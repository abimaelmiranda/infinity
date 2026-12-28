//! O teclado virtual, com o texto em cima para nada ficar escondido atrás dele.
use crate::ui::{
    Launcher,
    icons::Press,
    keyboard::{Key, WIDTH},
    panels::Panel,
    theme::ink_on,
    view::style::Style,
};
use gpui::{Animation, AnimationExt, AnyElement, Context, div, ease_out_quint, prelude::*, rgb};
use infinity::t;
use std::time::Duration;

const KEY: f32 = 88.;
const HEIGHT: f32 = 58.;
const GAP: f32 = 8.;

/// O botão do controle que faz o mesmo que a tecla.
fn press_of(key: Key) -> Option<Press> {
    match key {
        Key::Char(_) => None,
        Key::Shift => Some(Press::Shift),
        Key::Symbols => Some(Press::Symbols),
        Key::Space => Some(Press::Favorite),
        Key::Erase => Some(Press::Options),
        Key::Done => Some(Press::Menu),
    }
}

impl Launcher {
    pub fn keyboard_view(&mut self, s: Style, cx: &mut Context<Self>) -> Option<AnyElement> {
        let keyboard = self.keyboard?;
        let secret = matches!(self.panels.last(), Some(Panel::Key { .. } | Panel::Retro { user: Some(_), .. }));
        // Em uma página da web, o texto aparece nela.
        let text = if self.on_web() { None } else { Some(self.typed()?.clone()) };
        let text = text.map(|text| if secret { "•".repeat(text.chars().count()) } else { text });
        let pad = self.shown_pad();
        let rows = keyboard.rows().into_iter().enumerate().map(|(row, keys)| {
            let cells = WIDTH / keys.len();
            let width = KEY * cells as f32 + GAP * (cells - 1) as f32;
            div().flex().gap(s.px(GAP)).children(keys.into_iter().enumerate().map(|(place, key)| {
                let active = row == keyboard.row && place == keyboard.place();
                let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
                let button = press_of(key).map(|press| press.icons(pad)).unwrap_or_default().into_iter();
                let on = (key == Key::Shift && keyboard.upper) || (key == Key::Symbols && keyboard.symbols);
                div()
                    .id(("tecla", row * WIDTH + place))
                    .cursor_pointer()
                    .w(s.px(width))
                    .h(s.px(HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(s.px(8.))
                    .rounded(s.px(s.theme.radius.min(10.)))
                    .text_size(s.px(if cells == 1 { 27. } else { 20. }))
                    .map(|d| match active {
                        true => d.bg(s.glow()).text_color(ink_on(s.accent)),
                        false => d.bg(s.veil(if on { 0x40 } else { 0x16 })).hover(|d| d.bg(s.veil(0x2c))),
                    })
                    .children(button.map(|(icon, color)| icon.view(34., color.filter(|_| !active).unwrap_or(ink), s)))
                    .child(match key {
                        Key::Char(c) => c.to_string(),
                        Key::Shift => t!("Maiúscula").into(),
                        Key::Symbols if keyboard.symbols => t!("Letras").into(),
                        Key::Symbols => t!("Símbolos").into(),
                        Key::Space => t!("Espaço").into(),
                        Key::Erase => t!("Apagar").into(),
                        Key::Done => t!("Pronto").into(),
                    })
                    .on_click(cx.listener(move |launcher, _, window, cx| {
                        if let Some(keyboard) = &mut launcher.keyboard {
                            keyboard.point(row, place);
                        }
                        launcher.press_key(key, window, cx);
                        cx.notify();
                    }))
            }))
        });
        let board = div()
            .occlude()
            .p(s.px(28.))
            .flex()
            .flex_col()
            .gap(s.px(GAP))
            .rounded(s.px(s.theme.radius.clamp(12., 24.)))
            .border(s.px(1.))
            .border_color(s.veil(0x24))
            .bg(rgb(s.theme.panel))
            .shadow_lg()
            .children(text.map(|text| {
                div()
                    .h(s.px(48.))
                    .max_w(s.px(KEY * WIDTH as f32 + GAP * (WIDTH - 1) as f32))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(s.px(30.))
                    // Um texto comprido mostra o final, onde se escreve.
                    .flex()
                    .justify_start()
                    .when(text.chars().count() > 50, |d| d.justify_end())
                    .child(format!("{text}▏"))
            }))
            .children(rows);
        let rise = Animation::new(Duration::from_millis(240)).with_easing(ease_out_quint());
        Some(
            div()
                .absolute()
                .bottom(s.px(92.))
                .w_full()
                .flex()
                .justify_center()
                .child(board)
                .with_animation("teclado", rise, move |d, t| d.bottom(s.px(92. - 60. * (1. - t))).opacity(t))
                .into_any_element(),
        )
    }
}
