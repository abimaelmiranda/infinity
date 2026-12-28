//! Mouse e teclado de mentira pelo `SendInput`.
use crate::system::{desktop::Handle, input::Key};
use std::mem;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
            MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_BACK,
            VK_DOWN, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP,
        },
        WindowsAndMessaging::{GetClientRect, GetCursorPos, SetCursorPos},
    },
};

fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), mem::size_of::<INPUT>() as i32) };
}

fn mouse(flags: u32, data: i32) -> INPUT {
    let mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

fn stroke(code: VIRTUAL_KEY, unit: u16, flags: u32) -> INPUT {
    let ki = KEYBDINPUT { wVk: code, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

pub fn click() {
    send(&[mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]);
}

pub fn wheel(amount: i32) {
    send(&[mouse(MOUSEEVENTF_WHEEL, amount)]);
}

pub fn press(key: Key) {
    let code = match key {
        Key::Backspace => VK_BACK,
        Key::Enter => VK_RETURN,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
    };
    send(&[stroke(code, 0, 0), stroke(code, 0, KEYEVENTF_KEYUP)]);
}

pub fn write(letter: char) {
    let mut units = [0; 2];
    for unit in letter.encode_utf16(&mut units) {
        send(&[stroke(0, *unit, KEYEVENTF_UNICODE), stroke(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]);
    }
}

pub fn move_cursor(window: Handle, dx: i32, dy: i32) {
    let window = window as HWND;
    let (mut area, mut origin, mut at) = (RECT::default(), POINT::default(), POINT::default());
    unsafe {
        if GetClientRect(window, &mut area) == 0
            || ClientToScreen(window, &mut origin) == 0
            || GetCursorPos(&mut at) == 0
        {
            return;
        }
        let x = (at.x + dx).clamp(origin.x, origin.x + (area.right - 1).max(0));
        let y = (at.y + dy).clamp(origin.y, origin.y + (area.bottom - 1).max(0));
        SetCursorPos(x, y);
    }
}

pub fn center_cursor(window: Handle) {
    let mut area = RECT::default();
    unsafe { GetClientRect(window as HWND, &mut area) };
    // Encosta no canto e volta metade.
    move_cursor(window, -100_000, -100_000);
    move_cursor(window, area.right / 2, area.bottom / 2);
}
