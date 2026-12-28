//! Controles pelo XInput, que continua respondendo com o foco em outro programa, e os da Sony, que ele não enxerga.
use super::playstation;
use crate::{
    system::pad::{Pad, button},
    t,
};
use std::{
    mem,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::XboxController::{
    BATTERY_DEVTYPE_GAMEPAD, BATTERY_LEVEL_EMPTY, BATTERY_LEVEL_LOW, BATTERY_LEVEL_MEDIUM, BATTERY_TYPE_ALKALINE,
    BATTERY_TYPE_NIMH, XINPUT_BATTERY_INFORMATION, XINPUT_GAMEPAD, XINPUT_STATE, XInputGetBatteryInformation,
    XInputGetState,
};

/// O XInput numera os controles, e só até quatro.
pub(super) const SLOTS: u32 = 4;
/// Perguntar por um controle desligado é caro; só de vez em quando.
const RECHECK: Duration = Duration::from_secs(2);
const TRIGGER: u8 = 100;

#[derive(Default)]
pub struct Pads {
    present: [bool; SLOTS as usize],
    checked: Option<Instant>,
}

impl Pads {
    pub fn read(&mut self) -> Option<Pad> {
        let search = self.checked.is_none_or(|checked| checked.elapsed() > RECHECK);
        if search {
            self.checked = Some(Instant::now());
        }
        let mut found: Option<Pad> = None;
        for (slot, present) in self.present.iter_mut().enumerate() {
            if !*present && !search {
                continue;
            }
            let state = state(slot as u32);
            *present = state.is_some();
            if let Some(pad) = state.map(|state| pad(&state)) {
                found = Some(found.map_or(pad, |other| other.join(pad)));
            }
        }
        found.into_iter().chain(direct()).reduce(Pad::join)
    }
}

/// O Windows nem sempre reconhece os da Sony como controle de jogo; estes vêm do próprio aparelho.
pub fn direct() -> Option<Pad> {
    playstation::states().into_iter().map(|state| state.pad).reduce(Pad::join)
}

fn state(slot: u32) -> Option<XINPUT_GAMEPAD> {
    let mut state: XINPUT_STATE = unsafe { mem::zeroed() };
    (unsafe { XInputGetState(slot, &mut state) } == 0).then_some(state.Gamepad)
}

fn pad(state: &XINPUT_GAMEPAD) -> Pad {
    let axis = |value: i16| (f32::from(value) / 32767.).max(-1.);
    let left = if state.bLeftTrigger > TRIGGER { button::LEFT_TRIGGER } else { 0 };
    let right = if state.bRightTrigger > TRIGGER { button::RIGHT_TRIGGER } else { 0 };
    Pad {
        buttons: u32::from(state.wButtons) | left | right,
        left: (axis(state.sThumbLX), axis(state.sThumbLY)),
        right: (axis(state.sThumbRX), axis(state.sThumbRY)),
    }
}

pub fn battery() -> Option<&'static str> {
    xbox_battery().or_else(|| playstation::battery().map(direct_battery))
}

/// De 0 a 10, nos mesmos nomes do XInput.
fn direct_battery(level: u8) -> &'static str {
    match level {
        0 => t!("quase vazia"),
        1..=2 => t!("baixa"),
        3..=6 => t!("média"),
        _ => t!("cheia"),
    }
}

fn xbox_battery() -> Option<&'static str> {
    (0..SLOTS).find_map(|slot| {
        state(slot)?;
        let mut battery: XINPUT_BATTERY_INFORMATION = unsafe { mem::zeroed() };
        let read = unsafe { XInputGetBatteryInformation(slot, BATTERY_DEVTYPE_GAMEPAD, &mut battery) } == 0;
        if !read || ![BATTERY_TYPE_ALKALINE, BATTERY_TYPE_NIMH].contains(&battery.BatteryType) {
            return None;
        }
        Some(match battery.BatteryLevel {
            BATTERY_LEVEL_EMPTY => t!("quase vazia"),
            BATTERY_LEVEL_LOW => t!("baixa"),
            BATTERY_LEVEL_MEDIUM => t!("média"),
            _ => t!("cheia"),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_botoes_gatilhos_e_eixos() {
        let mut state: XINPUT_GAMEPAD = unsafe { mem::zeroed() };
        (state.wButtons, state.bRightTrigger, state.sThumbLX) = (0x1001, 255, i16::MIN);
        let pad = pad(&state);
        assert_eq!(pad.buttons, button::UP | button::SOUTH | button::RIGHT_TRIGGER);
        assert_eq!((pad.left, pad.right), ((-1., 0.), (0., 0.)));
    }
}
