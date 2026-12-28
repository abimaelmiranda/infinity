//! Mouse e teclado de mentira, para o controle usar uma página como se fosse uma pessoa no PC.
//! O sistema entrega tudo à janela da frente: só chame com a nossa na frente.
use super::{desktop::Handle, os};

/// Teclas que o controle aperta em uma página.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Backspace,
    Enter,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
}

pub fn click() {
    os::input::click();
}

/// 120 é um passo da roda; positivo sobe.
pub fn wheel(amount: i32) {
    os::input::wheel(amount);
}

pub fn press(key: Key) {
    os::input::press(key);
}

pub fn write(letter: char) {
    os::input::write(letter);
}

/// Anda com o cursor sem deixá-lo sair da janela.
pub fn move_cursor(window: Handle, dx: i32, dy: i32) {
    os::input::move_cursor(window, dx, dy);
}

/// Põe o cursor no meio da janela, onde dá para achá-lo.
pub fn center_cursor(window: Handle) {
    os::input::center_cursor(window);
}
