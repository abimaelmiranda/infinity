//! Os controles de PlayStation, que o XInput não enxerga: DualSense, DualShock 4 e os compatíveis.
//!
//! Quem os entende é a SDL, a mesma biblioteca que a Steam e muitos jogos usam. Ela só escuta: nenhum efeito vai para o
//! controle, que continua com o jogo. A leitura começa no primeiro uso e vale para o app todo.
mod battery;

use crate::system::pad::{Pad, button};
use sdl3_sys::everything::*;
use std::{
    collections::{HashMap, hash_map::Entry},
    ffi::CStr,
    sync::{LazyLock, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_millis(8);
/// Sem nenhum controle, basta notar quando um chega.
const IDLE: Duration = Duration::from_millis(250);
const TRIGGER: i16 = i16::MAX / 5 * 2;

const BUTTONS: [(SDL_GamepadButton, u32); 11] = [
    (SDL_GAMEPAD_BUTTON_DPAD_UP, button::UP),
    (SDL_GAMEPAD_BUTTON_DPAD_DOWN, button::DOWN),
    (SDL_GAMEPAD_BUTTON_DPAD_LEFT, button::LEFT),
    (SDL_GAMEPAD_BUTTON_DPAD_RIGHT, button::RIGHT),
    (SDL_GAMEPAD_BUTTON_START, button::START),
    (SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, button::LEFT_SHOULDER),
    (SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER, button::RIGHT_SHOULDER),
    (SDL_GAMEPAD_BUTTON_SOUTH, button::SOUTH),
    (SDL_GAMEPAD_BUTTON_EAST, button::EAST),
    (SDL_GAMEPAD_BUTTON_WEST, button::WEST),
    (SDL_GAMEPAD_BUTTON_NORTH, button::NORTH),
];

/// Um instante de um controle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub pad: Pad,
    pub home: bool,
}

#[derive(Default)]
struct Reading {
    states: Vec<State>,
    battery: Option<u8>,
}

static READING: LazyLock<Mutex<Reading>> = LazyLock::new(|| {
    thread::spawn(|| {
        if start() {
            follow();
        }
    });
    Mutex::default()
});

/// O último instante de cada controle ligado.
pub fn states() -> Vec<State> {
    READING.lock().unwrap_or_else(PoisonError::into_inner).states.clone()
}

/// Carga de um controle por Bluetooth, de 0 a 10. `None` com cabo ou quando ele não informa.
pub fn battery() -> Option<u8> {
    READING.lock().unwrap_or_else(PoisonError::into_inner).battery
}

/// Liga só a leitura dos controles de PlayStation: os outros já têm quem os leia.
fn start() -> bool {
    const OFF: &CStr = c"0";
    const ON: &CStr = c"1";
    let hints = [
        (SDL_HINT_XINPUT_ENABLED, OFF),
        (SDL_HINT_JOYSTICK_RAWINPUT, OFF),
        (SDL_HINT_JOYSTICK_WGI, OFF),
        (SDL_HINT_JOYSTICK_GAMEINPUT, OFF),
        (SDL_HINT_JOYSTICK_DIRECTINPUT, OFF),
        (SDL_HINT_JOYSTICK_HIDAPI, OFF),
        (SDL_HINT_JOYSTICK_HIDAPI_PS4, ON),
        (SDL_HINT_JOYSTICK_HIDAPI_PS5, ON),
        // Ligado, a SDL mudaria a luz do controle e o formato em que ele fala com o jogo.
        (SDL_HINT_JOYSTICK_ENHANCED_REPORTS, OFF),
        (SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, ON),
        // O relógio do Windows fica como está; acelerá-lo gastaria energia à toa.
        (SDL_HINT_TIMER_RESOLUTION, OFF),
    ];
    for (name, value) in hints {
        unsafe { SDL_SetHint(name, value.as_ptr()) };
    }
    unsafe { SDL_Init(SDL_INIT_GAMEPAD) }
}

/// Lê para sempre. A SDL pede que seja na mesma thread que a ligou.
fn follow() {
    let mut open = HashMap::new();
    let mut battery = None;
    let mut asked: Option<Instant> = None;
    loop {
        refresh(&mut open);
        if open.is_empty() {
            (battery, asked) = (None, None);
        } else if asked.is_none_or(|asked| asked.elapsed() > battery::RECHECK) {
            (battery, asked) = (battery::read(), Some(Instant::now()));
        }
        let states = open.values().map(|pad| state(*pad)).collect();
        *READING.lock().unwrap_or_else(PoisonError::into_inner) = Reading { states, battery };
        thread::sleep(if open.is_empty() { IDLE } else { POLL });
    }
}

/// Abre os que chegaram e solta os que saíram.
fn refresh(open: &mut HashMap<SDL_JoystickID, *mut SDL_Gamepad>) {
    unsafe { SDL_UpdateGamepads() };
    open.retain(|_, pad| {
        let connected = unsafe { SDL_GamepadConnected(*pad) };
        if !connected {
            unsafe { SDL_CloseGamepad(*pad) };
        }
        connected
    });
    let mut count = 0;
    let list = unsafe { SDL_GetGamepads(&mut count) };
    if list.is_null() {
        return;
    }
    for index in 0..count as usize {
        let id = unsafe { *list.add(index) };
        if let Entry::Vacant(place) = open.entry(id) {
            let pad = unsafe { SDL_OpenGamepad(id) };
            if !pad.is_null() {
                place.insert(pad);
            }
        }
    }
    unsafe { SDL_free(list.cast()) };
}

fn state(pad: *mut SDL_Gamepad) -> State {
    let axis = |axis| unsafe { SDL_GetGamepadAxis(pad, axis) };
    let stick = |value: i16| (f32::from(value) / 32767.).max(-1.);
    let is_down = |button| unsafe { SDL_GetGamepadButton(pad, button) };
    let triggers = [
        (SDL_GAMEPAD_AXIS_LEFT_TRIGGER, button::LEFT_TRIGGER),
        (SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, button::RIGHT_TRIGGER),
    ];
    let pressed = BUTTONS.iter().filter(|(button, _)| is_down(*button)).map(|(_, bit)| bit);
    let pulled = triggers.iter().filter(|(trigger, _)| axis(*trigger) > TRIGGER).map(|(_, bit)| bit);
    State {
        pad: Pad {
            buttons: pressed.chain(pulled).fold(0, |all, bit| all | bit),
            // Na SDL, para baixo é positivo.
            left: (stick(axis(SDL_GAMEPAD_AXIS_LEFTX)), -stick(axis(SDL_GAMEPAD_AXIS_LEFTY))),
            right: (stick(axis(SDL_GAMEPAD_AXIS_RIGHTX)), -stick(axis(SDL_GAMEPAD_AXIS_RIGHTY))),
        },
        home: is_down(SDL_GAMEPAD_BUTTON_GUIDE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um DualSense de mentira, dentro da própria SDL: nada aparece no Windows.
    #[test]
    fn le_um_controle_simulado_do_inicio_ao_fim() {
        assert!(start());
        let mut open = HashMap::new();
        refresh(&mut open);
        let desc = SDL_VirtualJoystickDesc {
            r#type: SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16,
            vendor_id: 0x054c,
            product_id: 0x0ce6,
            naxes: SDL_GAMEPAD_AXIS_COUNT.0 as u16,
            nbuttons: SDL_GAMEPAD_BUTTON_COUNT.0 as u16,
            ..SDL_VirtualJoystickDesc::new()
        };
        let id = unsafe { SDL_AttachVirtualJoystick(&desc) };
        refresh(&mut open);
        let pad = *open.get(&id).expect("a SDL mostra o controle simulado");
        let joystick = unsafe { SDL_GetGamepadJoystick(pad) };
        let press = |button: SDL_GamepadButton, down| unsafe { SDL_SetJoystickVirtualButton(joystick, button.0, down) };
        let push = |axis: SDL_GamepadAxis, value| unsafe { SDL_SetJoystickVirtualAxis(joystick, axis.0, value) };

        for trigger in [SDL_GAMEPAD_AXIS_LEFT_TRIGGER, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER] {
            push(trigger, i16::MIN);
        }
        unsafe { SDL_UpdateGamepads() };
        assert_eq!(state(pad), State { pad: Pad::default(), home: false }, "parado");

        for (button, bit) in BUTTONS {
            press(button, true);
            unsafe { SDL_UpdateGamepads() };
            assert_eq!(state(pad).pad.buttons, bit);
            press(button, false);
        }
        press(SDL_GAMEPAD_BUTTON_GUIDE, true);
        push(SDL_GAMEPAD_AXIS_LEFTX, i16::MAX);
        push(SDL_GAMEPAD_AXIS_LEFTY, i16::MIN);
        push(SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, i16::MAX);
        unsafe { SDL_UpdateGamepads() };
        let now = state(pad);
        assert!(now.home);
        assert_eq!((now.pad.left, now.pad.buttons), ((1., 1.), button::RIGHT_TRIGGER), "para cima é positivo");

        assert!(unsafe { SDL_DetachVirtualJoystick(id) });
        refresh(&mut open);
        assert!(!open.contains_key(&id));
    }
}
