//! Páginas pelo WebView2, o motor do Edge que já vem no Windows.
mod cookies;
mod events;

use crate::system::{
    browser::{Event, Visit},
    desktop::Handle,
};
use crate::t;
use anyhow::{Context, Result};
use events::{flag, limit, listen};
use std::{cell::RefCell, path::Path, rc::Rc};
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    ExecuteScriptCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows::{
    Win32::Foundation::{HWND, RECT},
    core::{HSTRING, Interface, PCWSTR, w},
};

const REVEAL_FIELD: PCWSTR = w!("document.activeElement?.scrollIntoView({ block: 'center' })");

type Send = Rc<dyn Fn(Event)>;

#[derive(Default)]
struct Slot {
    controller: Option<ICoreWebView2Controller>,
    closed: bool,
    bounds: RECT,
    visible: bool,
}

pub const SUPPORTED: bool = true;

pub struct Browser(Rc<RefCell<Slot>>);

impl Browser {
    pub fn open(window: Handle, folder: &Path, visit: Visit, send: impl Fn(Event) + 'static) -> Result<Self> {
        let slot = Rc::new(RefCell::new(Slot::default()));
        let (send, shared): (Send, _) = (Rc::new(send), slot.clone());
        let window = HWND(window as *mut _);
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, environment| {
            let failed = send.clone();
            let started = status.and_then(|()| create(environment, window, shared, visit, send));
            if let Err(error) = started {
                failed(Event::Failed(error.message()));
            }
            Ok(())
        }));
        let folder = HSTRING::from(folder);
        unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, None, &handler) }
            .context(t!("o WebView2 do Windows não abriu"))?;
        Ok(Self(slot))
    }

    fn controller(&self) -> Option<ICoreWebView2Controller> {
        self.0.borrow().controller.clone()
    }

    fn view(&self) -> Option<ICoreWebView2> {
        unsafe { self.controller()?.CoreWebView2().ok() }
    }

    pub fn place(&self, [left, top, right, bottom]: [i32; 4]) -> bool {
        let bounds = RECT { left, top, right, bottom };
        // Solto antes de chamar o WebView2, que pode voltar para cá.
        let changed = std::mem::replace(&mut self.0.borrow_mut().bounds, bounds) != bounds;
        if changed && let Some(controller) = self.controller() {
            _ = unsafe { controller.SetBounds(bounds) };
        }
        changed
    }

    pub fn show(&self, visible: bool) {
        let changed = std::mem::replace(&mut self.0.borrow_mut().visible, visible) != visible;
        if changed && let Some(controller) = self.controller() {
            _ = unsafe { apply_visibility(&controller, visible) };
        }
    }

    pub fn focus(&self) {
        if let Some(controller) = self.controller() {
            _ = unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
        }
    }

    pub fn reveal_field(&self) {
        if let Some(view) = self.view() {
            _ = unsafe {
                view.ExecuteScript(REVEAL_FIELD, &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))))
            };
        }
    }

    pub fn back(&self) -> bool {
        let Some(view) = self.view() else { return false };
        flag(|out| unsafe { view.CanGoBack(out) }) && unsafe { view.GoBack() }.is_ok()
    }

    pub fn forward(&self) {
        if let Some(view) = self.view() {
            _ = unsafe { view.GoForward() };
        }
    }

    pub fn is_playing(&self) -> bool {
        let view = self.view().and_then(|view| view.cast::<ICoreWebView2_8>().ok());
        view.is_some_and(|view| flag(|out| unsafe { view.IsDocumentPlayingAudio(out) }))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let controller = {
            let mut slot = self.0.borrow_mut();
            // Ainda abrindo: quem terminar de criar a página vê isto e a fecha.
            slot.closed = true;
            slot.controller.take()
        };
        if let Some(controller) = controller {
            _ = unsafe { controller.Close() };
        }
    }
}

fn create(
    environment: Option<ICoreWebView2Environment>,
    window: HWND,
    slot: Rc<RefCell<Slot>>,
    visit: Visit,
    send: Send,
) -> windows::core::Result<()> {
    let environment: ICoreWebView2Environment10 =
        environment.ok_or(windows::core::Error::from(windows::Win32::Foundation::E_POINTER))?.cast()?;
    let private = visit.private;
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |status, controller| {
        let started = status.and_then(|()| match controller {
            Some(controller) => start(controller, &slot, visit, &send),
            None => Ok(()),
        });
        if let Err(error) = started {
            send(Event::Failed(error.message()));
        }
        Ok(())
    }));
    unsafe {
        let options = environment.CreateCoreWebView2ControllerOptions()?;
        options.SetIsInPrivateModeEnabled(private)?;
        environment.CreateCoreWebView2ControllerWithOptions(window, &options, &handler)
    }
}

