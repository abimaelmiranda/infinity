//! Conquistas de um jogo: as da Steam e as do RetroAchievements vêm prontas; nos outros, o jogador marca.
mod source;

pub use source::{Candidate, Found, candidates};

use crate::ui::{Launcher, Msg, panels::Panel, plain};
use infinity::{
    achievements::{self, Achievement, Board, Unlocked},
    gamepad::Action,
    model::{Launch, Source, now},
    retro, t,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

/// Cartões por linha na tela.
pub const COLUMNS: usize = 2;

/// Conquistas do último jogo aberto na tela de detalhes.
#[derive(Default)]
pub struct Achievements {
    pub game: String,
    pub board: Option<Board>,
    pub list: Vec<Achievement>,
    pub unlocked: Unlocked,
    pub icons: HashMap<String, PathBuf>,
    /// Secretas que o jogador pediu para ver.
    pub revealed: HashSet<String>,
    pub loading: bool,
    pub problem: Option<String>,
    epoch: u64,
    icons_asked: bool,
}

impl Achievements {
    /// Ainda esconde o que é.
    pub fn is_veiled(&self, item: &Achievement) -> bool {
        item.secret && !self.unlocked.contains_key(&item.id) && !self.revealed.contains(&item.id)
    }
}

impl Launcher {
    /// O progresso vem da conta; nos demais jogos é marcado aqui.
    pub fn marks_by_hand(&self, id: &str) -> bool {
        self.library.get(id).is_some_and(|game| game.source != Source::Steam) && self.retro_system(id).is_none()
    }

    /// O console do jogo, quando as conquistas dele vêm do RetroAchievements.
    pub fn retro_system(&self, id: &str) -> Option<&str> {
        let Launch::Rom { system, .. } = &self.library.get(id)?.launch else { return None };
        (retro::covers(system) && retro::connected(&self.storage)).then_some(system)
    }

    /// De onde vêm as conquistas deste jogo.
    pub fn achievements_site(&self, id: &str) -> &'static str {
        if self.retro_system(id).is_some() { "RetroAchievements" } else { "Steam" }
    }

    /// Só na Steam o jogo já vem identificado.
    pub fn can_identify(&self, id: &str) -> bool {
        self.library.get(id).is_some_and(|game| game.source != Source::Steam)
    }

    pub fn load_achievements(&mut self, id: &str) {
        let system = self.retro_system(id).map(String::from);
        let by_hand = self.marks_by_hand(id);
        let Some(game) = self.library.get(id) else { return };
        let board = match system {
            Some(_) => game.retro_id.map(Board::Retro),
            None => game.appid().map(Board::Steam),
        };
        let marks = game.appid().and_then(|appid| game.marks.get(&appid)).cloned().unwrap_or_default();
        let title = game.title.clone();
        self.epoch += 1;
        let epoch = self.epoch;
        // Recarregar o mesmo jogo não apaga o que já está na tela.
        if self.achievements.game != id || self.achievements.board != board {
            self.achievements = Achievements { game: id.into(), board, ..Achievements::default() };
        }
        self.achievements.epoch = epoch;
        if board.is_none() && system.is_none() {
            return;
        }
        self.achievements.loading = true;
        self.background(move |storage, tx| {
            let found = match (board, system) {
                (Some(board), _) => source::load(&storage, board, by_hand.then_some(marks)),
                (None, Some(system)) => source::load_by_name(&storage, &system, &title),
                (None, None) => return,
            };
            _ = tx.send_blocking(Msg::Achievements(epoch, plain(found)));
        });
    }

    pub fn achievements_found(&mut self, epoch: u64, result: Result<Found, String>) {
        if self.achievements.epoch != epoch {
            return;
        }
        self.achievements.loading = false;
        match result {
            Ok(Found { board: None, .. }) => {
                self.achievements.problem = None;
                if let Some(Panel::Achievements { id, .. }) = self.panels.last() {
                    self.open_identify(id.clone());
                }
            }
            Ok(Found { board, list, unlocked, problem }) => {
                if let Some(Board::Retro(retro_id)) = board
                    && let Some(game) = self.library.get_mut(&self.achievements.game)
                    && game.retro_id != Some(retro_id)
                {
                    game.retro_id = Some(retro_id);
                    self.dirty = true;
                }
                self.achievements.board = board;
                (self.achievements.list, self.achievements.unlocked) = (list, unlocked);
                self.achievements.problem = problem;
            }
            Err(problem) => self.achievements.problem = Some(problem),
        }
        self.fetch_icons();
    }

    /// Os ícones só são baixados para quem abre a tela.
    fn fetch_icons(&mut self) {
        let open = self.panels.iter().any(|panel| matches!(panel, Panel::Achievements { .. }));
        let state = &mut self.achievements;
        let Some(board) = state.board.filter(|_| open && !state.icons_asked && !state.list.is_empty()) else { return };
        state.icons_asked = true;
        let (game, list) = (state.game.clone(), state.list.clone());
        self.background(move |storage, tx| {
            achievements::icons(&storage, board, &list, |item, path| {
                _ = tx.send_blocking(Msg::AchievementIcon(game.clone(), board, item.into(), path));
            });
        });
    }

    pub fn icon_ready(&mut self, game: &str, board: Board, item: String, path: PathBuf) {
        if self.achievements.game == game && self.achievements.board == Some(board) {
            self.achievements.icons.insert(item, path);
        }
    }

    pub fn open_achievements(&mut self, id: String) {
        self.load_achievements(&id);
        self.panels.push(Panel::Achievements { id: id.clone(), selected: 0 });
        self.fetch_icons();
        // Sem saber qual é o jogo, não há o que listar.
        if self.achievements.board.is_none() && !self.achievements.loading {
            self.open_identify(id);
        }
    }

    /// Texto do botão na tela de detalhes. `None` quando o site diz que o jogo não tem conquistas.
    pub fn achievements_label(&self, id: &str) -> Option<String> {
        let state = &self.achievements;
        if state.game != id || state.list.is_empty() {
            let none = state.game == id && !state.loading && state.problem.is_none();
            return (!none || self.can_identify(id)).then(|| t!("Conquistas").into());
        }
        Some(match state.problem {
            Some(_) => t!("Conquistas").into(),
            None => t!("Conquistas {done} de {total}", done = state.unlocked.len(), total = state.list.len()),
        })
    }

    pub fn move_achievement(&mut self, action: Action) {
        let count = self.achievements.list.len();
        let Some(Panel::Achievements { selected, .. }) = self.panels.last_mut() else { return };
        *selected = step(*selected, action, count);
    }

    /// Mostra a secreta e, nos jogos marcados à mão, liga e desliga a conquista.
    pub fn confirm_achievement(&mut self) {
        let Some(Panel::Achievements { id, selected }) = self.panels.last() else { return };
        let (id, selected) = (id.clone(), *selected);
        let by_hand = self.marks_by_hand(&id);
        let can_identify = self.can_identify(&id);
        let state = &mut self.achievements;
        let (Some(board), Some(item)) = (state.board, state.list.get(selected)) else {
            if can_identify && !state.loading {
                self.open_identify(id);
            }
            return;
        };
        if state.is_veiled(item) {
            state.revealed.insert(item.id.clone());
            return;
        }
        let Board::Steam(appid) = board else { return };
        if !by_hand {
            return;
        }
        if state.unlocked.remove(&item.id).is_none() {
            state.unlocked.insert(item.id.clone(), now());
        }
        let marks = state.unlocked.clone();
        if let Some(game) = self.library.get_mut(&id) {
            game.marks.insert(appid, marks);
            self.dirty = true;
        }
    }

    /// Pergunta que jogo do site das conquistas é este.
    pub fn open_identify(&mut self, id: String) {
        let Some(title) = self.library.get(&id).map(|game| game.title.clone()) else { return };
        self.panels.push(Panel::Identify { id, title, matches: Vec::new(), searching: false, selected: 0 });
        self.search_matches();
    }

    pub fn confirm_identify(&mut self) {
        let Some(Panel::Identify { id, matches, selected, .. }) = self.panels.last() else { return };
        let (id, Some(found)) = (id.clone(), matches.get(*selected).cloned()) else { return };
        self.panels.pop();
        if let Some(game) = self.library.get_mut(&id) {
            match found.board {
                Board::Steam(appid) => game.steam_appid = Some(appid),
                Board::Retro(retro_id) => game.retro_id = Some(retro_id),
            }
            self.dirty = true;
        }
        self.load_achievements(&id);
        for panel in self.panels.iter_mut() {
            if let Panel::Achievements { selected, .. } = panel {
                *selected = 0;
            }
        }
    }
}

fn step(selected: usize, action: Action, count: usize) -> usize {
    let last = count.saturating_sub(1);
    match action {
        Action::Left => selected.saturating_sub(1),
        Action::Right => (selected + 1).min(last),
        Action::Up if selected >= COLUMNS => selected - COLUMNS,
        // Da penúltima linha, desce mesmo que a última seja mais curta.
        Action::Down if selected / COLUMNS < last / COLUMNS => (selected + COLUMNS).min(last),
        _ => selected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anda_em_duas_colunas() {
        assert_eq!(step(0, Action::Up, 5), 0);
        assert_eq!(step(1, Action::Down, 5), 3);
        assert_eq!(step(3, Action::Down, 5), 4);
        assert_eq!(step(4, Action::Down, 5), 4);
        assert_eq!(step(4, Action::Up, 5), 2);
        assert_eq!(step(4, Action::Right, 5), 4);
        assert_eq!(step(0, Action::Right, 0), 0);
    }
}
