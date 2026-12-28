//! Os controles que o sistema lê à parte, por estado: aqui eles viram toques.
use super::{Action, stick};
use crate::system::pad::{Pad, button};

const BUTTONS: [(u32, Action); 9] = [
    (button::SOUTH, Action::Confirm),
    (button::EAST, Action::Back),
    (button::WEST, Action::Options),
    (button::NORTH, Action::Favorite),
    (button::START, Action::Menu),
    (button::LEFT_SHOULDER, Action::PreviousTab),
    (button::RIGHT_SHOULDER, Action::NextTab),
    (button::LEFT_TRIGGER, Action::PreviousLetter),
    (button::RIGHT_TRIGGER, Action::NextLetter),
];
const DIRECTIONS: [(u32, Action); 4] = [
    (button::UP, Action::Up),
    (button::DOWN, Action::Down),
    (button::LEFT, Action::Left),
    (button::RIGHT, Action::Right),
];

/// Os botões da leitura anterior. `None` sem controle.
#[derive(Default)]
pub struct Direct(Option<u32>);

impl Direct {
    pub fn is_connected(&self) -> bool {
        self.0.is_some()
    }

    /// Os toques desde a última leitura e a direção de agora. `held` é a direção que já estava valendo.
    pub fn read(&mut self, pad: Option<Pad>, held: Option<Action>) -> (Vec<Action>, Option<Action>) {
        // O que já estava apertado ao aparecer não é um toque.
        let before = self.0.unwrap_or(u32::MAX);
        self.0 = pad.map(|pad| pad.buttons);
        let Some(pad) = pad else { return (Vec::new(), None) };
        let pressed = pad.buttons & !before;
        let actions = BUTTONS.iter().filter(|(bit, _)| pressed & bit != 0).map(|(_, action)| *action).collect();
        let arrow = DIRECTIONS.iter().find(|(bit, _)| pad.buttons & bit != 0).map(|(_, action)| *action);
        (actions, arrow.or_else(|| stick(pad.left.0, pad.left.1, held)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(buttons: u32) -> Option<Pad> {
        Some(Pad { buttons, ..Pad::default() })
    }

    #[test]
    fn so_o_aperto_conta_como_toque() {
        let mut direct = Direct::default();
        assert_eq!(direct.read(pad(button::SOUTH), None).0, [], "já estava apertado");
        assert_eq!(direct.read(pad(0), None).0, []);
        assert_eq!(direct.read(pad(button::SOUTH | button::START), None).0, [Action::Confirm, Action::Menu]);
        assert_eq!(direct.read(pad(button::SOUTH), None).0, [], "segurar não repete");
        assert!(direct.is_connected());
        assert_eq!(direct.read(None, None), (vec![], None));
        assert!(!direct.is_connected());
    }

    #[test]
    fn direcional_e_analogico_dao_a_direcao() {
        let mut direct = Direct::default();
        assert_eq!(direct.read(pad(button::LEFT), None).1, Some(Action::Left));
        let up = Some(Pad { left: (0.1, 0.9), ..Pad::default() });
        assert_eq!(direct.read(up, None).1, Some(Action::Up));
    }
}
