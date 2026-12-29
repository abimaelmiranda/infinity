//! Tela cheia com as conquistas de um jogo.
use crate::ui::{
    Launcher, icons,
    images::Size,
    panels::{Panel, achievements::COLUMNS},
    theme::ink_on,
    view::{
        library::bar,
        screens::heading,
        style::{MARGIN, Style, alpha},
        text::ago,
    },
};
use gpui::{Context, Div, FontWeight, ObjectFit, Stateful, div, img, prelude::*, rgb};
use infinity::{achievements::Achievement, language::Language, model::now, t};

/// Começo da lista, com folga para a barra de progresso.
const TOP: f32 = 264.;
const ROW: f32 = 119.;
const GAP: f32 = 12.;
const ICON: f32 = 78.;

/// Espaço das dicas de botão no rodapé.
const FLOOR: f32 = 96.;

/// Abaixo disso, a conquista é rara.
const RARE: f32 = 10.;

fn percent(value: f32) -> String {
    Language::active().decimal(&format!("{value:.1}%"))
}

impl Launcher {
    pub fn achievements_view(&mut self, index: usize, s: Style, cx: &mut Context<Self>) -> Option<Div> {
        let Panel::Achievements { id, selected } = &self.panels[index] else { return None };
        let (selected, title) = (*selected, self.library.get(id)?.title.clone());
        let by_hand = self.marks_by_hand(id);
        let (done, total) = (self.achievements.unlocked.len(), self.achievements.list.len());
        let site = self.achievements_site(id);
        let known = self.achievements.problem.is_none();
        let status = match &self.achievements.problem {
            _ if total == 0 && self.achievements.loading => t!("Buscando no site da {site}…", site),
            Some(problem) => t!("Sem o progresso: {problem}.", problem),
            None if self.achievements.board.is_none() => {
                t!("Escolha a qual jogo do site este corresponde ({site}).", site)
            }
            None if total == 0 => t!("Este jogo não tem conquistas ({site}).", site),
            None => {
                let share = percent(done as f32 * 100. / total as f32);
                let how = if by_hand { t!("  ·  marcadas por você") } else { "" };
                t!("{done} de {total}  ·  {share}{how}", done, total, share, how)
            }
        };
        let progress = (total > 0 && known).then(|| {
            let bar = bar(done as f32 / total as f32, s);
            div().absolute().top(s.px(226.)).left(s.px(MARGIN)).right(s.px(MARGIN)).child(bar)
        });

        // Desenha só as linhas que cabem, com a selecionada por perto do meio.
        let rows = total.div_ceil(COLUMNS);
        let fits = (((s.units.1 - TOP - FLOOR) / ROW) as usize).max(1);
        let first = (selected / COLUMNS).saturating_sub(fits / 2).min(rows.saturating_sub(fits));
        let width = (s.units.0 - 2. * MARGIN - 40. - GAP) / COLUMNS as f32;
        let mut cards = Vec::new();
        for place in (first * COLUMNS)..((first + fits) * COLUMNS).min(total) {
            let (row, column) = (place / COLUMNS - first, place % COLUMNS);
            let card = self.achievement_card(place, place == selected, by_hand, s, cx);
            cards.push(
                card.absolute()
                    .top(s.px(TOP + row as f32 * ROW))
                    .left(s.px(MARGIN + column as f32 * (width + GAP)))
                    .w(s.px(width))
                    .h(s.px(ROW - GAP)),
            );
        }
        let track = (rows > fits).then(|| {
            let height = fits as f32 * ROW - GAP;
            let thumb = height * fits as f32 / rows as f32;
            div()
                .absolute()
                .top(s.px(TOP))
                .right(s.px(MARGIN))
                .w(s.px(6.))
                .h(s.px(height))
                .rounded_full()
                .bg(s.veil(0x18))
                .child(
                    div()
                        .absolute()
                        .top(s.px((height - thumb) * first as f32 / (rows - fits) as f32))
                        .w_full()
                        .h(s.px(thumb))
                        .rounded_full()
                        .bg(s.veil(0x60)),
                )
        });
        Some(
            div()
                .absolute()
                .size_full()
                .child(heading(&t!("Conquistas de {title}", title), &status, s))
                .children(progress)
                .children(cards)
                .children(track),
        )
    }

    fn achievement_card(
        &mut self,
        place: usize,
        active: bool,
        by_hand: bool,
        s: Style,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let item: Achievement = self.achievements.list[place].clone();
        let since = self.achievements.unlocked.get(&item.id).copied();
        let (done, veiled) = (since.is_some(), self.achievements.is_veiled(&item));
        let icon = self.achievements.icons.get(&item.id).cloned().filter(|_| !veiled);
        let picture = icon.and_then(|path| self.images.get(&path, Size::Icon));
        let (ink, soft) = match active {
            true => (ink_on(s.accent), alpha(ink_on(s.accent), 0.78)),
            false => (rgb(s.theme.text), rgb(s.theme.muted)),
        };
        let (title, about) = match (veiled, item.about.is_empty()) {
            (true, _) => (t!("Conquista secreta").into(), t!("Confirme para ver o que é")),
            (false, true) if item.secret => (item.title.clone(), t!("O jogo não informa como conseguir")),
            _ => (item.title.clone(), item.about.as_str()),
        };
        let state = match since {
            Some(0) => t!("Desbloqueada").into(),
            Some(at) => ago(now().saturating_sub(at)),
            None if by_hand => t!("Falta").into(),
            None => String::new(),
        };
        let rarity = if item.percent < RARE { t!("rara · ") } else { "" };
        let medal = div()
            .flex_shrink_0()
            .size(s.px(ICON))
            .rounded(s.px(8.))
            .overflow_hidden()
            .bg(rgb(s.theme.tile))
            .when(!done, |d| d.opacity(0.5))
            .children(picture.map(|image| img(image).size_full().object_fit(ObjectFit::Cover).grayscale(!done)));
        let line = |text: String| div().flex().items_center().justify_end().gap(s.px(8.)).child(text);
        div()
            .id(("conquista", place))
            .cursor_pointer()
            .px(s.px(16.))
            .flex()
            .items_center()
            .gap(s.px(20.))
            .rounded(s.px(s.theme.radius.min(14.)))
            .text_color(ink)
            .when(active, |d| d.bg(s.glow()))
            .when(!active, |d| d.bg(s.veil(if done { 0x16 } else { 0x0a })).hover(|d| d.bg(s.veil(0x22))))
            .child(medal)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(s.px(2.))
                    .child(div().text_size(s.px(24.)).font_weight(FontWeight::SEMIBOLD).truncate().child(title))
                    .child(
                        div()
                            .text_size(s.px(18.))
                            .line_height(s.px(24.))
                            .text_color(soft)
                            .line_clamp(2)
                            .child(about.to_string()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .w(s.px(190.))
                    .flex()
                    .flex_col()
                    .gap(s.px(4.))
                    .text_size(s.px(18.))
                    .child(line(state).when(done, |d| d.child(icons::CHECK.view(20., ink, s))))
                    .child(line(format!("{rarity}{}", percent(item.percent))).text_color(soft)),
            )
            .on_click(cx.listener(move |launcher, _, window, cx| {
                // O primeiro clique escolhe; o segundo marca ou revela.
                if active {
                    launcher.confirm_row(place, window, cx);
                } else if let Some(row) = launcher.panels.last_mut().and_then(Panel::selected_mut) {
                    *row = place;
                    cx.notify();
                }
            }))
    }
}
