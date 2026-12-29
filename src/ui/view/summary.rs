//! Resumo de um jogo: logo ou título, situação e o que se sabe dele.
use crate::ui::{
    Launcher, icons,
    images::Size,
    theme::ink_on,
    view::{
        style::Style,
        text::{bytes, duration, shorten},
    },
};
use gpui::{Div, FontWeight, div, img, prelude::*, rgb};
use infinity::{download::Phase, model::Game, t};
use std::path::PathBuf;

impl Launcher {
    pub fn summary(&mut self, game: &Game, s: Style, width: f32) -> Div {
        // Em colunas estreitas a letra diminui, para uma palavra comprida não ser cortada.
        let size = (width / 12.).clamp(44., 68.);
        let title = match self.logo(&game.art.logo, s, (width.min(460.), 150.)) {
            Some(logo) => logo.into_any_element(),
            None => div()
                .font_family(s.theme.display)
                .font_weight(FontWeight::BOLD)
                .w_full()
                .text_size(s.px(size))
                .line_height(s.px(size * 1.26))
                .line_clamp(2)
                .child(game.title.clone())
                .into_any_element(),
        };
        div().flex().flex_col().items_start().gap(s.px(18.)).w(s.px(width)).child(title).child(self.facts(game, s))
    }

    /// Situação do jogo e o que se sabe dele, em uma linha.
    pub fn facts(&self, game: &Game, s: Style) -> Div {
        let mut facts = vec![game.origin().to_string(), duration(game.playtime_secs)];
        facts.extend(game.year().map(Into::into));
        // Dois gêneros bastam para a linha não quebrar.
        facts.push(game.genres.split(", ").take(2).collect::<Vec<_>>().join(", "));
        facts.push(shorten(&game.developer, 28));
        facts.retain(|fact| !fact.is_empty());
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(s.px(18.))
            .text_size(s.px(22.))
            .child(
                div()
                    .px(s.px(16.))
                    .py(s.px(5.))
                    .rounded(s.px(6.))
                    .font_family(s.theme.display)
                    .bg(if game.installed { s.glow() } else { s.veil(0x24).into() })
                    .text_color(if game.installed { ink_on(s.accent) } else { rgb(s.theme.text) })
                    .child(match self.install_status(&game.id) {
                        _ if self.transfers.removing(&game.id) => t!("Desinstalando…").into(),
                        Some((status, _)) => status,
                        None if game.installed => t!("Pronto para jogar").into(),
                        None => t!("Não instalado").into(),
                    }),
            )
            .children(facts.into_iter().map(|fact| div().text_color(rgb(s.theme.soft)).child(fact)))
            .when(game.favorite, |d| d.child(icons::STAR.view(26., s.accent, s)))
    }

    /// Texto e fração do que está sendo baixado deste jogo.
    pub fn install_status(&self, id: &str) -> Option<(String, f32)> {
        let Some(download) = self.transfers.download(id) else {
            let store = self.library.get(id).map_or("", |game| game.source.label());
            let text = if store.is_empty() { t!("Preparando…").into() } else { t!("Pedindo à {store}…", store) };
            return self.transfers.installing(id).then_some((text, 0.));
        };
        let percent = (download.fraction * 100.).floor();
        let text = match download.phase {
            Phase::Queued => t!("Na fila").into(),
            Phase::Preparing => t!("Preparando o download…").into(),
            Phase::Downloading if download.speed > 0 => {
                t!("Baixando {percent}% · {speed}/s", percent, speed = bytes(download.speed))
            }
            Phase::Downloading => t!("Baixando {percent}%", percent),
            Phase::Stopped => t!("Parado em {percent}%", percent),
            Phase::Finishing => t!("Finalizando a instalação…").into(),
            Phase::Guided => t!("Siga o instalador do projeto, na outra janela").into(),
            Phase::Building if percent > 0. && percent < 100. => t!("Montando o jogo: {percent}%", percent),
            Phase::Building => t!("Montando o jogo. Pode levar alguns minutos…").into(),
        };
        Some((text, download.fraction))
    }

    /// Logo encaixado em uma área, sem sobras, para alinhar com o texto.
    pub fn logo(&mut self, path: &Option<PathBuf>, s: Style, area: (f32, f32)) -> Option<Div> {
        let size = Size::Title { light_theme: s.theme.light };
        let image = self.images.get(path.as_ref()?, size)?;
        let pixels = image.size(0);
        let aspect = pixels.width.0 as f32 / pixels.height.0.max(1) as f32;
        let width = (area.1 * aspect).min(area.0);
        Some(div().flex().child(img(image).flex_none().w(s.px(width)).h(s.px(width / aspect))))
    }
}
