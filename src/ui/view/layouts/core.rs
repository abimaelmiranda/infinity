//! Lista ao lado de um núcleo com a capa.
use crate::ui::{
    Launcher,
    theme::{self, ink_on},
    view::{
        layouts::edge,
        library::{clickable, description},
        style::{MARGIN, Style, alpha},
    },
};
use gpui::{Context, Div, div, prelude::*, rgb};

impl Launcher {
    pub fn core_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        const LINE: f32 = 92.;
        const LIST: f32 = 600.;
        let Some(game) = self.current().cloned() else { return div() };
        let center = (s.units.0 * theme::CORE.0, s.units.1 * theme::CORE.1);
        let first = (self.motion.list.floor() as usize).saturating_sub(5);
        let mut items = Vec::new();
        for index in first..(first + 12).min(self.order.len()) {
            let Some(game) = self.row(index) else { continue };
            let offset = index as f32 - self.motion.list;
            let focus = 1. - offset.abs().min(1.);
            let y = center.1 - 38. + offset * LINE;
            let shown = edge(y, 76., 120., s.units.1 - 134.);
            if shown <= 0. {
                continue;
            }
            // A lista acompanha a curva do núcleo.
            let x = MARGIN + 70. - offset * offset * 5.5;
            let active = index == self.selected;
            let ink = if active { ink_on(s.accent) } else { rgb(s.theme.soft) };
            let item = div()
                .id(("jogo", index))
                .absolute()
                .left(s.px(x.max(24.)))
                .top(s.px(y))
                .w(s.px(LIST))
                .h(s.px(76.))
                .px(s.px(32.))
                .flex()
                .items_center()
                .justify_between()
                .gap(s.px(20.))
                .rounded_full()
                .border(s.px(2.))
                .border_color(alpha(s.accent, 0.25 + 0.75 * focus))
                .bg(if active { s.glow() } else { alpha(rgb(s.theme.panel), 0.8).into() })
                .text_color(ink)
                .font_family(s.theme.display)
                .text_size(s.px(27.))
                .opacity(shown * (1. - offset.abs() * 0.1).max(0.4))
                .child(div().flex_1().min_w_0().truncate().child(game.title.clone()))
                .child(self.mark(&game, ink, s));
            items.push(clickable(item, index, cx));
        }
        let cover = self
            .cover(&game, 300., 1.5, s)
            .child(self.spot())
            .absolute()
            .left(s.px(center.0 - 150.))
            .top(s.px(center.1 - 225.))
            .border(s.px(4.))
            .border_color(s.accent);
        // O texto fica entre a lista e a capa; em janela estreita, só o essencial cabe.
        let start = MARGIN + 70. + LIST + 50.;
        let room = center.0 - 150. - 50. - start;
        let text = (room > 260.).then(|| {
            let summary = self.summary(&game, s, room);
            div()
                .absolute()
                .left(s.px(start))
                .top(s.px(130.))
                .bottom(s.px(130.))
                .w(s.px(room))
                .flex()
                .flex_col()
                .justify_center()
                .gap(s.px(20.))
                .child(summary)
                .children(description(&game, s).map(|about| about.line_clamp(4)))
        });
        div().absolute().size_full().children(items).children(text).child(cover)
    }
}
