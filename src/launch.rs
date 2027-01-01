//! Abre o jogo e acompanha até fechar, para contar o tempo jogado.
use crate::{
    emulators,
    model::{ExecutionProfile, Game, Launch},
    store::Stores,
    system::{compat, process},
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_secs(2);
/// A loja pode atualizar o jogo ou mostrar avisos antes de abrir.
const START_TIMEOUT: Duration = Duration::from_secs(180);
/// Launchers fecham antes de o jogo aparecer; espera um pouco antes de encerrar.
const END_GRACE: Duration = Duration::from_secs(8);

pub enum Event {
    /// Processos do jogo: a primeira vez é quando ele abriu, as outras quando mudaram.
    Running(Vec<u32>),
    /// Segundos jogados.
    Ended(u64),
    /// Abriu, mas não dá para acompanhar.
    Untracked,
}

/// Abre o jogo e bloqueia até ele terminar. Rode em uma thread própria. `data` é a pasta de dados do app.
pub fn play(game: &Game, stores: &Stores, emulators: &Path, data: &Path, notify: impl Fn(Event)) -> Result<()> {
    let before = run_auxiliary(game, game.execution.before.as_deref(), data)?;
    let pid = match &game.launch {
        Launch::Store { .. } => {
            stores.of(game.source).context(t!("este jogo não vem de uma loja"))?.launch(game)?;
            None
        }
        Launch::Exe { path, args } => {
            if !path.is_file() {
                bail!(t!("{path} não foi encontrado", path = path.display()));
            }
            compat::run_profile(&game.id, &process::unlinked(path), args, data, &game.execution)?
        }
        Launch::Rom { system, path } => {
            emulators::find(system).context(t!("este console não é conhecido"))?.launch(emulators, path)?
        }
    };
    let mut watch = Watch::new(pid, game.install_dir.as_deref());
    watch.auxiliary.extend(before);
    if watch.is_blind() {
        notify(Event::Untracked);
        return Ok(());
    }
    let opened = Instant::now();
    let mut known = watch.running();
    while known.is_empty() {
        if opened.elapsed() > START_TIMEOUT {
            notify(Event::Untracked);
            return Ok(());
        }
        std::thread::sleep(POLL);
        known = watch.running();
    }
    notify(Event::Running(known.clone()));
    let started = Instant::now();
    let mut last_seen = Instant::now();
    loop {
        std::thread::sleep(POLL);
        let alive = watch.running();
        if !alive.is_empty() {
            last_seen = Instant::now();
            if alive != known {
                known = alive;
                notify(Event::Running(known.clone()));
            }
        } else if last_seen.elapsed() >= END_GRACE {
            let result = run_auxiliary(game, game.execution.after.as_deref(), data);
            notify(Event::Ended(last_seen.duration_since(started).as_secs()));
            return result.map(|_| ());
        }
    }
}

/// O auxiliar é aberto separadamente, sem entrar na família de processos do jogo.
fn run_auxiliary(game: &Game, program: Option<&Path>, data: &Path) -> Result<Option<u32>> {
    if let Some(program) = program {
        if !program.is_file() {
            bail!(t!("{path} não foi encontrado", path = program.display()));
        }
        let profile =
            ExecutionProfile { environment: game.execution.environment.clone(), ..ExecutionProfile::default() };
        return compat::run_profile(&game.id, &process::unlinked(program), "", data, &profile);
    }
    Ok(None)
}

struct Watch {
    family: HashSet<u32>,
    auxiliary: HashSet<u32>,
    dir: Option<PathBuf>,
    paths: HashMap<u32, bool>,
}

impl Watch {
    fn new(pid: Option<u32>, dir: Option<&Path>) -> Self {
        Self {
            family: pid.into_iter().collect(),
            auxiliary: HashSet::new(),
            dir: dir.map(Path::to_path_buf),
            paths: HashMap::new(),
        }
    }

    fn is_blind(&self) -> bool {
        self.family.is_empty() && self.dir.is_none()
    }

    /// Conta o processo aberto, seus filhos e tudo que roda de dentro da pasta do jogo.
    fn running(&mut self) -> Vec<u32> {
        let processes = process::list();
        loop {
            let before = self.family.len() + self.auxiliary.len();
            for process in &processes {
                if self.family.contains(&process.parent) {
                    self.family.insert(process.pid);
                }
                if self.auxiliary.contains(&process.parent) {
                    self.auxiliary.insert(process.pid);
                }
            }
            if self.family.len() + self.auxiliary.len() == before {
                break;
            }
        }
        let alive: HashSet<u32> = processes.iter().map(|process| process.pid).collect();
        // PIDs são reciclados: esquece os que morreram.
        self.family.retain(|pid| alive.contains(pid));
        self.auxiliary.retain(|pid| alive.contains(pid));
        self.paths.retain(|pid, _| alive.contains(pid));
        if !self.family.is_empty() {
            return sorted(self.family.iter());
        }
        let Some(dir) = &self.dir else { return Vec::new() };
        sorted(alive.iter().filter(|pid| {
            !self.auxiliary.contains(*pid) && *self.paths.entry(**pid).or_insert_with(|| process::runs_from(**pid, dir))
        }))
    }
}

fn sorted<'a>(pids: impl Iterator<Item = &'a u32>) -> Vec<u32> {
    let mut list: Vec<u32> = pids.copied().collect();
    list.sort_unstable();
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acompanha_processo_ate_fechar() {
        #[cfg(windows)]
        let mut command = {
            let mut command = std::process::Command::new("ping");
            command.args(["-n", "30", "127.0.0.1"]);
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = std::process::Command::new("sleep");
            command.arg("30");
            command
        };
        let mut child = command.stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut watch = Watch::new(Some(child.id()), None);
        assert_eq!(watch.running(), [child.id()]);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(watch.running().is_empty());
    }

    #[test]
    fn acha_jogo_pela_pasta() {
        let exe = std::env::current_exe().unwrap();
        assert!(Watch::new(None, exe.parent()).running().contains(&std::process::id()));
        assert!(Watch::new(None, Some(Path::new(r"C:\pasta\que\nao\existe"))).running().is_empty());
        assert!(Watch::new(None, None).is_blind());
    }
}
