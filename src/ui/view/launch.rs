//! Do jogo escolhido à tela dele: a imagem sai do lugar, cresce até as bordas e vira o fundo.
use crate::ui::{
    Launcher,
    view::style::{Style, alpha},
};
use gpui::{
    Animation, AnimationExt, Bounds, Canvas, Div, FontWeight, ObjectFit, Pixels, Styled, Window, canvas, div,
    ease_in_out, point, prelude::*, rgb, size,
};
use infinity::{
    model::{Art, ArtKind},
    t,
};
use std::time::Duration;

const LENGTH: Duration = Duration::from_millis(850);

/// Quanto de um trecho da transição já passou, chegando devagar ao fim.
fn phase(t: f32, from: f32, to: f32) -> f32 {
    1. - (1. - ((t - from) / (to - from)).clamp(0., 1.)).powi(3)
}

fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds {
        origin: point(mix(from.origin.x, to.origin.x), mix(from.origin.y, to.origin.y)),
        size: size(mix(from.size.width, to.size.width), mix(from.size.height, to.size.height)),
    }
}

impl Launcher {
    /// Vai dentro da imagem do jogo em foco e anota onde ela está na janela.
    pub(super) fn spot(&self) -> Canvas<()> {
        let spot = self.motion.spot.clone();
        canvas(move |bounds, _, _| spot.set(Some(bounds)), |_, _, _, _| ()).absolute().top_0().left_0().size_full()
    }

    /// Tela cheia do jogo enquanto ele abre e roda.
    pub fn launch_view(&mut self, s: Style, window: &Window) -> Option<Div> {
        let running = self.running.as_ref().filter(|running| !running.dismissed)?;
        let (title, started, from) = (running.title.clone(), running.started, running.from);
        let t = (running.shown.elapsed().as_secs_f32() / LENGTH.as_secs_f32()).min(1.);
        if t < 1. {
            window.request_animation_frame();
        }
        let art = self.library.get(&running.id).map(|game| game.art.clone()).unwrap_or_default();
        let full = Bounds { origin: point(s.px(0.), s.px(0.)), size: window.viewport_size() };
        let from = from.unwrap_or_else(|| Bounds::centered_at(full.center(), full.size.map(|side| side * 0.3)));
        let (grow, arrive, words) = (phase(t, 0., 0.8), phase(t, 0.2, 0.75), phase(t, 0.5, 1.));
        let ground = rgb(s.theme.ground);
        Some(
            div()
                .absolute()
                .size_full()
                .occlude()
                .child(div().absolute().size_full().bg(ground).opacity(phase(t, 0., 0.45)))
                .child(self.growing(&art, from, full, grow, arrive, s))
                .child(div().absolute().size_full().bg(alpha(ground, 0.66 * arrive)))
                .child(self.launch_words(&art, title, started, s).top(s.px(28. * (1. - words))).opacity(words)),
        )
    }

    /// A imagem que estava na biblioteca, dando lugar ao fundo do jogo enquanto cresce.
    fn growing(
        &mut self,
        art: &Art,
        from: Bounds<Pixels>,
        full: Bounds<Pixels>,
        grow: f32,
        arrive: f32,
        s: Style,
    ) -> Div {
        let shape = from.size.width / from.size.height;
        let hero = self.picture(&art.hero, ArtKind::Hero);
        let small = match shape {
            _ if grow >= 1. && hero.is_some() => None,
            shape if shape > 1.2 && art.hero.is_some() => None,
            shape if shape > 0.9 && art.square.is_some() => self.picture(&art.square, ArtKind::Square),
            _ => self.picture(&art.cover, ArtKind::Cover),
        };
        let spot = between(from, full, grow);
        let radius = s.px(s.theme.radius * (1. - grow));
        let shown = if small.is_some() { arrive } else { 1. };
        let layer = |image: gpui::Img| {
            let image = image.size_full().rounded(radius).object_fit(ObjectFit::Cover);
            div().absolute().top_0().left_0().size_full().child(image)
        };
        div()
            .absolute()
            .left(spot.origin.x)
            .top(spot.origin.y)
            .w(spot.size.width)
            .h(spot.size.height)
            .rounded(radius)
            .overflow_hidden()
            .children(small.map(layer))
            .children(hero.map(|hero| layer(hero).opacity(shown)))
    }

    fn launch_words(&mut self, art: &Art, title: String, started: bool, s: Style) -> Div {
        let logo = self.logo(&art.logo, s, (760., 280.));
        let bar = div().absolute().h_full().w(s.px(110.)).bg(s.glow());
        let bar = if started {
            div().size_full().bg(s.glow()).into_any_element()
        } else {
            let sweep = Animation::new(Duration::from_millis(1300)).repeat().with_easing(ease_in_out);
            bar.with_animation("abrindo", sweep, move |bar, t| bar.left(s.px(-110. + 470. * t))).into_any_element()
        };
        let name = match logo {
            Some(logo) => logo.into_any_element(),
            None => div()
                .font_family(s.theme.display)
                .font_weight(FontWeight::BOLD)
                .text_size(s.px(84.))
                .line_height(s.px(104.))
                .child(title)
                .into_any_element(),
        };
        div()
            .absolute()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(s.px(44.))
            .child(name)
            .child(
                div().relative().overflow_hidden().w(s.px(360.)).h(s.px(5.)).rounded_full().bg(s.veil(0x26)).child(bar),
            )
            .child(div().text_size(s.px(24.)).text_color(rgb(s.theme.soft)).child(if started {
                t!("Em execução")
            } else {
                t!("Abrindo")
            }))
    }
}
