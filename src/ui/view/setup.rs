//! O assistente do primeiro início: o passo no centro da tela e o caminho embaixo.
use crate::ui::{
    Launcher,
    panels::setup::Step,
    view::{boot::symbol, settings::option, style::Style},
};
use gpui::{Animation, AnimationExt, Context, Div, div, ease_out_quint, prelude::*, rgb};
use std::time::Duration;

const WIDTH: f32 = 920.;

impl Launcher {
    pub(super) fn setup_view(&self, step: Step, selected: usize, s: Style, cx: &mut Context<Self>) -> Div {
        let rows = self.setup_commands(step).into_iter().enumerate().map(|(index, (_, row))| {
            option(index, row, index == selected, s)
                .on_click(cx.listener(move |launcher, _, window, cx| launcher.confirm_row(index, window, cx)))
        });
        let reached = Step::LIST.iter().position(|known| *known == step).unwrap_or(0);
        let page = Page {
            title: step.title(),
            description: step.description().into(),
            body: div().flex().flex_col().gap(s.px(12.)).children(rows),
            stroke: 1.,
            marks: (reached, Step::LIST.len()),
            scene: self.scene,
            direction: self.scene_direction,
        };
        page.view(s)
    }
}

/// Um passo na tela, do assistente ou do instalador.
pub(super) struct Page {
    pub title: &'static str,
    pub description: String,
    pub body: Div,
    /// Quanto do símbolo está desenhado, de 0 a 1.
    pub stroke: f32,
    /// O traço aceso do rodapé e quantos são.
    pub marks: (usize, usize),
    pub scene: usize,
    pub direction: f32,
}

impl Page {
    pub fn view(self, s: Style) -> Div {
        let text = div()
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .gap(s.px(12.))
            .child(div().font_family(s.theme.display).text_size(s.px(60.)).line_height(s.px(74.)).child(self.title))
            .child(
                div()
                    .max_w(s.px(WIDTH))
                    .h(s.px(68.))
                    .text_size(s.px(24.))
                    .line_height(s.px(34.))
                    .text_color(rgb(s.theme.muted))
                    .child(self.description),
            );
        let direction = self.direction;
        let enter = Animation::new(Duration::from_millis(360)).with_easing(ease_out_quint());
        let body = div()
            .relative()
            .w(s.px(WIDTH))
            .flex()
            .flex_col()
            .gap(s.px(36.))
            .child(text)
            .child(self.body)
            .with_animation(("passo", self.scene), enter, move |body, t| {
                body.left(s.px(90. * direction * (1. - t))).opacity(t)
            });
        div()
            .absolute()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(s.px(84.))
            .gap(s.px(26.))
            .child(symbol(self.stroke, s.glow(), 190., s))
            .child(body)
            .child(trail(self.marks, s))
    }
}

/// Um traço por passo, os já vistos acesos.
fn trail((reached, total): (usize, usize), s: Style) -> Div {
    let marks = (0..total).map(|index| {
        let mark = div().w(s.px(if index == reached { 64. } else { 32. })).h(s.px(6.)).rounded_full();
        if index <= reached { mark.bg(s.accent) } else { mark.bg(s.veil(0x30)) }
    });
    div().absolute().bottom(s.px(96.)).w_full().flex().justify_center().gap(s.px(12.)).children(marks)
}
