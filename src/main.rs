#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use infinity::{
    install,
    language::Language,
    storage::Storage,
    system::{self, startup},
    t,
};

const TITLE: &str = "Infinity";

fn main() {
    install::answer_installer();
    // Até ler a escolha da pessoa, os avisos seguem o sistema.
    Language::of_system().activate();
    let storage = match Storage::open() {
        Ok(storage) => storage,
        // Ainda não há tela nossa para mostrar o erro.
        Err(error) => {
            return system::alert(
                TITLE,
                &t!("Não consegui abrir a pasta de dados: {problem}", problem = format!("{error:#}")),
            );
        }
    };
    // Duas cópias gravariam a biblioteca uma por cima da outra.
    if !system::is_first(&format!("infinity@{}", storage.root.display())) {
        return system::bring_to_front(TITLE);
    }
    let settings = storage.load_settings();
    settings.language.unwrap_or_else(Language::of_system).activate();
    let fullscreen = startup::launched() || settings.fullscreen;
    let windowed = !fullscreen || std::env::args().any(|arg| arg == "--janela");
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(if windowed {
                    WindowBounds::Windowed(bounds)
                } else {
                    WindowBounds::Fullscreen(bounds)
                }),
                window_min_size: Some(size(px(960.), px(540.))),
                titlebar: Some(TitlebarOptions { title: Some(TITLE.into()), ..Default::default() }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| ui::Launcher::new(storage, window, cx)),
        );
        cx.spawn(async move |_| {
            if let Err(error) = window.await {
                system::alert(TITLE, &t!("Não consegui criar a janela: {problem}", problem = format!("{error:#}")));
                std::process::exit(1);
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
