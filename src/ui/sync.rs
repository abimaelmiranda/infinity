//! Sincroniza a biblioteca com as lojas e baixa a arte que falta.
use crate::ui::{Launcher, messages::Msg};
use infinity::{
    art,
    model::{Game, Source},
    store::Catalog,
    system::startup,
};

impl Launcher {
    pub fn sync(&mut self, source: Source) {
        self.syncing += 1;
        self.epoch += 1;
        let epoch = self.epoch;
        let known: Vec<Game> = self.library.games.iter().filter(|game| game.source == source).cloned().collect();
        let stores = self.stores.clone();
        self.background(move |_, tx| {
            let catalog = stores.of(source).map(|store| store.sync(&known)).unwrap_or_default();
            _ = tx.send_blocking(Msg::Synced(epoch, source, catalog));
        });
    }

    pub(super) fn synced(&mut self, epoch: u64, source: Source, catalog: Catalog) {
        self.syncing = self.syncing.saturating_sub(1);
        // Uma mais lenta, pedida antes, traria de volta o que já mudou.
        let latest = self.synced.entry(source).or_default();
        if epoch < *latest {
            return;
        }
        *latest = epoch;
        self.library.merge(source, catalog.games);
        self.dirty = true;
        self.reorder(None);
        self.motion.list = self.scroll_target();
        if let Some(warning) = catalog.warning {
            self.notify_user(warning);
        }
        self.download_art();
        self.enrich();
        self.translate_descriptions();
        self.measure_page();
    }

    /// Com o PC acabando de ligar, a rede ainda pode não ter subido.
    pub fn first_sync(&mut self) {
        if !startup::launched() {
            return self.sync_all();
        }
        self.background(|_, tx| {
            startup::wait_for_network();
            _ = tx.send_blocking(Msg::Online);
        });
    }

    pub fn sync_all(&mut self) {
        let sources: Vec<Source> = self.stores.iter().map(|store| store.source()).collect();
        for source in sources {
            self.sync(source);
        }
    }

    pub fn download_art(&mut self) {
        let (community, squares) = (self.settings.steamgriddb, self.shows_squares());
        let games: Vec<Game> = self
            .library
            .games
            .iter()
            .filter(|game| art::kinds(squares).any(|kind| art::missing(game, kind, community)))
            .cloned()
            .collect();
        if games.is_empty() || !self.downloading.start() {
            return;
        }
        self.background(move |storage, tx| {
            let searched = art::download(&storage, &games, squares, community, |id, kind, path| {
                _ = tx.send_blocking(Msg::Art(id.into(), kind, path));
            });
            _ = tx.send_blocking(Msg::ArtFinished(searched));
        });
    }
}
