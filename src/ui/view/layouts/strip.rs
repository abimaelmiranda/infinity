//! Faixa de ícones em cima, com o jogo escolhido ocupando o resto da tela.
use crate::ui::{
    Launcher,
    theme::ink_on,
    view::{
        library::{clickable, description},
        style::{MARGIN, Style},
    },
};
use gpui::{Context, Div, div, prelude::*, rgb};

const TOP: f32 = 138.;
/// Lado das capas no tamanho médio: as da faixa e a escolhida.
const SMALL: f32 = 156.;
const BIG: f32 = 240.;
const GAP: f32 = 18.;

impl Launcher {
    pub fn strip_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        let Some(current) = self.current().cloned() else { return div() };
        let scale = self.card_scale();
        let (small, big) = (SMALL * scale, BIG * scale);
        let step = small + GAP;
        let first = (self.motion.list.floor() as usize).saturating_sub(1);
        let visible = (s.units.0 / step) as usize + 3;
        let mut icons = Vec::new();
        for index in first..(first + visible).min(self.order.len()) {
            let Some(game) = self.row(index) else { continue };
            let offset = index as f32 - self.motion.list;
            let focus = 1. - offset.abs().min(1.);
            let width = small + (big - small) * focus;
            let x = MARGIN + offset * step + (big - small) * offset.clamp(0., 1.);
            let icon = div()
                .id(("jogo", index))
                .absolute()
                .left(s.px(x))
                .top(s.px(TOP))
                // Os que já passaram somem na borda.
                .opacity((1. + offset * 0.75).clamp(0., 1.))
                .rounded(s.px(s.theme.radius + 6.))
                .when(focus > 0.5, |d| d.p(s.px(5.)).border(s.px(3.)).border_color(s.accent))
                .child(
                    self.square(&game, if focus > 0.5 { width - 16. } else { width }, s)
                        .when(index == self.selected, |d| d.child(self.spot())),
                );
            icons.push(clickable(icon, index, cx));
        }
        let name = div()
            .absolute()
            .left(s.px(MARGIN + big + GAP + 4.))
            .top(s.px(TOP + small + 16.))
            .w(s.px(1100.))
            .truncate()
            .text_size(s.px(34.))
            .child(current.title.clone());
        let label = self.play_label(&current);
        let play = div()
            .id("jogar")
            .cursor_pointer()
            .px(s.px(64.))
            .py(s.px(15.))
            .rounded_full()
            .bg(s.glow())
            .text_color(ink_on(s.accent))
            .text_size(s.px(26.))
            .child(label)
            .on_click(cx.listener(|launcher, _, _, cx| {
                launcher.play_selected();
                cx.notify();
            }));
        let about = div()
            .absolute()
            .left(s.px(MARGIN))
            .bottom(s.px(122.))
            .w(s.px(1000.))
            .flex()
            .flex_col()
            .items_start()
            .gap(s.px(24.))
            .child(self.summary(&current, s, 1000.))
            .children(description(&current, s).map(|text| text.text_color(rgb(s.theme.soft))))
            .child(play);
        div().absolute().size_full().children(icons).child(name).child(about)
    }
}
