//! Telas cheias: a escolha de qual mostrar, o carrossel de arte, mais a prévia do navegador de arquivos.
use crate::ui::{
    Launcher,
    panels::{Panel, artwork::label, explorer::Purpose},
    theme::ink_on,
    view::style::{MARGIN, Style, alpha},
};
use gpui::{Animation, AnimationExt, AnyElement, Context, Div, ObjectFit, div, ease_out_quint, prelude::*, rgb};
use infinity::{files, model::ArtKind, t};
use std::time::Duration;

pub const TOP: f32 = 250.;

const DRAWER: f32 = 720.;

/// Altura das miniaturas do carrossel; a largura depende só do tipo de arte.
const STRIP: f32 = 190.;

/// Largura da miniatura e tamanho do preview, sempre os mesmos para cada tipo.
fn frames(kind: ArtKind) -> (f32, (f32, f32)) {
    match kind {
        ArtKind::Cover => (127., (340., 510.)),
        ArtKind::Square => (190., (510., 510.)),
        ArtKind::Hero => (338., (1340., 480.)),
        ArtKind::Logo => (338., (1000., 440.)),
    }
}

pub fn heading(title: &str, about: &str, s: Style) -> Div {
    div()
        .absolute()
        .top(s.px(84.))
        .left(s.px(MARGIN))
        .right(s.px(MARGIN))
        .flex()
        .flex_col()
        .gap(s.px(10.))
        .child(div().font_family(s.theme.display).text_size(s.px(54.)).truncate().child(title.to_string()))
        .child(div().h(s.px(32.)).text_color(rgb(s.theme.muted)).child(about.to_string()))
}

pub fn toggle(on: bool, active: bool, s: Style) -> Div {
    let track = match (on, active) {
        (true, true) => ink_on(s.accent),
        (true, false) => s.accent,
        // O véu claro sumiria sobre o destaque.
        (false, true) => alpha(ink_on(s.accent), 0.35),
        (false, false) => s.veil(0x40),
    };
    let knob = match (on, active) {
        (true, true) => s.accent,
        // Sempre legível sobre a cor principal, que pode ser clara.
        (true, false) => ink_on(s.accent),
        (false, _) => rgb(s.theme.text),
    };
    div()
        .flex_shrink_0()
        .w(s.px(68.))
        .h(s.px(36.))
        .p(s.px(5.))
        .rounded_full()
        .bg(track)
        .flex()
        .when(on, |d| d.justify_end())
        .child(div().size(s.px(26.)).rounded_full().bg(knob))
}

/// Quadro de tamanho fixo: a imagem preenche e o que sobra é cortado. Logos aparecem inteiros.
pub fn frame(picture: Option<gpui::Img>, kind: ArtKind, s: Style) -> Div {
    let fit = if kind == ArtKind::Logo { ObjectFit::Contain } else { ObjectFit::Cover };
    div()
        .size_full()
        .rounded(s.px(8.))
        .overflow_hidden()
        .bg(rgb(s.theme.tile))
        .when(kind == ArtKind::Logo, |d| d.p(s.px(18.)))
        .children(picture.map(|image| image.size_full().object_fit(fit)))
}

