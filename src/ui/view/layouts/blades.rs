//! Cada aba é uma lâmina.
use crate::ui::{
    Launcher, icons,
    theme::ink_on,
    view::{
        layouts::edge,
        library::{clickable, description},
        style::Style,
    },
};
use gpui::{Context, Div, FontWeight, ObjectFit, div, prelude::*, rgb};
use infinity::model::ArtKind;

/// Largura de cada lâmina fechada.
const BLADE: f32 = 88.;

impl Launcher {
    /// Onde termina a pilha de lâminas da esquerda.
    pub fn blades_left(&self) -> f32 {
        (self.motion.tabs + 1.) * BLADE
    }

    pub fn blades(&self, s: Style, cx: &mut Context<Self>) -> Div {
        let tabs = self.tabs();
        let count = tabs.len();
        let strips = tabs.into_iter().enumerate().map(|(index, tab)| {
            let active = tab == self.tab;
            // Cada lâmina atravessa a tela quando a seleção passa por ela.
            let open = (index as f32 - self.motion.tabs).clamp(0., 1.);
            let closed_left = index as f32 * BLADE;
            let closed_right = s.units.0 - (count - index) as f32 * BLADE;
            let ink = if active { ink_on(s.accent) } else { rgb(s.theme.soft) };
            let x = closed_left + (closed_right - closed_left) * open;
            div()
                .id(("aba", index))
                .cursor_pointer()
                .absolute()
                .left(s.px(x))
                .top_0()
                .bottom(s.px(84.))
                .w(s.px(BLADE - 4.))
                .pt(s.px(150.))
                .flex()
                .flex_col()
                .items_center()
                .gap(s.px(18.))
                .map(|d| if open < 0.5 { d.rounded_br(s.px(44.)) } else { d.rounded_bl(s.px(44.)) })
                .bg(if active { s.glow() } else { s.veil(0x24).into() })
                .text_color(ink)
                .hover(|d| d.opacity(0.85))
                .child(icons::of_tab(tab).view(38., ink, s))
                .child(div().text_size(s.px(15.)).font_weight(FontWeight::SEMIBOLD).child(tab.label()))
                .on_click(cx.listener(move |launcher, _, _, cx| launcher.click_tab(tab, cx)))
        });
        let left = self.blades_left() + 48.;
        div().absolute().size_full().children(strips).child(
            div()
                .absolute()
                .top(s.px(48.))
                .left(s.px(left))
                .w(s.px(s.units.0 - count as f32 * BLADE - 96.))
                .flex()
                .items_center()
                .justify_between()
                .child(div().font_family(s.theme.display).text_size(s.px(50.)).child(self.tab.label()))
                .child(self.clock(s)),
        )
    }

    pub fn blades_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        const TOP: f32 = 160.;
        const LINE: f32 = 92.;
        let Some(game) = self.current().cloned() else { return div() };
        let left = self.blades_left() + 48.;
        let width = s.units.0 - self.tabs().len() as f32 * BLADE - 96.;
        let list = (width * 0.44).min(560.);
        let detail = width - list - 48.;
        let lines = ((s.units.1 - 84. - TOP) / LINE).floor();
        // O destaque anda pela lista, que só rola perto das pontas.
        let top_line = (self.motion.list - (lines / 2.).floor()).clamp(0., (self.order.len() as f32 - lines).max(0.));
        let mut items = Vec::new();
        for index in top_line as usize..(top_line as usize + lines as usize + 1).min(self.order.len()) {
            let Some(game) = self.row(index) else { continue };
            let y = TOP + (index as f32 - top_line) * LINE;
            let shown = edge(y, LINE - 8., TOP, s.units.1 - 84.);
            let active = index == self.selected;
            let cover = self.cover(&game, 46., 1.5, s);
            let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
            let item = div()
                .id(("jogo", index))
                .absolute()
                .left(s.px(left))
                .top(s.px(y))
                .w(s.px(list))
                .h(s.px(LINE - 8.))
                .px(s.px(10.))
                .flex()
                .items_center()
                .gap(s.px(20.))
                .rounded(s.px(s.theme.radius))
                .opacity(shown)
                .text_size(s.px(25.))
                .bg(if active { s.glow() } else { s.veil(0x0f).into() })
                .text_color(ink)
                .when(!active, |d| d.hover(|d| d.bg(s.veil(0x1c))))
                .child(cover)
                .child(div().flex_1().min_w_0().truncate().child(game.title.clone()))
                .child(self.mark(&game, ink, s));
            items.push(clickable(item, index, cx));
        }
        let hero = self.backdrop.current.clone();
        let picture = self.picture(&hero, ArtKind::Hero);
        let radius = s.px(s.theme.radius + 6.);
        let screen = div()
            .w_full()
            .h(s.px((detail * 0.5).min(400.)))
            .rounded(radius)
            .overflow_hidden()
            .bg(rgb(s.theme.tile))
            .children(picture.map(|image| image.size_full().rounded(radius).object_fit(ObjectFit::Cover)))
            .child(self.spot());
        let detail = div()
            .absolute()
            .left(s.px(left + list + 48.))
            .top(s.px(TOP))
            .w(s.px(detail))
            .flex()
            .flex_col()
            .gap(s.px(24.))
            .child(screen)
            .child(self.summary(&game, s, detail))
            .children(description(&game, s).map(|about| about.line_clamp(4)));
        div().absolute().size_full().children(items).child(detail)
    }
}
