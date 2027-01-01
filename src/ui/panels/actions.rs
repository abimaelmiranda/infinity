//! O que cada botão faz com um painel aberto.
use super::commands::Commands;
use super::install::InstallChoice;
use super::question::Question;
use super::settings::Section;
use super::{Caret, Panel};
use crate::ui::Launcher;
use gpui::{Context, Window};
use infinity::{gamepad::Action, t};
use std::sync::atomic::Ordering;

impl Launcher {
    /// Comandos dos painéis em que cada linha é um, e o jogo a que eles se aplicam.
    pub(super) fn commands(&self, panel: &Panel) -> Option<(Commands, Option<String>)> {
        Some(match panel {
            Panel::Menu { .. } => (self.menu_commands(), None),
            Panel::Downloads { .. } => (self.download_commands(), None),
            Panel::DownloadAdd { .. } => (self.download_add_commands(), None),
            Panel::DownloadItem { gid, .. } => (self.download_item_commands(gid), Some(gid.clone())),
            Panel::DownloadPreferences { .. } => (self.download_preferences_commands(), None),
            Panel::LibraryTools { .. } => (self.library_commands(), None),
            Panel::LibraryFilter { kind, .. } => (self.filter_commands(*kind), None),
            Panel::Versions { id, .. } => (self.version_commands(id), Some(id.clone())),
            Panel::Collections { id, .. } => (self.collection_commands(id), Some(id.clone())),
            Panel::Power { .. } => (self.power_commands(), None),
            Panel::Metrics { .. } => (self.metrics_commands(), None),
            Panel::Options { id, .. } => (self.option_commands(id), Some(id.clone())),
            Panel::Pages { .. } => (self.pages_commands(), None),
            Panel::AddMenu { .. } => (self.add_commands(), None),
            Panel::Execution { id, .. } => (self.execution_commands(id), Some(id.clone())),
            Panel::Customize { id, .. } => (self.customize_commands(id), Some(id.clone())),
            Panel::Facts { id, .. } => (self.facts_commands(id), Some(id.clone())),
            Panel::Saves { id, list, busy, .. } => (self.saves_commands(id, list, *busy), Some(id.clone())),
            Panel::Emulators { .. } => (self.emulators_commands(), None),
            Panel::Emulator { system, .. } => (self.emulator_commands(system), None),
            Panel::Recomps { .. } => (self.recomps_commands(), None),
            Panel::RecompsOf { console, .. } => (self.console_commands(console), None),
            Panel::Recomp { recomp, .. } => (self.recomp_commands(recomp), None),
            Panel::Page { id, .. } => (self.page_commands(id), Some(id.clone())),
            Panel::Setup { step, .. } => (self.setup_commands(*step), None),
            Panel::Settings { section, .. } => (self.settings_commands(Section::LIST[*section]), None),
            _ => return None,
        })
    }

    pub fn close_panel(&mut self) {
        if let Some(Panel::Steam { .. }) = self.panels.pop() {
            self.login_cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn panel_action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.on_web() {
            return self.web_action(action, window, cx);
        }
        if self.setup_action(action) {
            return;
        }
        let count = self.panels.last().map_or(0, |panel| self.rows(panel).len());
        let Some(panel) = self.panels.last_mut() else { return };
        if let Panel::Settings { section, inside, selected } = panel {
            match action {
                Action::Up | Action::Down if !*inside => {
                    let step = if action == Action::Down { 1 } else { Section::LIST.len() - 1 };
                    *section = (*section + step) % Section::LIST.len();
                    return;
                }
                Action::Right | Action::Confirm if !*inside => {
                    (*inside, *selected) = (true, 0);
                    return;
                }
                Action::Left | Action::Back if *inside => {
                    *inside = false;
                    return;
                }
                _ => {}
            }
        }
        if let Panel::Artwork { selected, .. } = panel {
            match action {
                Action::Left | Action::Up => return *selected = selected.saturating_sub(1),
                Action::Right | Action::Down => return *selected = (*selected + 1).min(count - 1),
                _ => {}
            }
        }
        if let Panel::Page { selected, .. } = panel {
            match action {
                Action::Left => return *selected = selected.saturating_sub(1),
                Action::Right => return *selected = (*selected + 1).min(count.saturating_sub(1)),
                Action::Up | Action::Down => return self.scroll_page(action == Action::Down, window),
                Action::Options => return self.open_options(),
                Action::Favorite => return self.toggle_favorite(),
                _ => {}
            }
        }
        if let (Panel::Product { .. }, Action::Options) = (&*panel, action) {
            return self.open_offer_otherwise(window);
        }
        if let Panel::Achievements { id, .. } = panel {
            match action {
                Action::Left | Action::Right | Action::Up | Action::Down => return self.move_achievement(action),
                Action::Options => {
                    let id = id.clone();
                    if self.can_identify(&id) {
                        self.open_identify(id);
                    }
                    return;
                }
                _ => {}
            }
        }
        match action {
            Action::PreviousLetter | Action::NextLetter if count > 0 => {
                if let Some(selected) = panel.selected_mut() {
                    let forward = action == Action::NextLetter;
                    *selected = if forward { (*selected + 10).min(count - 1) } else { selected.saturating_sub(10) };
                }
            }
            Action::Back if matches!(panel, Panel::Files { trail, .. } if !trail.is_empty()) => self.leave_folder(),
            Action::Up | Action::Down if count > 0 => {
                if let Some(selected) = panel.selected_mut() {
                    let step = if action == Action::Down { 1 } else { count - 1 };
                    *selected = (*selected + step) % count;
                }
            }
            Action::Left if panel.move_caret(Caret::Left) => {}
            Action::Right if panel.move_caret(Caret::Right) => {}
            Action::Up if panel.move_caret(Caret::Start) => {}
            Action::Down if panel.move_caret(Caret::End) => {}
            Action::Left | Action::Right if matches!(panel, Panel::Tuning { .. }) => self.tune(action),
            Action::Back => self.close_panel(),
            Action::Menu => {
                // O assistente só fecha pelo próprio botão, que o dá por visto.
                while self.panels.last().is_some_and(|panel| !matches!(panel, Panel::Setup { .. })) {
                    self.close_panel();
                }
            }
            Action::Confirm => self.confirm_panel(window, cx),
            // Abre a página da Epic de novo.
            Action::Options if matches!(panel, Panel::Epic { .. }) => self.open_epic_page(),
            Action::Options if self.pad.is_some() && self.typed().is_some() => self.open_keyboard(),
            _ => {}
        }
    }

    pub fn confirm_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(selected) = self.panels.last_mut().and_then(Panel::selected_mut) {
            *selected = index;
        }
        let before = self.snapshot();
        self.confirm_panel(window, cx);
        self.react(before, true);
        cx.notify();
    }

