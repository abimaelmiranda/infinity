//! O painel que o botão Home abre por cima do jogo. É uma janela nossa: nada entra no processo do jogo.
mod screen;

use crate::ui::{Launcher, closing::Closing, panels::settings::Look};
use gpui::{
    AnyWindowHandle, Bounds, Context, DisplayId, Render, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, prelude::*,
};
use infinity::{
    gamepad::Action,
    sound::Cue,
    system::{
        desktop::{self, GameWindow},
        pad,
        process::Frozen,
        volume,
    },
    t,
};
use screen::{Screen, insist_on_focus};
use std::time::Duration;

/// O jogo só para depois que o Windows terminou de trocar a janela da frente.
const FREEZE_DELAY: Duration = Duration::from_millis(250);
const VOLUME_STEP: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Resume,
    Volume,
    Freeze,
    /// O contador de desempenho sobre o jogo.
    Counter,
    Library,
    Close,
}

impl Choice {
    pub const LIST: [Choice; 6] =
        [Choice::Resume, Choice::Volume, Choice::Freeze, Choice::Counter, Choice::Library, Choice::Close];
}

pub struct Overlay {
    /// Diferencia este painel de um aberto logo antes.
    epoch: u64,
    /// Chega um instante depois de o painel ser pedido.
    screen: Option<WindowHandle<Screen>>,
    pub game: Option<GameWindow>,
    pub selected: usize,
    pub closing: Closing,
    pub volume: Option<u8>,
    pub battery: Option<&'static str>,
    pub frozen: Option<Frozen>,
}

