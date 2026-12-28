//! Controles pelo evdev, que a gilrs já lê.
use crate::{
    system::pad::{Pad, button},
    t,
};
use gilrs::{Axis, Button, Gamepad, Gilrs};
use std::fs;

const BUTTONS: [(Button, u32); 13] = [
    (Button::DPadUp, button::UP),
    (Button::DPadDown, button::DOWN),
    (Button::DPadLeft, button::LEFT),
    (Button::DPadRight, button::RIGHT),
    (Button::Start, button::START),
    (Button::LeftTrigger, button::LEFT_SHOULDER),
    (Button::RightTrigger, button::RIGHT_SHOULDER),
    (Button::South, button::SOUTH),
    (Button::East, button::EAST),
    (Button::West, button::WEST),
    (Button::North, button::NORTH),
    (Button::LeftTrigger2, button::LEFT_TRIGGER),
    (Button::RightTrigger2, button::RIGHT_TRIGGER),
];

/// Abre a leitura no primeiro uso.
#[derive(Default)]
pub struct Pads(Option<Gilrs>);

impl Pads {
    pub fn read(&mut self) -> Option<Pad> {
        if self.0.is_none() {
            self.0 = Gilrs::new().ok();
        }
        let gilrs = self.0.as_mut()?;
        // O estado dos controles só muda enquanto os avisos são lidos.
        while gilrs.next_event().is_some() {}
        gilrs.gamepads().map(|(_, gamepad)| pad(&gamepad)).reduce(Pad::join)
    }
}

/// A gilrs já lê todos por aqui.
pub fn direct() -> Option<Pad> {
    None
}

fn pad(gamepad: &Gamepad) -> Pad {
    let pressed = BUTTONS.iter().filter(|(button, _)| gamepad.is_pressed(*button));
    Pad {
        buttons: pressed.fold(0, |all, (_, bit)| all | bit),
        left: (gamepad.value(Axis::LeftStickX), gamepad.value(Axis::LeftStickY)),
        right: (gamepad.value(Axis::RightStickX), gamepad.value(Axis::RightStickY)),
    }
}

pub fn battery() -> Option<&'static str> {
    fs::read_dir("/sys/class/power_supply").ok()?.flatten().find_map(|supply| {
        // Mouse e fone sem fio também aparecem aqui.
        let name = supply.file_name().to_string_lossy().to_lowercase();
        if !["controller", "gip", "xpad"].iter().any(|kind| name.contains(kind)) {
            return None;
        }
        let read = |file| fs::read_to_string(supply.path().join(file)).ok();
        let level = match read("capacity").and_then(|text| text.trim().parse::<u32>().ok()) {
            Some(level) => level,
            None => match read("capacity_level")?.trim() {
                "Critical" => 5,
                "Low" => 20,
                "Normal" => 55,
                "High" | "Full" => 100,
                _ => return None,
            },
        };
        Some(match level {
            0..=10 => t!("quase vazia"),
            11..=35 => t!("baixa"),
            36..=75 => t!("média"),
            _ => t!("cheia"),
        })
    })
}
