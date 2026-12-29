//! As cópias do save de um jogo: a que é feita quando ele fecha e a volta para uma antiga.
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel,
        commands::{Command, Commands},
        explorer::Purpose,
        question::Question,
        row,
    },
    plain,
    view::text::{bytes, middle},
};
use infinity::{
    model::Game,
    saves::{self, Backup, Outcome},
    system::clock,
    t,
};
use std::path::PathBuf;

impl Launcher {
    pub(super) fn open_saves(&mut self, id: String) {
        let list = saves::backups(&self.storage, &id);
        self.panels.push(Panel::Saves { id, list, busy: false, selected: 0 });
    }

    pub(super) fn saves_commands(&self, id: &str, list: &[Backup], busy: bool) -> Commands {
        let chosen = self.library.get(id).and_then(|game| game.save_dir.as_ref());
        let place = chosen.map_or(t!("automática").into(), |dir| middle(&dir.display().to_string(), 34));
        let mut rows = vec![
            (Command::KeepSave, row(t!("Guardar agora"), if busy { t!("guardando…") } else { "" })),
            (Command::SaveFolder, row(t!("Pasta do save"), place)),
        ];
        if chosen.is_some() {
            rows.push((Command::ForgetSaveFolder, row(t!("Voltar à pasta automática"), "")));
        }
        rows.extend(
            list.iter().map(|copy| (Command::Restore(copy.at), row(clock::describe(copy.at), bytes(copy.size)))),
        );
        rows
    }

    /// Ao fechar o jogo, sem ninguém pedir.
    pub fn keep_save_after(&mut self, id: &str) {
        let Some(game) = self.library.get(id).cloned() else { return };
        if self.settings.backup_saves && saves::covers(&game) {
            self.keep_save(game, false);
        }
    }

    pub(super) fn keep_save_now(&mut self, id: &str) {
        let Some(game) = self.library.get(id).cloned() else { return };
        if let Some(Panel::Saves { busy, .. }) = self.panels.last_mut()
            && !std::mem::replace(busy, true)
        {
            self.keep_save(game, true);
        }
    }

    fn keep_save(&self, game: Game, asked: bool) {
        self.background(move |storage, tx| {
            let result = plain(saves::back_up(&storage, &game));
            _ = tx.send_blocking(Msg::SaveKept(game.id, asked, result));
        });
    }

    pub fn save_kept(&mut self, id: &str, asked: bool, result: Result<Outcome, String>) {
        self.refresh_saves(id);
        let title = self.library.get(id).map(|game| game.title.clone()).unwrap_or_default();
        let text = match result {
            Ok(Outcome::Saved) => t!("Save de {title} guardado", title),
            Ok(Outcome::Unknown) if asked => t!("A pasta do save não foi encontrada. Escolha em Pasta do save").into(),
            Ok(Outcome::Unknown) => {
                // Um lembrete por sessão basta.
                if self.unknown_saves.iter().any(|known| known == id) {
                    return;
                }
                self.unknown_saves.push(id.into());
                t!("A pasta do save de {title} não foi encontrada. Escolha em Opções > Saves", title)
            }
            Ok(Outcome::Same) if asked => t!("Nada mudou desde a última cópia").into(),
            Ok(Outcome::Empty) if asked => t!("Ainda não há save na pasta deste jogo").into(),
            Ok(Outcome::Same | Outcome::Empty) => return,
            Err(problem) => t!("Não foi possível guardar o save de {title}: {problem}", title, problem),
        };
        self.notify_user(text);
    }

    fn refresh_saves(&mut self, wanted: &str) {
        let copies = saves::backups(&self.storage, wanted);
        for panel in self.panels.iter_mut() {
            if let Panel::Saves { id, list, busy, .. } = panel
                && id == wanted
            {
                (*list, *busy) = (copies.clone(), false);
            }
        }
    }

    pub(super) fn ask_restore(&mut self, id: &str, at: u64) {
        if self.running.as_ref().is_some_and(|running| running.id == id) {
            return self.notify_user(t!("Feche o jogo antes de voltar o save"));
        }
        self.ask(Question::Restore(at), id);
    }

    pub(super) fn restore_save(&mut self, id: &str, at: u64) {
        let Some(game) = self.library.get(id).cloned() else { return };
        // O jogo pode ter sido aberto enquanto a pergunta esperava.
        if self.running.as_ref().is_some_and(|running| running.id == id) {
            return self.notify_user(t!("Feche o jogo antes de voltar o save"));
        }
        self.background(move |storage, tx| {
            let result = plain(saves::restore(&storage, &game, at));
            _ = tx.send_blocking(Msg::SaveRestored(game.id, result));
        });
    }

    pub fn save_restored(&mut self, id: &str, result: Result<(), String>) {
        self.refresh_saves(id);
        self.notify_user(match result {
            Ok(()) => t!("Save trocado. O que estava no lugar também foi guardado").into(),
            Err(problem) => t!("Não foi possível restaurar o save: {problem}", problem),
        });
    }

    pub(super) fn open_save_folder(&mut self, id: String) {
        self.open_files(Purpose::Saves(id));
    }

    pub(super) fn choose_save_folder(&mut self, id: &str, folder: Option<PathBuf>) {
        let Some(game) = self.library.get(id) else { return };
        if folder.as_ref().is_some_and(|folder| !saves::acceptable(&self.storage, game, folder)) {
            return self.notify_user(t!("Essa pasta tem mais que o save. Entre até a pasta só dele"));
        }
        if let Some(Panel::Files { .. }) = self.panels.last() {
            self.panels.pop();
        }
        if let Some(game) = self.library.get_mut(id) {
            game.save_dir = folder;
            self.dirty = true;
        }
    }
}
