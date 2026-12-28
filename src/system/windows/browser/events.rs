//! O que uma página pode fazer e o que ela conta para o app.
use super::Send;
use crate::{system::browser::Event, t};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler,
    WebMessageReceivedEventHandler, take_pwstr,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

const ESCAPE: u32 = 0x1B;
const F11: u32 = 0x7A;

/// Avisa quando a pessoa clica em um campo de texto, para o teclado virtual abrir.
const WATCH_FIELDS: PCWSTR = w!(r#"addEventListener('click', event => {
    const field = event.composedPath()[0]?.closest?.('input, textarea, [contenteditable=""], [contenteditable="true"]');
    const pressed = /^(button|submit|reset|checkbox|radio|range|file|color|image|hidden)$/;
    if (field && !pressed.test(field.type)) chrome.webview.postMessage('campo');
}, true)"#);
const READ_PAGE: PCWSTR = w!("document.body.innerText");

/// Tira o que abriria janelas do sistema ou não faz sentido em um console.
pub(super) unsafe fn limit(view: &ICoreWebView2) -> windows::core::Result<()> {
    let mut token = 0;
    unsafe {
        let settings = view.Settings()?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| match args {
                Some(args) => args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
                None => Ok(()),
            })),
            &mut token,
        )?;
        view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |args| args.SetCancel(true)))),
            &mut token,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|view, args| {
                let (Some(view), Some(args)) = (view, args) else { return Ok(()) };
                let features = args.cast::<ICoreWebView2NewWindowRequestedEventArgs2>()?.WindowFeatures()?;
                // Uma janelinha com tamanho certo costuma ser um login, que precisa conversar com a página de origem.
                if flag(|out| features.HasSize(out)) {
                    return Ok(());
                }
                args.SetHandled(true)?;
                view.Navigate(&HSTRING::from(text(|out| args.Uri(out))))
            })),
            &mut token,
        )
    }
}

pub(super) unsafe fn listen(
    controller: &ICoreWebView2Controller,
    view: &ICoreWebView2,
    awaited: Option<&'static str>,
    send: &Send,
) -> windows::core::Result<()> {
    let mut token = 0;
    let sender = || send.clone();
    unsafe {
        view.AddScriptToExecuteOnDocumentCreated(
            WATCH_FIELDS,
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
        )?;
        let send = sender();
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if args.is_some_and(|args| text(|out| args.TryGetWebMessageAsString(out)) == "campo") {
                    send(Event::Field);
                }
                Ok(())
            })),
            &mut token,
        )?;
        let send = sender();
        view.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |view, _| {
                if let Some(view) = view {
                    send(Event::Title(text(|out| view.DocumentTitle(out))));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let send = sender();
        view.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |view, _| {
                if let Some(view) = view {
                    send(Event::Address(text(|out| view.Source(out))));
                }
                Ok(())
            })),
            &mut token,
        )?;
        let send = sender();
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                send(Event::Failed(t!("a página parou de responder").into()));
                Ok(())
            })),
            &mut token,
        )?;
        let send = sender();
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |controller, args| {
                let (Some(controller), Some(args)) = (controller, args) else { return Ok(()) };
                key_pressed(&controller, &args, &send)
            })),
            &mut token,
        )?;
        if let Some(prefix) = awaited {
            let send = sender();
            let handler = NavigationCompletedEventHandler::create(Box::new(move |view, _| match view {
                Some(view) if text(|out| view.Source(out)).starts_with(prefix) => read_page(&view, send.clone()),
                _ => Ok(()),
            }));
            view.add_NavigationCompleted(&handler, &mut token)?;
        }
    }
    Ok(())
}

/// Esc e F11 são do app; as outras teclas, da página.
unsafe fn key_pressed(
    controller: &ICoreWebView2Controller,
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    send: &Send,
) -> windows::core::Result<()> {
    let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
    unsafe {
        args.KeyEventKind(&mut kind)?;
        args.VirtualKey(&mut key)?;
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
            return Ok(());
        }
        let event = match key {
            F11 => Event::Fullscreen,
            // Com um vídeo em tela cheia, o Esc só sai dela.
            ESCAPE if !flag(|out| controller.CoreWebView2()?.ContainsFullScreenElement(out)) => Event::Leave,
            _ => return Ok(()),
        };
        args.SetHandled(true)?;
        send(event);
    }
    Ok(())
}

unsafe fn read_page(view: &ICoreWebView2, send: Send) -> windows::core::Result<()> {
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |status, json| {
        status?;
        if let Ok(text) = serde_json::from_str(&json) {
            send(Event::Text(text));
        }
        Ok(())
    }));
    unsafe { view.ExecuteScript(READ_PAGE, &handler) }
}

pub(super) fn flag(read: impl FnOnce(*mut BOOL) -> windows::core::Result<()>) -> bool {
    let mut value = BOOL(0);
    read(&mut value).is_ok() && value.as_bool()
}

pub(super) fn text(read: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut value = PWSTR::null();
    if read(&mut value).is_err() || value.is_null() { String::new() } else { take_pwstr(value) }
}
