//! Tela cheia com tudo que se sabe de um jogo.
use crate::ui::{
    Launcher, icons,
    panels::Panel,
    theme::ink_on,
    view::{
        library::bar,
        screens::frame,
        style::{MARGIN, Style, alpha},
        text::{ago, bytes, middle, played},
    },
};
use gpui::{Context, Div, FontWeight, div, prelude::*, rgb};
use infinity::{
    model::{ArtKind, Game, now},
    t,
};

pub(super) const COVER: (f32, f32) = (260., 390.);

/// Altura de uma linha da descrição.
const LINE: f32 = 34.;

/// Linhas da descrição que cabem; o que passar disso rola.
const LINES: f32 = 5.;

/// Quanto a descrição anda por toque: linhas inteiras, para nenhuma ficar cortada.
pub const SCROLL: f32 = 3. * LINE;

fn caption(text: &'static str, s: Style) -> Div {
    div().text_size(s.px(20.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(s.theme.muted)).child(text)
}

/// Um grupo de pares nome e valor, em duas colunas. O que não se sabe fica de fora.
pub(super) fn group(title: &'static str, facts: Vec<(&'static str, String)>, s: Style) -> Option<Div> {
    let mut facts = facts.into_iter().filter(|(_, value)| !value.is_empty()).peekable();
    facts.peek()?;
    let cells = facts.map(|(label, value)| {
        div()
            .w(s.px(208.))
            .flex()
            .flex_col()
            .gap(s.px(2.))
            .child(div().text_size(s.px(18.)).text_color(rgb(s.theme.muted)).child(label))
            .child(div().text_size(s.px(23.)).line_height(s.px(30.)).line_clamp(3).text_ellipsis().child(value))
    });
    Some(
        div()
            .flex()
            .flex_col()
            .gap(s.px(14.))
            .child(caption(title, s))
            .child(div().flex().flex_wrap().gap_x(s.px(24.)).gap_y(s.px(16.)).children(cells)),
    )
}

