//! Instalar, atualizar, cancelar e desinstalar pela loja.
use crate::ui::{
    Launcher, Msg,
    panels::{Panel, Row, question::Question, row},
    plain,
    view::text::bytes,
};
use infinity::{
    download::Download,
    model::{Game, Source},
    store::{Installation, Place, Removal, Store, Window},
    t,
};
use std::sync::atomic::AtomicBool;

#[derive(Clone)]
pub enum InstallChoice {
    /// Baixa em silêncio para esta pasta.
    Here(Place),
    /// Baixa antes o programa que falta para instalar por aqui.
    Tool(Source),
    /// Abre uma janela da loja.
    Open(Window),
    Cancel,
    /// Para a atualização; o jogo continua instalado.
    StopUpdate,
}

impl Launcher {
    /// A loja deste jogo; `None` se ele foi adicionado à mão.
    pub fn store(&self, game: &Game) -> Option<&dyn Store> {
        self.stores.of(game.source)
    }

    pub fn open_install(&mut self, id: String) {
        let Some(game) = self.library.get(&id) else { return };
        let mut places = Vec::new();
        if !self.transfers.installing(&id) {
            places = self.store(game).map(|store| store.places()).unwrap_or_default();
            let (game, stores) = (game.clone(), self.stores.clone());
            self.background(move |_, tx| {
                // Sem a estimativa a tela funciona do mesmo jeito.
                if let Some(needed) = stores.of(game.source).and_then(|store| store.required_space(&game)) {
                    _ = tx.send_blocking(Msg::Needed(game.id, needed));
                }
            });
        }
        self.panels.push(Panel::Install { id, places, needed: None, selected: 0 });
    }

    pub fn install_choices(&self, id: &str, places: &[Place], needed: Option<u64>) -> Vec<(InstallChoice, Row)> {
        let Some(game) = self.library.get(id) else { return Vec::new() };
        let Some(store) = self.store(game) else { return Vec::new() };
        let open = |window: Window| {
            let row = row(window.label, "");
            (InstallChoice::Open(window), row)
        };
        if self.transfers.installing(id) {
            let mut list: Vec<_> = store.downloads_window().map(open).into_iter().collect();
            if game.installed {
                if self.transfers.is_ours(id) {
                    list.push((InstallChoice::StopUpdate, row(t!("Parar a atualização"), "")));
                }
            } else if self.transfers.download(id).is_some() {
                // Um pedido que ainda não virou download não tem o que cancelar.
                list.push((InstallChoice::Cancel, row(t!("Cancelar instalação"), "")));
            }
            return list;
        }
        places
            .iter()
            .map(|place| {
                let tight = needed.is_some_and(|needed| needed > place.free);
                let space = bytes(place.free);
                let detail = if tight { t!("só {space} livres", space) } else { t!("{space} livres", space) };
                (InstallChoice::Here(place.clone()), row(place.path.display().to_string(), detail))
            })
            .chain(self.tool_offer(game.source).map(|row| (InstallChoice::Tool(game.source), row)))
            .chain(store.install_window(game).map(open))
            .collect()
    }

    pub fn install(&mut self, id: &str, choice: InstallChoice) {
        match choice {
            InstallChoice::Here(place) => {
                self.transfer(id, move |store, game, cancel, notify| store.install(game, &place, cancel, notify));
            }
            InstallChoice::Tool(source) => self.choose_tool(source),
            InstallChoice::Open(window) => {
                if let Err(error) = window.open() {
                    self.notify_user(t!("Algo deu errado: {problem}", problem = format!("{error:#}")));
                }
            }
            InstallChoice::Cancel => self.ask(Question::Files, id),
            InstallChoice::StopUpdate => _ = self.transfers.stop(id),
        }
    }

    pub fn update(&mut self, id: &str) {
        self.transfer(id, |store, game, cancel, notify| store.update(game, cancel, notify));
    }

    /// Roda uma instalação ou atualização em segundo plano, avisando do andamento e do fim.
    fn transfer(
        &mut self,
        id: &str,
        work: impl FnOnce(&dyn Store, &Game, &AtomicBool, &mut dyn FnMut(Download)) -> anyhow::Result<Installation>
        + Send
        + 'static,
    ) {
        let Some(game) = self.library.get(id).cloned() else { return };
        let (stores, cancel) = (self.stores.clone(), self.transfers.begin(id));
        self.background(move |_, tx| {
            let Some(store) = stores.of(game.source) else { return };
            let mut notify = |download| _ = tx.send_blocking(Msg::Progress(game.id.clone(), download));
            let result = plain(work(store, &game, &cancel, &mut notify));
            _ = tx.send_blocking(Msg::Installed(game.id, result));
        });
    }

    pub fn installed(&mut self, id: &str, result: Result<Installation, String>) {
        self.transfers.finish(id);
        let Some(game) = self.library.get(id) else { return };
        let (name, updating, source) = (game.title.clone(), game.installed, game.source);
        self.notify_user(match result {
            // O cliente da loja assumiu: o andamento já aparece na tela.
            Ok(Installation::Requested) => return,
            Ok(Installation::Done) if updating => t!("{name} está atualizado", name),
            Ok(Installation::Done) => t!("{name} está pronto para jogar", name),
            Ok(Installation::Cancelled) if updating => t!("Atualização de {name} interrompida", name),
            Ok(Installation::Cancelled) => t!("Instalação de {name} cancelada", name),
            Err(problem) => format!("{name}: {problem}"),
        });
        self.sync(source);
    }

    pub fn space_found(&mut self, id: &str, space: u64) {
        if let Some(Panel::Install { id: current, needed, .. }) = self.panels.last_mut()
            && current == id
        {
            *needed = Some(space);
        }
    }

    pub fn uninstall(&mut self, id: &str) {
        let Some(game) = self.library.get(id).cloned() else { return };
        if self.running.as_ref().is_some_and(|running| running.id == id) {
            return self.notify_user(t!("Feche {title} antes de desinstalar", title = game.title));
        }
        // Cancelar um download nosso é mandar parar: quem baixa apaga o que já veio.
        if self.transfers.stop(id) {
            return;
        }
        self.transfers.begin_removal(id);
        let stores = self.stores.clone();
        self.background(move |_, tx| {
            let Some(store) = stores.of(game.source) else { return };
            let result = plain(store.uninstall(&game));
            _ = tx.send_blocking(Msg::Removed(game.id, result));
        });
    }

    pub fn removed(&mut self, id: &str, result: Result<Removal, String>) {
        self.transfers.end_removal(id);
        match result {
            Ok(Removal::Gone) => {
                let Some(game) = self.library.get(id) else { return };
                let (name, source) = (game.title.clone(), game.source);
                self.sync(source);
                self.notify_user(t!("{name} foi desinstalado", name));
            }
            Ok(Removal::Handed(next)) => self.notify_user(next),
            Err(problem) => self.notify_user(problem),
        }
    }
}
