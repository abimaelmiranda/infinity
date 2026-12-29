//! Trocar capa, fundo e logo.
use crate::ui::{
    Launcher, Msg,
    panels::{Panel, explorer::Purpose},
    plain,
};
use infinity::{media, model::ArtKind, t};
use std::path::PathBuf;

pub fn label(kind: ArtKind) -> &'static str {
    match kind {
        ArtKind::Cover => t!("capa"),
        ArtKind::Square => t!("capa quadrada"),
        ArtKind::Hero => t!("fundo"),
        ArtKind::Logo => t!("logo"),
    }
}

impl Launcher {
    pub fn open_artwork(&mut self, id: String, kind: ArtKind) {
        let Some(game) = self.library.get(&id).cloned() else { return };
        self.epoch += 1;
        let epoch = self.epoch;
        self.motion.art = 0.;
        self.panels.push(Panel::Artwork { id, kind, epoch, found: Vec::new(), searching: true, selected: 0 });
        let settings = self.settings.clone();
        self.background(move |storage, tx| {
            let problem = media::artwork(&storage, &settings, &game, kind, |image| {
                _ = tx.send_blocking(Msg::ArtFound(epoch, image));
            });
            _ = tx.send_blocking(Msg::ArtSearched(epoch, problem));
        });
    }

    pub fn art_found(&mut self, wanted: u64, image: media::Image) {
        for panel in self.panels.iter_mut() {
            if let Panel::Artwork { epoch, found, selected, .. } = panel
                && *epoch == wanted
                && !found.iter().any(|other| other.thumb == image.thumb)
            {
                // A primeira imagem já aparece no preview.
                if found.is_empty() && *selected == 0 {
                    (*selected, self.motion.art) = (1, 1.);
                }
                return found.push(image);
            }
        }
    }

    pub fn art_searched(&mut self, wanted: u64, problem: Option<String>) {
        for panel in self.panels.iter_mut() {
            if let Panel::Artwork { epoch, searching, .. } = panel
                && *epoch == wanted
            {
                *searching = false;
                if let Some(problem) = problem {
                    self.notify_user(problem);
                }
                return;
            }
        }
    }

    pub fn confirm_artwork(&mut self) {
        let Some(Panel::Artwork { id, kind, found, selected, .. }) = self.panels.last() else { return };
        let (id, kind) = (id.clone(), *kind);
        let Some(index) = selected.checked_sub(1) else { return self.open_files(Purpose::Art(id, kind)) };
        let Some(image) = found.get(index).cloned() else { return };
        self.panels.close_drawers();
        self.notify_user(t!("Baixando {art}…", art = label(kind)));
        self.background(move |storage, tx| {
            let result = plain(media::keep(&storage, &id, kind, &image.url));
            _ = tx.send_blocking(Msg::ArtChosen(id, kind, result));
        });
    }

    pub fn art_chosen(&mut self, id: &str, kind: ArtKind, result: Result<PathBuf, String>) {
        match (result, self.library.get_mut(id)) {
            (Ok(path), Some(game)) => {
                *game.art.file_mut(kind) = Some(path);
                self.dirty = true;
                self.notify_user(t!("Pronto"));
            }
            (Err(error), _) => self.notify_user(t!("Não foi possível trocar: {error}", error)),
            _ => {}
        }
    }

    pub fn copy_art(&mut self, id: String, kind: ArtKind, source: PathBuf) {
        self.background(move |storage, tx| {
            let result = plain(media::keep_file(&storage, &id, kind, &source));
            _ = tx.send_blocking(Msg::ArtChosen(id, kind, result));
        });
    }
}
