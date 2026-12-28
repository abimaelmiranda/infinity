//! O controle lido direto do sistema, inclusive com outro programa na frente: o botão Home durante um jogo e
//! os analógicos dentro de uma página da web. A navegação comum do app fica em `gamepad`.
use super::os;
use anyhow::Result;

pub mod button {
    //! Um bit por botão. A numeração é a do XInput, com os gatilhos acima dela.
    pub const UP: u32 = 0x0001;
    pub const DOWN: u32 = 0x0002;
    pub const LEFT: u32 = 0x0004;
    pub const RIGHT: u32 = 0x0008;
    pub const START: u32 = 0x0010;
    pub const LEFT_SHOULDER: u32 = 0x0100;
    pub const RIGHT_SHOULDER: u32 = 0x0200;
    /// Os quatro da direita, pelo lugar: A no Xbox é X no PlayStation.
    pub const SOUTH: u32 = 0x1000;
    pub const EAST: u32 = 0x2000;
    pub const WEST: u32 = 0x4000;
    pub const NORTH: u32 = 0x8000;
    pub const LEFT_TRIGGER: u32 = 1 << 16;
    pub const RIGHT_TRIGGER: u32 = 1 << 17;
}

/// Um instante do controle. Os analógicos vão de -1 a 1, com o positivo para a direita e para cima.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: u32,
    pub left: (f32, f32),
    pub right: (f32, f32),
}

impl Pad {
    /// Junta dois controles em um, ficando com o eixo que está mais longe do centro.
    pub(super) fn join(self, other: Self) -> Self {
        let far = |a: f32, b: f32| if a.abs() >= b.abs() { a } else { b };
        let stick = |a: (f32, f32), b: (f32, f32)| (far(a.0, b.0), far(a.1, b.1));
        Self {
            buttons: self.buttons | other.buttons,
            left: stick(self.left, other.left),
            right: stick(self.right, other.right),
        }
    }
}

/// Leitura dos controles ligados, para chamar muitas vezes por segundo.
#[derive(Default)]
pub struct Pads(os::pad::Pads);

impl Pads {
    /// Todos juntos, porque a Steam pode apresentar o mesmo controle duas vezes. `None` sem nenhum ligado.
    pub fn read(&mut self) -> Option<Pad> {
        self.0.read()
    }
}

/// Os controles que a leitura comum, da gilrs, pode não entender neste sistema. `None` sem nenhum ligado.
pub fn direct() -> Option<Pad> {
    os::pad::direct()
}

/// Bloqueia para sempre, avisando cada toque no Home, com qualquer programa na frente.
/// `send` devolve `false` quando a interface fechou.
pub fn watch_home(send: impl Fn() -> bool) {
    os::home::watch(send);
}

/// Carga do primeiro controle sem fio. `None` com cabo ou quando ele não informa.
pub fn battery() -> Option<&'static str> {
    os::pad::battery()
}

/// O painel do próprio sistema (a Game Bar, no Windows) também abre com o Home. `false` onde não há um.
pub fn is_home_shared() -> bool {
    os::home::is_shared()
}

/// Deixa ou não o painel do sistema responder ao Home. É preferência da pessoa: não pede administrador.
pub fn share_home(on: bool) -> Result<()> {
    os::home::share(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junta_o_mesmo_controle_visto_duas_vezes() {
        let moved = Pad { left: (-0.9, 0.), ..Pad::default() };
        let pressed = Pad { left: (0.04, 0.), buttons: button::UP, ..Pad::default() };
        assert_eq!(moved.join(pressed), Pad { left: (-0.9, 0.), buttons: button::UP, ..Pad::default() });
    }
}
