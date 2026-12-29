#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use gpui::{App, Bounds, Context, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, prelude::*, px, size};
use infinity::{
    catalog, crash, install,
    installer::{self, Payload},
    language::Language,
    storage::Storage,
    system::{self, desktop, startup},
    t,
};

const TITLE: &str = "Infinity";

fn main() {
    install::answer_installer();
    // Até ler a escolha da pessoa, os avisos seguem o sistema.
    Language::of_system().activate();
    if let Some(payload) = Payload::find() {
        // Antes da janela, para uma atualização não mostrar a licença por um instante.
        let installed = installer::installed_place();
        return show(true, |window, cx| ui::installer::Installer::new(payload, installed, window, cx));
    }
    let storage = match Storage::open() {
        Ok(storage) => storage,
        // Ainda não há tela nossa para mostrar o erro.
        Err(error) => {
            return system::alert(
                TITLE,
                &t!("Não foi possível abrir a pasta de dados: {problem}", problem = format!("{error:#}")),
            );
        }
    };
    // Duas cópias gravariam a biblioteca uma por cima da outra.
    if !system::is_first(&format!("infinity@{}", storage.root.display())) {
        return system::bring_to_front(TITLE);
    }
    crash::watch(&storage.root);
    catalog::load(&storage);
    let settings = storage.load_settings();
    settings.language.unwrap_or_else(Language::of_system).activate();
    let fullscreen = startup::launched() || settings.fullscreen;
    let windowed = !fullscreen || std::env::args().any(|arg| arg == "--janela");
    show(windowed, |window, cx| ui::Launcher::new(storage, window, cx));
}

/// Abre a janela e só volta quando ela fechar.
fn show<V: Render>(windowed: bool, build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static) {
    // Nos testes, a janela não pode tomar o lugar do que a pessoa está fazendo.
    let quiet = std::env::var_os("INFINITY_QUIET").is_some();
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(if windowed {
                    WindowBounds::Windowed(bounds)
                } else {
                    WindowBounds::Fullscreen(bounds)
                }),
                focus: !quiet,
                window_min_size: Some(size(px(960.), px(540.))),
                titlebar: Some(TitlebarOptions { title: Some(TITLE.into()), ..Default::default() }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| build(window, cx)),
        );
        cx.spawn(async move |cx| {
            match window.await {
                // Pedir a frente dentro do `update` faria a janela responder no meio dele.
                Ok(window) => {
                    let handle = window.update(cx, |_, window, _| desktop::handle(window)).ok().flatten();
                    if let Some(handle) = handle.filter(|_| !quiet) {
                        desktop::come_forward(handle);
                    }
                }
                Err(error) => {
                    system::alert(
                        TITLE,
                        &t!("Não foi possível criar a janela: {problem}", problem = format!("{error:#}")),
                    );
                    std::process::exit(1);
                }
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if !quiet {
            cx.activate(true);
        }
    });
}
