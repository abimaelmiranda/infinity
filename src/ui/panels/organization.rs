//! A biblioteca usa um único painel para busca, filtros e agrupamento.
use crate::ui::{
    Launcher,
    panels::{
        Panel,
        commands::{Command, Commands},
        row, switch,
    },
    view::text::about,
};
use infinity::{
    model::{FilterKind, LibraryFilter},
    t,
    tab::Tab,
};

impl Launcher {
    pub fn open_library_tools(&mut self) {
        if matches!(self.tab, Tab::Shop | Tab::Hidden) {
            self.set_tab(Tab::Games);
        }
        self.panels.push(Panel::LibraryTools { selected: 0 });
    }

    pub fn filter_badge(&self) -> String {
        let count = self.settings.filters.count();
        match count {
            0 => String::new(),
            1 => t!("1 filtro").into(),
            _ => t!("{count} filtros", count),
        }
    }

    pub fn library_summary(&self) -> String {
        let visible = self.library.games.iter().filter(|game| !game.hidden);
        let count = if self.settings.group_versions {
            self.library.group_versions(visible.clone().collect()).len()
        } else {
            visible.clone().count()
        };
        let time = about(std::time::Duration::from_secs(visible.map(|game| game.playtime_secs).sum()));
        t!("{count} jogos · {time} de jogo", count, time)
    }

    pub(super) fn library_commands(&self) -> Commands {
        let mut list = vec![(Command::Search, row(t!("Buscar por nome"), self.query.clone()))];
        for kind in FilterKind::ALL {
            let selected = self.settings.filters.value(kind);
            let label = self.library.filter_choices(kind).into_iter().find(|(key, _)| key == selected).map_or_else(
                || if selected.is_empty() { t!("Todos").into() } else { selected.into() },
                |(_, label)| label,
            );
            list.push((Command::Filter(kind), row(kind.label(), label)));
        }
        list.push((Command::GroupVersions, switch(t!("Agrupar versões das lojas"), self.settings.group_versions)));
        if self.settings.filters.count() > 0 || !self.query.is_empty() {
            list.push((Command::ClearFilters, row(t!("Limpar filtros e busca"), "")));
        }
        list
    }

    pub(super) fn open_filter(&mut self, kind: FilterKind) {
        let selected = self
            .library
            .filter_choices(kind)
            .iter()
            .position(|(key, _)| key == self.settings.filters.value(kind))
            .map_or(0, |i| i + 1);
        self.panels.push(Panel::LibraryFilter { kind, selected });
    }

    pub(super) fn filter_commands(&self, kind: FilterKind) -> Commands {
        let value = self.settings.filters.value(kind);
        let mut rows = vec![(Command::FilterValue(0), row(t!("Todos"), if value.is_empty() { "✓" } else { "" }))];
        rows.extend(
            self.library.filter_choices(kind).into_iter().enumerate().map(|(i, (key, label))| {
                (Command::FilterValue(i + 1), row(label, if key == value { "✓" } else { "" }))
            }),
        );
        rows
    }

    pub(super) fn pick_filter(&mut self, index: usize) {
        let Some(Panel::LibraryFilter { kind, .. }) = self.panels.last() else { return };
        let kind = *kind;
        let value = if index == 0 {
            String::new()
        } else {
            let Some((key, _)) = self.library.filter_choices(kind).into_iter().nth(index - 1) else { return };
            key
        };
        self.settings.filters.set(kind, value);
        self.panels.pop();
        self.apply_library_options();
    }

    pub(super) fn clear_filters(&mut self) {
        self.settings.filters = LibraryFilter::default();
        self.query.clear();
        if let Some(Panel::LibraryTools { selected }) = self.panels.last_mut() {
            *selected = 0;
        }
        self.apply_library_options();
    }

    pub(super) fn toggle_grouping(&mut self) {
        self.settings.group_versions = !self.settings.group_versions;
        self.apply_library_options();
    }

    fn apply_library_options(&mut self) {
        self.reorder(None);
        self.motion.list = self.scroll_target();
        self.report(self.storage.save_settings(&self.settings));
    }

    fn available_collections(&self, id: &str) -> Vec<(String, String)> {
        let mut choices = self.library.filter_choices(FilterKind::Collection);
        if let Some(game) = self.library.get(id) {
            for name in &game.collections {
                let key = infinity::model::fold(name);
                if !choices.iter().any(|(other, _)| *other == key) {
                    choices.push((key, name.clone()));
                }
            }
        }
        choices
    }

    pub(super) fn collection_commands(&self, id: &str) -> Commands {
        let Some(game) = self.library.get(id) else { return Vec::new() };
        let choices = self.available_collections(id);
        let title = if choices.is_empty() { t!("Criar coleção") } else { t!("Criar ou editar nomes") };
        let mut rows = vec![(Command::Edit(crate::ui::panels::edit::Edit::Collections), row(title, ""))];
        rows.extend(choices.into_iter().enumerate().map(|(i, (key, name))| {
            (
                Command::ToggleCollection(i),
                switch(&name, game.collections.iter().any(|entry| infinity::model::fold(entry) == key)),
            )
        }));
        rows
    }

    pub(super) fn toggle_collection(&mut self, id: &str, index: usize) {
        let Some((key, name)) = self.available_collections(id).into_iter().nth(index) else { return };
        let Some(game) = self.library.get_mut(id) else { return };
        if let Some(position) = game.collections.iter().position(|entry| infinity::model::fold(entry) == key) {
            game.collections.remove(position);
        } else {
            game.collections.push(name);
        }
        self.dirty = true;
        let count = self.collection_commands(id).len();
        if let Some(Panel::Collections { selected, .. }) = self.panels.last_mut() {
            *selected = (*selected).min(count.saturating_sub(1));
        }
        self.reorder(None);
        self.motion.list = self.scroll_target();
    }

    pub(super) fn open_versions(&mut self, id: String) {
        let versions = self.library.versions(&id);
        let selected = versions.iter().position(|game| game.id == id).unwrap_or(0);
        self.panels.push(Panel::Versions { id, selected });
    }

    pub(super) fn version_commands(&self, id: &str) -> Commands {
        self.library
            .versions(id)
            .into_iter()
            .enumerate()
            .map(|(i, game)| {
                let status = if game.preferred_release {
                    t!("Preferida")
                } else if game.installed {
                    t!("Instalados")
                } else {
                    t!("Não instalados")
                };
                (Command::PickVersion(i), row(game.source.label(), status))
            })
            .collect()
    }

    pub(super) fn pick_version(&mut self, id: &str, index: usize) {
        let Some(game) = self.library.versions(id).get(index).map(|game| game.id.clone()) else { return };
        if self.library.prefer(&game) {
            self.dirty = true;
            self.panels.clear();
            self.reorder(Some(game));
            self.motion.list = self.scroll_target();
        }
    }
}
