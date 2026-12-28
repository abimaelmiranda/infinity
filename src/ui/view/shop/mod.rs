//! Aba Loja: campo de busca e resultados.
mod offer;
mod product;

use crate::ui::{
    Launcher,
    icons::{self, Press},
    shop::{COLUMNS, Focus},
    theme::ink_on,
    view::style::{MARGIN, Style, alpha},
};
use gpui::{Context, Div, FontWeight, ObjectFit, Stateful, div, prelude::*, rgb};
use infinity::{model::ArtKind, shop::Product, t};
use offer::line;

const FIELD_TOP: f32 = 150.;
const TOP: f32 = 290.;
const CARD: f32 = 206.;
const GAP: f32 = 18.;

/// Espaço das dicas de botão no rodapé.
const FLOOR: f32 = 90.;

impl Launcher {
    pub fn shop_hints(&self) -> Vec<(Press, &'static str)> {
        let around = [(Press::Menu, t!("Menu")), (Press::Tabs, t!("Trocar aba"))];
        let here = match self.shop.focus {
            _ if self.shop.typing => {
                return vec![(Press::Confirm, t!("Ver resultados")), (Press::Back, t!("Parar de digitar"))];
            }
            Focus::Card(_) => [(Press::Confirm, t!("Ver preços")), (Press::Back, t!("Voltar à busca"))].to_vec(),
            Focus::Field if self.shop.query.is_empty() => vec![(Press::Confirm, t!("Digitar"))],
            Focus::Field => vec![(Press::Confirm, t!("Digitar")), (Press::Back, t!("Limpar"))],
        };
        here.into_iter().chain(around).collect()
    }

    pub fn shop_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        let fits = (((s.units.1 - TOP - FLOOR) / (CARD + GAP)) as usize).max(1);
        let count = self.shop.products.len();
        let (row, rows) = match self.shop.focus {
            Focus::Card(index) => (index / COLUMNS, count.div_ceil(COLUMNS)),
            Focus::Field => (0, count.div_ceil(COLUMNS)),
        };
        // Só rola quando a linha escolhida passaria do fim da tela.
        let first = (row + 1).saturating_sub(fits).min(rows.saturating_sub(fits));
        let width = (s.units.0 - 2. * MARGIN - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
        let mut cards = Vec::new();
        for index in first * COLUMNS..((first + fits) * COLUMNS).min(count) {
            let (row, column) = (index / COLUMNS - first, index % COLUMNS);
            let card = self.shop_card(index, s, cx);
            cards.push(
                card.absolute()
                    .top(s.px(TOP + row as f32 * (CARD + GAP)))
                    .left(s.px(MARGIN + column as f32 * (width + GAP)))
                    .w(s.px(width))
                    .h(s.px(CARD)),
            );
        }
        // Resultados da busca anterior ficam apagados até os novos chegarem.
        let results = div().absolute().size_full().when(self.shop.loading, |d| d.opacity(0.45)).children(cards);
        div().absolute().size_full().child(self.shop_field(s, cx)).children(self.shop_status(s)).child(results)
    }

    fn shop_field(&self, s: Style, cx: &mut Context<Self>) -> Stateful<Div> {
        let (typing, focused) = (self.shop.typing, self.shop.focus == Focus::Field);
        let border = if focused { s.accent } else { s.veil(0x30) };
        let text = match (self.shop.query.as_str(), typing) {
            (query, true) => format!("{query}▏"),
            ("", false) => t!("Buscar um jogo na Steam e na Epic").into(),
            (query, false) => query.into(),
        };
        let faint = self.shop.query.is_empty() && !typing;
        let ink = rgb(if faint { s.theme.muted } else { s.theme.text });
        div()
            .id("busca da loja")
            .cursor_pointer()
            .absolute()
            .top(s.px(FIELD_TOP))
            .left(s.px(MARGIN))
            .w(s.px(900.))
            .h(s.px(80.))
            .px(s.px(28.))
            .flex()
            .items_center()
            .gap(s.px(20.))
            .rounded(s.px(s.theme.radius.clamp(8., 40.)))
            .border(s.px(3.))
            .border_color(border)
            .bg(if typing { rgb(s.theme.ground) } else { s.veil(0x10) })
            .text_size(s.px(29.))
            .text_color(ink)
            .child(icons::SEARCH.view(34., if focused { s.accent } else { rgb(s.theme.muted) }, s))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .on_click(cx.listener(|launcher, _, _, cx| {
                launcher.shop.focus = Focus::Field;
                launcher.shop.typing = true;
                cx.notify();
            }))
    }

    /// O que dizer quando não há resultados para mostrar.
    fn shop_status(&self, s: Style) -> Option<Div> {
        let shop = &self.shop;
        let (title, text) = match &shop.problem {
            _ if shop.loading && shop.products.is_empty() => (t!("Procurando…").into(), String::new()),
            _ if shop.loading || !shop.products.is_empty() => return None,
            Some(problem) => (t!("As lojas não responderam").into(), format!("{problem}.")),
            None if shop.query.trim().chars().count() < 2 => (
                t!("Compare antes de comprar").into(),
                t!("O preço de cada loja aparece aqui; a compra é feita nela.").into(),
            ),
            None => {
                (String::from(t!("Nada com esse nome")), t!("Confira a escrita ou busque por menos palavras.").into())
            }
        };
        Some(
            div()
                .absolute()
                .top(s.px(400.))
                .left(s.px(MARGIN))
                .flex()
                .flex_col()
                .gap(s.px(16.))
                .child(div().w(s.px(72.)).h(s.px(6.)).bg(s.glow()))
                .child(div().font_family(s.theme.display).text_size(s.px(54.)).child(title))
                .child(div().text_size(s.px(26.)).text_color(rgb(s.theme.muted)).child(text)),
        )
    }

    fn shop_card(&mut self, index: usize, s: Style, cx: &mut Context<Self>) -> Stateful<Div> {
        let product: Product = self.shop.products[index].clone();
        let active = self.shop.focus == Focus::Card(index);
        let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
        let picture = self.picture(&product.art.cover, ArtKind::Cover);
        let radius = s.px(s.theme.radius.min(10.));
        let cover = div()
            .flex_none()
            .w(s.px(116.))
            .h(s.px(174.))
            .rounded(radius)
            .overflow_hidden()
            .bg(rgb(s.theme.tile))
            .children(picture.map(|image| image.size_full().rounded(radius).object_fit(ObjectFit::Cover)));
        let offers = product.offers.iter().map(|offer| line(offer, ink, s));
        div()
            .id(("produto", index))
            .cursor_pointer()
            .p(s.px(16.))
            .flex()
            .gap(s.px(22.))
            .rounded(s.px(s.theme.radius.min(14.)))
            .text_color(ink)
            .bg(if active { s.glow() } else { s.veil(0x12).into() })
            .when(!active, |d| d.hover(|d| d.bg(s.veil(0x20))))
            .child(cover)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(s.px(4.))
                            .child(
                                div()
                                    .text_size(s.px(25.))
                                    .line_height(s.px(31.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_clamp(2)
                                    .child(product.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(s.px(18.))
                                    .text_color(alpha(ink, 0.65))
                                    .truncate()
                                    .child(product.developer.clone()),
                            ),
                    )
                    .child(div().flex().flex_col().gap(s.px(6.)).children(offers)),
            )
            .on_click(cx.listener(move |launcher, _, _, cx| {
                let before = launcher.snapshot();
                launcher.shop.typing = false;
                launcher.open_product(index);
                launcher.react(before, true);
                cx.notify();
            }))
    }
}
