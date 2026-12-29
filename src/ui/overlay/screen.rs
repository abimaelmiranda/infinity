//! A janela do painel: desenha o que o `Launcher` manda, ouve o teclado e garante a frente.
use crate::ui::{Launcher, input::action_of};
use gpui::{
    AsyncApp, Context, Entity, FocusHandle, KeyDownEvent, Render, Subscription, WeakEntity, Window, WindowHandle, div,
    prelude::*,
};
use infinity::system::desktop;
use std::time::Duration;

/// O Windows às vezes recusa a troca de janela na primeira vez; o painel insiste um pouco.
const FOCUS_TRIES: usize = 5;
const FOCUS_WAIT: Duration = Duration::from_millis(100);

/// Raiz da janela do painel. O estado fica no `Launcher`; aqui só se desenha e se ouve o teclado.
pub struct Screen {
    launcher: WeakEntity<Launcher>,
    epoch: u64,
    focus: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl Screen {
    pub fn new(launcher: Entity<Launcher>, epoch: u64, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let subscriptions = [
            cx.observe(&launcher, |_, _, cx| cx.notify()),
            cx.observe_window_activation(window, |screen, window, cx| {
                let (active, epoch) = (window.is_window_active(), screen.epoch);
                _ = screen.launcher.update(cx, |launcher, cx| launcher.overlay_activated(epoch, active, cx));
            }),
            // Sem a janela principal não há estado para mostrar.
            cx.observe_release_in(&launcher, window, |_, _, window, _| window.remove_window()),
        ];
        // Alt+F4 fecha o painel, não o jogo nem o app.
        let owner = launcher.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            _ = owner.update(cx, |launcher, cx| launcher.resume_game(cx));
            false
        });
        Self { launcher: launcher.downgrade(), epoch, focus, _subscriptions: subscriptions }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = action_of(&event.keystroke.key) else { return };
        cx.stop_propagation();
        _ = self.launcher.update(cx, |launcher, cx| {
            launcher.pad = None;
            launcher.overlay_action(action, cx);
        });
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.launcher.update(cx, |launcher, cx| launcher.overlay_view(window, cx)).ok().flatten();
        div().size_full().track_focus(&self.focus).on_key_down(cx.listener(Self::key)).children(content)
    }
}

/// Sem a frente, o painel aparece, mas o teclado e o controle continuam com o jogo.
pub async fn insist_on_focus(screen: WindowHandle<Screen>, handle: desktop::Handle, cx: &mut AsyncApp) {
    for _ in 0..FOCUS_TRIES {
        cx.background_executor().timer(FOCUS_WAIT).await;
        if desktop::has_focus(handle) || screen.update(cx, |_, window, _| window.activate_window()).is_err() {
            return;
        }
    }
}
