//! As janelinhas que uma página abre, como o login do Google: tomam o lugar dela na tela em vez de abrir por cima, e ao
//! fechar ela volta. As duas continuam conversando, e é assim que o login chega à página de origem.
use super::{
    Send, Slot, apply_visibility,
    events::{announce, flag, limit, listen, watch},
};
use crate::system::browser::Event;
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, Microsoft::Web::WebView2::Win32::*, WindowCloseRequestedEventHandler,
};
use windows::{
    Win32::Foundation::HWND,
    core::{Interface, Result},
};

/// Uma página e o lugar dela na pilha: 0 é a que o app abriu, e as outras, janelinhas.
#[derive(Clone)]
pub(super) struct Place {
    pub slot: Weak<RefCell<Slot>>,
    pub level: usize,
    /// O que [`crate::system::browser::Visit::reads_pad`] disse; vale para as janelinhas também.
    pub reads_pad: bool,
    pub send: Send,
}

impl Place {
    /// É ela que está na tela; as de baixo não falam pelo app.
    pub fn is_top(&self) -> bool {
        self.slot.upgrade().is_some_and(|slot| slot.borrow().popups.len() == self.level)
    }
}

/// Atende o pedido de uma janelinha com uma página nossa, na mesma sessão de quem pediu.
pub(super) unsafe fn adopt(
    view: &ICoreWebView2,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    opener: Place,
) -> Result<()> {
    let Some(slot) = opener.slot.upgrade() else { return Ok(()) };
    let Some(below) = slot.borrow().controller.clone() else { return Ok(()) };
    unsafe {
        let mut window = HWND::default();
        below.ParentWindow(&mut window)?;
        let environment: ICoreWebView2Environment10 = view.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
        let profile = view.cast::<ICoreWebView2_13>()?.Profile()?;
        let options = environment.CreateCoreWebView2ControllerOptions()?;
        options.SetIsInPrivateModeEnabled(flag(|out| profile.IsInPrivateModeEnabled(out)))?;
        let deferral = args.GetDeferral()?;
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |status, controller| {
            let shown = status.and_then(|()| match controller {
                Some(controller) => show(controller, &args, &deferral, opener),
                None => Ok(()),
            });
            // Sem a nossa, o pedido segue e o WebView2 abre a dele.
            if shown.is_err() { deferral.Complete() } else { Ok(()) }
        }));
        environment.CreateCoreWebView2ControllerWithOptions(window, &options, &handler)
    }
}

unsafe fn show(
    controller: ICoreWebView2Controller,
    args: &ICoreWebView2NewWindowRequestedEventArgs,
    deferral: &ICoreWebView2Deferral,
    opener: Place,
) -> Result<()> {
    unsafe {
        // Enquanto ela nascia, a pessoa pode ter saído da página.
        let Some(slot) = opener.slot.upgrade().filter(|slot| !slot.borrow().closed) else {
            args.SetHandled(true)?;
            controller.Close()?;
            return deferral.Complete();
        };
        let view = controller.CoreWebView2()?;
        let place = Place { level: slot.borrow().popups.len() + 1, ..opener };
        limit(&view, &place)?;
        listen(&controller, &view, None, &place)?;
        let mut token = 0;
        let closing = place.clone();
        view.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                if let Some(slot) = closing.slot.upgrade() {
                    close(&slot, closing.level - 1, &closing.send);
                }
                Ok(())
            })),
            &mut token,
        )?;
        let (args, deferral, page) = (args.clone(), deferral.clone(), view.clone());
        // A página só começa depois de entregue, já com o nosso script.
        watch(&view, place.reads_pad, move || {
            args.SetNewWindow(&page)?;
            args.SetHandled(true)?;
            deferral.Complete()
        })?;
        let (below, bounds, visible) = {
            let mut slot = slot.borrow_mut();
            let below = slot.top();
            slot.popups.push(controller.clone());
            (below, slot.bounds, slot.visible)
        };
        controller.SetBounds(bounds)?;
        apply_visibility(&controller, visible)?;
        if let Some(below) = below {
            below.SetIsVisible(false)?;
        }
        if visible {
            controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)?;
        }
        (place.send)(Event::Popup);
    }
    Ok(())
}

