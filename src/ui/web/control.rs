//! O que cada botão do controle faz com uma página aberta.
use crate::ui::Launcher;
use gpui::{Context, Window};
use infinity::{
    gamepad::Action,
    system::{
        desktop,
        input::{self, Key},
    },
};

impl Launcher {
    pub(super) fn panel_or_keyboard(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.keyboard.is_some() {
            self.keyboard_action(action, window, cx);
        } else {
            self.web_action(action, window, cx);
        }
    }

    /// Botões do controle na página. O cursor e a rolagem ficam com o [`Pointer`].
    pub fn web_action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.web.open else { return self.close_web() };
        // Sem leitura do analógico, as direções levam o cursor.
        const STEP: i32 = 42;
        let moves = !open.pointer.is_reading();
        let handle = desktop::handle(window).unwrap_or_default();
        match action {
            Action::Menu => self.leave_web(window, cx),
            Action::Back => {
                let stays = if self.pad.is_some() { open.browser.back() } else { open.browser.close_popup() };
                if !stays {
                    self.leave_web(window, cx);
                }
            }
            Action::Options if self.web.way_out().is_some() => self.go_outside(window, cx),
            // Daqui para baixo é o controle; o teclado e o mouse já falam direto com a página.
            _ if self.pad.is_none() => open.browser.focus(),
            // Os cliques e teclas daqui iriam para o programa da frente, seja qual for.
            _ if !desktop::has_focus(handle) => {}
            Action::Confirm => input::click(),
            Action::Favorite => self.open_keyboard(),
            Action::PreviousTab => _ = open.browser.back(),
            Action::NextTab => open.browser.forward(),
            Action::PreviousLetter => input::press(Key::PageUp),
            Action::NextLetter => input::press(Key::PageDown),
            Action::Left if moves => input::move_cursor(handle, -STEP, 0),
            Action::Right if moves => input::move_cursor(handle, STEP, 0),
            Action::Up if moves => input::move_cursor(handle, 0, -STEP),
            Action::Down if moves => input::move_cursor(handle, 0, STEP),
            Action::Left => input::press(Key::Left),
            Action::Right => input::press(Key::Right),
            Action::Up => input::press(Key::Up),
            Action::Down => input::press(Key::Down),
            Action::Options => {}
        }
    }
}
