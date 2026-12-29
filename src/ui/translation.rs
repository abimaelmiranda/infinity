//! Tradução das descrições: o download do tradutor e a fila de textos.
use crate::ui::{Launcher, Msg, plain};
use infinity::{
    language::Language,
    t,
    translate::{self, Translator},
};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Como o download aparece em `Transfers`.
const TRANSFER: &str = "tradutor";

/// O tradutor só sabe passar do inglês para o português.
pub fn can_translate() -> bool {
    Language::active() == Language::Portuguese
}

impl Launcher {
    fn set_translation(&mut self, on: bool) {
        self.settings.translate = on;
        self.report(self.storage.save_settings(&self.settings));
    }

    pub fn translates(&self) -> bool {
        can_translate() && self.settings.translate
    }

    pub fn translation_label(&self) -> Option<String> {
        self.transfers.is_ours(TRANSFER).then(|| match self.transfers.download(TRANSFER) {
            Some(download) => t!("baixando, {percent}%", percent = format!("{:.0}", download.fraction * 100.)),
            None => t!("baixando").into(),
        })
    }

    pub fn turn_translation_on(&mut self) {
        self.set_translation(true);
        self.prepare_translation();
    }

    /// As descrições voltam ao que eram, e o tradutor sai do disco.
    pub fn turn_translation_off(&mut self) {
        self.set_translation(false);
        self.library.games.iter_mut().for_each(translate::undo);
        self.dirty = true;
        // Um download em andamento apaga o que deixou ao terminar.
        if !self.transfers.stop(TRANSFER) {
            self.report(translate::remove(&self.storage));
        }
    }

    /// Baixa o tradutor, se faltar, e traduz o que estiver esperando.
    pub(super) fn prepare_translation(&mut self) {
        if !self.translates() || self.transfers.is_ours(TRANSFER) {
            return;
        }
        if translate::is_installed(&self.storage) {
            return self.translate_descriptions();
        }
        let cancel = self.transfers.begin(TRANSFER);
        self.background(move |storage, tx| {
            let result = translate::install(&storage, &cancel, &mut |download| {
                _ = tx.send_blocking(Msg::Progress(TRANSFER.into(), download));
            });
            _ = tx.send_blocking(Msg::TranslatorReady(plain(result)));
        });
    }

    pub(super) fn translator_ready(&mut self, result: Result<bool, String>) {
        self.transfers.finish(TRANSFER);
        if !self.translates() {
            return self.report(translate::remove(&self.storage));
        }
        match result {
            Ok(true) => self.translate_descriptions(),
            // Desligou e ligou de novo no meio do download.
            Ok(false) => self.prepare_translation(),
            Err(problem) => {
                self.notify_user(t!(
                    "Não foi possível baixar o tradutor: {problem}. O Infinity tenta de novo na próxima vez",
                    problem
                ));
            }
        }
    }

    pub fn translate_descriptions(&mut self) {
        if !self.translates() || !translate::is_installed(&self.storage) {
            return;
        }
        let waiting = self.library.games.iter().filter(|game| translate::is_pending(game));
        let texts: Vec<_> = waiting.map(|game| (game.id.clone(), game.description.clone())).collect();
        if texts.is_empty() || !self.translating.start() {
            return;
        }
        self.background(move |storage, tx| {
            // Um defeito no tradutor não pode deixar a fila presa.
            _ = catch_unwind(AssertUnwindSafe(|| {
                let Ok(translator) = Translator::open(&storage) else { return };
                for (id, original) in texts {
                    let translated = translator.translate(&original);
                    if tx.send_blocking(Msg::Translated(id, original, translated)).is_err() {
                        return;
                    }
                }
            }));
            _ = tx.send_blocking(Msg::TranslateFinished);
        });
    }

    pub(super) fn translated(&mut self, id: &str, original: &str, translated: Option<String>) {
        if !self.translates() {
            return;
        }
        if let Some(game) = self.library.get_mut(id) {
            translate::apply(game, original, translated);
            self.dirty = true;
        }
    }
}
