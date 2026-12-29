//! O instalador em passos: o próprio app, com o pacote do Velopack levado no fim do executável.
//!
//! `payload` acha o pacote, `folder` decide onde pode instalar, e aqui o Velopack faz o trabalho, sem mostrar nada.
//! A tela é de `src/ui/installer`.
mod folder;
mod payload;

pub use folder::{Place, choose, installed_place, places};
pub use payload::Payload;

use crate::{
    install,
    system::{
        self,
        desktop::{self, GameWindow},
        installed, process,
    },
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

/// A licença do projeto, que a pessoa aceita ao instalar; quem atualiza já a aceitou.
pub const LICENSE: &str = include_str!("../../LICENSE");

/// O nome no registro do sistema; o mesmo `--packId` de `tools/instalador.ps1`.
const NAME: &str = "Infinity";

/// Onde o Infinity já está instalado. A pasta pode ter sido apagada à mão, e aí não conta.
pub fn current() -> Option<PathBuf> {
    installed::folder(NAME).filter(|folder| install::is_installed(folder))
}

/// Instala ou troca a versão que está na pasta, mantendo os dados. Demora alguns segundos.
pub fn run(payload: &Payload, folder: &Path) -> Result<()> {
    folder::check(folder)?;
    // O Velopack fecharia à força, sem o app gravar a biblioteca.
    if process::list().iter().any(|process| process::runs_from(process.pid, folder)) {
        bail!(t!("o Infinity está aberto; feche e tente de novo"));
    }
    let work = std::env::temp_dir().join(format!("infinity-instalador-{}", std::process::id()));
    fs::create_dir_all(&work).with_context(|| t!("não foi possível criar {path}", path = work.display()))?;
    let result = unpack(payload, folder, &work);
    _ = fs::remove_dir_all(&work);
    result
}

fn unpack(payload: &Payload, folder: &Path, work: &Path) -> Result<()> {
    let (setup, log) = (work.join("setup.exe"), work.join("setup.log"));
    payload.extract(&setup)?;
    let mut command = Command::new(&setup);
    command.arg("--silent").arg("--installto").arg(folder).arg("--log").arg(&log);
    let status = process::hide_window(&mut command).status().context(t!("não foi possível abrir o pacote"))?;
    if status.success() && install::is_installed(folder) {
        return Ok(());
    }
    let log = fs::read_to_string(&log).unwrap_or_default();
    match problem(&log) {
        Some(reason) => bail!(t!("a instalação não terminou: {reason}", reason)),
        None => bail!(t!("a instalação não terminou")),
    }
}

/// O último erro que o Velopack anotou, sem a hora e o processo.
fn problem(log: &str) -> Option<&str> {
    log.lines().rev().find_map(|line| line.split_once("[ERROR]")).map(|(_, reason)| reason.trim())
}

/// Abre o app recém-instalado e volta quando a janela dele aparece. Se o instalador fechasse antes, o sistema daria a
/// frente a outro programa.
pub fn open(folder: &Path) -> Result<()> {
    const PATIENCE: Duration = Duration::from_secs(10);
    let program = install::program(folder);
    let Some(pid) = system::open(&program, "", program.parent())? else { return Ok(()) };
    desktop::give_way(pid);
    let started = Instant::now();
    while started.elapsed() < PATIENCE && GameWindow::find(&[pid]).is_none() {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mostra_o_ultimo_erro_do_velopack() {
        let log = "[setup:1] [10:00:00] [ERROR] antigo\n[setup:1] [10:00:01] [ERROR] sem espaço\n[setup:1] [INFO] fim";
        assert_eq!(problem(log), Some("sem espaço"));
        assert_eq!(problem("[setup:1] [INFO] fim"), None);
    }
}