impl Launcher {
    pub fn page_view(&mut self, index: usize, s: Style, cx: &mut Context<Self>) -> Option<Div> {
        let Panel::Page { id, selected, size } = &self.panels[index] else { return None };
        let (selected, size, game) = (*selected, *size, self.library.get(id)?.clone());
        let cover = self.picture(&game.art.cover, ArtKind::Cover);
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
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(s.px(COVER.0))
                            .h(s.px(COVER.1))
                            .child(frame(cover, ArtKind::Cover, s).child(self.spot())),
                    )
                    .child(self.page_story(&game, selected, s, cx))
                    .child(self.page_facts(&game, size, s)),
            ),
        )
    }

    /// Título, botões, download em andamento e descrição.
    fn page_story(&self, game: &Game, selected: usize, s: Style, cx: &mut Context<Self>) -> Div {
        let line = [game.year().unwrap_or_default(), &game.genres, game.origin()];
        let line: Vec<_> = line.into_iter().filter(|part| !part.is_empty()).collect();
        let buttons = self.page_commands(&game.id).into_iter().enumerate().map(|(index, (_, row))| {
            let active = index == selected;
            div()
                .id(("botão", index))
                .cursor_pointer()
                .h(s.px(64.))
                .px(s.px(36.))
                .flex()
                .items_center()
                .rounded(s.px(s.theme.radius.min(14.)))
                .text_size(s.px(25.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(active, |d| d.bg(s.glow()).text_color(ink_on(s.accent)))
                .when(!active, |d| d.bg(s.veil(0x1c)).hover(|d| d.bg(s.veil(0x30))))
                .child(row.label)
                .on_click(cx.listener(move |launcher, _, window, cx| launcher.confirm_row(index, window, cx)))
        });
        let progress = self.install_status(&game.id).map(|(text, fraction)| {
            let text = div().text_size(s.px(20.)).text_color(rgb(s.theme.soft)).child(text);
            div().max_w(s.px(520.)).flex().flex_col().gap(s.px(10.)).child(text).child(bar(fraction, s))
        });
        let about = if game.description.is_empty() {
            t!("Sem descrição. Opções > Personalizar > Buscar informações procura uma.")
        } else {
            &game.description
        };
        // Sobra texto abaixo do que aparece?
        let (offset, hidden) = (-self.motion.page.offset().y, self.motion.page.max_offset().y);
        let more = hidden > s.px(2.) && offset < hidden - s.px(2.);
        div()
            .flex_1()
            .min_w_0()
            .max_w(s.px(960.))
            .flex()
            .flex_col()
            .gap(s.px(20.))
            .child(
                div()
                    .font_family(s.theme.display)
                    .font_weight(FontWeight::BOLD)
                    .text_size(s.px(56.))
                    .line_height(s.px(66.))
                    .line_clamp(2)
                    .child(game.title.clone()),
            )
            .child(div().text_color(rgb(s.theme.soft)).line_clamp(1).child(line.join("  ·  ")))
            .child(div().flex().flex_wrap().gap(s.px(14.)).children(buttons))
            .children(progress)
            .child(
                div()
                    .id("descrição")
                    .max_h(s.px(LINES * LINE))
                    .overflow_hidden()
                    .track_scroll(&self.motion.page)
                    .text_size(s.px(23.))
                    .line_height(s.px(LINE))
                    .text_color(rgb(s.theme.soft))
                    .child(div().child(about.to_string())),
            )
            .when(hidden > s.px(2.), |d| {
                let (arrow, text) =
                    if more { (icons::DOWN, t!("continuar lendo")) } else { (icons::UP, t!("voltar ao começo")) };
                let muted = rgb(s.theme.muted);
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(s.px(8.))
                        .text_size(s.px(19.))
                        .text_color(muted)
                        .child(arrow.view(22., muted, s))
                        .child(text),
                )
            })
    }

    fn page_facts(&self, game: &Game, size: Option<u64>, s: Style) -> Div {
        let state: String = match self.install_status(&game.id) {
            _ if self.transfers.removing(&game.id) => t!("Desinstalando…").into(),
            // A porcentagem já está ao lado, com a barra.
            Some(_) if game.installed => t!("Atualizando").into(),
            Some(_) => t!("Instalando").into(),
            None if game.installed => t!("Pronto para jogar").into(),
            None => t!("Não instalado").into(),
        };
        let last = if game.last_played == 0 { t!("nunca").into() } else { ago(now().saturating_sub(game.last_played)) };
        let activity = vec![
            (t!("Tempo de jogo"), played(game.playtime_secs)),
            (t!("Última vez"), last),
            (t!("Situação"), state),
            (t!("Favorito"), if game.favorite { t!("Sim") } else { t!("Não") }.into()),
        ];
        // O HowLongToBeat entra aqui quando existir.
        let information = vec![
            (t!("Desenvolvedora"), game.developer.clone()),
            (t!("Publicadora"), game.publisher.clone()),
            (t!("Lançamento"), game.released.clone()),
            (t!("Tamanho em disco"), size.map(bytes).unwrap_or_default()),
        ];
        let folder = game.install_dir.as_ref().filter(|_| game.installed).map(|folder| {
            let path = div().text_size(s.px(20.)).truncate().child(middle(&folder.display().to_string(), 42));
            div().flex().flex_col().gap(s.px(4.)).child(caption(t!("Pasta"), s)).child(path)
        });
        div()
            .flex_shrink_0()
            .w(s.px(500.))
            .p(s.px(28.))
            .flex()
            .flex_col()
            .gap(s.px(26.))
            .rounded(s.px(s.theme.radius.min(14.)))
            .bg(alpha(rgb(s.theme.panel), 0.86))
            .children(group(t!("Atividade"), activity, s))
            .children(group(t!("Sobre o jogo"), information, s))
            .children(folder)
    }
}
