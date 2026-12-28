//! Junta vários controles em uma navegação só: repete a direção segurada e ignora o eco.
//!
//! A Steam e o DS4Windows apresentam o controle da Sony também como Xbox, e aí cada toque chega por dois caminhos.
use super::{Action, FIRST_REPEAT, REPEAT};
use std::{
    collections::HashMap,
    hash::Hash,
    time::{Duration, Instant},
};

/// O mesmo toque visto por outro controle chega antes disto.
const ECHO: Duration = Duration::from_millis(100);

pub struct Navigator<Id> {
    /// A direção de cada controle, com o eco também.
    directions: HashMap<Id, Action>,
    /// Quem segura a direção: o ruído de um segundo controle parado não solta a do primeiro.
    held: Option<(Id, Action)>,
    next_repeat: Option<Instant>,
    /// O último toque de cada ação.
    pressed: HashMap<Action, (Id, Instant)>,
}

impl<Id: Copy + Eq + Hash> Navigator<Id> {
    pub fn new() -> Self {
        Self { directions: HashMap::new(), held: None, next_repeat: None, pressed: HashMap::new() }
    }

    /// `false` quando o toque é o eco do de outro controle.
    pub fn press(&mut self, id: Id, action: Action, now: Instant) -> bool {
        let is_echo =
            self.pressed.get(&action).is_some_and(|(other, at)| *other != id && now.duration_since(*at) < ECHO);
        if !is_echo {
            self.pressed.insert(action, (id, now));
        }
        !is_echo
    }

    /// A direção que este controle aponta agora.
    pub fn direction(&self, id: Id) -> Option<Action> {
        self.directions.get(&id).copied()
    }

    /// Muda a direção de um controle. Devolve a ação, se há uma nova.
    pub fn steer(&mut self, id: Id, direction: Option<Action>, now: Instant) -> Option<Action> {
        if direction == self.direction(id) {
            return None;
        }
        match direction {
            Some(action) => self.directions.insert(id, action),
            None => self.directions.remove(&id),
        };
        if self.held.is_some_and(|(owner, _)| owner == id) {
            self.held = None;
        }
        let action = direction.filter(|action| self.press(id, *action, now))?;
        self.held = Some((id, action));
        self.next_repeat = Some(now + FIRST_REPEAT);
        Some(action)
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// A ação segurada, quando está na hora de repetir.
    pub fn repeat(&mut self, now: Instant) -> Option<Action> {
        let (_, action) = self.held?;
        if self.next_repeat.is_some_and(|next| now < next) {
            return None;
        }
        self.next_repeat = Some(now + REPEAT);
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: u8 = 0;
    const COPY: u8 = 1;

    #[test]
    fn o_mesmo_toque_por_dois_caminhos_conta_um() {
        let (mut pads, start) = (Navigator::new(), Instant::now());
        let at = |millis| start + Duration::from_millis(millis);
        assert!(pads.press(REAL, Action::Confirm, at(0)));
        assert!(!pads.press(COPY, Action::Confirm, at(8)));
        assert!(pads.press(REAL, Action::Confirm, at(60)), "dois toques rápidos no mesmo controle valem");
        assert!(pads.press(COPY, Action::Back, at(62)));
        assert!(pads.press(COPY, Action::Confirm, at(500)));
    }

    #[test]
    fn a_copia_nao_repete_nem_solta_a_direcao() {
        let (mut pads, start) = (Navigator::new(), Instant::now());
        let at = |millis| start + Duration::from_millis(millis);
        assert_eq!(pads.steer(REAL, Some(Action::Right), at(0)), Some(Action::Right));
        assert_eq!(pads.steer(COPY, Some(Action::Right), at(8)), None);
        assert_eq!(pads.repeat(at(100)), None);
        assert_eq!(pads.repeat(at(360)), Some(Action::Right));
        assert_eq!(pads.repeat(at(370)), None);
        assert_eq!(pads.steer(REAL, None, at(400)), None);
        assert!(!pads.is_held());
        assert_eq!(pads.steer(COPY, Some(Action::Right), at(404)), None, "a cópia ainda não soltou");
        assert_eq!(pads.steer(COPY, None, at(408)), None);
    }

    #[test]
    fn um_controle_parado_nao_solta_a_direcao_do_outro() {
        let (mut pads, start) = (Navigator::new(), Instant::now());
        pads.steer(REAL, Some(Action::Down), start);
        assert_eq!(pads.steer(COPY, None, start), None);
        assert!(pads.is_held());
    }
}
