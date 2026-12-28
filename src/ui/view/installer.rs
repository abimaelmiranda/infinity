//! O instalador na tela, com a mesma página do assistente do primeiro início.
use crate::ui::{
    decor,
    icons::Press,
    installer::{Installer, MARKS, Step},
    theme::{THEMES, readable},
    view::{
        BODY,
        chrome::hint_bar,
        drawer::{first_shown, scrollbar},
        settings::option,
        setup::Page,
        style::Style,
    },
};
use gpui::{Context, Div, Render, Window, div, prelude::*, rgb};
use infinity::{installer::LICENSE, t};

/// Linhas que cabem entre a descrição e o rodapé.
const FITS: usize = 5;

impl Render for Installer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = style(window);
        let page = Page {
            title: self.title(),
            description: self.description(),
            body: self.body(s, cx),
            stroke: self.stroke(),
            marks: (self.step.mark(), MARKS),
            scene: self.scene,
            direction: self.direction,
        };
        div()
            .id("instalador")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(s.theme.ground))
            .text_color(rgb(s.theme.text))
            .font_family(BODY)
            .text_size(s.px(22.))
            .on_key_down(cx.listener(Self::key))
            .child(decor::backdrop(&self.clock, true, s))
            .child(page.view(s))
            .child(hint_bar(self.hints(), self.pad, s))
    }
}

impl Installer {
    fn body(&self, s: Style, cx: &mut Context<Self>) -> Div {
        let rows = self.rows();
        let total = rows.len();
        let first = first_shown(self.selected, FITS, total);
        let list = rows.into_iter().enumerate().skip(first).take(FITS).map(|(index, row)| {
            option(index, row, index == self.selected, s).on_click(cx.listener(move |installer, _, _, cx| {
                installer.confirm(index, cx);
                cx.notify();
            }))
        });
        let list = div()
            .relative()
            .flex()
            .flex_col()
            .gap(s.px(12.))
            .when(total > FITS, |d| d.pr(s.px(26.)).child(scrollbar(first, FITS, total, s)))
            .children(list);
        let note = self.problem.clone().or_else(|| self.loading.then(|| t!("Lendo…").to_string()));
        div()
            .flex()
            .flex_col()
            .gap(s.px(24.))
            .when(self.step == Step::License, |d| d.child(license(s)))
            .child(list)
            .children(note.map(|note| div().text_center().text_size(s.px(24.)).child(note)))
    }

    fn hints(&self) -> Vec<(Press, &'static str)> {
        match self.step {
            Step::Working | Step::Opening => Vec::new(),
            Step::Folder if self.updates() => vec![(Press::Confirm, t!("Confirmar"))],
            Step::License | Step::Done => vec![(Press::Confirm, t!("Confirmar"))],
            Step::Folder | Step::Browse(_) => vec![(Press::Confirm, t!("Confirmar")), (Press::Back, t!("Voltar"))],
        }
    }
}

/// O texto inteiro, no original: é ele que vale.
fn license(s: Style) -> Div {
    div()
        .p(s.px(24.))
        .rounded(s.px(8.))
        .bg(s.veil(0x0d))
        .flex()
        .flex_col()
        .gap(s.px(10.))
        .text_size(s.px(16.))
        .line_height(s.px(22.))
        .text_color(rgb(s.theme.soft))
        .children(LICENSE.lines().filter(|line| !line.is_empty()))
}

/// O tema padrão, porque ainda não há preferências.
fn style(window: &Window) -> Style {
    let theme = &THEMES[0];
    let viewport = window.viewport_size();
    let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
    let factor = (height / 1080.).min(width / 1500.);
    Style { factor, units: (width / factor, height / factor), accent: readable(rgb(theme.accent), theme), theme }
}