fn start(
    controller: ICoreWebView2Controller,
    slot: &RefCell<Slot>,
    visit: Visit,
    send: &Send,
) -> windows::core::Result<()> {
    let (closed, bounds, visible) = {
        let slot = slot.borrow();
        (slot.closed, slot.bounds, slot.visible)
    };
    unsafe {
        if closed {
            return controller.Close();
        }
        controller.SetBounds(bounds)?;
        apply_visibility(&controller, visible)?;
        let view = controller.CoreWebView2()?;
        limit(&view)?;
        listen(&controller, &view, visit.awaited, send)?;
        if visit.forget.is_empty() {
            cookies::add(&view, visit.cookies)?;
            view.Navigate(&HSTRING::from(visit.url))?;
        } else {
            cookies::forget(&view, visit.forget, send.clone())?;
        }
    }
    slot.borrow_mut().controller = Some(controller);
    send(Event::Ready);
    Ok(())
}

unsafe fn apply_visibility(controller: &ICoreWebView2Controller, visible: bool) -> windows::core::Result<()> {
    unsafe {
        controller.SetIsVisible(visible)?;
        let level = if visible {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        };
        controller.CoreWebView2()?.cast::<ICoreWebView2_19>()?.SetMemoryUsageTargetLevel(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::browser::Cookie;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::mpsc::{Receiver, channel},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Devolve o que a página mandou de cookies, como texto.
    fn serve() -> String {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://localhost:{}/", server.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 8192];
                let size = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..size]).into_owned();
                let sent = request.lines().find_map(|line| line.strip_prefix("Cookie: ")).unwrap_or("nenhum");
                let size = sent.len();
                _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{sent}");
            }
        });
        url
    }

    /// O WebView2 responde pela fila de mensagens da janela.
    fn wait(events: &Receiver<Event>) -> String {
        let limit = Instant::now() + Duration::from_secs(20);
        while Instant::now() < limit {
            unsafe {
                let mut message = std::mem::zeroed();
                while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
            }
            for event in events.try_iter() {
                match event {
                    Event::Text(text) => return text,
                    Event::Forgotten => return "esquecido".into(),
                    Event::Failed(problem) => panic!("{problem}"),
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("a página não respondeu");
    }

    #[test]
    #[ignore = "abre o WebView2 de verdade"]
    fn cookies_entram_antes_da_pagina_e_saem_ao_desconectar() {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED)
        }
        .unwrap();
        let class = crate::system::windows::wide("STATIC");
        let none = std::ptr::null_mut();
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                300,
                200,
                none,
                none,
                none,
                none.cast(),
            )
        };
        let folder = std::env::temp_dir().join(format!("infinity-cookies-{}", std::process::id()));
        let url = serve();
        let open = |visit: Visit| {
            let (tx, events) = channel();
            let page = Browser::open(window as Handle, &folder, visit, move |event| _ = tx.send(event)).unwrap();
            (wait(&events), page)
        };
        let visit =
            |cookies| Visit { url: url.clone(), awaited: Some("http://localhost"), cookies, ..Visit::default() };
        let cookie = Cookie { host: "localhost", name: "sessao", value: "765%7C%7Ct".into() };
        // As páginas ficam abertas para o motor não fechar entre uma e outra.
        let (sent, first) = open(visit(vec![cookie]));
        assert_eq!(sent, "sessao=765%7C%7Ct");
        let (_, second) = open(Visit { forget: &["outro.com"], ..Visit::default() });
        let (sent, third) = open(visit(Vec::new()));
        assert_eq!(sent, "sessao=765%7C%7Ct", "o de outro site fica");
        open(Visit { forget: &["localhost"], ..Visit::default() });
        let (sent, fourth) = open(visit(Vec::new()));
        assert_eq!(sent, "nenhum");
        drop((first, second, third, fourth));
        // O motor demora um pouco a soltar os arquivos.
        let gone = (0..40).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            std::fs::remove_dir_all(&folder).is_ok()
        });
        assert!(gone, "a pasta de teste ficou presa");
    }
}
