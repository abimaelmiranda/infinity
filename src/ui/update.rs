//! Versão nova do app: procurar, baixar e reabrir nela.
use crate::ui::{Launcher, Msg, panels::question::Question, plain, view::text::bytes};
use gpui::Context;
use infinity::{
    catalog::{self, Catalog},
    system::startup,
    t,
    update::{self, Update},
};

/// Em que pé está a versão nova.
#[derive(Default)]
pub enum Updates {
    /// Esta cópia não se atualiza sozinha.
    #[default]
    Unsupported,
    Unknown,
    Searching,
    Latest,
    Available(Update),
    Downloading(Update, i16),
    Ready(Update),
}

impl Updates {
    pub fn find_support() -> Self {
        if update::supported() { Self::Unknown } else { Self::Unsupported }
    }

    /// O que a linha das configurações mostra; `None` quando ela não existe.
    pub fn label(&self) -> Option<String> {
        Some(match self {
            Self::Unsupported => return None,
            Self::Unknown => t!("procurar").into(),
            Self::Searching => t!("procurando").into(),
            Self::Latest => t!("esta é a mais nova").into(),
            Self::Available(update) => {
                t!("baixar a {version}, até {size}", version = update.version(), size = bytes(update.size()))
            }
            Self::Downloading(update, done) => t!("baixando a {version}, {done}%", version = update.version(), done),
            Self::Ready(update) => t!("reabrir na {version}", version = update.version()),
        })
    }

    /// Versão baixada, à espera de o app reabrir.
    pub fn ready(&self) -> Option<&str> {
        if let Self::Ready(update) = self { Some(update.version()) } else { None }
    }
}

impl Launcher {
    /// Ao abrir, sem incomodar: só avisa se houver uma versão nova.
    pub(super) fn first_update_check(&mut self) {
        if self.settings.check_updates {
            self.find_catalog();
            self.find_update(false);
        }
    }

    /// Sem aviso, dê certo ou não: o que já está no PC continua servindo.
    fn find_catalog(&self) {
        let storage = self.storage.clone();
        self.background(move |_, tx| {
            if startup::launched() {
                startup::wait_for_network();
            }
            if let Ok(Some(catalog)) = catalog::find(&storage) {
                _ = tx.send_blocking(Msg::CatalogFound(catalog));
            }
        });
    }

    /// Com uma lista aberta, as linhas mudariam debaixo da seleção: aí ele só vale na próxima vez.
    pub(super) fn catalog_found(&self, catalog: &'static Catalog) {
        if self.panels.is_empty() {
            catalog.activate();
        }
    }

    /// `asked` quando foi a pessoa que pediu, e então um erro também é contado.
    fn find_update(&mut self, asked: bool) {
        if !matches!(self.updates, Updates::Unknown | Updates::Latest) {
            return;
        }
        self.updates = Updates::Searching;
        self.background(move |_, tx| {
            if !asked && startup::launched() {
                startup::wait_for_network();
            }
            _ = tx.send_blocking(Msg::UpdateFound(asked, plain(update::find())));
        });
    }

    pub(super) fn update_found(&mut self, asked: bool, result: Result<Option<Update>, String>) {
        self.updates = match result {
            Ok(Some(update)) => {
                if !asked {
                    self.notify_user(t!(
                        "Infinity {version} disponível em Configurações > Sobre",
                        version = update.version()
                    ));
                }
                Updates::Available(update)
            }
            Ok(None) => Updates::Latest,
            Err(problem) => {
                if asked {
                    self.notify_user(t!("Não foi possível procurar: {problem}", problem));
                }
                Updates::Unknown
            }
        };
    }

    /// O próximo passo, qualquer que seja ele.
    pub fn advance_update(&mut self) {
        match &self.updates {
            Updates::Unknown | Updates::Latest => self.find_update(true),
            Updates::Available(update) => {
                let update = update.clone();
                self.updates = Updates::Downloading(update.clone(), 0);
                self.background(move |_, tx| {
                    let result = update.download(|done| _ = tx.send_blocking(Msg::UpdateProgress(done)));
                    _ = tx.send_blocking(Msg::UpdateReady(plain(result)));
                });
            }
            Updates::Ready(_) => self.ask(Question::Update, ""),
            Updates::Unsupported | Updates::Searching | Updates::Downloading(..) => {}
        }
    }

    pub(super) fn update_progress(&mut self, progress: i16) {
        if let Updates::Downloading(_, done) = &mut self.updates {
            *done = progress;
        }
    }

    pub(super) fn update_ready(&mut self, result: Result<(), String>) {
        let Updates::Downloading(update, _) = std::mem::take(&mut self.updates) else { return };
        match result {
            Ok(()) => {
                self.updates = Updates::Ready(update);
                self.ask(Question::Update, "");
            }
            Err(problem) => {
                self.updates = Updates::Available(update);
                self.notify_user(t!("Não foi possível baixar a versão nova: {problem}", problem));
            }
        }
    }

    /// Fecha o app; o Velopack troca os arquivos e o abre de novo.
    pub fn apply_update(&mut self, cx: &mut Context<Self>) {
        let Updates::Ready(update) = &self.updates else { return };
        // O contador injetado é um arquivo do app dentro do jogo, e um download pararia no meio.
        if self.running.is_some() || self.transfers.any_ours() {
            return self.notify_user(t!("Termine o jogo ou o download antes de atualizar"));
        }
        match plain(update.apply_on_exit()) {
            Ok(()) => cx.quit(),
            Err(problem) => self.notify_user(t!("Não foi possível atualizar: {problem}", problem)),
        }
    }
}