/// Deixa só as `keep` primeiras janelinhas e mostra a página que ficou por cima. `false` se não havia o que fechar.
pub(super) fn close(slot: &Rc<RefCell<Slot>>, keep: usize, send: &Send) -> bool {
    let (closed, top, bounds, visible) = {
        let mut slot = slot.borrow_mut();
        let keep = keep.min(slot.popups.len());
        (slot.popups.split_off(keep), slot.top(), slot.bounds, slot.visible)
    };
    if closed.is_empty() {
        return false;
    }
    unsafe {
        for controller in closed {
            _ = controller.Close();
        }
        if let Some(top) = top {
            _ = top.SetBounds(bounds);
            _ = apply_visibility(&top, visible);
            if visible {
                _ = top.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
            if let Ok(view) = top.CoreWebView2() {
                announce(&view, send);
            }
        }
    }
    send(Event::Popup);
    true
}

#[cfg(test)]
mod tests {
    use super::super::tests::{hidden_window, serve, settle, wait};
    use crate::system::{
        browser::{Event, Visit},
        windows::browser::Browser,
    };
    use std::sync::mpsc::channel;

    const OPENER: &str = r#"<title>origem</title><script>
        addEventListener('message', event => location = '/fim?' + event.data);
        open('/login', 'login', 'width=400,height=500');
    </script>"#;
    const LOGIN: &str = r#"<title>login</title><script>
        const pad = String(navigator.getGamepads).includes('native code') ? 'solto' : 'guardado';
        setTimeout(() => { opener.postMessage(pad); close(); }, 1500);
    </script>"#;
    const STAYS: &str = r#"<title>origem</title><script>open('/parado', 'login', 'width=400,height=500')</script>"#;

    #[test]
    #[ignore = "abre o WebView2 de verdade"]
    fn janelinha_abre_no_lugar_da_pagina_e_devolve_a_resposta() {
        let window = hidden_window();
        let folder = tempfile::tempdir().unwrap();
        let url = serve(|path, _| {
            match path {
                "/" => OPENER,
                "/login" => LOGIN,
                "/fica" => STAYS,
                "/parado" => "<title>parado</title>",
                path => path,
            }
            .into()
        });
        let end: &'static str = format!("{url}fim").leak();
        let (tx, events) = channel();
        let visit = Visit { url: url.clone(), awaited: Some(end), private: true, ..Visit::default() };
        let page = Browser::open(window, folder.path(), visit, move |event| _ = tx.send(event)).unwrap();
        page.show(true);
        let mut seen = Vec::new();
        let text = wait(&events, |event| match event {
            Event::Text(text) => Some(text),
            Event::Popup => {
                seen.push("janelinha".to_string());
                None
            }
            Event::Title(title) => {
                seen.push(title);
                None
            }
            _ => None,
        });
        assert_eq!(text, "/fim?guardado", "a resposta chegou, e o controle não era da janelinha");
        assert_eq!(seen.iter().filter(|name| *name == "janelinha").count(), 2, "abriu e fechou: {seen:?}");
        assert!(seen.contains(&"login".into()) && page.0.borrow().popups.is_empty());
        assert!(!page.close_popup(), "não sobrou nenhuma");

        let (tx, events) = channel();
        let visit = Visit { url: format!("{url}fica"), private: true, ..Visit::default() };
        let other = Browser::open(window, folder.path(), visit, move |event| _ = tx.send(event)).unwrap();
        other.show(true);
        wait(&events, |event| matches!(event, Event::Title(title) if title == "parado").then_some(()));
        assert!(other.back(), "voltar fecha a janelinha");
        wait(&events, |event| matches!(event, Event::Title(title) if title == "origem").then_some(()));
        assert!(!other.back(), "e depois não há para onde voltar");
        drop((page, other));
        settle(folder);
    }
}
