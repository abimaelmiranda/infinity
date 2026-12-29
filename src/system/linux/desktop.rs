//! Janelas. O app ainda não acha a do jogo: no XWayland, onde o Proton as abre, dá para perguntar ao servidor X11; no
//! Wayland puro, não.
use raw_window_handle::RawWindowHandle;

/// Só diz que a janela existe; ainda não há pedido que precise do número dela.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Handle;

pub fn handle(_window: RawWindowHandle) -> Option<Handle> {
    Some(Handle)
}

/// Janela de qualquer programa. Nenhuma, por enquanto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window {}

impl Window {
    pub fn pid(self) -> Option<u32> {
        match self {}
    }

    pub fn kind(self) -> String {
        match self {}
    }

    pub fn area(self) -> i64 {
        match self {}
    }

    pub fn focus(self) {
        match self {}
    }

    pub fn monitor(self) -> Option<u64> {
        match self {}
    }

    pub fn exists(self) -> bool {
        match self {}
    }

    pub fn close(self) {
        match self {}
    }
}

pub fn front() -> Option<Window> {
    None
}

pub fn visible() -> Vec<Window> {
    Vec::new()
}

pub fn front_monitor() -> Option<u64> {
    None
}

pub fn has_focus(_window: Handle) -> bool {
    false
}

pub fn take_focus(_window: Handle) {}

/// O gerenciador de janelas já põe na frente quem a pessoa acabou de abrir.
pub fn come_forward(_window: Handle) {}

pub fn give_way(_pid: u32) {}

pub fn fill_monitor(_window: Handle) {}

pub fn make_ghost(_window: Handle) {}
