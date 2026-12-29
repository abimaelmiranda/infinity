//! Os programas que uma receita abre: os que trabalham sem janela e o instalador que conversa com a pessoa.
use crate::{
    system::process::{Job, hide_window, program_or_script},
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    fs::File,
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// O que os programas da receita escreveram, para entender uma falha.
pub(super) const LOG: &str = "instalacao.log";

/// Roda sem janela até terminar. `false` quando foi cancelado.
pub(super) fn run(dir: &Path, program: &str, args: &[String], cancel: &AtomicBool) -> Result<bool> {
    let log = File::create(dir.join(LOG))?;
    let mut command = program_or_script(&dir.join(program));
    command.args(args).current_dir(dir).stdin(Stdio::null()).stderr(log.try_clone()?).stdout(log);
    let job = Job::new()?;
    let mut child =
        job.spawn(hide_window(&mut command)).with_context(|| t!("não foi possível abrir o {program}", program))?;
    let Some(status) = wait(&mut child, cancel)? else {
        // Leva junto o que ele abriu.
        job.kill();
        child.wait()?;
        return Ok(false);
    };
    if !status.success() {
        bail!(t!(
            "o {program} não aceitou o arquivo do jogo ou falhou; o motivo está em {log}, na pasta do projeto",
            program,
            log = LOG
        ));
    }
    Ok(true)
}

/// Abre o instalador do projeto e espera a pessoa terminar. `false` quando foi cancelado.
/// Fora de um grupo: o jogo que ele abrir no final não pode fechar junto com o app.
pub(super) fn guide(setup: &Path, cancel: &AtomicBool) -> Result<bool> {
    let dir = setup.parent().context(t!("instalador sem pasta"))?;
    let mut child =
        Command::new(setup).current_dir(dir).spawn().context(t!("não foi possível abrir o instalador do projeto"))?;
    if wait(&mut child, cancel)?.is_none() {
        child.kill()?;
        child.wait()?;
        return Ok(false);
    }
    Ok(true)
}

/// `None` quando foi cancelado; o programa segue aberto.
fn wait(child: &mut Child, cancel: &AtomicBool) -> Result<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
