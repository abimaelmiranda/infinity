//! Os painéis sobre a biblioteca, em uma gaveta à direita ou em uma janela no centro.
mod body;
mod text;

pub use body::{first_shown, scrollbar};

use crate::ui::{
    Launcher,
    panels::{Panel, explorer::Purpose},
    view::style::{Style, alpha},
};
use gpui::{Animation, AnimationExt, AnyElement, Context, Div, MouseButton, div, ease_out_quint, prelude::*, rgb};
use infinity::settings::MenuStyle;
use std::time::Duration;

const DRAWER: f32 = 720.;
const MODAL: f32 = 860.;

/// A janela do centro tem sempre a mesma altura; o que não cabe rola dentro dela.
const MODAL_HEIGHT: f32 = 780.;

/// Com o teclado virtual aberto, ela termina onde ele começa.
const MODAL_TYPING: f32 = 420.;

fn quick(millis: u64) -> Animation {
    Animation::new(Duration::from_millis(millis)).with_easing(ease_out_quint())
}

fn scrim(s: Style) -> Div {
    div().absolute().size_full().bg(alpha(rgb(s.theme.ground), 0.76))
}

fn tray(s: Style) -> Div {
    div().absolute().right_0().h_full().w(s.px(DRAWER)).bg(rgb(s.theme.panel))
}

fn heading(title: String, subtitle: String, s: Style) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(s.px(10.))
        .child(
            div().font_family(s.theme.display).text_size(s.px(42.)).line_height(s.px(50.)).line_clamp(2).child(title),
        )
        .when(!subtitle.is_empty(), |d| {
            d.child(div().text_size(s.px(20.)).line_height(s.px(29.)).text_color(rgb(s.theme.muted)).child(subtitle))
        })
}

impl Launcher {
    pub fn drawer(&self, s: Style, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(panel) = self.panels.last() else { return self.leaving_drawer(s) };
        if panel.is_screen() {
            return None;
        }
        let (title, subtitle) = self.panel_text(panel);
        let content = div()
            .p(s.px(64.))
            .flex()
            .flex_col()
            .gap(s.px(28.))
            .child(heading(title, subtitle, s))
            .child(self.panel_body(panel, s, cx));
        // Só o primeiro painel traz a gaveta; os seguintes trocam o conteúdo dela.
        let below = self.panels.len().checked_sub(2).map(|index| &self.panels[index]);
        let first = below.is_none_or(Panel::is_screen);
        let holder = match self.is_modal(panel) {
            true => self.modal(content, s),
            false => self.side(content, first, s),
        };
        let close = cx.listener(|launcher, _, _, cx| {
            let before = launcher.snapshot();
            launcher.close_panel();
            launcher.react(before, false);
            cx.notify();
        });
        Some(
            div()
                .absolute()
                .size_full()
                .occlude()
                .on_mouse_down(MouseButton::Left, close)
                .child(scrim(s).with_animation("véu", quick(300), |d, t| d.opacity(t)))
                .child(holder)
                .into_any_element(),
        )
    }

    /// A escolha de imagem precisa da lateral: a prévia ocupa o resto da tela.
    fn is_modal(&self, panel: &Panel) -> bool {
        let previews = matches!(panel, Panel::Files { purpose: Purpose::Art(..), .. });
        self.settings.menus == MenuStyle::Modal && !previews
    }

    fn side(&self, content: Div, first: bool, s: Style) -> AnyElement {
        let content =
            content.absolute().size_full().with_animation(("conteúdo", self.panel_scene), quick(380), move |d, t| {
                d.left(s.px(60. * (1. - t))).opacity(t)
            });
        tray(s)
            .occlude()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(content)
            .with_animation("gaveta", quick(340), move |d, t| {
                d.right(s.px(if first { -DRAWER * (1. - t) } else { 0. }))
            })
            .into_any_element()
    }

    fn modal(&self, content: Div, s: Style) -> AnyElement {
        let height = if self.keyboard.is_some() { MODAL_TYPING } else { MODAL_HEIGHT };
        let window = content
            .relative()
            .w(s.px(MODAL))
            .h(s.px(height))
            .occlude()
            .overflow_hidden()
            .rounded(s.px(s.theme.radius.max(12.)))
            .border(s.px(1.))
            .border_color(s.veil(0x24))
            .bg(rgb(s.theme.panel))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .with_animation(("janela", self.panel_scene), quick(280), move |d, t| {
                d.top(s.px(26. * (1. - t))).opacity(t)
            });
        div()
            .absolute()
            .size_full()
            .flex()
            .justify_center()
            // O teclado virtual ocupa a parte de baixo.
            .map(|d| if self.keyboard.is_some() { d.items_start().pt(s.px(60.)) } else { d.items_center() })
            .child(window)
            .into_any_element()
    }

    /// Ao fechar, a gaveta vazia sai de cena; antes do primeiro painel não há o que animar.
    fn leaving_drawer(&self, s: Style) -> Option<AnyElement> {
        let side = self.settings.menus == MenuStyle::Side;
        (self.panel_scene > 0).then(|| {
            div()
                .absolute()
                .size_full()
                .child(scrim(s).with_animation(("véu sai", self.panel_scene), quick(260), |d, t| d.opacity(1. - t)))
                .when(side, |d| {
                    d.child(tray(s).with_animation(("gaveta sai", self.panel_scene), quick(260), move |d, t| {
                        d.right(s.px(-DRAWER * t)).opacity(if t < 1. { 1. } else { 0. })
                    }))
                })
                .into_any_element()
        })
    }
}
