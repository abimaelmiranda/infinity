//! O que está na tela da biblioteca: aba, ordem, seleção e rolagem.
use crate::ui::{
    Launcher, SETTLE,
    theme::{self, Layout},
    view::layouts::channels::PAGE,
};
use gpui::Context;
use infinity::{
    model::{Game, fold},
    settings::{CoverShape, Sort},
    t,
    tab::Tab,
};
use std::time::{Duration, Instant};

fn next_letter(letters: &[Option<char>], from: usize, forward: bool) -> usize {
    let Some(current) = letters.get(from) else { return 0 };
    if forward {
        return (from..letters.len()).find(|i| letters[*i] != *current).unwrap_or(letters.len() - 1);
    }
    // Primeiro volta ao começo da letra atual; depois, ao começo da anterior.
    let start = |at: usize| (0..=at).rev().take_while(|i| letters[*i] == letters[at]).last().unwrap_or(0);
    match start(from) {
        0 => 0,
        first if first < from => first,
        first => start(first - 1),
    }
}

impl Launcher {
    pub fn current(&self) -> Option<&Game> {
        self.library.get(self.order.get(self.selected)?)
    }

    /// Jogo com a tela de detalhes aberta, ou o selecionado na biblioteca.
    pub fn focused(&self) -> Option<&Game> {
        self.panels.page().map_or_else(|| self.current(), |id| self.library.get(id))
    }

    /// Refaz a lista visível mantendo `keep` (ou o jogo atual) selecionado.
    pub fn reorder(&mut self, keep: Option<String>) {
        let keep = keep.or_else(|| self.order.get(self.selected).cloned());
        let query = fold(self.query.trim());
        let mut games: Vec<&Game> = self
            .library
            .games
            .iter()
            .filter(|game| self.tab.accepts(game))
            .filter(|game| self.tab == Tab::Hidden || self.settings.filters.accepts(game))
            .filter(|game| query.is_empty() || fold(&game.title).contains(&query))
            .collect();
        if self.settings.group_versions && matches!(self.tab, Tab::Games | Tab::Favorites | Tab::Installed) {
            games = self.library.group_versions(games);
        }
        if self.settings.sort == Sort::Name || !query.is_empty() {
            games.sort_by_cached_key(|game| fold(&game.title));
        } else {
            games.sort_by_cached_key(|game| (std::cmp::Reverse(game.last_played.max(game.added)), fold(&game.title)));
        }
        self.order = games.into_iter().map(|game| game.id.clone()).collect();
        self.selected = keep
            .and_then(|id| self.order.iter().position(|other| *other == id))
            .unwrap_or_else(|| self.selected.min(self.order.len().saturating_sub(1)));
        self.selected_at = Instant::now();
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let index = index.min(self.order.len().saturating_sub(1));
        if index == self.selected {
            return;
        }
        self.selected = index;
        self.selected_at = Instant::now();
        // Um quadro depois da pausa, para o fundo acompanhar.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE + Duration::from_millis(10)).await;
            _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }

    /// As abas do alto, na ordem da tela.
    pub fn tabs(&self) -> Vec<Tab> {
        Tab::visible(&self.settings.tabs, self.tab)
    }

    pub fn tab_index(&self) -> usize {
        self.tabs().iter().position(|tab| *tab == self.tab).unwrap_or(0)
    }

    pub fn set_tab(&mut self, tab: Tab) {
        let place = |tab| Tab::ALL.iter().position(|other| *other == tab);
        self.scene += 1;
        self.scene_direction = if place(tab) < place(self.tab) { -1. } else { 1. };
        self.leave_field();
        self.tab = tab;
        self.selected = 0;
        self.order.clear();
        self.reorder(None);
        self.motion.list = 0.;
    }

    /// Aba vizinha; `wrap` volta ao começo depois da última.
    pub fn step_tab(&mut self, forward: bool, wrap: bool) {
        let tabs = self.tabs();
        let (count, index) = (tabs.len(), self.tab_index());
        let next = if forward { index + 1 } else { index.wrapping_sub(1) };
        if wrap {
            self.set_tab(tabs[(index + if forward { 1 } else { count - 1 }) % count]);
        } else if next < count {
            self.set_tab(tabs[next]);
        }
    }

    pub fn set_grid(&mut self, grid: bool) {
        self.scene += 1;
        self.scene_direction = 0.;
        self.grid = grid;
        self.reorder(None);
        self.motion.list = self.scroll_target();
    }

    pub fn layout(&self) -> Layout {
        if self.settings.classic { Layout::Row } else { theme::find(&self.settings.theme).layout }
    }

    /// O tema em uso mostra capas quadradas.
    pub fn shows_squares(&self) -> bool {
        match self.layout() {
            Layout::Strip => true,
            Layout::Cross => self.settings.cover_shape == CoverShape::Square,
            _ => false,
        }
    }

    pub fn scroll_target(&self) -> f32 {
        match self.layout() {
            _ if self.grid => (self.selected / self.columns) as f32,
            Layout::Channels => (self.selected / PAGE) as f32,
            _ => self.selected as f32,
        }
    }

    /// A grade em ordem alfabética pula de letra em letra; nos outros casos, de alguns em alguns.
    pub fn jump(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !self.jumps_letters() {
            let step = match self.layout() {
                _ if self.grid => 2 * self.columns,
                Layout::Channels => PAGE,
                _ => 5,
            };
            let target = if forward { self.selected + step } else { self.selected.saturating_sub(step) };
            return self.select(target, cx);
        }
        let letters: Vec<Option<char>> = self
            .order
            .iter()
            .map(|id| self.library.get(id).and_then(|game| fold(&game.title).chars().next()))
            .collect();
        self.select(next_letter(&letters, self.selected, forward), cx);
    }

    pub fn jumps_letters(&self) -> bool {
        self.grid && (self.settings.sort == Sort::Name || !self.query.is_empty())
    }

    pub fn toggle_favorite(&mut self) {
        let Some(id) = self.focused().map(|game| game.id.clone()) else { return };
        if let Some(game) = self.library.get_mut(&id) {
            game.favorite = !game.favorite;
            let title = game.title.as_str();
            let text = if game.favorite {
                t!("{title} foi adicionado aos favoritos", title)
            } else {
                t!("{title} foi removido dos favoritos", title)
            };
            self.notify_user(text);
        }
        self.dirty = true;
        self.reorder(None);
    }
}

#[cfg(test)]
mod tests {
    use super::next_letter;

    #[test]
    fn pula_letras() {
        let letters: Vec<Option<char>> = "aabbbc".chars().map(Some).collect();
        assert_eq!(next_letter(&letters, 0, true), 2);
        assert_eq!(next_letter(&letters, 5, true), 5);
        assert_eq!(next_letter(&letters, 4, false), 2);
        assert_eq!(next_letter(&letters, 2, false), 0);
        assert_eq!(next_letter(&[], 0, true), 0);
    }
}
