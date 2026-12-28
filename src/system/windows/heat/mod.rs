//! Temperatura do processador pelo PawnIO, um driver aberto e assinado que só atende administradores.
//!
//! O ajudante fica em uma pasta que só administrador muda e é aberto por uma tarefa agendada, que já tem a
//! permissão. Ele escreve a temperatura em um canal que o app só pode ler.
mod pawnio;
mod ryzen;
mod serve;
mod setup;

use super::{permission, run_as_admin};
use crate::{
    system::heat::{Driver, Finish},
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    fs::OpenOptions,
    io::Read,
    path::Path,
    time::{Duration, Instant},
};

const EXE: &str = "infinity-sensores.exe";
const TASK: &str = r"Infinity\Temperatura do processador";
const PIPE: &str = r"\\.\pipe\infinity-temperatura";

const INSTALL: &str = "--instalar";
const REMOVE: &str = "--remover";
const REMOVE_ALL: &str = "--remover-tudo";

pub const NEEDS_HELPER: bool = true;

pub const DRIVER: Driver = Driver {
    url: "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe",
    sha256: "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032",
};

/// Como o ajudante diz ao app o que aconteceu.
#[derive(Clone, Copy)]
#[repr(i32)]
enum Outcome {
    Done = 0,
    Failed = 1,
    BadDriver = 2,
    DriverFailed = 3,
    /// O mesmo código que o Windows usa.
    Restart = 3010,
}

pub fn is_supported() -> bool {
    ryzen::is_supported()
}

pub fn is_installed() -> bool {
    setup::folder().is_ok_and(|folder| folder.join(EXE).is_file())
}

pub fn has_driver() -> bool {
    setup::driver_folder().is_some()
}

pub fn install(driver: Option<&Path>) -> Result<Finish> {
    // A tarefa é da conta de quem pediu, mesmo que outra pessoa aprove.
    let mut args = format!("{INSTALL} {}", permission::current_user()?);
    if let Some(driver) = driver {
        args += &format!(" \"{}\"", driver.display());
    }
    elevate(&args)
}

pub fn remove(driver: bool) -> Result<Finish> {
    elevate(if driver { REMOVE_ALL } else { REMOVE })
}

fn elevate(args: &str) -> Result<Finish> {
    let exe = std::env::current_exe()?.with_file_name(EXE);
    if !exe.is_file() {
        bail!(t!("o {file} não está ao lado do Infinity", file = EXE));
    }
    let code =
        run_as_admin(exe.to_str().context(t!("a pasta do Infinity tem um nome que o Windows não aceita"))?, args)?;
    match code as i32 {
        code if code == Outcome::Done as i32 => Ok(Finish::Ready),
        code if code == Outcome::Restart as i32 => Ok(Finish::NeedsRestart),
        code if code == Outcome::BadDriver as i32 => bail!(t!("o driver baixado não é o esperado")),
        code if code == Outcome::DriverFailed as i32 => bail!(t!("o instalador do PawnIO não terminou")),
        _ => bail!(t!("o Windows não deixou o ajudante terminar")),
    }
}

/// Abre o ajudante e entrega cada leitura, até `send` devolver `false` ou ele fechar.
pub fn follow(mut send: impl FnMut(u32) -> bool) {
    const PATIENCE: Duration = Duration::from_secs(10);
    // Se já estiver aberto, a tarefa não abre outro.
    if setup::tasks(&["/run", "/tn", TASK]).is_err() {
        return;
    }
    let since = Instant::now();
    let mut pipe = loop {
        match OpenOptions::new().read(true).open(PIPE) {
            Ok(pipe) => break pipe,
            Err(_) if since.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => return,
        }
    };
    let mut degrees = [0];
    while pipe.read_exact(&mut degrees).is_ok() && send(u32::from(degrees[0])) {}
}

/// Sem argumentos, mede; com eles, instala ou remove.
pub fn helper() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args.as_slice() {
        [] => serve::run().map(|()| Outcome::Done),
        [INSTALL, user] => setup::install(user, None),
        [INSTALL, user, driver] => setup::install(user, Some(Path::new(driver))),
        [REMOVE] => setup::remove(false),
        [REMOVE_ALL] => setup::remove(true),
        _ => Ok(Outcome::Failed),
    };
    outcome.unwrap_or(Outcome::Failed) as i32
}
