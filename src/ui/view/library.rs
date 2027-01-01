//! Fileira, grade e as peças que todos os layouts usam para mostrar um jogo.
use crate::ui::{
    Launcher,
    view::{
        style::{MARGIN, Style, alpha},
        text::shorten,
    },
};
use gpui::{
    Animation, AnimationExt, BoxShadow, Context, Div, MouseButton, ObjectFit, Stateful, div, point, prelude::*, px,
    relative, rgb,
};
use infinity::{
    model::{ArtKind, Game},
    settings::{CardSize, RowPlace},
    sound::Cue,
    t,
    tab::Tab,
};
use std::time::Duration;

const CARD: f32 = 200.;

pub const STEP: f32 = 220.;

const GROW: f32 = 40.;

const GRID_TOP: f32 = 210.;

/// Um clique seleciona, o segundo joga e o direito abre as opções.
pub fn clickable(item: Stateful<Div>, index: usize, cx: &mut Context<Launcher>) -> Stateful<Div> {
    item.cursor_pointer()
        .on_click(cx.listener(move |launcher, _, _, cx| {
            launcher.pad = None;
            launcher.cue(if launcher.selected == index { Cue::Launch } else { Cue::Move });
            if launcher.selected == index {
                launcher.play_selected();
            } else {
                launcher.select(index, cx);
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |launcher, _, _, cx| {
                let before = launcher.snapshot();
                launcher.select(index, cx);
                launcher.open_options();
                launcher.react(before, false);
                cx.notify();
            }),
        )
}

pub fn description(game: &Game, s: Style) -> Option<Div> {
    (!game.description.is_empty()).then(|| {
        div()
            .text_size(s.px(22.))
            .line_height(s.px(32.))
            .text_color(rgb(s.theme.soft))
            .line_clamp(2)
            .child(shorten(&game.description, 150))
    })
}

pub fn bar(fraction: f32, s: Style) -> Div {
    let track = div().h(s.px(10.)).rounded_full().overflow_hidden().bg(s.veil(0x40));
    track.child(div().h_full().w(relative(fraction)).rounded_full().bg(s.glow()))
}

impl Launcher {
    pub(super) fn card_scale(&self) -> f32 {
        match self.settings.card_size {
            CardSize::Small => 0.8,
            CardSize::Medium => 1.,
            CardSize::Large => 1.15,
        }
    }

    /// Quantas capas cabem em uma linha da grade.
    pub fn grid_columns(&self, s: Style) -> usize {
        let scale = self.card_scale();
        (((s.units.0 - 2. * MARGIN + (STEP - CARD) * scale) / (STEP * scale)) as usize).max(1)
    }

    pub fn home(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        let Some(game) = self.current().cloned() else { return div() };
        let c = self.card_scale();
        let (card, step, grow) = (CARD * c, STEP * c, GROW * c);
        let tall = (card + grow) * 1.5;
        let top = match self.settings.row {
            RowPlace::Top => 170.,
            RowPlace::Middle => 430.,
            RowPlace::Bottom => s.units.1 - 100. - tall,
        };
        let bottom = s.units.1 - top - tall;
        let first = (self.motion.list.floor() as usize).saturating_sub(1);
        let visible = (s.units.0 / step) as usize + 3;
        let mut cards = Vec::new();
        for index in first..(first + visible).min(self.order.len()) {
            let offset = index as f32 - self.motion.list;
            let focus = 1. - offset.abs().min(1.);
            let width = card + grow * focus;
            let x = MARGIN + offset * step + grow * offset.clamp(0., 1.);
            // Com a fileira em cima, os quadros crescem para baixo.
            let quadro = self.card(index, width, focus, s, cx).absolute().left(s.px(x));
            cards.push(match self.settings.row {
                RowPlace::Top => quadro.top(s.px(top)),
                _ => quadro.bottom(s.px(bottom)),
            });
        }
        let (summary, about) = (self.summary(&game, s, 860.), description(&game, s));
        let text = div().absolute().left(s.px(MARGIN)).flex().flex_col().gap(s.px(18.)).w(s.px(860.));
        let view = div().absolute().size_full();
        let view = match self.settings.row {
            RowPlace::Top => view.child(text.top(s.px(top + tall + 40.)).child(summary).children(about)),
            RowPlace::Bottom => view.child(text.bottom(s.px(bottom + tall + 40.)).child(summary).children(about)),
            RowPlace::Middle => view.child(text.bottom(s.px(bottom + tall + 40.)).child(summary)).children(
                about.map(|about| about.absolute().left(s.px(MARGIN)).w(s.px(860.)).top(s.px(top + tall + 32.))),
            ),
        };
        view.children(cards)
    }

    pub fn grid_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        let first_row = (self.motion.list.floor() as usize).saturating_sub(1);
        let c = self.card_scale();
        let (card, step, line) = (CARD * c, STEP * c, 32. + 300. * c);
        let rows = (s.units.1 / line) as usize + 3;
        // Centraliza as colunas no espaço que sobra.
        let left = (s.units.0 - self.columns as f32 * step + step - card) / 2.;
        let mut cards = Vec::new();
        for index in first_row * self.columns..((first_row + rows) * self.columns).min(self.order.len()) {
            let (row, column) = (index / self.columns, index % self.columns);
            let focus = if index == self.selected { 1. } else { 0. };
            let grow = 14. * focus;
            cards.push(
                self.card(index, card + grow, focus, s, cx)
                    .absolute()
                    .left(s.px(left + column as f32 * step - grow / 2.))
                    .top(s.px(12. + (row as f32 - self.motion.list) * line - grow * 0.75)),
            );
        }
        let title = self.current().map(|game| game.title.clone()).unwrap_or_default();
        let count = self.order.len();
        let heading = if self.searching || !self.query.is_empty() {
            let cursor = if self.searching { "▏" } else { "" };
            t!("Busca: {query}{cursor}", query = self.query, cursor)
        } else {
            title
        };
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .top(s.px(GRID_TOP - 20.))
                    .bottom(s.px(76.))
                    .w_full()
                    .overflow_hidden()
                    .child(div().absolute().top(s.px(20.)).size_full().children(cards)),
            )
            .child(
                div()
                    .absolute()
                    .top(s.px(118.))
                    .left(s.px(left))
                    .right(s.px(left))
                    .flex()
                    .justify_between()
                    .items_end()
                    .child(
                        div()
                            .font_family(s.theme.display)
                            .text_size(s.px(40.))
                            .max_w(s.px(1300.))
                            .truncate()
                            .child(heading),
                    )
                    .child(div().text_color(rgb(s.theme.muted)).child(t!(
                        "{selected} de {count}",
                        selected = self.selected + 1,
                        count
                    ))),
            )
    }

    fn card(&mut self, index: usize, width: f32, focus: f32, s: Style, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let Some(game) = self.library.get(&self.order[index]) else { return div().id(("jogo", index)) };
        let (cover, title, installed) = (game.art.cover.clone(), game.title.clone(), game.installed);
        let progress = self.install_status(&game.id).filter(|_| !installed).map(|(_, fraction)| fraction);
        let radius = s.px(s.theme.radius);
        let picture = self.picture(&cover, ArtKind::Cover);
        let quadro = div()
            .id(("jogo", index))
            .cursor_pointer()
            .w(s.px(width))
            .h(s.px(width * 1.5))
            .rounded(radius)
            .bg(rgb(s.theme.tile))
            .when(focus > 0.02, |d| {
                d.shadow(vec![BoxShadow {
                    color: alpha(s.accent, 0.5 * focus).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: s.px(46.),
                    spread_radius: s.px(4.),
                    inset: false,
                }])
            })
            .child(match picture {
                Some(image) => div()
                    .size_full()
                    .child(image.size_full().rounded(radius).object_fit(ObjectFit::Cover))
                    .with_animation(("capa", index), Animation::new(Duration::from_millis(240)), |d, t| d.opacity(t))
                    .into_any_element(),
                None => div()
                    .size_full()
                    .p(s.px(18.))
                    // Deixa lugar para a barra do download.
                    .when(progress.is_some(), |d| d.pb(s.px(32.)))
                    .flex()
                    .items_end()
                    .font_family(s.theme.display)
                    .text_size(s.px(26.))
                    .line_height(s.px(30.))
                    .child(div().w_full().line_clamp(5).child(title))
                    .into_any_element(),
            })
            .when(index == self.selected, |d| d.child(self.spot()))
            .when(focus > 0.02, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(s.px(-7.))
                        .left(s.px(-7.))
                        .right(s.px(-7.))
                        .bottom(s.px(-7.))
                        .rounded(s.px(s.theme.radius + 5.))
                        .border(s.px(4.))
                        .border_color(alpha(s.accent, focus)),
                )
            })
            .when_some(progress, |d, fraction| {
                d.child(bar(fraction, s).absolute().bottom(s.px(12.)).left(s.px(12.)).right(s.px(12.)))
            })
            // Marca discreta do que já está no disco.
            .when(installed, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(s.px(10.))
                        .right(s.px(10.))
                        .size(s.px(14.))
                        .rounded_full()
                        .border(s.px(2.))
                        .border_color(rgb(s.theme.ground))
                        .bg(rgb(0x7fd18b)),
                )
            });
        clickable(quadro, index, cx)
    }

    pub fn empty(&self, s: Style) -> Div {
        let (title, text) = if !self.query.is_empty() || self.searching {
            (t!("Busca: {query}{cursor}", query = self.query, cursor = "▏"), t!("Nenhum jogo com esse nome."))
        } else if self.settings.filters.count() > 0 && self.tab != Tab::Hidden {
            (t!("Nenhum jogo com esses filtros").into(), t!("Abra Buscar e filtrar para mudar ou limpar os filtros."))
        } else if self.syncing > 0 {
            (t!("Montando sua biblioteca").into(), t!("Lendo Steam e Epic neste PC."))
        } else {
            match self.tab {
                Tab::Installed => (t!("Nada instalado ainda").into(), t!("Escolha um jogo em Jogos para instalar.")),
                Tab::Favorites => (t!("Sem favoritos").into(), t!("Marque um jogo com Y ou F.")),
                Tab::Epic => (t!("Nenhum jogo da Epic").into(), t!("Conecte a conta Epic Games no menu.")),
                Tab::Hidden => (t!("Nenhum jogo oculto").into(), t!("O que você ocultar aparece aqui.")),
                _ => (
                    t!("Sua biblioteca está vazia").into(),
                    t!("Abra o menu para conectar uma conta ou adicionar um jogo."),
                ),
            }
        };
        div()
            .absolute()
            .flex()
            .flex_col()
            .gap(s.px(16.))
            .child(div().w(s.px(72.)).h(s.px(6.)).bg(s.glow()))
            .child(div().font_family(s.theme.display).text_size(s.px(60.)).child(title))
            .child(div().text_size(s.px(26.)).text_color(rgb(s.theme.muted)).child(text))
    }
}
