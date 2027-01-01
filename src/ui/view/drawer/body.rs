//! O conteúdo de cada painel: campos, listas e avisos.
use super::MODAL_HEIGHT;
use crate::ui::{
    Launcher,
    panels::{Panel, explorer::Purpose},
    theme::ink_on,
    view::{
        library::bar,
        screens::toggle,
        style::{Style, alpha},
    },
};
use gpui::{AnyElement, Context, Div, SharedString, canvas, div, fill, point, prelude::*, px, relative, rgb, size};
use infinity::t;

pub fn field(value: &str, s: Style) -> Div {
    text_box(s).child(format!("{value}▏"))
}

/// Campo com o cursor no meio do texto. O comprido mostra só o que está em volta dele.
fn passage(before: &str, after: &str, lines: f32, s: Style) -> Div {
    /// Letras por linha, com folga para as largas.
    const LINE: f32 = 36.;
    let room = (lines * LINE) as usize;
    let total = before.chars().count();
    let hidden = total.saturating_sub(room * 2 / 3);
    let start = if hidden > 0 { "…" } else { "" };
    let shown: String = before.chars().skip(hidden).collect();
    let left = room - (total - hidden).min(room);
    let rest: String = after.chars().take(left).collect();
    let end = if rest.len() < after.len() { "…" } else { "" };
    text_box(s).child(format!("{start}{shown}▏{rest}{end}"))
}

fn text_box(s: Style) -> Div {
    div()
        .w_full()
        .px(s.px(20.))
        .py(s.px(14.))
        .rounded(s.px(8.))
        .border(s.px(2.))
        .border_color(s.accent)
        .bg(rgb(s.theme.ground))
        .text_size(s.px(27.))
        .overflow_hidden()
}

pub fn problem(error: &str, action: &str, s: Style) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(s.px(10.))
        .child(div().text_size(s.px(25.)).child(t!("Algo deu errado: {error}.", error)))
        .child(div().text_color(rgb(s.theme.muted)).child(action.to_string()))
}

/// Primeira linha à vista para a selecionada também aparecer.
pub fn first_shown(selected: usize, fits: usize, total: usize) -> usize {
    (selected + 1).saturating_sub(fits).min(total.saturating_sub(fits))
}

/// Que parte de uma lista comprida está à vista.
pub fn scrollbar(first: usize, shown: usize, total: usize, s: Style) -> Div {
    let part = |count: usize| relative(count as f32 / total as f32);
    div()
        .absolute()
        .right_0()
        .top_0()
        .h_full()
        .w(s.px(6.))
        .rounded_full()
        .bg(s.veil(0x16))
        .child(div().absolute().w_full().top(part(first)).h(part(shown)).rounded_full().bg(s.glow()))
}

fn qr(code: Vec<Vec<bool>>, side: f32, s: Style) -> Div {
    // Quatro módulos de borda clara, como o padrão exige.
    const QUIET: usize = 4;
    div().size(s.px(side)).rounded(s.px(12.)).bg(rgb(0xffffff)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let module = bounds.size.width / (code.len() + 2 * QUIET) as f32;
                for (y, row) in code.iter().enumerate() {
                    for (x, _) in row.iter().enumerate().filter(|(_, dark)| **dark) {
                        let origin = bounds.origin + point(module * (x + QUIET) as f32, module * (y + QUIET) as f32);
                        // Um fio a mais evita frestas entre módulos vizinhos.
                        let side = module + px(0.5);
                        window.paint_quad(fill(gpui::Bounds::new(origin, size(side, side)), rgb(0x000000)));
                    }
                }
            },
        )
        .size_full(),
    )
}

