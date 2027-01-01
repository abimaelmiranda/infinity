//! Loja, preço e desconto, do mesmo jeito nos resultados e na página do jogo.
use crate::ui::{
    icons,
    view::style::{Style, alpha},
};
use gpui::{Div, FontWeight, Rgba, div, prelude::*, rgb};
use infinity::shop::{Offer, Sale};

const GREEN: u32 = 0x3f9b57;

/// Desconto, preço cheio riscado e preço de agora.
pub fn price(offer: &Offer, ink: Rgba, size: f32, s: Style) -> Div {
    let paid = match &offer.sale {
        Sale::Paid(price) => price
            .discount()
            .filter(|_| !price.currency.is_empty() || price.full_label != price.now_label)
            .map(|percent| (percent, price.full_label.clone())),
        _ => None,
    };
    let closed = offer.sale == Sale::Closed;
    div()
        .flex()
        .items_center()
        .gap(s.px(size * 0.45))
        .text_size(s.px(size))
        .children(paid.map(|(percent, full)| {
            div()
                .flex()
                .items_center()
                .gap(s.px(size * 0.45))
                .text_size(s.px(size * 0.8))
                .child(
                    div()
                        .px(s.px(size * 0.35))
                        .rounded(s.px(5.))
                        .bg(rgb(GREEN))
                        .text_color(rgb(0xffffff))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("-{percent}%")),
                )
                .child(div().line_through().text_color(alpha(ink, 0.6)).child(full))
        }))
        .child(
            div()
                .text_color(alpha(ink, if closed { 0.6 } else { 1. }))
                .when(!closed, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(offer.sale.label()),
        )
}

/// Uma oferta em uma linha: ícone da loja à esquerda e preço ao lado.
pub fn line(offer: &Offer, ink: Rgba, s: Style) -> Div {
    div()
        .flex()
        .items_center()
        .gap(s.px(12.))
        .child(icons::of_source(offer.source).view(24., ink, s))
        .child(price(offer, ink, 21., s))
}
