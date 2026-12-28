//! A Steam como loja. Quem baixa, atualiza e apaga é sempre o cliente dela.
use super::{catalog, downloads::Tracker, local, store};
use crate::{
    download::Download,
    language::translate,
    later,
    model::{Game, Launch, Source},
    storage::Storage,
    store::{Catalog, Installation, Notice, Place, Removal, Store, Window, open_link},
    system::{disks, launchers},
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub(super) const MISSING: &str = later!("a Steam não está instalada");
/// Tempo para a Steam fechar antes de reabrir com o pedido.
const EXIT_TIMEOUT: Duration = Duration::from_secs(15);
/// Tempo para a Steam abrir, entrar na conta e criar o manifesto do jogo.
const START_TIMEOUT: Duration = Duration::from_secs(90);
/// Apagar um jogo grande demora mais do que começar a baixar.
const REMOVE_TIMEOUT: Duration = Duration::from_secs(180);

pub struct Steam {
    storage: Storage,
    tracker: Mutex<Tracker>,
}

impl Steam {
    pub fn new(storage: &Storage) -> Self {
        Self { storage: storage.clone(), tracker: Mutex::default() }
    }
}

impl Store for Steam {
    fn source(&self) -> Source {
        Source::Steam
    }

    fn sync(&self, known: &[Game]) -> Catalog {
        catalog::collect(&self.storage, known)
    }

    fn installed(&self) -> Vec<String> {
        let root = local::root();
        root.iter().flat_map(|root| local::installed(root)).map(|game| super::id(game.appid)).collect()
    }

    fn downloads(&self) -> HashMap<String, Download> {
        let Some(root) = local::root() else { return HashMap::new() };
        let mut tracker = self.tracker.lock().unwrap_or_else(|broken| broken.into_inner());
        let found = tracker.poll(&root, Instant::now());
        found.into_iter().map(|(appid, download)| (super::id(appid), download)).collect()
    }

    fn launch(&self, game: &Game) -> Result<()> {
        let Launch::Store { run, .. } = &game.launch else { bail!(t!("este jogo não vem da Steam")) };
        open_link(run, MISSING)
    }

    /// As bibliotecas da Steam. Discos desconectados ficam de fora.
    fn places(&self) -> Vec<Place> {
        let Some(root) = local::root() else { return Vec::new() };
        let mut list: Vec<Place> = local::libraries(&root)
            .into_iter()
            .filter_map(|(index, path)| Some(Place { index, free: disks::free_space(&path)?, path }))
            .collect();
        list.sort_by_key(|place| std::cmp::Reverse(place.free));
        list
    }

    fn required_space(&self, game: &Game) -> Option<u64> {
        store::required_space(game.appid()?).ok().flatten()
    }

    /// Pede sem mostrar janela nenhuma e volta quando o download aparece. Se não der, abre a janela da Steam.
    fn install(
        &self,
        game: &Game,
        place: &Place,
        cancel: &AtomicBool,
        _notify: &mut dyn FnMut(Download),
    ) -> Result<Installation> {
        let requested = target(game).and_then(|(appid, root)| {
            ask(&root, &format!("+app_install {appid} {}", place.index))?;
            if !wait(START_TIMEOUT, || local::is_present(&root, appid)) {
                bail!(t!("a Steam não começou o download"));
            }
            Ok(())
        });
        if let Err(problem) = requested {
            match self.install_window(game).context(t!("este jogo não vem da Steam"))?.open() {
                Ok(()) => bail!(t!(
                    "{problem}. Abri a janela da Steam para você instalar por lá",
                    problem = format!("{problem:#}")
                )),
                Err(error) => bail!("{problem:#}; {error:#}"),
            }
        }
        if cancel.load(Ordering::Relaxed) {
            remove(game)?;
            return Ok(Installation::Cancelled);
        }
        Ok(Installation::Requested)
    }

    fn install_window(&self, game: &Game) -> Option<Window> {
        let Launch::Store { install, .. } = &game.launch else { return None };
        Some(Window { label: t!("Escolher na janela da Steam"), url: install.clone(), missing: MISSING })
    }

    fn downloads_window(&self) -> Option<Window> {
        let url = "steam://open/downloads".into();
        Some(Window { label: t!("Abrir downloads da Steam"), url, missing: MISSING })
    }

    fn uninstall(&self, game: &Game) -> Result<Removal> {
        let Err(problem) = remove(game) else { return Ok(Removal::Gone) };
        let appid = game.appid().context(t!("o jogo não tem um número da Steam"))?;
        match open_link(&format!("steam://uninstall/{appid}"), MISSING) {
            Ok(()) => bail!(t!(
                "{problem}. Abri a janela da Steam para você confirmar por lá",
                problem = format!("{problem:#}")
            )),
            Err(error) => bail!("{problem:#}; {error:#}"),
        }
    }

    fn notice(&self, notice: Notice, _game: &Game) -> &'static str {
        match notice {
            Notice::Install => {
                t!("Escolha onde instalar. Se a Steam estiver aberta, ela fecha e volta sozinha, sem janela.")
            }
            Notice::Cancel => {
                t!("A Steam para o download e apaga o que já baixou. Ela fecha e volta sozinha, sem janela.")
            }
            Notice::Uninstall => {
                t!("A Steam apaga os arquivos do jogo. Se ela estiver aberta, fecha e volta sozinha, sem janela.")
            }
        }
    }
}

/// Pede para a Steam apagar o jogo e espera ele sair do disco.
fn remove(game: &Game) -> Result<()> {
    let (appid, root) = target(game)?;
    ask(&root, &format!("+app_uninstall {appid}"))?;
    if !wait(REMOVE_TIMEOUT, || !local::is_present(&root, appid)) {
        bail!(t!("a Steam não desinstalou o jogo"));
    }
    Ok(())
}

fn target(game: &Game) -> Result<(u32, PathBuf)> {
    let appid = game.appid().context(t!("o jogo não tem um número da Steam"))?;
    Ok((appid, local::root().context(translate(MISSING))?))
}

/// Reabre a Steam em silêncio com um comando. Como no Hatband, o cliente precisa reabrir para recebê-lo.
fn ask(root: &Path, command: &str) -> Result<()> {
    shut_down(root)?;
    start(root, command)
}

/// Fecha a Steam e espera. Devolve se ela estava aberta.
pub(super) fn shut_down(root: &Path) -> Result<bool> {
    if launchers::is_steam_playing() {
        bail!(t!("feche antes o jogo da Steam que está aberto"));
    }
    if !launchers::is_steam_open(root) {
        return Ok(false);
    }
    launchers::run_steam(root, "-shutdown")?;
    if !wait(EXIT_TIMEOUT, || !launchers::is_steam_open(root)) {
        bail!(t!("a Steam não fechou para receber o pedido"));
    }
    Ok(true)
}

/// Abre sem janela.
pub(super) fn start(root: &Path, command: &str) -> Result<()> {
    launchers::run_steam(root, &format!("-silent {command}"))
}

fn wait(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    loop {
        if done() {
            return true;
        }
        if started.elapsed() > limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