impl Launcher {
    pub(super) fn panel_body(&self, panel: &Panel, s: Style, cx: &mut Context<Self>) -> AnyElement {
        match panel {
            Panel::Edit { value, after, .. } => {
                let lines = if self.keyboard.is_some() { 5. } else { 12. };
                passage(value, after, lines, s).into_any_element()
            }
            Panel::Address { value } | Panel::DownloadLink { value } => field(value, s).into_any_element(),
            Panel::Add { title, searching, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(20.))
                .child(field(title, s))
                .child(div().text_size(s.px(19.)).text_color(rgb(s.theme.muted)).child(if *searching {
                    t!("Procurando na Steam, no SteamGridDB e na IGN…")
                } else {
                    t!("Digite para corrigir o nome. Escolha o jogo para trazer a capa:")
                }))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            Panel::Identify { title, searching, matches, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(20.))
                .child(field(title, s))
                .child(div().text_size(s.px(19.)).text_color(rgb(s.theme.muted)).child(match matches.is_empty() {
                    _ if *searching => t!("Procurando…"),
                    true => t!("Nenhum resultado. Tente outro nome:"),
                    false => t!("Digite para corrigir o nome e escolha o jogo:"),
                }))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            Panel::Steam { code, error, .. } => match (error, code) {
                (Some(error), _) => problem(error, t!("Confirme para gerar outro código."), s).into_any_element(),
                (None, Some(code)) => {
                    qr(code.clone(), if self.is_modal(panel) { 420. } else { 520. }, s).into_any_element()
                }
                (None, None) => {
                    div().text_color(rgb(s.theme.muted)).child(t!("Pedindo um código à Steam…")).into_any_element()
                }
            },
            Panel::Epic { busy, error } => match error {
                _ if *busy => div().text_color(rgb(s.theme.muted)).child(t!("Entrando…")).into_any_element(),
                Some(error) => problem(error, t!("Copie a página de novo e confirme."), s).into_any_element(),
                None => div().into_any_element(),
            },
            Panel::Key { value, busy, error } | Panel::Retro { value, busy, error, .. } => {
                let open = matches!(panel, Panel::Retro { user: None, .. });
                let shown = if open { value.clone() } else { "•".repeat(value.chars().count()) };
                let note = match error {
                    _ if *busy => Some(div().text_color(rgb(s.theme.muted)).child(t!("Conferindo…"))),
                    Some(error) => Some(problem(error, t!("Corrija a chave e confirme de novo."), s)),
                    None => None,
                };
                div().flex().flex_col().gap(s.px(24.)).child(field(&shown, s)).children(note).into_any_element()
            }
            Panel::Files { loading: true, .. } => {
                div().text_color(rgb(s.theme.muted)).child(t!("Lendo…")).into_any_element()
            }
            Panel::Files { error: Some(error), .. } => {
                problem(error, t!("Volte e escolha outra pasta."), s).into_any_element()
            }
            Panel::Files { purpose, trail, entries, .. }
                if entries.is_empty() && !purpose.accepts_folder(trail) && purpose.reset_label().is_none() =>
            {
                let text = match purpose {
                    Purpose::Game | Purpose::Entrypoint(_) => t!("Nenhum jogo ou subpasta aqui."),
                    Purpose::Firmware(_) => t!("Nenhuma BIOS ou subpasta aqui."),
                    Purpose::TorrentFile => t!("Nenhum arquivo torrent ou subpasta aqui."),
                    Purpose::Recomp(_) => t!("Nenhum arquivo do tipo que este jogo usa."),
                    _ => t!("Nenhuma imagem ou subpasta aqui."),
                };
                div().text_color(rgb(s.theme.muted)).child(text).into_any_element()
            }
            Panel::DownloadItem { gid, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(24.))
                .children(self.download_fraction(gid).map(|fraction| bar(fraction, s)))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            Panel::Emulator { system, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(28.))
                .children(self.emulator_progress(system).map(|fraction| bar(fraction, s)))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            Panel::Recomp { recomp, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(28.))
                .children(self.recomp_progress(recomp).map(|fraction| bar(fraction, s)))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            Panel::Install { id, .. } => div()
                .flex()
                .flex_col()
                .gap(s.px(28.))
                .children(self.install_status(id).map(|(_, fraction)| bar(fraction, s)))
                .child(self.row_list(panel, s, cx))
                .into_any_element(),
            _ => self.row_list(panel, s, cx).into_any_element(),
        }
    }

