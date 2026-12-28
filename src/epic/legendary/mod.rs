//! Instala, abre e remove jogos da Epic sem o launcher dela, pelo Legendary (GPL-3.0), que roda
//! como programa separado: <https://github.com/legendary-gl/legendary>.
//!
//! Ele guarda a conta em um arquivo de texto puro. Aqui ele só recebe o token de acesso, que vence
//! em poucas horas, e o arquivo é apagado assim que o login termina. O token que renova a sessão
//! nunca sai do nosso cofre.
mod fetch;
mod folder;
mod output;

use crate::{
    download::{Download, Phase},
    epic::{Identity, online},
    model::Game,
    storage::{Storage, write_atomic},
    store::Installation,
    system::{
        compat,
        process::{self, Job},
    },
    t,
};
use anyhow::{Context, Result, bail};
pub use fetch::{OFFERED, TOOL, fetch};
use folder::{MARKER, claim, folder_name, release};
use output::{Progress, explain, failure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::Duration,
};

const EXE: &str = if cfg!(windows) { "legendary.exe" } else { "legendary" };
const POLL: Duration = Duration::from_millis(300);
const CONFIG: &str = "[Legendary]\ndisable_update_check = true\ndisable_update_notice = true\n";

/// O Legendary só aceita uma instalação ou remoção por vez.
static BUSY: Mutex<()> = Mutex::new(());
/// Quantos processos ainda precisam do arquivo da conta.
static LOGINS: Mutex<usize> = Mutex::new(0);

#[derive(Clone)]
pub struct Legendary {
    exe: PathBuf,
    /// Pasta de dados só dele: jogos instalados e catálogo.
    home: PathBuf,
    storage: Storage,
}

#[derive(Deserialize)]
struct Installed {
    title: String,
    install_path: PathBuf,
    #[serde(default)]
    is_dlc: bool,
}

impl Legendary {
    /// Procura o programa na pasta de dados, ao lado do Infinity ou em uma pasta `vendor` acima dele. No Linux, que o
    /// tem nas lojas de programas, também nas pastas do sistema.
    pub fn find(storage: &Storage) -> Option<Self> {
        let shared = if cfg!(windows) { None } else { std::env::var_os("PATH") }.unwrap_or_default();
        let exe = match std::env::var_os("INFINITY_LEGENDARY") {
            Some(path) => PathBuf::from(path),
            None => std::env::current_exe()
                .ok()?
                .ancestors()
                .skip(1)
                .flat_map(|dir| [dir.join(EXE), dir.join("vendor").join(EXE)])
                .chain([storage.root.join(EXE)])
                .chain(std::env::split_paths(&shared).map(|dir| dir.join(EXE)))
                .find(|path| path.is_file())?,
        };
        exe.is_file().then(|| Self { exe, home: storage.root.join("legendary"), storage: storage.clone() })
    }

    /// Apaga a conta que tenha sobrado se o app foi encerrado à força.
    pub fn forget_account(&self) {
        _ = fs::remove_file(self.account_file());
    }

    pub fn has(&self, app: &str) -> bool {
        self.read_installed().contains_key(app)
    }

    pub fn installed(&self) -> Vec<Game> {
        self.read_installed()
            .into_iter()
            .filter(|(_, game)| !game.is_dlc && game.install_path.is_dir())
            .filter_map(|(app, installed)| {
                let metadata = fs::read(self.home.join("metadata").join(format!("{app}.json"))).ok()?;
                let metadata = &serde_json::from_slice::<Value>(&metadata).ok()?["metadata"];
                let identity = Identity {
                    namespace: metadata["namespace"].as_str()?.into(),
                    item: metadata["id"].as_str()?.into(),
                    app,
                };
                let mut game = super::game(&identity, installed.title);
                game.installed = true;
                game.install_dir = Some(installed.install_path);
                Some(game)
            })
            .collect()
    }

