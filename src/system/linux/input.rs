//! Mouse e teclado de mentira só servem para as páginas da web, que ainda faltam: veja `browser`.
use crate::system::{desktop::Handle, input::Key};

pub fn click() {}

pub fn wheel(_amount: i32) {}

pub fn press(_key: Key) {}

pub fn write(_letter: char) {}

pub fn move_cursor(_window: Handle, _dx: i32, _dy: i32) {}

pub fn center_cursor(_window: Handle) {}
