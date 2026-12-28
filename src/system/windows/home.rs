//! O botão Home pelo XInput, e a Game Bar, que também responde a ele.
use super::{
    library::Library,
    pad::SLOTS,
    registry::{HKEY_CURRENT_USER, registry_number, set_registry_number},
};
use anyhow::Result;
use std::{mem, time::Duration};
use windows_sys::Win32::UI::Input::XboxController::XINPUT_STATE;

const HOME: u16 = 0x0400;
const POLL: Duration = Duration::from_millis(30);
/// Perguntar por um controle desligado é caro; só de vez em quando.
const RECHECK: u32 = 60;

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

/// A versão do `XInputGetState` que inclui o Home. A Microsoft não a documenta: só tem número, 100.
fn state_with_home() -> Option<GetState> {
    let found = Library::open("xinput1_4.dll")?.numbered(100)?;
    Some(unsafe { mem::transmute::<*const std::ffi::c_void, GetState>(found) })
}

/// O que se sabe do Home em um controle.
#[derive(Clone, Copy, Default, PartialEq)]
enum Held {
    /// Desligado, ou ainda não foi visto solto: o mesmo botão liga o controle.
    #[default]
    Unknown,
    Up,
    Down,
}

impl Held {
    /// O estado seguinte e se foi um toque.
    fn next(self, down: Option<bool>) -> (Self, bool) {
        match (self, down) {
            (_, None) => (Held::Unknown, false),
            (_, Some(false)) => (Held::Up, false),
            (Held::Up, Some(true)) => (Held::Down, true),
            (held, Some(true)) => (held, false),
        }
    }
}

pub fn watch(send: impl Fn() -> bool) {
    let Some(get_state) = state_with_home() else { return };
    let mut slots = [Held::default(); SLOTS as usize];
    for turn in 0u32.. {
        for (slot, held) in slots.iter_mut().enumerate() {
            if *held == Held::Unknown && !turn.wrapping_add(slot as u32).is_multiple_of(RECHECK) {
                continue;
            }
            let mut state: XINPUT_STATE = unsafe { mem::zeroed() };
            let connected = unsafe { get_state(slot as u32, &mut state) } == 0;
            let pressed;
            (*held, pressed) = held.next(connected.then_some(state.Gamepad.wButtons & HOME != 0));
            if pressed && !send() {
                return;
            }
        }
        std::thread::sleep(POLL);
    }
}

const GAME_BAR: &str = r"Software\Microsoft\GameBar";
const GAME_BAR_HOME: &str = "UseNexusForGameBarEnabled";

/// Sem o valor gravado, a Game Bar responde ao botão.
pub fn is_shared() -> bool {
    registry_number(HKEY_CURRENT_USER, GAME_BAR, GAME_BAR_HOME) != Some(0)
}

pub fn share(on: bool) -> Result<()> {
    set_registry_number(HKEY_CURRENT_USER, GAME_BAR, GAME_BAR_HOME, on.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ligar_o_controle_nao_conta_como_toque() {
        let (held, pressed) = Held::default().next(Some(true));
        assert!(!pressed);
        let (held, pressed) = held.next(Some(false));
        assert!(!pressed);
        let (held, pressed) = held.next(Some(true));
        assert!(pressed);
        assert!(!held.next(Some(true)).1, "segurar não repete");
        assert!(held.next(None).0 == Held::Unknown);
    }

    #[test]
    fn windows_tem_a_funcao_do_home() {
        assert!(state_with_home().is_some());
    }
}