    /// Bytes que o jogo ocupa instalado.
    pub fn required_space(&self, app: &str) -> Result<u64> {
        let _login = self.login()?;
        let mut command = self.command(["info", app, "--json"])?;
        let output = command.stderr(Stdio::null()).output()?;
        let info: Value = serde_json::from_slice(&output.stdout).context(t!("o Legendary não informou o tamanho"))?;
        info["manifest"]["disk_size"].as_u64().context(t!("o Legendary não informou o tamanho"))
    }

    /// Instala em uma pasta nova dentro de `base`, continua de onde parou ou atualiza um jogo que
    /// já está no disco. Bloqueia até terminar; ligue `cancel` para parar.
    pub fn install(
        &self,
        app: &str,
        title: &str,
        base: Option<&Path>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Download),
    ) -> Result<Installation> {
        let _turn = loop {
            match BUSY.try_lock() {
                Ok(turn) => break turn,
                Err(TryLockError::Poisoned(turn)) => break turn.into_inner(),
                Err(TryLockError::WouldBlock) if cancel.load(Ordering::Relaxed) => return Ok(Installation::Cancelled),
                Err(TryLockError::WouldBlock) => {
                    notify(Download { phase: Phase::Queued, ..Download::default() });
                    std::thread::sleep(POLL);
                }
            }
        };
        notify(Download::default());
        let updating = self.has(app);
        let mut args: Vec<&OsStr> = ["-y", "install", app, "--skip-sdl", "--skip-dlcs"].map(OsStr::new).to_vec();
        let folder = match base {
            Some(base) if !updating => Some(base.join(folder_name(title, app))),
            _ if updating => None,
            _ => bail!(t!("escolha onde instalar")),
        };
        // Antes de criar a pasta: sem conta não sobra nada no disco.
        let mut login = Some(self.login()?);
        if let Some(folder) = &folder {
            claim(folder)?;
            let base = folder.parent().context(t!("pasta de instalação inválida"))?;
            args.extend([OsStr::new("--base-path"), base.as_os_str()]);
            args.extend([OsStr::new("--game-folder"), folder.file_name().context(t!("pasta de instalação inválida"))?]);
        }

        let mut progress = Progress::default();
        let result = self.run(&args, cancel, |line| {
            if line.contains("Preparing download") {
                // A conta já foi lida.
                login = None;
            }
            if progress.read(line) {
                notify(progress.download);
            }
        })?;
        drop(login);
        match result {
            Finished::Cancelled => {
                if let Some(folder) = &folder {
                    release(folder);
                    _ = fs::remove_file(self.home.join("tmp").join(format!("{app}.resume")));
                }
                Ok(Installation::Cancelled)
            }
            Finished::Exited { problem, success } if !self.has(app) || (updating && !success) => {
                // Um download pela metade fica no disco para continuar depois; uma pasta vazia, não.
                if let Some(folder) = folder.filter(|folder| fs::read_dir(folder).is_ok_and(|list| list.count() == 1)) {
                    release(&folder);
                }
                bail!("{}", explain(problem.as_deref().unwrap_or(t!("o Legendary parou antes de terminar"))))
            }
            Finished::Exited { .. } => {
                if let Some(folder) = &folder {
                    _ = fs::remove_file(folder.join(MARKER));
                }
                Ok(Installation::Done)
            }
        }
    }

    /// Apaga os arquivos que o Legendary instalou; o que o jogo criou depois fica na pasta.
    pub fn uninstall(&self, app: &str) -> Result<()> {
        let _turn = match BUSY.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(turn)) => turn.into_inner(),
            Err(TryLockError::WouldBlock) => bail!(t!("espere o download da Epic terminar")),
        };
        let args = ["-y", "uninstall", app].map(OsStr::new);
        let result = self.run(&args, &AtomicBool::new(false), |_| {})?;
        if self.has(app) {
            let Finished::Exited { problem, .. } = result else { bail!(t!("cancelado")) };
            bail!("{}", explain(problem.as_deref().unwrap_or(t!("o Legendary não removeu o jogo"))));
        }
        Ok(())
    }

    /// Entra na conta e abre o jogo. Volta assim que ele abre.
    pub fn launch(&self, app: &str) -> Result<()> {
        let _login = self.login()?;
        // O jogo herda a saída de erros e segue aberto depois do Legendary: por isso um arquivo.
        let log = self.home.join("launch.log");
        // Jogos só para um jogador abrem mesmo com atualização pendente.
        let mut command = self.command(["launch", app, "--skip-version-check"])?;
        compat::wrap_legendary(&mut command, &format!("epic:{app}"), &self.storage.root)?;
        command.stdout(Stdio::null()).stderr(fs::File::create(&log)?).status().context(t!("o Legendary não abriu"))?;
        let output = String::from_utf8_lossy(&fs::read(&log)?).into_owned();
        if output.lines().any(|line| line.contains("INFO: Launching ")) {
            return Ok(());
        }
        let problem = output.lines().filter_map(failure).next_back();
        bail!("{}", explain(problem.unwrap_or(t!("o Legendary não abriu o jogo"))))
    }

    fn read_installed(&self) -> HashMap<String, Installed> {
        let data = fs::read(self.home.join("installed.json")).ok();
        data.and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    fn account_file(&self) -> PathBuf {
        self.home.join("user.json")
    }

    /// Empresta a conta enquanto o valor devolvido existir.
    fn login(&self) -> Result<Login> {
        let session =
            online::session(&self.storage)?.context(t!("conecte a conta da Epic em Configurações > Contas"))?;
        let mut count = LOGINS.lock().unwrap_or_else(|broken| broken.into_inner());
        fs::create_dir_all(&self.home)?;
        write_atomic(&self.account_file(), &serde_json::to_vec(&account(&session))?)?;
        *count += 1;
        Ok(Login(self.account_file()))
    }

    fn command<const N: usize>(&self, args: [&str; N]) -> Result<Command> {
        self.command_with(&args.map(OsStr::new))
    }

    fn command_with(&self, args: &[&OsStr]) -> Result<Command> {
        fs::create_dir_all(&self.home)?;
        let config = self.home.join("config.ini");
        if !config.exists() {
            fs::write(&config, CONFIG)?;
        }
        let mut command = Command::new(&self.exe);
        command
            .args(args)
            .env("LEGENDARY_CONFIG_PATH", &self.home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        process::hide_window(&mut command);
        Ok(command)
    }

    /// Roda até o fim, entregando cada linha. Ele e os processos que criar fecham junto com o app.
    fn run(&self, args: &[&OsStr], cancel: &AtomicBool, mut each: impl FnMut(&str)) -> Result<Finished> {
        let job = Job::new()?;
        let mut child = job.spawn(&mut self.command_with(args)?).context(t!("o Legendary não abriu"))?;
        let (tx, lines) = mpsc::channel();
        let outputs: [Option<Box<dyn Read + Send>>; 2] =
            [child.stdout.take().map(|out| Box::new(out) as _), child.stderr.take().map(|out| Box::new(out) as _)];
        for output in outputs.into_iter().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
                    if tx.send(String::from_utf8_lossy(&line).trim_end().to_string()).is_err() {
                        return;
                    }
                }
            });
        }
        drop(tx);
        let mut problem = None;
        loop {
            if cancel.load(Ordering::Relaxed) {
                job.kill();
                child.wait()?;
                return Ok(Finished::Cancelled);
            }
            match lines.recv_timeout(POLL) {
                Ok(line) => {
                    if let Some(text) = failure(&line) {
                        problem = Some(text.to_string());
                    }
                    each(&line);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Ok(Finished::Exited { success: child.wait()?.success(), problem })
    }
}

enum Finished {
    Exited { success: bool, problem: Option<String> },
    Cancelled,
}

/// Apaga o arquivo da conta quando o último processo que precisava dele termina.
struct Login(PathBuf);

impl Drop for Login {
    fn drop(&mut self) {
        let mut count = LOGINS.lock().unwrap_or_else(|broken| broken.into_inner());
        *count -= 1;
        if *count == 0 {
            _ = fs::remove_file(&self.0);
        }
    }
}

/// A conta no formato do Legendary, sem o token que renova a sessão.
fn account(session: &online::Session) -> Value {
    json!({
        "access_token": session.access_token,
        "refresh_token": "guardado-no-infinity",
        "account_id": session.account_id,
        "displayName": session.name,
        "expires_at": iso(session.expires_at),
    })
}

/// Segundos Unix como `2026-12-27T16:58:00.000Z`.
fn iso(seconds: u64) -> String {
    // Calendário civil a partir da contagem de dias, com o ano começando em março.
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let time = seconds % 86_400;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::Phase;

    #[test]
    fn data_no_formato_da_epic() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso(1_798_390_680), "2026-12-27T16:58:00.000Z");
    }

    #[test]
    fn le_o_andamento() {
        let mut progress = Progress::default();
        assert!(progress.read("[cli] INFO: Download size: 1024.00 MiB (Compression savings: 10.0%)"));
        assert!(progress.read("[DLManager] INFO: = Progress: 12.50% (1/8), Running for 00:00:01, ETA: 00:00:07"));
        assert!(progress.read("[DLManager] INFO:  + Download\t- 25.00 MiB/s (raw) / 30.00 MiB/s (decompressed)"));
        assert!(!progress.read("[DLManager] INFO:  + Disk\t- 25.00 MiB/s (write) / 0.00 MiB/s (read)"));
        let download = progress.download;
        assert_eq!((download.phase, download.done()), (Phase::Downloading, 128 << 20));
        assert_eq!(download.speed, 25 << 20);
        assert!(progress.read("[DLManager] INFO: = Progress: 100.00% (8/8), Running for 00:00:08, ETA: 00:00:00"));
        assert_eq!(progress.download.phase, Phase::Finishing);
    }

    #[test]
    fn traduz_os_erros_conhecidos() {
        let line = "[cli] ERROR: The selected title has to be installed via a third-party store: Origin";
        assert!(explain(failure(line).unwrap()).contains("outra loja"));
        assert_eq!(failure("[cli] INFO: tudo certo"), None);
        assert_eq!(explain("algo novo"), "algo novo");
    }

    #[test]
    fn nunca_apaga_pasta_que_ja_existia() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, theirs) = (dir.path().join("Novo"), dir.path().join("Antigo"));
        fs::create_dir(&theirs).unwrap();
        fs::write(theirs.join("save.dat"), "x").unwrap();
        assert!(claim(&theirs).is_err());
        release(&theirs);
        assert!(theirs.join("save.dat").exists());

        claim(&mine).unwrap();
        fs::write(mine.join("parte.pak"), "x").unwrap();
        claim(&mine).unwrap();
        release(&mine);
        assert!(!mine.exists());
        assert_eq!(folder_name("Hades: Edição™?. ", "App"), "Hades Edição");
        assert_eq!(folder_name("???", "App"), "App");
    }

    #[test]
    fn sem_conta_nao_cria_pasta() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let legendary = Legendary { exe: "nada.exe".into(), home: dir.path().join("legendary"), storage };
        let base = dir.path().join("Epic Games");
        let result = legendary.install("App", "Jogo", Some(&base), &AtomicBool::new(false), |_| {});
        assert!(result.is_err() && !base.exists());
    }

    #[test]
    fn conta_vai_sem_o_token_de_renovacao_e_some_depois() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        online::save_test_session(&storage);
        let legendary = Legendary { exe: "nada.exe".into(), home: dir.path().join("legendary"), storage };
        let (first, second) = (legendary.login().unwrap(), legendary.login().unwrap());
        let text = fs::read_to_string(legendary.account_file()).unwrap();
        assert!(text.contains("acesso-1") && !text.contains("renova-1"));
        drop(first);
        assert!(legendary.account_file().exists(), "ainda há quem precise da conta");
        drop(second);
        assert!(!legendary.account_file().exists());
        online::disconnect(&legendary.storage).unwrap();
    }
}
