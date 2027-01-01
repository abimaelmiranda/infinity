//! Adicionar jogos de fora das lojas.
use crate::ui::{
    Launcher, Msg,
    panels::{Panel, achievements},
    plain,
};
use infinity::{
    manual,
    media::{self, Suggestion},
    model::Launch,
    steam, t,
    tab::Tab,
};
use std::{path::PathBuf, sync::atomic::Ordering, time::Duration};

/// Sugestões que cabem na gaveta sem rolar.
const MATCHES: usize = 6;

impl Launcher {
    pub fn scan(&mut self, folders: Vec<PathBuf>) {
        self.notify_user(t!("Procurando jogos…"));
        self.background(move |_, tx| {
            let found = folders.iter().flat_map(|folder| manual::scan(folder)).collect();
            _ = tx.send_blocking(Msg::Scanned(found));
        });
    }

    pub fn show_candidates(&mut self, mut found: Vec<manual::Candidate>) {
        found.retain(|candidate| !self.has_exe(&candidate.path));
        found.truncate(200);
        self.toast = None;
        if found.is_empty() {
            return self.notify_user(t!("Nenhum jogo novo encontrado"));
        }
        self.panels.replace(Panel::Candidates { found, selected: 0 });
    }

    fn has_exe(&self, wanted: &std::path::Path) -> bool {
        self.library.games.iter().any(|game| matches!(&game.launch, Launch::Exe { path, .. } if path == wanted))
    }

    pub fn start_adding(&mut self, path: PathBuf) {
        if self.has_exe(&path) {
            return self.notify_user(t!("Esse jogo já está na biblioteca"));
        }
        let title = manual::guess_title(&path);
        self.panels.push(Panel::Add { path, title, matches: Vec::new(), searching: false, selected: 0 });
        self.search_matches();
    }

    /// Procura o nome escrito: em todas as fontes ao adicionar, e só no site das conquistas para elas.
    pub fn search_matches(&mut self) {
        let (term, identified) = match self.panels.last_mut() {
            Some(Panel::Add { title, searching, matches, selected, .. }) => {
                matches.clear();
                (*selected, *searching) = (0, title.trim().chars().count() > 1);
                (title.trim().to_string(), None)
            }
            Some(Panel::Identify { id, title, searching, matches, selected }) => {
                matches.clear();
                (*selected, *searching) = (0, title.trim().chars().count() > 1);
                (title.trim().to_string(), Some(id.clone()))
            }
            _ => return,
        };
        self.epoch += 1;
        self.latest_search.store(self.epoch, Ordering::Relaxed);
        if term.chars().count() < 2 {
            return;
        }
        let (epoch, latest) = (self.epoch, self.latest_search.clone());
        let settings = self.settings.clone();
        let system = identified.as_ref().and_then(|id| self.retro_system(id)).map(String::from);
        self.background(move |storage, tx| {
            // Espera a digitação parar.
            std::thread::sleep(Duration::from_millis(350));
            if latest.load(Ordering::Relaxed) != epoch {
                return;
            }
            _ = tx.send_blocking(if identified.is_none() {
                let result = plain(media::suggest(&storage, &settings, &term));
                Msg::Suggestions(term, result)
            } else {
                let result = plain(achievements::candidates(&storage, system.as_deref(), &term));
                Msg::Matches(term, result)
            });
        });
    }

    pub fn show_suggestions(&mut self, term: &str, result: Result<Vec<Suggestion>, String>) {
        let Some(Panel::Add { title, searching, matches, .. }) = self.panels.last_mut() else { return };
        if title.trim() != term {
            return;
        }
        *searching = false;
        match result {
            Ok(mut found) => {
                found.truncate(MATCHES);
                *matches = found;
            }
            Err(error) => self.notify_user(t!("A busca falhou: {error}", error)),
        }
    }

    pub fn show_matches(&mut self, term: &str, result: Result<Vec<achievements::Candidate>, String>) {
        let Some(Panel::Identify { title, searching, matches, .. }) = self.panels.last_mut() else { return };
        if title.trim() != term {
            return;
        }
        *searching = false;
        match result {
            Ok(mut found) => {
                found.truncate(MATCHES);
                *matches = found;
            }
            Err(error) => self.notify_user(t!("A busca falhou: {error}", error)),
        }
    }

    pub fn add_game(&mut self, path: PathBuf, title: String, found: Option<Suggestion>) {
        // Fora da Steam a arte é achada pelo nome, então ele precisa ser o da fonte.
        let title = match &found {
            Some(Suggestion { name, appid: None, .. }) => name.clone(),
            _ => title,
        };
        let game = manual::game(path.clone(), title);
        let id = game.id.clone();
        let appid = found.and_then(|found| found.appid);
        if let Some(appid) = appid {
            let mut details = game.clone();
            self.background(move |_, tx| {
                _ = tx.send_blocking(match steam::catalog::borrow_details(&mut details, appid) {
                    Ok(()) => Msg::Details(details.id.clone(), Box::new(details)),
                    Err(error) => {
                        Msg::Notice(t!("Não foi possível baixar a capa: {problem}", problem = format!("{error:#}")))
                    }
                });
            });
        }
        self.notify_user(t!("{title} foi adicionado à biblioteca", title = game.title));
        self.library.games.push(game);
        self.dirty = true;
        if appid.is_none() {
            self.download_art();
            self.enrich_one(&id);
        }
        // Voltando de uma varredura, a lista continua aberta para adicionar outros.
        self.panels.pop();
        if let Some(Panel::Candidates { found, selected }) = self.panels.last_mut() {
            found.retain(|candidate| candidate.path != path);
            *selected = (*selected).min(found.len().saturating_sub(1));
            if found.is_empty() {
                self.panels.pop();
            }
        }
        if !self.library.get(&id).is_some_and(|game| self.tab.accepts(game)) {
            self.tab = Tab::Games;
        }
        if self.library.get(&id).is_some_and(|game| !self.settings.filters.accepts(game)) {
            self.settings.filters = infinity::model::LibraryFilter::default();
            self.report(self.storage.save_settings(&self.settings));
        }
        self.query.clear();
        self.searching = false;
        self.reorder(Some(id));
        self.motion.list = self.scroll_target();
    }
}
