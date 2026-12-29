//! A Epic como loja: pelo Legendary quando ele está neste PC, senão pelo launcher dela.
use super::{
    legendary::{self, Legendary},
    local, online,
};
use crate::{
    download::Download,
    later,
    model::{Game, Launch, Source},
    package::Outcome,
    storage::Storage,
    store::{Catalog, Installation, Notice, Place, Removal, Store, Tool, Window, open_link},
    system::{self, disks},
    t,
};
use anyhow::{Context, Result, bail};
use std::sync::{OnceLock, atomic::AtomicBool};

const MISSING: &str = later!("o Epic Games Launcher não está instalado");

pub struct Epic {
    storage: Storage,
    /// Vazio até ele existir neste PC; o app pode baixá-lo enquanto está aberto.
    legendary: OnceLock<Legendary>,
}

impl Epic {
    pub fn new(storage: &Storage) -> Self {
        let epic = Self { storage: storage.clone(), legendary: OnceLock::new() };
        epic.find_legendary();
        epic
    }

    fn find_legendary(&self) {
        if let Some(legendary) = Legendary::find(&self.storage) {
            legendary.forget_account();
            _ = self.legendary.set(legendary);
        }
    }

    /// O Legendary e o nome do jogo nele, quando foi ele que instalou.
    fn managed<'a>(&'a self, game: &'a Game) -> Option<(&'a Legendary, &'a str)> {
        self.legendary.get().zip(game.epic_app()).filter(|(legendary, app)| legendary.has(app))
    }

    fn legendary<'a>(&'a self, game: &'a Game) -> Result<(&'a Legendary, &'a str)> {
        self.legendary.get().zip(game.epic_app()).context(t!("o Legendary não acompanha esta cópia do Infinity"))
    }
}

impl Store for Epic {
    fn source(&self) -> Source {
        Source::Epic
    }

    fn sync(&self, _known: &[Game]) -> Catalog {
        let mut installed = local::installed();
        installed.extend(self.legendary.get().into_iter().flat_map(Legendary::installed));
        let (mut games, warning) = match online::library(&self.storage) {
            Ok(games) => (games.unwrap_or_default(), None),
            Err(error) => (Vec::new(), Some(format!("Epic: {error:#}"))),
        };
        for local in installed {
            match games.iter_mut().find(|game| game.id == local.id) {
                Some(game) => {
                    game.installed = true;
                    game.install_dir = local.install_dir;
                }
                None => games.push(local),
            }
        }
        Catalog { games, warning }
    }

    fn installed(&self) -> Vec<String> {
        local::installed().into_iter().map(|game| game.id).collect()
    }

    fn launch(&self, game: &Game) -> Result<()> {
        if let Some((legendary, app)) = self.managed(game) {
            return legendary.launch(app);
        }
        let Launch::Store { run, .. } = &game.launch else { bail!(t!("este jogo não vem da Epic")) };
        open_link(run, MISSING)
    }

    /// Uma pasta de jogos por disco.
    fn places(&self) -> Vec<Place> {
        if self.legendary.get().is_none() {
            return Vec::new();
        }
        let mut list: Vec<Place> = disks::list()
            .into_iter()
            .map(|disk| Place { index: 0, path: disk.root.join("Epic Games"), free: disk.free })
            .collect();
        list.sort_by_key(|place| std::cmp::Reverse(place.free));
        list
    }

    fn required_space(&self, game: &Game) -> Option<u64> {
        let (legendary, app) = self.legendary(game).ok()?;
        legendary.required_space(app).ok()
    }

    fn install(
        &self,
        game: &Game,
        place: &Place,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Installation> {
        let (legendary, app) = self.legendary(game)?;
        legendary.install(app, &game.title, Some(&place.path), cancel, notify)
    }

    fn install_window(&self, game: &Game) -> Option<Window> {
        let Launch::Store { install, .. } = &game.launch else { return None };
        if self.legendary.get().is_some() {
            return None;
        }
        Some(if system::has_protocol("com.epicgames.launcher") {
            Window { label: t!("Instalar pelo Epic Games Launcher"), url: install.clone(), missing: MISSING }
        } else {
            let url = "https://store.epicgames.com/download".into();
            Window { label: t!("Baixar o Epic Games Launcher"), url, missing: MISSING }
        })
    }

    fn tool(&self) -> Option<Tool> {
        legendary::OFFERED.then(|| Tool { ready: self.legendary.get().is_some(), ..legendary::TOOL })
    }

    fn add_tool(&self, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<Outcome> {
        let outcome = legendary::fetch(&self.storage, cancel, notify)?;
        self.find_legendary();
        Ok(outcome)
    }

    fn can_update(&self, game: &Game) -> bool {
        self.managed(game).is_some()
    }

    fn update(&self, game: &Game, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<Installation> {
        let (legendary, app) = self.legendary(game)?;
        legendary.install(app, &game.title, None, cancel, notify)
    }

    fn uninstall(&self, game: &Game) -> Result<Removal> {
        if let Some((legendary, app)) = self.managed(game) {
            return legendary.uninstall(app).map(|()| Removal::Gone);
        }
        // Ela não tem link para desinstalar um jogo; o mais perto é a biblioteca.
        open_link("com.epicgames.launcher://store/library", MISSING)?;
        Ok(Removal::Handed(t!("A biblioteca da Epic foi aberta. Desinstale por lá; o Infinity se atualiza sozinho")))
    }

    fn notice(&self, notice: Notice, game: &Game) -> &'static str {
        match notice {
            Notice::Install if self.legendary.get().is_some() => {
                t!("Escolha onde instalar. O download é feito aqui mesmo, sem o launcher da Epic.")
            }
            Notice::Install if self.tool().is_some() => {
                t!("Os jogos da Epic podem ser baixados por aqui, com um programa livre, ou pelo launcher dela.")
            }
            Notice::Install => {
                t!(
                    "Quem baixa os jogos da Epic é o launcher dela. Quando terminar, o jogo aparece aqui pronto para jogar."
                )
            }
            Notice::Cancel => t!("O download para e o que já baixou é apagado."),
            Notice::Uninstall if self.managed(game).is_some() => t!("Os arquivos do jogo são apagados do disco."),
            Notice::Uninstall => t!("A remoção é feita na biblioteca do Epic Games Launcher, que vai abrir."),
        }
    }
}
