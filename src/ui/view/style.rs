//! Tema, cor e medidas do quadro atual.
use crate::ui::theme::{Theme, companion};
use gpui::{Background, Rgba, linear_color_stop, linear_gradient, px, rgb};

pub const MARGIN: f32 = 96.;

/// Tudo que o desenho precisa saber do quadro atual: tema, cor e medidas em 1080p.
#[derive(Clone, Copy)]
pub struct Style {
    pub factor: f32,
    /// Largura e altura da janela em medidas de 1080p.
    pub units: (f32, f32),
    /// Cor de destaque, já legível sobre o tema.
    pub accent: Rgba,
    pub theme: &'static Theme,
}

impl Style {
    pub fn px(self, value: f32) -> gpui::Pixels {
        px(value * self.factor)
    }

    /// O destaque do que está escolhido: a cor principal passando para a vizinha dela.
    pub fn glow(self) -> Background {
        self.blend(90., 1., 1.)
    }

    /// Degradê da cor principal para a vizinha, com a opacidade de cada ponta.
    pub fn blend(self, angle: f32, from: f32, to: f32) -> Background {
        let (start, end) = (alpha(self.accent, from), alpha(companion(self.accent), to));
        linear_gradient(angle, linear_color_stop(start, 0.), linear_color_stop(end, 1.))
    }

    /// Véu da cor do texto: clareia temas escuros e escurece os claros.
    pub fn veil(self, a: u8) -> Rgba {
        Rgba { a: a as f32 / 255., ..rgb(self.theme.text) }
    }
}

pub fn alpha(color: Rgba, a: f32) -> Rgba {
    Rgba { a, ..color }
}
