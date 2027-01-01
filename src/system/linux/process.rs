//! Processos pelo `/proc`.
use super::text;
use crate::{system::process::Process, t};
use anyhow::{Result, bail};
use std::{
    fs, io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
};

/// Um grupo de processos do Unix. O programa também recebe o sinal de encerrar se a thread que o abriu morrer.
pub struct Job(Mutex<Vec<u32>>);

impl Job {
    pub fn new() -> Result<Self> {
        Ok(Self(Mutex::default()))
    }

    /// Chame em uma thread que fique até o programa terminar.
    pub fn spawn(&self, command: &mut Command) -> Result<Child> {
        // Só chamadas que valem entre o `fork` e o `exec`.
        unsafe {
            command.process_group(0).pre_exec(|| {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        self.groups().push(child.id());
        Ok(child)
    }

    fn groups(&self) -> std::sync::MutexGuard<'_, Vec<u32>> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn kill(&self) {
        for group in self.groups().drain(..) {
            unsafe { libc::killpg(group as i32, libc::SIGKILL) };
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.kill();
    }
}

fn read(pid: u32, file: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&fs::read(format!("/proc/{pid}/{file}")).ok()?).into_owned())
}

pub fn list() -> Vec<Process> {
    let pids = fs::read_dir("/proc").into_iter().flatten().flatten();
    let pids = pids.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    pids.filter_map(|pid| Some(Process { pid, parent: text::parent(&read(pid, "stat")?)? })).collect()
}

pub fn path(pid: u32) -> Option<PathBuf> {
    let program = fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let name = program.file_name()?.to_str()?;
    if name.starts_with("wine") {
        return windows_path(pid).or(Some(program));
    }
    Some(program)
}

/// O `.exe` que um processo do Wine está rodando.
fn windows_path(pid: u32) -> Option<PathBuf> {
    let command = read(pid, "cmdline")?;
    let program = text::windows_program(&command)?;
    if let Some((letter, rest)) = text::drive(program) {
        let environment = read(pid, "environ")?;
        let prefix = Path::new(text::variable(&environment, "WINEPREFIX")?);
        // Cada letra é um atalho para uma pasta.
        return Some(prefix.join(format!("dosdevices/{letter}:")).join(rest));
    }
    let program = program.replace('\\', "/");
    if program.starts_with('/') {
        return Some(program.into());
    }
    Some(fs::read_link(format!("/proc/{pid}/cwd")).ok()?.join(program))
}

/// Sem atalhos: a Steam e o Wine usam vários para a mesma pasta.
pub fn comparable(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

pub fn real(dir: &Path) -> Option<PathBuf> {
    dir.canonicalize().ok()
}

pub fn program_or_script(path: &Path) -> Command {
    use std::os::unix::fs::PermissionsExt;
    if path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("sh"))
        && !std::fs::metadata(path).is_ok_and(|data| data.permissions().mode() & 0o111 != 0)
    {
        let mut command = Command::new("bash");
        command.arg(path);
        return command;
    }
    Command::new(path)
}

pub fn hide_window(command: &mut Command) -> &mut Command {
    command
}

fn signal(pid: u32, signal: i32) -> Result<()> {
    if unsafe { libc::kill(pid as i32, signal) } != 0 {
        bail!(t!("o Linux não permitiu controlar o jogo: {problem}", problem = io::Error::last_os_error()));
    }
    Ok(())
}

pub fn kill(pid: u32) -> Result<()> {
    signal(pid, libc::SIGKILL)
}

pub struct Suspended(u32);

impl Suspended {
    pub fn new(pid: u32) -> Result<Self> {
        signal(pid, libc::SIGSTOP).map(|()| Self(pid))
    }

    pub fn resume(&self) {
        _ = signal(self.0, libc::SIGCONT);
    }
}
