//! Controle → ações de navegação, com repetição ao segurar a direção.
mod direct;
mod navigator;

use crate::system::pad;
use direct::Direct;
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use navigator::Navigator;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Options,
    Favorite,
    Menu,
    PreviousTab,
    NextTab,
    PreviousLetter,
    NextLetter,
}

/// Família do controle, para mostrar os botões que estão mesmo na mão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Xbox,
    PlayStation,
}

impl Model {
    /// Quem não é da Sony quase sempre segue o desenho do Xbox.
    fn of(vendor: Option<u16>) -> Self {
        const SONY: u16 = 0x054c;
        if vendor == Some(SONY) { Model::PlayStation } else { Model::Xbox }
    }
}

const PRESS: f32 = 0.5;
const RELEASE: f32 = 0.35;
pub(crate) const FIRST_REPEAT: Duration = Duration::from_millis(350);
pub(crate) const REPEAT: Duration = Duration::from_millis(95);
/// Os controles que já estavam ligados aparecem logo depois de abrir a leitura.
const STARTUP: Duration = Duration::from_secs(1);
const SETTLE: Duration = Duration::from_secs(1);

/// Quando reabrir a leitura dos controles.
///
/// No instante em que um controle conecta, o Windows ainda pode apresentá-lo como genérico, e a gilrs
/// fica presa a essa primeira resposta: o analógico funciona, mas o direcional vira botão desconhecido.
struct Reopening {
    opened: Instant,
    due: Option<Instant>,
}

impl Reopening {
    fn new(opened: Instant) -> Self {
        Self { opened, due: None }
    }

    fn connected(&mut self, now: Instant) {
        // Os que já estavam ligados chegam certos; reabrir por eles não teria fim.
        if now - self.opened > STARTUP {
            self.due = Some(now + SETTLE);
        }
    }

    fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| now >= due)
    }
}

/// De onde vem um toque.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Pad {
    Common(GamepadId),
    /// Os que o sistema lê à parte, todos juntos.
    Direct,
}

/// Bloqueia para sempre. `send` devolve `false` quando a interface fechou.
pub fn run(send: impl Fn(Action, Model) -> bool) {
    let Ok(mut gilrs) = Gilrs::new() else { return };
    let mut reopening = Reopening::new(Instant::now());
    let mut model = Model::Xbox;
    let mut navigator = Navigator::new();
    let mut direct = Direct::default();
    loop {
        if reopening.is_due(Instant::now()) {
            if let Ok(fresh) = Gilrs::new() {
                gilrs = fresh;
            }
            reopening = Reopening::new(Instant::now());
            navigator = Navigator::new();
        }
        let is_watching = navigator.is_held() || direct.is_connected();
        let event = gilrs.next_event_blocking(Some(Duration::from_millis(if is_watching { 16 } else { 250 })));
        let mut actions = Vec::new();

        let (pressed, steered) = direct.read(pad::direct(), navigator.direction(Pad::Direct));
        let now = Instant::now();
        actions.extend(pressed.into_iter().filter(|action| navigator.press(Pad::Direct, *action, now)));
        actions.extend(navigator.steer(Pad::Direct, steered, now));
        if !actions.is_empty() {
            model = Model::PlayStation;
        }

        if let Some(event) = event {
            if event.event == EventType::Connected {
                reopening.connected(now);
            }
            let gamepad = gilrs.gamepad(event.id);
            let family = Model::of(gamepad.vendor_id());
            // Este já foi lido acima.
            if family != Model::PlayStation || !direct.is_connected() {
                let id = Pad::Common(event.id);
                let before = actions.len();
                if let EventType::ButtonPressed(button, _) = event.event {
                    actions.extend(button_action(button).filter(|action| navigator.press(id, *action, now)));
                }
                let direction = match event.event {
                    EventType::Disconnected => None,
                    _ => direction(&gamepad, navigator.direction(id)),
                };
                actions.extend(navigator.steer(id, direction, now));
                if actions.len() > before {
                    model = family;
                }
            }
        }
        actions.extend(navigator.repeat(now));
        if actions.into_iter().any(|action| !send(action, model)) {
            return;
        }
    }
}

fn button_action(button: Button) -> Option<Action> {
    Some(match button {
        Button::South => Action::Confirm,
        Button::East => Action::Back,
        Button::West => Action::Options,
        Button::North => Action::Favorite,
        Button::Start => Action::Menu,
        Button::LeftTrigger => Action::PreviousTab,
        Button::RightTrigger => Action::NextTab,
        Button::LeftTrigger2 => Action::PreviousLetter,
        Button::RightTrigger2 => Action::NextLetter,
        _ => return None,
    })
}

fn direction(pad: &gilrs::Gamepad, held: Option<Action>) -> Option<Action> {
    let dpad = [
        (Button::DPadUp, Action::Up),
        (Button::DPadDown, Action::Down),
        (Button::DPadLeft, Action::Left),
        (Button::DPadRight, Action::Right),
    ];
    dpad.into_iter()
        .find(|(button, _)| pad.is_pressed(*button))
        .map(|(_, action)| action)
        .or_else(|| stick(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY), held))
}

/// Histerese: soltar exige voltar mais ao centro do que o necessário para acionar.
pub(crate) fn stick(x: f32, y: f32, held: Option<Action>) -> Option<Action> {
    let limit = if held.is_some() { RELEASE } else { PRESS };
    if x.abs().max(y.abs()) < limit {
        return None;
    }
    Some(match (x.abs() > y.abs(), x > 0., y > 0.) {
        (true, true, _) => Action::Right,
        (true, false, _) => Action::Left,
        (false, _, true) => Action::Up,
        (false, _, false) => Action::Down,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reabre_so_para_quem_conecta_depois() {
        let start = Instant::now();
        let mut reopening = Reopening::new(start);
        reopening.connected(start + STARTUP / 2);
        assert!(!reopening.is_due(start + STARTUP * 10));
        let plugged = start + STARTUP * 5;
        reopening.connected(plugged);
        assert!(!reopening.is_due(plugged));
        assert!(reopening.is_due(plugged + SETTLE));
    }

    #[test]
    fn familia_pelo_fabricante() {
        assert_eq!(Model::of(Some(0x054c)), Model::PlayStation);
        assert_eq!(Model::of(Some(0x045e)), Model::Xbox);
        assert_eq!(Model::of(None), Model::Xbox);
    }

    #[test]
    fn analogico_com_histerese() {
        assert_eq!(stick(0.4, 0., None), None);
        assert_eq!(stick(0.6, 0.1, None), Some(Action::Right));
        assert_eq!(stick(0.4, 0., Some(Action::Right)), Some(Action::Right));
        assert_eq!(stick(0.2, 0., Some(Action::Right)), None);
        assert_eq!(stick(0., 0.9, None), Some(Action::Up));
    }
}
