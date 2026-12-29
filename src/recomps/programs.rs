//! Os programas que uma receita abre: os que trabalham sem janela e o instalador que conversa com a pessoa.
use crate::{
    language::translated,
    system::process::{Job, hide_window, program_or_script},
    t,
};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::Duration,
};

/// O que os programas da receita escreveram, para entender uma falha.
pub(super) const LOG: &str = "instalacao.log";

/// Quanto esperar pelas últimas linhas depois que o programa fechou: um filho dele pode segurar a saída aberta.
const LAST_WORDS: Duration = Duration::from_secs(2);

/// Um programa que conta o que está fazendo, com uma linha de JSON por vez.
pub(super) struct Speech<'a> {
    /// O nosso texto para cada `error` conhecido.
    pub problems: &'a BTreeMap<String, String>,
    pub progress: &'a mut dyn FnMut(f32),
}

#[derive(Default, Deserialize)]
struct Line {
    fraction: Option<f32>,
    error: Option<String>,
}

/// Roda sem janela até terminar. `false` quando foi cancelado.
pub(super) fn run(
    dir: &Path,
    program: &str,
    args: &[String],
    mut speech: Option<Speech>,
    cancel: &AtomicBool,
) -> Result<bool> {
    let log = File::create(dir.join(LOG))?;
    let mut command = program_or_script(&dir.join(program));
    command.args(args).current_dir(dir).stdin(Stdio::null()).stderr(log.try_clone()?);
    let said = if speech.is_some() {
        Some(log)
    } else {
        command.stdout(log);
        None
    };
    if said.is_some() {
        command.stdout(Stdio::piped());
    }
    let job = Job::new()?;
    let mut child =
        job.spawn(hide_window(&mut command)).with_context(|| t!("não foi possível abrir o {program}", program))?;
    let lines = said.zip(child.stdout.take()).map(|(log, stdout)| listen(stdout, log));
    let mut error = None;
    let mut hear = |line: Line| {
        if let (Some(fraction), Some(speech)) = (line.fraction, &mut speech) {
            (speech.progress)(fraction.clamp(0., 1.));
        }
        error = line.error.or(error.take());
    };
    let status = wait(&mut child, cancel, &mut || lines.iter().flat_map(Receiver::try_iter).for_each(&mut hear))?;
    let Some(status) = status else {
        // Leva junto o que ele abriu.
        job.kill();
        child.wait()?;
        return Ok(false);
    };
    if let Some(lines) = &lines {
        while let Ok(line) = lines.recv_timeout(LAST_WORDS) {
            hear(line);
        }
    }
    let known = error.zip(speech).and_then(|(error, speech)| speech.problems.get(&error));
    if let Some(text) = known.filter(|_| !status.success()) {
        bail!(translated(text));
    }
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
    if wait(&mut child, cancel, &mut || {})?.is_none() {
        child.kill()?;
        child.wait()?;
        return Ok(false);
    }
    Ok(true)
}

/// Lê em outra thread, para o cancelamento não esperar a próxima linha. Tudo também vai para o registro.
fn listen(stdout: ChildStdout, mut log: File) -> Receiver<Line> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for text in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            _ = log.write_all(&text).and_then(|()| log.write_all(b"\n"));
            if let Ok(line) = serde_json::from_slice(&text)
                && tx.send(line).is_err()
            {
                break;
            }
        }
    });
    rx
}

/// `None` quando foi cancelado; o programa segue aberto.
fn wait(child: &mut Child, cancel: &AtomicBool, tick: &mut dyn FnMut()) -> Result<Option<ExitStatus>> {
    loop {
        tick();
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn speak(script: &str) -> (Result<bool>, Vec<f32>, String) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("fala.ps1"), script).unwrap();
        let problems = BTreeMap::from([("not-a-game".to_string(), "não é este jogo".to_string())]);
        let mut heard = Vec::new();
        let mut progress = |fraction| heard.push(fraction);
        let speech = Speech { problems: &problems, progress: &mut progress };
        let result = run(dir.path(), "fala.ps1", &[], Some(speech), &AtomicBool::new(false));
        (result, heard, std::fs::read_to_string(dir.path().join(LOG)).unwrap())
    }

    #[test]
    fn ouve_o_andamento() {
        let script = r#"'{"event":"progress","fraction":0.25}'; 'texto solto'; '{"type":"result","error":null}'"#;
        let (result, heard, log) = speak(script);
        assert!(result.unwrap());
        assert_eq!(heard, [0.25]);
        assert!(log.contains("texto solto"));
    }

    #[test]
    fn traduz_o_erro_conhecido() {
        let (result, ..) = speak(r#"'{"type":"result","error":"not-a-game"}'; exit 71"#);
        assert_eq!(result.unwrap_err().to_string(), "não é este jogo");
        let (result, ..) = speak(r#"'{"type":"result","error":"outro"}'; exit 79"#);
        assert!(result.unwrap_err().to_string().contains(LOG));
    }
}