    /// Altura que sobra para a lista, tirando o que o painel mostra em cima dela.
    fn list_room(&self, panel: &Panel, s: Style) -> f32 {
        if !self.is_modal(panel) {
            return s.units.1
                - match panel {
                    Panel::Add { .. } | Panel::Identify { .. } | Panel::Details { .. } => 480.,
                    // Só têm o título em cima.
                    Panel::Menu { .. } | Panel::Options { .. } => 240.,
                    _ => 330.,
                };
        }
        // Margens e medidas de `heading`, com as linhas que cada texto ocupa nesta largura.
        let (title, subtitle) = self.panel_text(panel);
        let lines = |text: &str, line: usize| text.chars().count().div_ceil(line) as f32;
        let heading = lines(&title, 32).clamp(1., 2.) * 50. + 156.;
        let subtitle = if subtitle.is_empty() { 0. } else { 10. + 29. * lines(&subtitle, 72) };
        let extra = match panel {
            Panel::Add { .. } | Panel::Identify { .. } => 140.,
            Panel::Emulator { .. } | Panel::Recomp { .. } | Panel::Install { .. } => 50.,
            _ => 0.,
        };
        MODAL_HEIGHT - heading - subtitle - extra
    }

    fn row_list(&self, panel: &Panel, s: Style, cx: &mut Context<Self>) -> Div {
        let selected = match panel {
            Panel::Menu { selected }
            | Panel::Downloads { selected }
            | Panel::DownloadAdd { selected }
            | Panel::DownloadItem { selected, .. }
            | Panel::DownloadPreferences { selected }
            | Panel::LibraryTools { selected }
            | Panel::LibraryFilter { selected, .. }
            | Panel::Versions { selected, .. }
            | Panel::Collections { selected, .. }
            | Panel::Power { selected }
            | Panel::Metrics { selected }
            | Panel::Options { selected, .. }
            | Panel::AddMenu { selected }
            | Panel::Pages { selected }
            | Panel::Execution { selected, .. }
            | Panel::Customize { selected, .. }
            | Panel::Facts { selected, .. }
            | Panel::Emulators { selected }
            | Panel::Emulator { selected, .. }
            | Panel::Recomps { selected }
            | Panel::RecompsOf { selected, .. }
            | Panel::Recomp { selected, .. }
            | Panel::Tuning { selected, .. }
            | Panel::Candidates { selected, .. }
            | Panel::Add { selected, .. }
            | Panel::Confirm { selected, .. }
            | Panel::Install { selected, .. }
            | Panel::Files { selected, .. }
            | Panel::Identify { selected, .. }
            | Panel::Details { selected, .. } => *selected,
            _ => 0,
        };
        // Desenha só o que cabe, mantendo o item selecionado à vista.
        let row = if self.is_modal(panel) { 72. } else { 76. };
        // A última linha não tem espaço depois dela.
        let fits = (((self.list_room(panel, s) + 4.) / row) as usize).max(3);
        let rows = self.rows(panel);
        let first = first_shown(selected, fits, rows.len());
        let scroll = (rows.len() > fits).then(|| scrollbar(first, fits, rows.len(), s));
        div()
            .flex()
            .flex_col()
            .gap(s.px(4.))
            .relative()
            .when(rows.len() > fits, |d| d.pr(s.px(26.)))
            .children(rows.into_iter().enumerate().skip(first).take(fits).map(|(index, item)| {
                let active = index == selected;
                div()
                    .id(("linha", index))
                    .cursor_pointer()
                    .h(s.px(row - 4.))
                    .px(s.px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(s.px(20.))
                    .rounded(s.px(8.))
                    .when(active, |d| d.bg(s.glow()).text_color(ink_on(s.accent)))
                    .when(!active, |d| d.hover(|d| d.bg(s.veil(0x12))))
                    .child(
                        div()
                            .flex_shrink_0()
                            .max_w(s.px(if item.detail.is_empty() { 540. } else { 330. }))
                            .truncate()
                            .text_size(s.px(25.))
                            .child(SharedString::from(item.label)),
                    )
                    .child(match item.switch {
                        Some(on) => toggle(on, active, s).into_any_element(),
                        None => div()
                            .min_w_0()
                            .truncate()
                            .text_size(s.px(18.))
                            .text_color(if active { alpha(ink_on(s.accent), 0.75) } else { rgb(s.theme.muted) })
                            .child(SharedString::from(item.detail))
                            .into_any_element(),
                    })
                    .on_click(cx.listener(move |launcher, _, window, cx| launcher.confirm_row(index, window, cx)))
            }))
            .children(scroll)
    }
}
