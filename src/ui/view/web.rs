//! A moldura da página da web. A página é outra janela, que fica no meio.
use crate::ui::{
    Launcher,
    view::style::{MARGIN, Style},
    web::TOP,
};
use gpui::{Context, Div, div, prelude::*, rgb};
use infinity::t;

impl Launcher {
    pub fn web_view(&self, s: Style, cx: &mut Context<Self>) -> Div {
        let (title, host) = self.web.name();
        let button = |id: &'static str| {
            let shape = div().id(id).cursor_pointer().flex_shrink_0().px(s.px(18.)).py(s.px(6.)).rounded(s.px(8.));
            shape.bg(s.veil(0x16)).hover(|d| d.bg(s.veil(0x2c)))
        };
        let outside = self.web.way_out().map(|label| {
            button("fora-do-app").child(label).on_click(cx.listener(|launcher, _, window, cx| {
                launcher.go_outside(window, cx);
                cx.notify();
            }))
        });
        let close = button("sair-da-pagina").child(t!("Sair")).on_click(cx.listener(|launcher, _, window, cx| {
            launcher.leave_web(window, cx);
            cx.notify();
        }));
        let bar = div()
            .absolute()
            .top_0()
            .w_full()
            .h(s.px(TOP))
            .px(s.px(MARGIN))
            .flex()
            .items_center()
            .gap(s.px(20.))
            .child(div().max_w(s.px(900.)).truncate().text_size(s.px(26.)).child(title.to_string()))
            .child(div().flex_1().truncate().text_color(rgb(s.theme.muted)).child(host.to_string()))
            .children(outside)
            .child(close);
        div().size_full().child(bar).when(!self.web.is_ready(), |d| {
            d.child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(s.theme.muted))
                    .child(t!("Abrindo a página…")),
            )
        })
    }
}