impl Launcher {
    /// A tela cheia mais recente continua visível atrás de uma gaveta aberta por ela.
    pub fn screen(&mut self, s: Style, cx: &mut Context<Self>) -> Option<AnyElement> {
        let index = self.panels.screen()?;
        let (name, content) = match &self.panels[index] {
            Panel::Settings { section, inside, selected } => {
                ("configurações", self.settings_view(*section, *inside, *selected, s, cx))
            }
            Panel::Setup { step, selected } => ("assistente", self.setup_view(*step, *selected, s, cx)),
            Panel::Web => ("página", self.web_view(s, cx)),
            Panel::Page { .. } => ("detalhes", self.page_view(index, s, cx)?),
            Panel::Product { .. } => ("produto", self.product_view(index, s, cx)?),
            Panel::Achievements { .. } => ("conquistas", self.achievements_view(index, s, cx)?),
            _ => ("carrossel", self.artwork_view(index, s, cx)?),
        };
        let enter = Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint());
        // A arte vem antes do desenho do tema: por cima, ela o cortaria em uma linha onde termina.
        let art = matches!(self.panels[index], Panel::Page { .. } | Panel::Product { .. }).then(|| self.backdrop(s));
        let view = div().absolute().size_full().occlude().bg(rgb(s.theme.ground));
        let view = view.children(art).child(self.decor(s)).child(content);
        Some(view.with_animation(name, enter, |view, t| view.opacity(t)).into_any_element())
    }

    fn artwork_view(&mut self, index: usize, s: Style, cx: &mut Context<Self>) -> Option<Div> {
        const GAP: f32 = 20.;
        const FLOOR: f32 = 140.;
        let Panel::Artwork { id, kind, found, searching, selected, .. } = &self.panels[index] else { return None };
        let (kind, selected, searching, found) = (*kind, *selected, *searching, found.clone());
        let title = self.library.get(id).map(|game| game.title.clone()).unwrap_or_default();
        let (width, preview) = frames(kind);
        let step = width + GAP;
        // Só o que aparece na tela, com a imagem selecionada no centro.
        let around = (s.units.0 / 2. / step) as usize + 2;
        let center = self.motion.art.round() as usize;
        let mut tiles = Vec::new();
        for place in center.saturating_sub(around)..=(center + around).min(found.len()) {
            let active = place == selected;
            let image = place.checked_sub(1).map(|index| found[index].thumb.clone());
            let picture = self.picture(&image, kind);
            let x = s.units.0 / 2. - width / 2. + (place as f32 - self.motion.art) * step;
            tiles.push(
                div()
                    .id(("arte", place))
                    .absolute()
                    .left(s.px(x))
                    .bottom(s.px(FLOOR))
                    .cursor_pointer()
                    .w(s.px(width))
                    .h(s.px(STRIP))
                    .p(s.px(5.))
                    .rounded(s.px(12.))
                    .when(active, |d| d.bg(s.glow()))
                    .when(!active, |d| d.opacity(0.55).hover(|d| d.opacity(0.9)))
                    .child(frame(picture, kind, s).when(place == 0, |d| {
                        d.flex().items_center().justify_center().text_center().text_size(s.px(19.)).child(
                            if matches!(kind, ArtKind::Cover | ArtKind::Square) {
                                t!("Arquivo")
                            } else {
                                t!("Escolher um arquivo")
                            },
                        )
                    }))
                    .on_click(cx.listener(move |launcher, _, window, cx| {
                        // O primeiro clique mostra; o segundo usa.
                        if active {
                            launcher.confirm_row(place, window, cx);
                        } else if let Some(row) = launcher.panels.last_mut().and_then(Panel::selected_mut) {
                            *row = place;
                            cx.notify();
                        }
                    })),
            );
        }
        let chosen = selected.checked_sub(1).and_then(|index| found.get(index)).cloned();
        let status = match (&chosen, searching, found.len()) {
            (Some(image), searching, count) => {
                t!(
                    "{selected} de {count}{more} · {source}",
                    selected,
                    count,
                    more = if searching { "…" } else { "" },
                    source = image.source
                )
            }
            (None, true, 0) => t!("Procurando na loja, no SteamGridDB e na IGN…").into(),
            (None, false, 0) => t!("Nenhuma fonte tem essa arte. Você pode usar um arquivo do PC.").into(),
            _ => t!("Uma imagem sua, de qualquer pasta deste PC.").into(),
        };
        let picture = self.picture(&chosen.as_ref().map(|image| image.thumb.clone()), kind);
        let enter = Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint());
        let preview = frame(picture, kind, s)
            .w(s.px(preview.0))
            .h(s.px(preview.1))
            .when(chosen.is_none(), |d| {
                d.flex().items_center().justify_center().text_color(rgb(s.theme.muted)).child(if searching {
                    t!("Procurando…")
                } else {
                    t!("Escolher um arquivo")
                })
            })
            .with_animation(("preview", selected), enter, |d, t| d.opacity(0.4 + 0.6 * t));
        Some(
            div()
                .absolute()
                .size_full()
                .child(heading(&t!("Trocar {art} de {title}", art = label(kind), title), &status, s))
                .child(
                    div()
                        .absolute()
                        .top(s.px(200.))
                        .bottom(s.px(FLOOR + STRIP + 20.))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(preview),
                )
                .children(tiles),
        )
    }

    /// Imagem selecionada no navegador de arquivos, ao lado da gaveta.
    pub fn file_preview(&mut self, s: Style) -> Option<Div> {
        let Some(Panel::Files { purpose: Purpose::Art(_, kind), entries, selected, .. }) = self.panels.last() else {
            return None;
        };
        let entry = entries.get(*selected).filter(|entry| matches!(entry.kind, files::Kind::File(_)))?;
        let (kind, path) = (*kind, entry.path.clone());
        let image = self.picture(&Some(path), kind)?;
        let room = s.units.0 - DRAWER;
        let (width, height) = match kind {
            ArtKind::Cover => (440., 660.),
            ArtKind::Square => (560., 560.),
            _ => (room - 160., (room - 160.) * 0.5),
        };
        Some(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(s.px(room))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(s.px(width)).h(s.px(height)).child(image.size_full().object_fit(ObjectFit::Contain))),
        )
    }
}