impl Launcher {
    /// O que o Home faz depende do que está na frente.
    pub fn home_pressed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.settings.home_button {
            return;
        }
        if self.overlay.is_some() {
            return self.resume_game(cx);
        }
        let playing = self.running.as_ref().filter(|running| running.started);
        match (playing, window.is_window_active()) {
            (Some(running), true) => {
                if let Some(game) = GameWindow::find(&running.pids) {
                    game.focus();
                }
            }
            (Some(_), false) => self.open_overlay(cx),
            (None, true) => {}
            (None, false) => window.activate_window(),
        }
    }

    fn open_overlay(&mut self, cx: &mut Context<Self>) {
        // Os cartões do painel mostram o mesmo.
        self.hide_counter(cx);
        let Some(running) = &self.running else { return };
        let game = GameWindow::find(&running.pids);
        self.epoch += 1;
        let epoch = self.epoch;
        self.overlay = Some(Overlay {
            epoch,
            screen: None,
            game,
            selected: 0,
            closing: Closing::since(running.asked_to_close),
            volume: volume::get(),
            battery: pad::battery(),
            frozen: None,
        });
        self.cue(Cue::Open);
        // O do jogo, que pode não ser o da janela na frente.
        let monitor = game.and_then(GameWindow::monitor).or_else(desktop::front_monitor).map(DisplayId::new);
        let display = cx.displays().into_iter().find(|display| Some(display.id()) == monitor);
        let bounds = display.map_or_else(|| Bounds::maximized(None, cx), |display| display.bounds());
        let launcher = cx.entity();
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                display_id: monitor,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                window.activate_window();
                cx.new(|cx| Screen::new(launcher, epoch, window, cx))
            },
        );
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            // Fora de qualquer atualização: mudar o tamanho faz a janela se redesenhar na hora.
            let handle = opened
                .as_ref()
                .ok()
                .and_then(|screen| screen.update(cx, |_, window, _| desktop::handle(window)).ok()?);
            if let Some(handle) = handle {
                desktop::fill_monitor(handle);
            }
            let screen = opened.as_ref().ok().copied();
            _ = this.update(cx, |launcher, cx| match opened {
                Ok(screen) => match launcher.overlay.as_mut().filter(|overlay| overlay.epoch == epoch) {
                    Some(overlay) => overlay.screen = Some(screen),
                    // Fechado enquanto a janela nascia.
                    None => remove(screen, cx),
                },
                Err(error) => {
                    launcher.overlay = None;
                    launcher.notify_user(t!(
                        "Não foi possível abrir o painel do jogo: {problem}",
                        problem = format!("{error:#}")
                    ));
                }
            });
            if let (Some(screen), Some(handle)) = (screen, handle) {
                insist_on_focus(screen, handle, cx).await;
            }
        })
        .detach();
    }

    /// Some com o painel e solta o jogo, sem mexer em quem está na frente.
    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        let Some(overlay) = self.overlay.take() else { return };
        if let Some(screen) = overlay.screen {
            remove(screen, cx);
        }
        cx.notify();
    }

    fn overlay_activated(&mut self, epoch: u64, active: bool, cx: &mut Context<Self>) {
        if self.overlay.as_ref().is_none_or(|overlay| overlay.epoch != epoch) {
            return;
        }
        if !active {
            // Outro programa veio para a frente; um painel por cima dele só atrapalharia.
            return self.close_overlay(cx);
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FREEZE_DELAY).await;
            _ = this.update(cx, |launcher, _| {
                if launcher.overlay.as_ref().is_some_and(|overlay| overlay.epoch == epoch) && launcher.freezes() {
                    launcher.freeze();
                }
            });
        })
        .detach();
    }

    /// Se o jogo aberto deve parar enquanto o painel está na tela. Um jogo pode ler o controle mesmo sem estar na frente,
    /// e só parado ele deixa de responder junto com o painel.
    pub fn freezes(&self) -> bool {
        let Some(running) = &self.running else { return false };
        let game = self.library.get(&running.id);
        game.is_some_and(|game| game.freeze || running.pausable && !game.keep_running)
    }

    fn freeze(&mut self) {
        let Some(overlay) = self.overlay.as_mut().filter(|overlay| overlay.frozen.is_none()) else { return };
        let Some(game) = overlay.game else { return };
        match Frozen::new(game.pid) {
            Ok(frozen) => overlay.frozen = Some(frozen),
            Err(error) => self.notify_user(format!("{error:#}")),
        }
    }

    fn resume_game(&mut self, cx: &mut Context<Self>) {
        self.cue(Cue::Back);
        let Some(overlay) = &mut self.overlay else { return };
        overlay.frozen = None;
        // Antes de o painel sumir, enquanto a janela da frente ainda é nossa.
        if let Some(game) = overlay.game.filter(|game| game.exists()) {
            game.focus();
        }
        self.close_overlay(cx);
    }

    pub fn overlay_action(&mut self, action: Action, cx: &mut Context<Self>) {
        cx.notify();
        let Some(overlay) = &mut self.overlay else { return };
        let count = Choice::LIST.len();
        match action {
            Action::Up | Action::Down => {
                let step = if action == Action::Down { 1 } else { count - 1 };
                overlay.selected = (overlay.selected + step) % count;
                if overlay.closing == Closing::Asked {
                    overlay.closing = Closing::No;
                }
                self.cue(Cue::Move);
            }
            Action::Left | Action::Right if Choice::LIST[overlay.selected] == Choice::Volume => {
                let Some(level) = overlay.volume else { return };
                let level = match action {
                    Action::Right => (level + VOLUME_STEP).min(100),
                    _ => level.saturating_sub(VOLUME_STEP),
                };
                let result = volume::set(level);
                if result.is_ok() {
                    overlay.volume = Some(level);
                }
                self.report(result);
                self.cue(Cue::Move);
            }
            Action::Confirm => {
                let choice = Choice::LIST[overlay.selected];
                self.overlay_confirm(choice, cx);
            }
            Action::Back | Action::Menu => self.resume_game(cx),
            _ => {}
        }
    }

    pub fn overlay_click(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(overlay) = &mut self.overlay {
            overlay.selected = index;
            self.overlay_action(Action::Confirm, cx);
        }
    }

    fn overlay_confirm(&mut self, choice: Choice, cx: &mut Context<Self>) {
        match choice {
            Choice::Resume => self.resume_game(cx),
            Choice::Volume => {}
            Choice::Freeze => {
                self.cue(Cue::Confirm);
                let freeze = !self.freezes();
                let id = self.running.as_ref().map(|running| running.id.clone()).unwrap_or_default();
                if let Some(game) = self.library.get_mut(&id) {
                    (game.freeze, game.keep_running) = (freeze, !freeze);
                    self.dirty = true;
                }
                if freeze {
                    self.freeze();
                } else if let Some(overlay) = &mut self.overlay {
                    overlay.frozen = None;
                }
            }
            Choice::Counter => {
                self.cue(Cue::Confirm);
                self.cycle(Look::Counter);
                self.enter_late();
            }
            Choice::Library => {
                self.cue(Cue::Confirm);
                if let Some(running) = &mut self.running {
                    running.dismissed = true;
                }
                activate(self.window, cx);
                self.close_overlay(cx);
            }
            Choice::Close => self.close_game(),
        }
    }
}

/// As janelas só podem ser mudadas fora da atualização que está em andamento nelas.
pub fn activate(window: AnyWindowHandle, cx: &mut Context<Launcher>) {
    cx.defer(move |cx| _ = window.update(cx, |_, window, _| window.activate_window()));
}

pub fn remove<V: Render>(screen: WindowHandle<V>, cx: &mut Context<Launcher>) {
    cx.defer(move |cx| _ = screen.update(cx, |_, window, _| window.remove_window()));
}
