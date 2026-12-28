//! O controle como mouse, enquanto há uma página aberta: o analógico esquerdo move o cursor e o direito rola.
//!
//! Lê direto do sistema, porque a leitura comum para quando o foco vai para a página, que é de outro processo.
use crate::{
    gamepad::{Action, FIRST_REPEAT, REPEAT, stick},
    system::{
        desktop::{self, Handle},
        input,
        pad::{Pads, button},
    },
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const FRAME: Duration = Duration::from_millis(8);
const DEAD_ZONE: f32 = 0.18;
/// Pixels por segundo com o analógico no fim.
const SPEED: f32 = 1500.;
/// Unidades da roda por segundo.
const WHEEL: f32 = 2200.;

const BUTTONS: [(u32, Action); 13] = [
    (button::UP, Action::Up),
    (button::DOWN, Action::Down),
    (button::LEFT, Action::Left),
    (button::RIGHT, Action::Right),
    (button::START, Action::Menu),
    (button::LEFT_SHOULDER, Action::PreviousTab),
    (button::RIGHT_SHOULDER, Action::NextTab),
    (button::SOUTH, Action::Confirm),
    (button::EAST, Action::Back),
    (button::WEST, Action::Options),
    (button::NORTH, Action::Favorite),
    (button::LEFT_TRIGGER, Action::PreviousLetter),
    (button::RIGHT_TRIGGER, Action::NextLetter),
];

/// De quem é o controle agora.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum Mode {
    /// Das nossas telas; aqui ninguém lê.
    Idle,
    Page,
    /// Do teclado virtual: o analógico anda pelas teclas.
    Typing,
}

struct Shared {
    mode: AtomicU8,
    connected: AtomicBool,
    stop: AtomicBool,
}

/// A leitura termina quando ele é solto.
pub struct Pointer(Arc<Shared>);

impl Pointer {
    /// `send` recebe os botões; o cursor e a rolagem já saem prontos daqui.
    pub fn start(window: Handle, send: impl Fn(Action) + Send + 'static) -> Self {
        let shared = Arc::new(Shared {
            mode: AtomicU8::new(Mode::Idle as u8),
            connected: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let reader = shared.clone();
        thread::spawn(move || run(window, &reader, send));
        Self(shared)
    }

    pub fn set(&self, mode: Mode) {
        self.0.mode.store(mode as u8, Ordering::Relaxed);
    }

    /// Há um controle lido por aqui; o que a leitura comum mandar dele é repetido.
    pub fn is_reading(&self) -> bool {
        self.0.connected.load(Ordering::Relaxed) && self.0.mode.load(Ordering::Relaxed) != Mode::Idle as u8
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

fn run(window: Handle, shared: &Shared, send: impl Fn(Action)) {
    let mut pads = Pads::default();
    // Só vale um botão visto solto antes: o que abriu a página ainda pode estar apertado.
    let mut held = u32::MAX;
    let mut repeating: Option<(Action, Instant)> = None;
    let (mut x, mut y, mut turn) = (0., 0., 0.);
    let mut last = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) {
        thread::sleep(FRAME);
        let elapsed = last.elapsed().as_secs_f32().min(0.05);
        last = Instant::now();
        let pad = pads.read();
        shared.connected.store(pad.is_some(), Ordering::Relaxed);
        let mode = shared.mode.load(Ordering::Relaxed);
        let Some(pad) = pad.filter(|_| mode != Mode::Idle as u8 && desktop::has_focus(window)) else {
            (held, repeating) = (u32::MAX, None);
            continue;
        };
        let typing = mode == Mode::Typing as u8;
        let (left, right) = (pad.left, pad.right);

        let down = pad.buttons;
        for (action, _) in actions(down & !held).filter(|(_, direction)| !direction) {
            send(action);
        }
        held = down;

        let before = repeating.map(|(action, _)| action);
        let direction = actions(down).find(|(_, direction)| *direction).map(|(action, _)| action);
        let direction = direction.or_else(|| stick(left.0, left.1, before).filter(|_| typing));
        match (direction, repeating) {
            (None, _) => repeating = None,
            (Some(action), Some((same, next))) if same == action => {
                if Instant::now() >= next {
                    send(action);
                    repeating = Some((action, Instant::now() + REPEAT));
                }
            }
            (Some(action), _) => {
                send(action);
                repeating = Some((action, Instant::now() + FIRST_REPEAT));
            }
        }

        if !typing {
            let (dx, dy) = curve(left.0, left.1);
            // O resto da divisão fica para o próximo quadro; sem isso, devagar não anda.
            (x, y) = (x + dx * SPEED * elapsed, y - dy * SPEED * elapsed);
            if x.abs() >= 1. || y.abs() >= 1. {
                input::move_cursor(window, x as i32, y as i32);
                (x, y) = (x.fract(), y.fract());
            }
        }
        turn += curve(right.0, right.1).1 * WHEEL * elapsed;
        if turn.abs() >= 20. {
            input::wheel(turn as i32);
            turn = turn.fract();
        }
    }
}

/// As ações desses botões, e se cada uma é uma direção.
fn actions(down: u32) -> impl Iterator<Item = (Action, bool)> {
    let direction = |action| matches!(action, Action::Up | Action::Down | Action::Left | Action::Right);
    BUTTONS.into_iter().filter(move |(bit, _)| down & bit != 0).map(move |(_, action)| (action, direction(action)))
}

/// Devagar perto do centro, para acertar alvos pequenos, e rápido no fim.
fn curve(x: f32, y: f32) -> (f32, f32) {
    let reach = x.hypot(y);
    if reach < DEAD_ZONE {
        return (0., 0.);
    }
    let strength = ((reach.min(1.) - DEAD_ZONE) / (1. - DEAD_ZONE)).powi(2);
    (x / reach * strength, y / reach * strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_acelera_do_centro_para_fora() {
        assert_eq!(curve(0.1, 0.1), (0., 0.));
        let (slow, fast) = (curve(0.5, 0.).0, curve(1., 0.).0);
        assert!(slow > 0. && slow < 0.25 && (fast - 1.).abs() < 0.001);
        let (x, y) = curve(1., 1.);
        assert!(x.hypot(y) <= 1.001, "na diagonal não corre mais");
    }

    #[test]
    fn botoes_viram_acoes() {
        let found: Vec<_> = actions(button::UP | button::SOUTH | button::RIGHT_TRIGGER).collect();
        assert_eq!(found, [(Action::Up, true), (Action::Confirm, false), (Action::NextLetter, false)]);
    }
}
