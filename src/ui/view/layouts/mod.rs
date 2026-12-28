//! Telas iniciais próprias de cada tema. A fileira padrão e a grade ficam em `library`.
pub mod blades;
pub mod channels;
pub mod core;
pub mod cross;
pub mod strip;

use crate::ui::{Launcher, icons, images::Size, theme::Layout, view::style::Style};
use gpui::{Context, Div, Img, ObjectFit, Rgba, div, img, prelude::*, rgb};
use infinity::model::{ArtKind, Game};

/// Some perto das bordas da área, para nada ser cortado de repente.
pub fn edge(y: f32, height: f32, top: f32, bottom: f32) -> f32 {
    ((y - top).min(bottom - y - height) / 50. + 1.).clamp(0., 1.)
}

impl Launcher {
    /// Quanto o tema cobre o fundo do jogo; `None` quando nem desenha.
    pub fn backdrop_veil(&self) -> Option<f32> {
        match self.layout() {
            _ if self.grid => Some(0.),
            Layout::Row | Layout::Strip => Some(0.),
            Layout::Cross => Some(0.3),
            Layout::Core => Some(0.55),
            Layout::Blades | Layout::Channels => None,
        }
    }

    /// Abas e relógio, no jeito de cada layout.
    pub fn navigation(&self, s: Style, cx: &mut Context<Self>) -> Div {
        match self.layout() {
            // A loja é igual em todos os temas.
            _ if self.in_shop() => self.top_bar(s, cx),
            Layout::Cross if !self.grid => self.categories(s, cx),
            Layout::Blades if !self.grid => self.blades(s, cx),
            _ => self.top_bar(s, cx),
        }
    }

    pub fn cover(&mut self, game: &Game, width: f32, aspect: f32, s: Style) -> Div {
        let picture = self.picture(&game.art.cover, ArtKind::Cover);
        self.tile(picture, width, aspect, s)
    }

    /// Capa feita em formato quadrado; enquanto não há uma, a comum cortada.
    pub fn square(&mut self, game: &Game, width: f32, s: Style) -> Div {
        // A comum é carregada de qualquer jeito: a cor de destaque sai dela.
        let cover = self.picture(&game.art.cover, ArtKind::Cover);
        let picture = self.picture(&game.art.square, ArtKind::Square).or(cover);
        self.tile(picture, width, 1., s)
    }

    fn tile(&self, picture: Option<Img>, width: f32, aspect: f32, s: Style) -> Div {
        let radius = s.px(s.theme.radius);
        div()
            .flex_none()
            .w(s.px(width))
            .h(s.px(width * aspect))
            .rounded(radius)
            .overflow_hidden()
            .bg(rgb(s.theme.tile))
            .children(picture.map(|image| image.size_full().rounded(radius).object_fit(ObjectFit::Cover)))
    }

    /// Imagem para um quadro deitado: o fundo do jogo ou, sem ele, a capa.
    pub fn wide_picture(&mut self, game: &Game) -> Option<Img> {
        // Carregada mesmo sem aparecer: a cor de destaque sai dela.
        let cover = self.picture(&game.art.cover, ArtKind::Cover);
        match &game.art.hero {
            Some(path) => self.images.get(path, Size::Tile).map(img),
            None => cover,
        }
    }

    /// O que aparece à direita do nome nas listas.
    pub fn mark(&self, game: &Game, color: Rgba, s: Style) -> Div {
        let mark = div().flex_none().text_size(s.px(18.));
        match self.install_status(&game.id) {
            _ if game.installed => mark.child(icons::CHECK.view(26., color, s)),
            Some((_, fraction)) => mark.child(format!("{:.0}%", fraction * 100.)),
            None => mark,
        }
    }

    pub fn row(&self, index: usize) -> Option<Game> {
        self.library.get(self.order.get(index)?).cloned()
    }
}
