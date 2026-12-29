//! Janelas pelo Win32.
use raw_window_handle::RawWindowHandle;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute},
        Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow},
    },
    UI::{
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::{
            AllowSetForegroundWindow, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetClientRect, GetForegroundWindow,
            GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic,
            IsWindow, IsWindowVisible, LWA_ALPHA, PostMessageW, SC_CLOSE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow,
            WM_SYSCOMMAND, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
        },
    },
};

/// `HWND` como número, para poder andar entre threads.
pub type Handle = isize;

pub fn handle(window: RawWindowHandle) -> Option<Handle> {
    match window {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Janela de qualquer programa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window(isize);

impl Window {
    fn raw(self) -> HWND {
        self.0 as HWND
    }

    pub fn pid(self) -> Option<u32> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(self.raw(), &mut pid) };
        (pid != 0).then_some(pid)
    }

    /// Tipo da janela, que se repete quando o programa cria a mesma outra vez.
    pub fn kind(self) -> String {
        let mut buffer = [0u16; 256];
        let length = unsafe { GetClassNameW(self.raw(), buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..length.max(0) as usize])
    }

    pub fn area(self) -> i64 {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.raw(), &mut rect) };
        i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top)
    }

    /// O Windows só obedece se a janela da frente for nossa.
    pub fn focus(self) {
        unsafe {
            if IsIconic(self.raw()) != 0 {
                ShowWindow(self.raw(), SW_RESTORE);
            }
            SetForegroundWindow(self.raw());
        }
    }

    pub fn monitor(self) -> Option<u64> {
        Some(unsafe { MonitorFromWindow(self.raw(), MONITOR_DEFAULTTOPRIMARY) as u64 })
    }

    pub fn exists(self) -> bool {
        unsafe { IsWindow(self.raw()) != 0 }
    }

    /// O mesmo pedido do X e do Alt+F4, que o Windows transforma em `WM_CLOSE`. O `WM_CLOSE` direto não chega a quem
    /// só escuta o pedido do X: o LARP perdia a tela cheia e continuava aberto.
    pub fn close(self) {
        unsafe { PostMessageW(self.raw(), WM_SYSCOMMAND, SC_CLOSE as usize, 0) };
    }
}

pub fn front() -> Option<Window> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(Window(window as isize))
}

pub fn visible() -> Vec<Window> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> i32 {
        let list = unsafe { &mut *(list as *mut Vec<Window>) };
        if unsafe { IsWindowVisible(window) } != 0 {
            list.push(Window(window as isize));
        }
        1
    }
    let mut list: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(collect), &raw mut list as LPARAM) };
    list
}

pub fn front_monitor() -> Option<u64> {
    front()?.monitor()
}

pub fn has_focus(window: Handle) -> bool {
    unsafe { GetForegroundWindow() as isize == window }
}

pub fn take_focus(window: Handle) {
    unsafe { SetFocus(window as HWND) };
}

pub fn come_forward(window: Handle) {
    const STAY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let window = window as HWND;
    unsafe {
        // Sem permissão para tomar o teclado, ao menos aparece: ir e voltar do topo a deixa acima das comuns.
        if SetForegroundWindow(window) == 0 {
            SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, STAY);
            SetWindowPos(window, HWND_NOTOPMOST, 0, 0, 0, 0, STAY);
        }
    }
}

pub fn give_way(pid: u32) {
    unsafe { AllowSetForegroundWindow(pid) };
}

/// Sem os cantos arredondados do Windows 11.
pub fn fill_monitor(window: Handle) {
    let window = window as HWND;
    let corners = DWMWCP_DONOTROUND;
    unsafe {
        DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corners).cast(), 4);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &mut info) != 0 {
            // A janela tem uma moldura invisível; quem precisa encostar na borda é a área desenhada.
            let (mut outer, mut inner, mut origin) = (RECT::default(), RECT::default(), POINT::default());
            GetWindowRect(window, &mut outer);
            GetClientRect(window, &mut inner);
            ClientToScreen(window, &mut origin);
            let left = info.rcMonitor.left - (origin.x - outer.left);
            let top = info.rcMonitor.top - (origin.y - outer.top);
            let right = info.rcMonitor.right + (outer.right - origin.x - inner.right);
            let bottom = info.rcMonitor.bottom + (outer.bottom - origin.y - inner.bottom);
            SetWindowPos(window, HWND_TOPMOST, left, top, right - left, bottom - top, SWP_NOACTIVATE);
        }
    }
}

pub fn make_ghost(window: Handle) {
    const OPAQUE: u8 = 255;
    let window = window as HWND;
    let ghost = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as isize;
    unsafe {
        SetWindowLongPtrW(window, GWL_EXSTYLE, GetWindowLongPtrW(window, GWL_EXSTYLE) | ghost);
        SetLayeredWindowAttributes(window, 0, OPAQUE, LWA_ALPHA);
    }
}
