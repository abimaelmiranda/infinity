//! Página de um jogo à venda: o mesmo desenho dos detalhes, com as ofertas no lugar dos botões.
use super::offer::price;
use crate::ui::{
    Launcher,
    icons::{self, Press},
    panels::Panel,
    theme::ink_on,
    view::{
        page::{COVER, group},
        screens::frame,
        style::{MARGIN, Style, alpha},
    },
    web,
};
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, rgb};
use infinity::{
    model::ArtKind,
    shop::{Offer, Product},
    t,
};

impl Launcher {
    pub fn product_hints(&self) -> Vec<(Press, &'static str)> {
        let outside = self.chosen_offer().map_or(t!("Abrir na loja"), web::outside);
        let inside = t!("Abrir a página aqui");
        let (first, second) = if self.buys_inside() { (inside, outside) } else { (outside, inside) };
        let mut list = vec![(Press::Confirm, first)];
        if self.uses_web() {
            list.push((Press::Options, second));
        }
        list.push((Press::Back, t!("Voltar")));
        list
    }

    pub fn product_view(&mut self, index: usize, s: Style, cx: &mut Context<Self>) -> Option<Div> {
        let Panel::Product { id, selected } = &self.panels[index] else { return None };
        let (selected, product) = (*selected, self.shop.product(id)?.clone());
        let cover = self.picture(&product.art.cover, ArtKind::Cover);
        let backdrop = self.backdrop(s);
        Some(
            div().absolute().size_full().child(backdrop).child(
                div()
                    .absolute()
                    .left(s.px(MARGIN))
                    .right(s.px(MARGIN))
                    .bottom(s.px(124.))
                    .flex()
                    .items_end()
                    .gap(s.px(48.))
                    .child(div().flex_shrink_0().w(s.px(COVER.0)).h(s.px(COVER.1)).child(frame(
                        cover,
                        ArtKind::Cover,
                        s,
                    )))
                    .child(self.product_story(&product, selected, s, cx))
                    .child(product_facts(&product, s)),
            ),
        )
    }

    fn product_story(&self, product: &Product, selected: usize, s: Style, cx: &mut Context<Self>) -> Div {
        let offers = product.offers.iter().enumerate();
        let offers = offers.map(|(index, offer)| {
            let owned = self.owns(product, offer.source);
            offer_row(offer, index, index == selected, owned, self.buys_inside(), s, cx)
        });
        div()
            .flex_1()
            .min_w_0()
            .max_w(s.px(960.))
            .flex()
            .flex_col()
            .gap(s.px(22.))
            .child(
                div()
                    .font_family(s.theme.display)
                    .font_weight(FontWeight::BOLD)
                    .text_size(s.px(56.))
                    .line_height(s.px(66.))
                    .line_clamp(2)
                    .child(product.title.clone()),
            )
            .child(
                div()
                    .text_size(s.px(23.))
                    .line_height(s.px(34.))
                    .line_clamp(5)
                    .text_color(rgb(s.theme.soft))
                    .child(product.about.clone()),
            )
            .child(div().flex().flex_col().gap(s.px(10.)).children(offers))
    }
}

fn offer_row(
    offer: &Offer,
    index: usize,
    active: bool,
    owned: bool,
    inside: bool,
    s: Style,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
    let note = match &offer.bundle {
        _ if owned => t!("já está na sua biblioteca").into(),
        Some(bundle) => t!("no pacote {bundle}", bundle),
        None if inside || offer.has_app() => String::new(),
        None => t!("abre no navegador").into(),
    };
    div()
        .id(("oferta", index))
        .cursor_pointer()
        .h(s.px(84.))
        .px(s.px(28.))
        .flex()
        .items_center()
        .gap(s.px(20.))
        .rounded(s.px(s.theme.radius.min(14.)))
        .text_color(ink)
        .bg(if active { s.glow() } else { s.veil(0x1c).into() })
        .when(!active, |d| d.hover(|d| d.bg(s.veil(0x30))))
        .child(icons::of_source(offer.source).view(36., ink, s))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(s.px(26.)).font_weight(FontWeight::SEMIBOLD).child(offer.source.label()))
                .when(!note.is_empty(), |d| {
                    d.child(div().text_size(s.px(18.)).text_color(alpha(ink, 0.7)).truncate().child(note))
                }),
        )
        .child(price(offer, ink, 28., s).flex_none())
        .on_click(cx.listener(move |launcher, _, window, cx| launcher.confirm_row(index, window, cx)))
}

fn product_facts(product: &Product, s: Style) -> Div {
    let facts = vec![
        (t!("Desenvolvedora"), product.developer.clone()),
        (t!("Publicadora"), product.publisher.clone()),
        (t!("Lançamento"), product.released.clone()),
        (t!("Gêneros"), product.genres.clone()),
    ];
    div()
        .flex_shrink_0()
        .w(s.px(500.))
        .p(s.px(28.))
        .rounded(s.px(s.theme.radius.min(14.)))
        .bg(alpha(rgb(s.theme.panel), 0.86))
        .children(group(t!("Sobre o jogo"), facts, s))
}
