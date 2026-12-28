//! Páginas de quadros largos, como canais de TV.
use crate::ui::{
    Launcher,
    view::{
        library::{bar, clickable},
        style::{MARGIN, Style, alpha},
    },
};
use gpui::{Context, Div, ObjectFit, Stateful, div, prelude::*, relative, rgb};
use infinity::{gamepad::Action, system::clock};

const CHANNEL_COLUMNS: usize = 4;

const CHANNEL_ROWS: usize = 3;

/// Canais por página.
pub const PAGE: usize = CHANNEL_COLUMNS * CHANNEL_ROWS;

/// Próximo canal na direção pedida; passar da borda vira a página.
pub fn channel(from: usize, action: Action, count: usize) -> usize {
    let last = count.saturating_sub(1);
    let (page, place) = (from / PAGE, from % PAGE);
    let (row, column) = (place / CHANNEL_COLUMNS, place % CHANNEL_COLUMNS);
    let to = match action {
        Action::Left if column > 0 => from - 1,
        Action::Left if page > 0 => (page - 1) * PAGE + row * CHANNEL_COLUMNS + CHANNEL_COLUMNS - 1,
        Action::Right if column + 1 < CHANNEL_COLUMNS => from + 1,
        Action::Right if (page + 1) * PAGE <= last => (page + 1) * PAGE + row * CHANNEL_COLUMNS,
        Action::Up if row > 0 => from - CHANNEL_COLUMNS,
        // Só desce se houver outra linha nesta página.
        Action::Down if row + 1 < CHANNEL_ROWS && (page * PAGE + (row + 1) * CHANNEL_COLUMNS) <= last => {
            from + CHANNEL_COLUMNS
        }
        _ => from,
    };
    to.min(last)
}

impl Launcher {
    pub fn channels_view(&mut self, s: Style, cx: &mut Context<Self>) -> Div {
        const TOP: f32 = 136.;
        const GAP: f32 = 26.;
        let Some(current) = self.current().cloned() else { return div() };
        // Espaço de baixo reservado para o nome do jogo e o relógio.
        let height = ((s.units.1 - TOP - 296. - 2. * GAP) / CHANNEL_ROWS as f32)
            .min((s.units.0 - 2. * MARGIN - 3. * GAP) / CHANNEL_COLUMNS as f32 * 0.6);
        let width = (height * 1.85).min((s.units.0 - 2. * MARGIN - 3. * GAP) / CHANNEL_COLUMNS as f32);
        let left = (s.units.0 - 4. * width - 3. * GAP) / 2.;
        let pages = self.order.len().div_ceil(PAGE);
        let near = self.motion.list.floor() as usize;
        let mut tiles: Vec<Stateful<Div>> = Vec::new();
        for page in near..(near + 2).min(pages) {
            let shift = (page as f32 - self.motion.list) * s.units.0;
            if shift.abs() >= s.units.0 {
                continue;
            }
            for place in 0..PAGE {
                let index = page * PAGE + place;
                let x = left + shift + (place % CHANNEL_COLUMNS) as f32 * (width + GAP);
                let y = TOP + (place / CHANNEL_COLUMNS) as f32 * (height + GAP);
                let base = div()
                    .id(("jogo", index))
                    .absolute()
                    .left(s.px(x))
                    .top(s.px(y))
                    .w(s.px(width))
                    .h(s.px(height))
                    .rounded(s.px(s.theme.radius))
                    .border(s.px(4.))
                    .border_color(s.veil(0x26))
                    .bg(rgb(s.theme.tile));
                let Some(game) = self.row(index) else {
                    // Canal vago.
                    tiles.push(base.opacity(0.45));
                    continue;
                };
                let active = index == self.selected;
                let radius = s.px(s.theme.radius - 5.);
                let picture = self.wide_picture(&game);
                let progress = self.install_status(&game.id).filter(|_| !game.installed).map(|(_, fraction)| fraction);
                let tile = base
                    .overflow_hidden()
                    .when(active, |d| d.border(s.px(7.)).border_color(s.accent))
                    .children(picture.map(|image| image.size_full().rounded(radius).object_fit(ObjectFit::Cover)))
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px(s.px(20.))
                            .py(s.px(8.))
                            .rounded_b(radius)
                            .bg(alpha(rgb(s.theme.panel), 0.88))
                            .text_size(s.px(20.))
                            .truncate()
                            .child(game.title.clone()),
                    )
                    .when(active, |d| d.child(self.spot()))
                    .when_some(progress, |d, fraction| {
                        d.child(bar(fraction, s).absolute().top(s.px(16.)).left(s.px(20.)).right(s.px(20.)))
                    });
                tiles.push(clickable(tile, index, cx));
            }
        }
        let (time, _) = clock::read();
        let page = self.selected / PAGE;
        let dots = (pages > 1).then(|| {
            div().flex().gap(s.px(10.)).children((0..pages).map(|index| {
                div().size(s.px(12.)).rounded_full().bg(if index == page { s.accent } else { s.veil(0x30) })
            }))
        });
        let shelf = div()
            .absolute()
            .bottom(s.px(76.))
            .left_0()
            .right_0()
            .h(s.px(190.))
            .border_t(s.px(4.))
            .border_color(s.accent)
            .bg(s.veil(0x0d))
            .px(s.px(MARGIN))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .w(relative(0.62))
                    .flex()
                    .flex_col()
                    .gap(s.px(14.))
                    .child(
                        div().font_family(s.theme.display).text_size(s.px(42.)).truncate().child(current.title.clone()),
                    )
                    .child(self.facts(&current, s)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(s.px(16.))
                    .child(div().font_family(s.theme.display).text_size(s.px(72.)).line_height(s.px(76.)).child(time))
                    .children(dots),
            );
        div().absolute().size_full().children(tiles).child(shelf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canais_viram_a_pagina() {
        // 30 jogos: páginas de 12, 12 e 6.
        assert_eq!(channel(3, Action::Right, 30), 12);
        assert_eq!(channel(12, Action::Left, 30), 3);
        assert_eq!(channel(15, Action::Right, 30), 24);
        assert_eq!(channel(8, Action::Down, 30), 8, "última linha não muda de página");
        assert_eq!(channel(26, Action::Down, 30), 29, "linha incompleta vai para o último");
        assert_eq!(channel(29, Action::Right, 30), 29);
        assert_eq!(channel(0, Action::Up, 30), 0);
        assert_eq!(channel(0, Action::Right, 0), 0);
        assert_eq!(channel(11, Action::Right, 14), 13);
    }
}
