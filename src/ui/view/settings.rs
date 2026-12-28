//! Tela de configurações: as seções à esquerda e as opções da escolhida à direita.
use crate::ui::{
    Launcher,
    panels::{Panel, Row, settings::Section},
    theme::ink_on,
    view::{
        drawer::{first_shown, scrollbar},
        screens::{TOP, heading, toggle},
        style::{MARGIN, Style, alpha},
    },
};
use gpui::{Context, Div, Stateful, div, prelude::*, rgb};
use infinity::t;

/// Altura de uma opção.
const ROW: f32 = 80.;

/// Uma opção com o valor dela à direita.
pub(super) fn option(index: usize, row: Row, active: bool, s: Style) -> Stateful<Div> {
    let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
    div()
        .id(("opção", index))
        .cursor_pointer()
        .h(s.px(ROW))
        .px(s.px(28.))
        .flex()
        .items_center()
        .justify_between()
        .gap(s.px(32.))
        .rounded(s.px(8.))
        .text_size(s.px(26.))
        .text_color(ink)
        .bg(if active { s.glow() } else { s.veil(0x0d).into() })
        .when(!active, |d| d.hover(|d| d.bg(s.veil(0x1c))))
        .child(div().flex_shrink_0().child(row.label))
        .child(match row.switch {
            Some(on) => toggle(on, active, s).into_any_element(),
            None => div()
                .flex()
                .items_center()
                .gap(s.px(14.))
                .flex_shrink_0()
                .text_size(s.px(20.))
                .text_color(if active { alpha(ink_on(s.accent), 0.75) } else { rgb(s.theme.muted) })
                .children(row.color.map(|color| {
                    let dot = div().size(s.px(26.)).rounded_full().bg(rgb(color));
                    dot.border(s.px(2.)).border_color(if active { ink_on(s.accent) } else { s.veil(0x80) })
                }))
                .child(row.detail)
                .into_any_element(),
        })
}

impl Launcher {
    pub fn settings_view(
        &self,
        section: usize,
        inside: bool,
        selected: usize,
        s: Style,
        cx: &mut Context<Self>,
    ) -> Div {
        const LEFT: f32 = 400.;
        const GAP: f32 = 12.;
        const FOOT: f32 = 100.;
        let width = (s.units.0 - 2. * MARGIN - LEFT - 80.).min(1040.);
        let sections = Section::LIST.into_iter().enumerate().map(|(index, item)| {
            let current = index == section;
            div()
                .id(("seção", index))
                .cursor_pointer()
                .h(s.px(66.))
                .px(s.px(24.))
                .flex()
                .items_center()
                .rounded(s.px(8.))
                .text_size(s.px(26.))
                .when(current && !inside, |d| d.bg(s.glow()).text_color(ink_on(s.accent)))
                .when(current && inside, |d| d.bg(s.veil(0x1c)))
                .when(!current, |d| d.text_color(rgb(s.theme.muted)).hover(|d| d.bg(s.veil(0x12))))
                .child(item.title())
                .on_click(cx.listener(move |launcher, _, _, cx| {
                    launcher.panels.back_to_screen();
                    if let Some(Panel::Settings { section, inside, .. }) = launcher.panels.last_mut() {
                        (*section, *inside) = (index, false);
                    }
                    cx.notify();
                }))
        });
        let commands = self.settings_commands(Section::LIST[section]);
        // Desenha só o que cabe acima das dicas do rodapé, com a linha selecionada à vista.
        let fits = (((s.units.1 - TOP - FOOT + GAP) / (ROW + GAP)) as usize).max(3);
        let total = commands.len();
        let first = first_shown(if inside { selected } else { 0 }, fits, total);
        let scroll = (total > fits).then(|| scrollbar(first, fits, total, s));
        let rows = commands.into_iter().enumerate().skip(first).take(fits).map(|(index, (_, row))| {
            let active = inside && index == selected;
            option(index, row, active, s).on_click(cx.listener(move |launcher, _, window, cx| {
                if let Some(Panel::Settings { inside, .. }) = launcher.panels.last_mut() {
                    *inside = true;
                }
                launcher.confirm_row(index, window, cx);
            }))
        });
        let about = Section::LIST[section].description();
        div()
            .absolute()
            .size_full()
            .child(heading(t!("Configurações"), about, s))
            .child(
                div()
                    .absolute()
                    .top(s.px(TOP))
                    .left(s.px(MARGIN - 24.))
                    .w(s.px(LEFT))
                    .flex()
                    .flex_col()
                    .gap(s.px(6.))
                    .children(sections),
            )
            .child(
                div()
                    .absolute()
                    .top(s.px(TOP))
                    .left(s.px(MARGIN + LEFT + 56.))
                    .w(s.px(width))
                    .flex()
                    .flex_col()
                    .gap(s.px(GAP))
                    .when(total > fits, |d| d.pr(s.px(26.)))
                    .children(rows)
                    .children(scroll),
            )
    }
}
