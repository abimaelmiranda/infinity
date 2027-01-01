//! Processos abertos no PC e os que o app abre por conta própria.
use super::os;
use anyhow::Result;
use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
};

pub struct Process {
    pub pid: u32,
    pub parent: u32,
}

pub fn list() -> Vec<Process> {
    os::process::list()
}

/// O executável do processo.
///
/// Pelo Proton, o Linux diz que todo jogo é o `wine`. Lá, a resposta certa é o `.exe` que está na linha de
/// comando, como faz o monitor de processos do Hatband.
pub fn path(pid: u32) -> Option<PathBuf> {
    os::process::path(pid)
}

/// Se há algum processo aberto a partir desse executável.
pub fn is_running(exe: &Path) -> bool {
    let wanted = os::process::comparable(exe);
    list().iter().any(|process| path(process.pid).is_some_and(|path| os::process::comparable(&path) == wanted))
}

/// O executável do processo está dentro dessa pasta.
pub fn runs_from(pid: u32, dir: &Path) -> bool {
    path(pid).is_some_and(|path| os::process::comparable(&path).starts_with(os::process::comparable(dir)))
}

/// O mesmo programa pelo lugar de verdade da pasta dele: alguns se recusam a abrir por uma pasta ligada a outra.
pub fn unlinked(program: &Path) -> PathBuf {
    let real =
        program.parent().zip(program.file_name()).and_then(|(dir, name)| Some(os::process::real(dir)?.join(name)));
    real.unwrap_or_else(|| program.to_path_buf())
}

/// Encerra na hora, sem dar chance de salvar.
pub fn kill(pid: u32) -> Result<()> {
    os::process::kill(pid)
}

/// Processo parado enquanto este valor existir.
pub struct Frozen(os::process::Suspended);

impl Frozen {
    pub fn new(pid: u32) -> Result<Self> {
        os::process::Suspended::new(pid).map(Self)
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        self.0.resume();
    }
}

/// Abre um programa ou, onde o sistema não o faz sozinho, um script.
pub fn program_or_script(path: &Path) -> Command {
    os::process::program_or_script(path)
}

/// Um programa sem tela, aberto pelo app, não mostra janela nenhuma.
pub fn hide_window(command: &mut Command) -> &mut Command {
    os::process::hide_window(command)
}

/// Processos que fecham juntos: quando o valor some, ou o app morre, todos terminam.
pub struct Job(os::process::Job);

impl Job {
    pub fn new() -> Result<Self> {
        os::process::Job::new().map(Self)
    }

    /// Abre o programa já dentro do grupo, com tudo que ele abrir depois.
    pub fn spawn(&self, command: &mut Command) -> Result<Child> {
        self.0.spawn(command)
    }

    pub fn kill(&self) {
        self.0.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::Stdio,
        time::{Duration, Instant},
    };

    fn ping(seconds: &str) -> Command {
        let mut command = Command::new("ping");
        command.args([if cfg!(windows) { "-n" } else { "-c" }, seconds, "127.0.0.1"]).stdout(Stdio::null());
        command
    }

    #[test]
    fn grupo_fecha_os_processos() {
        let job = Job::new().unwrap();
        let mut child = job.spawn(&mut ping("30")).unwrap();
        let started = Instant::now();
        drop(job);
        child.wait().unwrap();
        assert!(started.elapsed().as_secs() < 10, "o ping levaria 30 segundos");
    }

    #[test]
    fn enxerga_o_proprio_processo() {
        let (pid, exe) = (std::process::id(), std::env::current_exe().unwrap());
        assert!(list().iter().any(|process| process.pid == pid));
        assert!(path(pid).unwrap().is_file());
        assert!(is_running(&exe) && !is_running(&exe.with_file_name("nao-existe.exe")));
        assert!(runs_from(pid, exe.parent().unwrap()) && !runs_from(pid, &exe.with_file_name("outra")));
    }

    #[cfg(windows)]
    #[test]
    fn reconhece_por_uma_pasta_ligada() {
        let dir = tempfile::tempdir().unwrap();
        let (link, exe) = (dir.path().join("ligada"), std::env::current_exe().unwrap());
        let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(exe.parent().unwrap()).output();
        assert!(made.unwrap().status.success());
        assert!(runs_from(std::process::id(), &link));
        std::fs::remove_dir(link).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn acha_o_lugar_de_verdade() {
        let dir = tempfile::tempdir().unwrap();
        let (link, exe) = (dir.path().join("ligada"), std::env::current_exe().unwrap());
        let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(exe.parent().unwrap()).output();
        assert!(made.unwrap().status.success());
        let found = unlinked(&link.join(exe.file_name().unwrap()));
        std::fs::remove_dir(&link).unwrap();
        assert!(found.is_file() && !found.starts_with(&link) && !found.to_string_lossy().starts_with(r"\\"));
        assert_eq!(unlinked(Path::new("nao-existe/a.exe")), Path::new("nao-existe/a.exe"));
    }

    #[test]
    fn pausa_e_solta_um_processo() {
        let started = Instant::now();
        let mut child = ping("3").spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let frozen = Frozen::new(child.id()).unwrap();
        std::thread::sleep(Duration::from_secs(4));
        assert!(child.try_wait().unwrap().is_none(), "levaria 2 segundos se não estivesse parado");
        drop(frozen);
        child.wait().unwrap();
        assert!(started.elapsed().as_secs() < 10);
    }
}