    pub fn confirm_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.panels.last() else { return };
        if let Some((commands, id)) = self.commands(panel) {
            let selected = self.panels.last_mut().and_then(Panel::selected_mut).map_or(0, |selected| *selected);
            if let Some((command, _)) = commands.into_iter().nth(selected) {
                self.run(command, id, window, cx);
            }
            return;
        }
        match self.panels.last_mut() {
            Some(Panel::Edit { .. }) => self.confirm_edit(),
            Some(Panel::DownloadLink { .. }) => self.confirm_download_link(),
            Some(Panel::Candidates { found, selected }) => {
                if let Some(candidate) = found.get(*selected) {
                    let path = candidate.path.clone();
                    self.start_adding(path);
                }
            }
            Some(Panel::Add { path, title, matches, selected, .. }) => {
                let title = title.trim().to_string();
                if title.is_empty() {
                    return self.notify_user(t!("Dê um nome ao jogo"));
                }
                let (path, found) = (path.clone(), matches.get(*selected).cloned());
                self.add_game(path, title, found);
            }
            Some(Panel::Steam { error, code, .. }) => {
                if error.take().is_some() {
                    *code = None;
                    self.start_steam_login();
                    let epoch = self.epoch;
                    if let Some(Panel::Steam { epoch: current, .. }) = self.panels.last_mut() {
                        *current = epoch;
                    }
                }
            }
            Some(Panel::Epic { busy, error }) => {
                if !*busy {
                    *busy = true;
                    *error = None;
                    let pasted = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
                    self.start_epic_login(pasted);
                }
            }
            Some(Panel::Confirm { what, id, selected }) => {
                let (what, id, confirmed) = (*what, id.clone(), *selected == 1);
                self.panels.pop();
                if confirmed {
                    match what {
                        Question::Game => self.panels.clear(),
                        // Pedido na biblioteca: o jogo sai dela, e as telas dele também.
                        Question::Recomp(_) if !matches!(self.panels.last(), Some(Panel::Recomp { .. })) => {
                            self.panels.clear();
                        }
                        Question::Files | Question::Power(_) => self.panels.close_drawers(),
                        _ => {}
                    }
                    self.answer_yes(what, &id, window, cx);
                }
            }
            Some(Panel::Install { id, places, needed, selected }) => {
                let (id, places, needed, selected) = (id.clone(), places.clone(), *needed, *selected);
                if let Some((choice, _)) = self.install_choices(&id, &places, needed).into_iter().nth(selected) {
                    // Depois do programa vem a escolha do disco, neste mesmo painel.
                    if !matches!(choice, InstallChoice::Tool(_)) {
                        self.panels.close_drawers();
                    }
                    self.install(&id, choice);
                }
            }
            Some(Panel::Address { value }) => {
                let text = value.clone();
                self.open_address(&text, window);
            }
            Some(Panel::Tuning { .. }) => self.tune(Action::Confirm),
            Some(Panel::Files { .. }) => self.confirm_file(),
            Some(Panel::Artwork { .. }) => self.confirm_artwork(),
            Some(Panel::Details { .. }) => self.confirm_details(),
            Some(Panel::Achievements { .. }) => self.confirm_achievement(),
            Some(Panel::Identify { .. }) => self.confirm_identify(),
            Some(Panel::Key { .. }) => self.confirm_key(),
            Some(Panel::Retro { .. }) => self.confirm_retro(),
            Some(Panel::Product { .. }) => self.open_offer(window),
            // Já saíram como comandos.
            Some(
                Panel::Menu { .. }
                | Panel::Downloads { .. }
                | Panel::DownloadAdd { .. }
                | Panel::DownloadItem { .. }
                | Panel::DownloadPreferences { .. }
                | Panel::LibraryTools { .. }
                | Panel::LibraryFilter { .. }
                | Panel::Versions { .. }
                | Panel::Collections { .. }
                | Panel::Power { .. }
                | Panel::Metrics { .. }
                | Panel::Options { .. }
                | Panel::AddMenu { .. }
                | Panel::Pages { .. }
                | Panel::Execution { .. }
                | Panel::Customize { .. }
                | Panel::Facts { .. }
                | Panel::Saves { .. }
                | Panel::Emulators { .. }
                | Panel::Emulator { .. }
                | Panel::Recomps { .. }
                | Panel::RecompsOf { .. }
                | Panel::Recomp { .. }
                | Panel::Page { .. }
                | Panel::Setup { .. }
                | Panel::Settings { .. },
            )
            // Trata as próprias ações.
            | Some(Panel::Web)
            | None => {}
        }
    }
}
