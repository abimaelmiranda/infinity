//! Gênero, ano e descrição, e a chave do SteamGridDB.
use crate::ui::{Launcher, Msg, panels::Panel, plain};
use infinity::{media, sgdb, system, t};
use std::time::Duration;

const KEY_PAGE: &str = "https://www.steamgriddb.com/profile/preferences/api";

/// Intervalo entre buscas automáticas: a loja da Steam limita pedidos seguidos.
const DETAILS_PAUSE: Duration = Duration::from_millis(1500);

impl Launcher {
    /// Completa aos poucos os jogos que nunca foram pesquisados.
    pub fn enrich(&mut self) {
        if !self.settings.details {
            return;
        }
        let games: Vec<_> = self.library.games.iter().filter(|game| game.details_at == 0).cloned().collect();
        if games.is_empty() || !self.enriching.start() {
            return;
        }
        let settings = self.settings.clone();
        self.background(move |_, tx| {
            let mut failures = 0;
            for game in games {
                match media::automatic(&game, &settings) {
                    Ok(details) => {
                        failures = 0;
                        if tx.send_blocking(Msg::Enriched(game.id, details)).is_err() {
                            return;
                        }
                    }
                    // Sem internet ou bloqueado: tenta de novo na próxima vez.
                    Err(_) if failures == 2 => break,
                    Err(_) => failures += 1,
                }
                std::thread::sleep(DETAILS_PAUSE);
            }
            _ = tx.send_blocking(Msg::EnrichFinished);
        });
    }

    /// Jogo recém-adicionado não espera a fila.
    pub fn enrich_one(&mut self, id: &str) {
        let Some(game) = self.library.get(id).filter(|_| self.settings.details).cloned() else { return };
        let settings = self.settings.clone();
        self.background(move |_, tx| {
            if let Ok(details) = media::automatic(&game, &settings) {
                _ = tx.send_blocking(Msg::Enriched(game.id, details));
            }
        });
    }

    pub fn enriched(&mut self, id: &str, details: Option<media::Details>) {
        if let Some(game) = self.library.get_mut(id) {
            details.unwrap_or_default().apply(game, false);
            self.dirty = true;
        }
        // Na fila longa, traduz tudo de uma vez no fim.
        if !self.enriching.is_running() {
            self.translate_descriptions();
        }
    }

    pub fn refetch(&mut self) {
        for game in &mut self.library.games {
            game.art_searched_at = 0;
            game.square_searched_at = 0;
            if game.genres.is_empty() || game.description.is_empty() {
                game.details_at = 0;
            }
        }
        self.dirty = true;
        self.notify_user(t!("Buscando o que falta"));
        self.download_art();
        self.enrich();
    }

    pub fn open_details(&mut self, id: String) {
        let Some(game) = self.library.get(&id).cloned() else { return };
        self.panels.push(Panel::Details { id, found: Vec::new(), searching: true, selected: 0 });
        let settings = self.settings.clone();
        self.background(move |_, tx| {
            let (found, problem) = media::search(&game, &settings);
            _ = tx.send_blocking(Msg::DetailsFound(game.id, found, problem));
        });
    }

    pub fn details_found(&mut self, wanted: &str, list: Vec<media::Details>, problem: Option<String>) {
        if let Some(Panel::Details { id, found, searching, .. }) = self.panels.last_mut()
            && id == wanted
        {
            (*found, *searching) = (list, false);
            if let Some(problem) = problem {
                self.notify_user(problem);
            }
        }
    }

    pub fn confirm_details(&mut self) {
        let Some(Panel::Details { id, found, selected, .. }) = self.panels.last() else { return };
        let (id, Some(details)) = (id.clone(), found.get(*selected).cloned()) else { return };
        self.panels.close_drawers();
        if let Some(game) = self.library.get_mut(&id) {
            details.apply(game, true);
            self.dirty = true;
            self.notify_user(t!("Informações de {name} ({source})", name = details.name, source = details.source));
        }
        self.translate_descriptions();
    }

    pub fn confirm_key(&mut self) {
        let Some(Panel::Key { value, busy, error }) = self.panels.last_mut() else { return };
        if *busy {
            return;
        }
        if value.trim().is_empty() {
            return self.report(system::open(KEY_PAGE, "", None));
        }
        (*busy, *error) = (true, None);
        let key = value.clone();
        self.background(move |storage, tx| {
            _ = tx.send_blocking(Msg::KeySaved(plain(sgdb::save_key(&storage, &key))));
        });
    }

    pub fn key_saved(&mut self, result: Result<(), String>) {
        let Some(Panel::Key { busy, error, .. }) = self.panels.last_mut() else { return };
        *busy = false;
        match result {
            Ok(()) => {
                self.panels.pop();
                self.notify_user(t!("Chave guardada no cofre do sistema"));
            }
            Err(problem) => *error = Some(problem),
        }
    }
}
