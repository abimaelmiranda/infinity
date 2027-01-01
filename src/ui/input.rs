//! Controle e teclado viram ações. O texto digitado fica em `typing`.
use crate::ui::{
    BOOT, Launcher,
    keyboard::Keyboard,
    panels::{Caret, Panel},
    shop::Focus,
    theme::Layout,
    view::layouts::channels::channel,
};
use gpui::{Context, KeyDownEvent, Window};
use infinity::{gamepad::Action, manual, sound::Cue, system::RUNNABLE, t};
use std::{path::PathBuf, time::Instant};

/// O que se compara antes e depois de uma ação para escolher som e animação.
#[derive(PartialEq)]
pub struct Snapshot {
    panels: usize,
    game: usize,
    row: Option<usize>,
    running: bool,
    scene: usize,
    shop: Focus,
    keyboard: Option<Keyboard>,
}

impl Launcher {
    /// Executa a ação e toca o som do que mudou na tela.
    pub fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.boot.elapsed() < BOOT {
            // Qualquer botão pula a abertura.
            self.boot = Instant::now() - BOOT;
            return;
        }
        if let Some(running) = self.running.as_mut().filter(|running| !running.dismissed) {
            if matches!(action, Action::Back | Action::Confirm) {
                running.dismissed = true;
                self.cue(Cue::Back);
            }
            return;
        }
        let before = self.snapshot();
        self.perform(action, window, cx);
        self.react(before, action == Action::Confirm);
    }

    fn perform(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.keyboard.is_some() {
            return self.keyboard_action(action, window, cx);
        }
        if !self.panels.is_empty() {
            return self.panel_action(action, window, cx);
        }
        if self.in_shop() {
            return self.shop_action(action);
        }
        let last = self.order.len().saturating_sub(1);
        match action {
            Action::Left | Action::Right if !self.grid && self.layout().vertical() => {
                self.step_tab(action == Action::Right, false);
            }
            Action::Up if !self.grid && self.layout().vertical() => self.select(self.selected.saturating_sub(1), cx),
            Action::Down if !self.grid && self.layout().vertical() => self.select(self.selected + 1, cx),
            Action::Left | Action::Right | Action::Up | Action::Down
                if !self.grid && self.layout() == Layout::Channels =>
            {
                self.select(channel(self.selected, action, self.order.len()), cx);
            }
            Action::Left => self.select(self.selected.saturating_sub(1), cx),
            Action::Right => self.select(self.selected + 1, cx),
            Action::Down if !self.grid => self.set_grid(true),
            Action::Down => {
                // Da penúltima linha, desce mesmo que a última seja mais curta.
                if self.selected / self.columns < last / self.columns {
                    self.select(self.selected + self.columns, cx);
                }
            }
            Action::Up if self.grid && self.selected < self.columns => self.set_grid(false),
            Action::Up if self.grid => self.select(self.selected - self.columns, cx),
            Action::Up => {}
            Action::Confirm => {
                if self.order.is_empty() && self.query.is_empty() {
                    self.open_menu();
                } else {
                    self.play_selected();
                }
            }
            Action::Back if !self.query.is_empty() || self.searching => {
                self.searching = false;
                self.query.clear();
                self.reorder(None);
            }
            Action::Back if self.grid => self.set_grid(false),
            Action::Back => {}
            Action::Options => self.open_options(),
            Action::Favorite => self.toggle_favorite(),
            Action::Menu => self.open_menu(),
            Action::PreviousTab | Action::NextTab => {
                self.step_tab(action == Action::NextTab, true);
            }
            Action::PreviousLetter | Action::NextLetter => self.jump(action == Action::NextLetter, cx),
        }
    }

    pub fn snapshot(&mut self) -> Snapshot {
        Snapshot {
            panels: self.panels.len(),
            game: self.selected,
            row: self.panels.last_mut().and_then(Panel::selected_mut).map(|row| *row),
            running: self.running.is_some(),
            scene: self.scene,
            shop: self.shop.focus,
            keyboard: self.keyboard,
        }
    }

    /// Som e animação conforme o que mudou.
    pub fn react(&mut self, before: Snapshot, confirmed: bool) {
        let after = self.snapshot();
        if after.panels != before.panels {
            self.panel_scene += 1;
        }
        if after.running && !before.running {
            self.cue(Cue::Launch);
        } else if confirmed {
            self.cue(Cue::Confirm);
        } else if after.panels > before.panels {
            self.cue(Cue::Open);
        } else if after.panels < before.panels {
            self.cue(Cue::Back);
        } else if after != before {
            self.cue(Cue::Move);
        }
    }

    pub fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let control = event.keystroke.modifiers.control;
        self.pad = None;
        self.keyboard = None;
        if self.typed().is_some() {
            let handled = match key {
                "backspace" => {
                    if let Some(text) = self.typed() {
                        text.pop();
                    }
                    self.text_changed();
                    true
                }
                "v" if control => {
                    let pasted = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
                    if let Some(text) = self.typed() {
                        let line = pasted.trim().replace('\n', " ");
                        text.extend(line.chars().filter(|c| !c.is_control()));
                    }
                    self.text_changed();
                    true
                }
                "left" | "right" | "home" | "end" | "delete" => {
                    let step = match key {
                        "left" => Caret::Left,
                        "right" => Caret::Right,
                        "home" => Caret::Start,
                        "end" => Caret::End,
                        _ => Caret::Delete,
                    };
                    self.panels.last_mut().is_some_and(|panel| panel.move_caret(step))
                }
                "enter" if self.panels.is_empty() => {
                    self.leave_field();
                    true
                }
                _ => false,
            };
            let navigates = matches!(key, "enter" | "escape" | "up" | "down" | "f11");
            if handled {
                cx.stop_propagation();
                return cx.notify();
            }
            // O resto é texto e chega por `replace_text_in_range`, já com acentos.
            if !navigates {
                return;
            }
        }
        let action = match key {
            "f11" => {
                window.toggle_fullscreen();
                return cx.stop_propagation();
            }
            "/" | "f" if self.panels.is_empty() && (control || key == "/") => {
                self.start_search();
                cx.stop_propagation();
                return cx.notify();
            }
            "f" if control => return,
            _ => match action_of(key) {
                Some(action) => action,
                None => return,
            },
        };
        self.hide_cursor = true;
        cx.stop_propagation();
        self.act(action, window, cx);
    }

    pub fn dropped(&mut self, paths: &[PathBuf]) {
        if let Some(path) =
            paths.iter().find(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("torrent")))
        {
            return self.dropped_torrent(path.clone());
        }
        match paths.iter().find(|path| manual::is_runnable(path)) {
            Some(path) => self.start_adding(path.clone()),
            None => self.notify_user(t!("Solte um destes arquivos: .{extensions}", extensions = RUNNABLE.join(", ."))),
        }
    }
}

/// Teclas que valem o mesmo que um botão do controle.
pub fn action_of(key: &str) -> Option<Action> {
    Some(match key {
        "left" => Action::Left,
        "right" => Action::Right,
        "up" => Action::Up,
        "down" => Action::Down,
        "enter" | "space" => Action::Confirm,
        "escape" | "backspace" => Action::Back,
        "o" => Action::Options,
        "f" => Action::Favorite,
        "m" | "tab" => Action::Menu,
        "q" => Action::PreviousTab,
        "e" => Action::NextTab,
        "pageup" => Action::PreviousLetter,
        "pagedown" => Action::NextLetter,
        _ => return None,
    })
}
