//! Percebe que o app vai fechar por erro e registra antes de ele sumir.
//!
//! Quem grava é uma thread à parte, que já existe desde o começo: a que falhou pode estar sem pilha, e nela não dá para
//! fazer quase nada.
use super::Reports;
use crate::system::crash::{self, Fault};
use std::{
    backtrace::Backtrace,
    cell::RefCell,
    panic::{self, PanicHookInfo},
    path::Path,
    sync::{
        Condvar, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, ThreadId},
    time::Duration,
};

/// Se a gravação travar, o app fecha mesmo assim.
const PATIENCE: Duration = Duration::from_secs(10);

static WRITER: OnceLock<Sender<Crash>> = OnceLock::new();
static MAIN: OnceLock<ThreadId> = OnceLock::new();
static REPORTED: AtomicBool = AtomicBool::new(false);
static WRITTEN: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

thread_local! {
    /// O último erro desta thread, que talvez ainda não feche o app.
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

struct Crash {
    thread: String,
    cause: Cause,
}

enum Cause {
    /// Um erro do nosso código, já descrito.
    Panic(String),
    Fault(Fault),
}

/// Passa a observar. Chame da thread da interface: um erro nela sempre fecha o app.
pub fn watch(root: &Path) {
    let (tx, rx) = channel();
    let reports = Reports::at(root);
    if WRITER.set(tx).is_err()
        || thread::Builder::new().name("falhas".into()).spawn(move || write(&reports, &rx)).is_err()
    {
        return;
    }
    _ = MAIN.set(thread::current().id());
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        panicked(info);
        before(info);
    }));
    crash::on_fault(|fault| report(Cause::Fault(fault)));
}

/// Um erro em uma thread de trabalho encerra só ela, e o app segue: não é uma falha do app. A não ser que ele chegue a um
/// lugar de onde não pode subir, e então o Rust avisa com um segundo erro e encerra tudo.
fn panicked(info: &PanicHookInfo) {
    let message = info.payload_as_str().unwrap_or("erro sem texto");
    let place = info.location().map(|place| format!(" em {place}")).unwrap_or_default();
    let last = message.starts_with("panic in a ");
    if !last {
        let text = format!("{message}{place}\n\n{}", Backtrace::force_capture());
        LAST.with(|slot| *slot.borrow_mut() = Some(text));
    }
    if last || MAIN.get() == Some(&thread::current().id()) {
        let first = LAST.with(|slot| slot.borrow_mut().take());
        report(Cause::Panic(first.unwrap_or_else(|| format!("{message}{place}"))));
    }
}

/// Manda gravar e espera. Só a primeira falha conta; as que vêm na sequência são consequência dela.
fn report(cause: Cause) {
    if !REPORTED.swap(true, Ordering::SeqCst) {
        let thread = thread::current().name().unwrap_or("sem nome").to_string();
        let Some(writer) = WRITER.get() else { return };
        if writer.send(Crash { thread, cause }).is_err() {
            return;
        }
    }
    let written = WRITTEN.0.lock().unwrap_or_else(PoisonError::into_inner);
    _ = WRITTEN.1.wait_timeout_while(written, PATIENCE, |written| !*written);
}

fn write(reports: &Reports, crashes: &Receiver<Crash>) {
    let Ok(Crash { thread, cause }) = crashes.recv() else { return };
    let (what, fault) = match cause {
        Cause::Panic(text) => (text, None),
        Cause::Fault(fault) => (fault.describe(), Some(fault)),
    };
    _ = reports.save(&format!("Thread: {thread}\n{what}"), |file| crash::dump(file, fault.as_ref()));
    *WRITTEN.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
    WRITTEN.1.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    const KIND: &str = "INFINITY_TESTE_FALHA";
    const FOLDER: &str = "INFINITY_TESTE_PASTA";

    /// Quebra de propósito, em um processo próprio. Sem a variável, não faz nada.
    #[test]
    #[ignore = "é aberto por guarda_cada_tipo_de_falha"]
    fn quebra() {
        let (Ok(kind), Ok(folder)) = (std::env::var(KIND), std::env::var(FOLDER)) else { return };
        watch(Path::new(&folder));
        extern "C" fn no_way_up() {
            panic!("erro sem saída");
        }
        #[allow(unconditional_recursion)]
        fn endless(depth: u64) -> u64 {
            std::hint::black_box([depth; 64])[0] + endless(depth + 1)
        }
        let worker = |work: fn()| thread::Builder::new().name("trabalho".into()).spawn(work).unwrap().join();
        match kind.as_str() {
            "interface" => panic!("erro na interface"),
            "trabalho" => _ = worker(|| panic!("erro que não fecha o app")),
            "sem saída" => _ = worker(|| no_way_up()),
            "memória" => _ = worker(|| unsafe { std::ptr::null_mut::<u8>().wrapping_add(8).write_volatile(1) }),
            "pilha" => _ = worker(|| _ = std::hint::black_box(endless(0))),
            other => unreachable!("{other}"),
        }
    }

    /// O que ficou guardado: o texto e o tamanho do retrato.
    fn crash_with(kind: &str) -> Option<(String, u64)> {
        let dir = tempfile::tempdir().unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["crash::watch::tests::quebra", "--exact", "--ignored"]);
        command.env(KIND, kind).env(FOLDER, dir.path()).output().unwrap();
        let files: Vec<_> = fs::read_dir(dir.path().join("falhas")).ok()?.flatten().map(|entry| entry.path()).collect();
        let find = |end: &str| files.iter().find(|path| path.extension().is_some_and(|kind| kind == end));
        let dump = find("dmp").map_or(0, |path| path.metadata().unwrap().len());
        Some((fs::read_to_string(find("txt")?).unwrap(), dump))
    }

    #[test]
    fn guarda_cada_tipo_de_falha() {
        let mut cases = vec![("interface", "erro na interface"), ("sem saída", "erro sem saída")];
        if cfg!(windows) {
            cases.extend([("memória", "exceção 0xC0000005"), ("pilha", "exceção 0xC00000FD")]);
        }
        for (kind, expected) in cases {
            let (text, dump) = crash_with(kind).unwrap_or_else(|| panic!("{kind} não deixou registro"));
            assert!(text.contains(expected), "{kind}: {text}");
            assert_eq!(dump > 0, cfg!(windows), "{kind}");
        }
        assert!(crash_with("trabalho").is_none(), "o app continuaria aberto");
    }
}
