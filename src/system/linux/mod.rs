//! O Linux cumprindo os contratos de `system`, um arquivo para cada. São de uso interno: `text`, que lê as respostas do
//! sistema, `proton` e `library`.
//!
//! Compila, mas ainda não rodou em um PC de verdade. O que falta, e responde que não tem: páginas da web (`browser` e
//! `input`), FPS (`fps`) e a janela do jogo (`desktop`), sem a qual não há painel do Home.
pub mod browser;
pub mod clock;
pub mod compat;
pub mod crash;
pub mod desktop;
pub mod disks;
pub mod fps;
pub mod heat;
pub mod home;
pub mod input;
pub mod installed;
pub mod language;
pub mod launchers;
pub mod library;
pub mod overlay;
pub mod pad;
pub mod permission;
pub mod power;
pub mod process;
mod proton;
pub mod sensors;
pub mod startup;
mod text;
pub mod vault;
pub mod volume;

use crate::t;
use anyhow::{Context, Result, bail};
use std::{
    ffi::OsStr,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    os::{
        linux::net::SocketAddrExt,
        unix::{
            fs::PermissionsExt,
            net::{SocketAddr, UnixListener},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError},
};

pub const NAME: &str = "Linux";
pub const RUNNABLE: &[&str] = &["exe", "bat", "cmd", "sh", "appimage", "desktop", "x86_64"];

pub fn is_first(name: &str) -> bool {
    // Um soquete sem arquivo: some com o processo, mesmo se ele travar. O nome tem limite de tamanho, daí o resumo.
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    let Ok(address) = SocketAddr::from_abstract_name(format!("infinity-{:016x}", hasher.finish())) else { return true };
    match UnixListener::bind_addr(&address) {
        Ok(listener) => {
            // Fica aberto de propósito, até o app fechar.
            std::mem::forget(listener);
            true
        }
        // Com outro problema, é melhor abrir do que recusar.
        Err(error) => error.kind() != std::io::ErrorKind::AddrInUse,
    }
}

/// O Wayland não deixa um programa trazer a janela de outro para a frente.
pub fn bring_to_front(_title: &str) {}

pub fn alert(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    let shown = [("kdialog", ["--title", title, "--error", text]), ("notify-send", ["-u", "critical", title, text])];
    for (program, args) in shown {
        if Command::new(program).args(args).status().is_ok_and(|status| status.success()) {
            return;
        }
    }
}

pub fn has_protocol(scheme: &str) -> bool {
    let kind = format!("x-scheme-handler/{scheme}");
    answer("xdg-mime", &["query", "default", &kind]).is_ok_and(|program| !program.trim().is_empty())
}

pub fn open(target: &OsStr, args: &str, directory: Option<&Path>) -> Result<Option<u32>> {
    let path = Path::new(target);
    let runs = fs::metadata(path).is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0);
    if runs {
        let mut command = Command::new(path);
        command.args(text::split_args(args).context(t!("falta fechar uma aspa nos parâmetros"))?);
        if let Some(directory) = directory {
            command.current_dir(directory);
        }
        return start(&mut command).map(Some);
    }
    start(Command::new("xdg-open").arg(target)).context(t!("o Linux não conseguiu abrir"))?;
    // O `xdg-open` só repassa o pedido: o número dele não é o do programa que abriu.
    Ok(None)
}

/// Abre um programa que continua depois do app e devolve o número dele.
fn start(command: &mut Command) -> Result<u32> {
    let child = command.stdin(Stdio::null()).process_group(0).spawn()?;
    let pid = child.id();
    // Sem alguém esperando, o programa terminado continuaria na lista de processos, como se o jogo não fechasse.
    std::thread::spawn(move || {
        let mut child = child;
        child.wait()
    });
    Ok(pid)
}

/// O que um programa do sistema respondeu.
fn answer(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program).args(args).stdin(Stdio::null()).output();
    let output = output.with_context(|| t!("falta o programa {program}", program))?;
    if !output.status.success() {
        bail!("{program}: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Procura um programa nas pastas do sistema.
fn find_program(name: &str) -> Option<PathBuf> {
    let folders = std::env::var_os("PATH")?;
    std::env::split_paths(&folders).map(|folder| folder.join(name)).find(|path| path.is_file())
}

/// O cursor some quando a pessoa usa o controle. Aqui falta: o GPUI não oferece isso, e o Wayland só deixa a
/// própria janela esconder o dela.
pub fn show_cursor(_show: bool) {}

/// O PipeWire toca a partir de um arquivo, então cada som é gravado uma vez.
pub fn play_wave(wave: &'static [u8]) {
    static PLAYING: Mutex<Option<Child>> = Mutex::new(None);
    let folder = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
    let file = folder.join(format!("infinity-{}-{:x}.wav", std::process::id(), wave.as_ptr() as usize));
    if !file.exists() && fs::write(&file, wave).is_err() {
        return;
    }
    let mut playing = PLAYING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(mut before) = playing.take() {
        _ = before.kill();
        _ = before.wait();
    }
    *playing = Command::new("pw-play").arg(file).stdin(Stdio::null()).stderr(Stdio::null()).spawn().ok();
}
