//! Categorias na horizontal e jogos na vertical.
use crate::ui::{
    Launcher, icons,
    view::{
        layouts::edge,
        library::{clickable, description},
        style::{MARGIN, Style, alpha},
    },
};
use gpui::{Context, Div, ObjectFit, Stateful, div, prelude::*, rgb};
use infinity::{model::Game, settings::CoverShape};

/// Onde as categorias e os jogos se cruzam.
pub const CROSS_X: f32 = 420.;

pub const CROSS_Y: f32 = 330.;

/// Largura e altura da capa na lista e no jogo selecionado.
fn sizes(shape: CoverShape) -> [(f32, f32); 2] {
    match shape {
        CoverShape::Square => [(84., 84.), (160., 160.)],
        CoverShape::Tall => [(62., 93.), (160., 240.)],
        CoverShape::Wide => [(144., 81.), (300., 169.)],
    }
}

impl Launcher {
    pub fn categories(&self, s: Style, cx: &mut Context<Self>) -> Div {
        const STEP: f32 = 190.;
        let items = self.tabs().into_iter().enumerate().filter_map(|(index, tab)| {
            let offset = index as f32 - self.motion.tabs;
            let focus = 1. - offset.abs().min(1.);
            let x = CROSS_X + offset * STEP;
            if x < -80. || x > s.units.0 + 80. {
                return None;
            }
            Some(
                div()
                    .id(("aba", index))
                    .cursor_pointer()
                    .absolute()
                    .left(s.px(x - 95.))
                    .top(s.px(CROSS_Y - 46.))
                    .w(s.px(190.))
                    .h(s.px(120.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .opacity(0.5 + 0.5 * focus)
                    .child(div().h(s.px(80.)).flex().items_center().child(icons::of_tab(tab).view(
                        50. + 22. * focus,
                        if focus > 0.5 { s.accent } else { rgb(s.theme.text) },
                        s,
                    )))
                    .child(div().text_size(s.px(22.)).opacity(focus).child(tab.label()))
                    .on_click(cx.listener(move |launcher, _, _, cx| launcher.click_tab(tab, cx))),
            )
        });
        div()
            .absolute()
            .size_full()
            .children(items)
            .child(div().absolute().top(s.px(44.)).right(s.px(MARGIN)).child(self.clock(s)))
    }

    pub fn cross_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        const TOP: f32 = CROSS_Y + 100.;
        const LINE: f32 = 108.;
        let first = (self.motion.list.floor() as usize).saturating_sub(3);
        let last = (first + 12).min(self.order.len());
        let shape = self.settings.cover_shape;
        let [small, big] = sizes(shape);
        // O texto fica alinhado em todas as linhas, à direita da capa maior.
        let text_x = big.0 / 2. + 34.;
        let slot = big.1 + 30.;
        let room = s.units.0 - CROSS_X - text_x - MARGIN;
        let mut items: Vec<Stateful<Div>> = Vec::new();
        for index in first..last {
            let Some(game) = self.row(index) else { continue };
            let offset = index as f32 - self.motion.list;
            let focus = 1. - offset.abs().min(1.);
            // Os anteriores ficam acima das categorias; o selecionado abre espaço embaixo delas.
            let y = if offset >= 1. {
                TOP + slot + (offset - 1.) * LINE
            } else if offset >= 0. {
                TOP + offset * slot
            } else if offset > -1. {
                TOP + offset * (TOP - CROSS_Y + 156.)
            } else {
                CROSS_Y - 156. + (offset + 1.) * LINE
            };
            let width = small.0 + (big.0 - small.0) * focus;
            let height = small.1 + (big.1 - small.1) * focus;
            let crossing = if offset < 0. && offset > -1. { (offset + 0.5).abs() * 2. } else { 1. };
            let shown = edge(y, height, 40., s.units.1 - 134.) * crossing;
            if shown <= 0. {
                continue;
            }
            let cover = match shape {
                CoverShape::Square => self.square(&game, width, s),
                CoverShape::Wide => self.plate(&game, width, height, s),
                CoverShape::Tall => self.cover(&game, width, height / width, s),
            };
            let cover = cover.when(focus > 0.5, |d| d.border(s.px(3.)).border_color(s.accent));
            let cover = cover.when(index == self.selected, |d| d.child(self.spot()));
            let text = div()
                .flex()
                .flex_col()
                .gap(s.px(10.))
                .w(s.px(room))
                .child(
                    div()
                        .font_family(s.theme.display)
                        .text_size(s.px(26. + 16. * focus))
                        .line_height(s.px(34. + 18. * focus))
                        .truncate()
                        .child(game.title.clone()),
                )
                .when(focus > 0.6, |d| {
                    // Uma linha só: se quebrasse, o texto invadiria o jogo de baixo.
                    let facts = self.facts(&game, s).flex_nowrap().whitespace_nowrap().overflow_hidden();
                    d.child(facts).children(description(&game, s).map(|about| about.max_w(s.px(880.))))
                });
            let item = div()
                .id(("jogo", index))
                .absolute()
                .left(s.px(CROSS_X - width / 2.))
                .top(s.px(y))
                .h(s.px(height))
                .flex()
                .items_center()
                .gap(s.px(text_x - width / 2.))
                .opacity(shown * (0.62 + 0.38 * focus))
                .child(cover)
                .child(text);
            items.push(clickable(item, index, cx));
        }
        div().absolute().size_full().children(items)
    }

    /// Quadro deitado: o fundo do jogo, escurecido para o logo aparecer. A imagem que já traz o nome fica como é.
    fn plate(&mut self, game: &Game, width: f32, height: f32, s: Style) -> Div {
        let radius = s.px(s.theme.radius);
        let picture = self.wide_picture(game);
        // Sem fundo, o quadro mostra a capa, que também tem o nome.
        let named = game.art.hero.is_none() || game.hero_has_title();
        let logo = if named { None } else { self.logo(&game.art.logo, s, (width * 0.76, height * 0.62)) };
        div()
            .flex_none()
            .w(s.px(width))
            .h(s.px(height))
            .rounded(radius)
            .overflow_hidden()
            .bg(rgb(s.theme.tile))
            .children(picture.map(|image| image.size_full().rounded(radius).object_fit(ObjectFit::Cover)))
            .children(logo.map(|logo| {
                let shade = div().absolute().top_0().left_0().size_full().rounded(radius);
                shade.flex().items_center().justify_center().bg(alpha(rgb(s.theme.ground), 0.42)).child(logo)
            }))
    }
}
