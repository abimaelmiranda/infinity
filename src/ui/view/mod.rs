//! Desenho. As medidas são pensadas em 1080p e escalam com a altura da janela.
pub mod achievements;
pub mod boot;
pub mod chrome;
pub mod counter;
pub mod drawer;
mod installer;
pub mod keyboard;
mod launch;
pub mod layouts;
pub mod library;
pub mod monitor;
pub mod overlay;
pub mod page;
pub mod screens;
pub mod settings;
mod setup;
pub mod shop;
pub mod style;
pub mod summary;
pub mod text;
pub mod web;

use crate::ui::{
    Launcher, SETTLE,
    motion::approach,
    panels::Panel,
    theme::{self, Layout, readable},
    view::{
        layouts::cross::{CROSS_X, CROSS_Y},
        style::{MARGIN, Style, alpha},
    },
};
use gpui::{
    Animation, AnimationExt, Context, Div, ElementInputHandler, ExternalPaths, ObjectFit, Render, ScrollEvent, Window,
    canvas, div, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*, px, rgb,
};
use infinity::{
    gamepad::Action,
    model::{Art, ArtKind},
    settings::Accent,
    system,
};
use std::{path::PathBuf, time::Duration};

pub const BODY: &str = "Segoe UI";

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.images.next_frame();
        let s = self.style(window);
        self.columns = self.grid_columns(s);
        self.animate(window);
        self.advance_decor(window);
        self.update_hero();
        self.place_web(s.factor, window);
        system::show_cursor(!self.hide_cursor);

        let typing = self.typed().is_some();
        let (focus, entity) = (self.focus.clone(), cx.entity());

        div()
            .id("infinity")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(s.theme.ground))
            .text_color(rgb(s.theme.text))
            .font_family(BODY)
            .text_size(s.px(22.))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|launcher, _, _, cx| {
                if std::mem::take(&mut launcher.hide_cursor) {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|launcher, event: &ScrollEvent, window, cx| {
                let delta = f32::from(event.delta.pixel_delta(px(20.)).y);
                let list =
                    launcher.grid || launcher.in_shop() || !launcher.panels.is_empty() || launcher.layout().vertical();
                let action = match (list, delta) {
                    (_, 0.) => return,
                    (true, d) if d > 0. => Action::Up,
                    (true, _) => Action::Down,
                    (false, d) if d > 0. => Action::Left,
                    (false, _) => Action::Right,
                };
                launcher.act(action, window, cx);
            }))
            .on_drop(cx.listener(|launcher, paths: &ExternalPaths, _, cx| {
                launcher.dropped(paths.paths());
                cx.notify();
            }))
            .children(
                self.backdrop_veil().map(|veil| {
                    self.backdrop(s).child(div().absolute().size_full().bg(alpha(rgb(s.theme.ground), veil)))
                }),
            )
            .child(self.decor(s))
            .child(self.content(s, cx))
            .child(self.navigation(s, cx))
            .children(self.screen(s, cx))
            .children(self.drawer(s, cx))
            .children(self.file_preview(s))
            .children(self.launch_view(s, window))
            .children(self.keyboard_view(s, cx))
            .child(self.hints(s))
            .children(self.toast_view(s))
            .children(self.boot_view(s, window))
            .when(typing, |d| {
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, cx| {
                            window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
    }
}

impl Launcher {
    pub fn style(&self, window: &Window) -> Style {
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        // Em janelas estreitas a largura manda, para as abas caberem.
        let factor = (height / 1080.).min(width / 1500.);
        let theme = theme::find(&self.settings.theme);
        let accent = match self.settings.accent {
            Accent::Cover => {
                self.stage().and_then(|art| self.images.accent(art.cover.as_ref()?)).unwrap_or(rgb(theme.accent))
            }
            Accent::Theme => rgb(theme.accent),
            Accent::Color(color) => rgb(color),
        };
        Style { factor, units: (width / factor, height / factor), accent: readable(accent, theme), theme }
    }

    pub fn content(&mut self, s: Style, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = if self.in_shop() {
            self.shop_view(s, cx)
        } else if self.order.is_empty() {
            let (x, y) = match self.layout() {
                _ if self.grid => (MARGIN, 400.),
                Layout::Cross => (CROSS_X + 90., CROSS_Y + 130.),
                Layout::Blades => (self.blades_left() + 48., 300.),
                _ => (MARGIN, 400.),
            };
            div().absolute().size_full().child(self.empty(s).left(s.px(x)).top(s.px(y)))
        } else if self.grid {
            self.grid_view(s, cx)
        } else {
            match self.layout() {
                Layout::Row => self.home(s, cx),
                Layout::Cross => self.cross_view(s, cx),
                Layout::Blades => self.blades_view(s, cx),
                Layout::Channels => self.channels_view(s, cx),
                Layout::Core => self.core_view(s, cx),
                Layout::Strip => self.strip_view(s, cx),
            }
        };
        // Trocar de aba desliza para o lado; abrir a grade sobe.
        let direction = self.scene_direction;
        let enter = Animation::new(Duration::from_millis(360)).with_easing(ease_out_quint());
        view.with_animation(("cena", self.scene), enter, move |view, t| {
            let distance = s.px(70. * (1. - t));
            let view = view.opacity(t);
            if direction == 0. { view.top(distance) } else { view.left(distance * direction) }
        })
    }

    /// Aproxima a rolagem do alvo, independente da taxa de quadros.
    fn animate(&mut self, window: &Window) {
        let elapsed = self.motion.elapsed();
        let target = self.scroll_target();
        let mut moving = approach(&mut self.motion.list, target, elapsed);
        if let Some(Panel::Artwork { selected, .. }) = self.panels.last() {
            moving |= approach(&mut self.motion.art, *selected as f32, elapsed);
        }
        let tab = self.tab_index() as f32;
        moving |= approach(&mut self.motion.tabs, tab, elapsed);
        if moving {
            window.request_animation_frame();
        }
    }

    /// Imagens do jogo em destaque, da biblioteca ou da loja.
    fn stage(&self) -> Option<&Art> {
        let product = self.panels.iter().find_map(|panel| match panel {
            Panel::Product { id, .. } => self.shop.product(id),
            _ => None,
        });
        product.map(|product| &product.art).or_else(|| self.focused().map(|game| &game.art))
    }

    /// Só troca o fundo quando a seleção para e a imagem nova já está pronta.
    fn update_hero(&mut self) {
        let wanted = self.stage().and_then(|art| art.hero.clone());
        if wanted != self.backdrop.current && self.selected_at.elapsed() >= SETTLE {
            let ready = wanted.as_ref().is_none_or(|path| self.images.get(path, ArtKind::Hero).is_some());
            if ready {
                self.backdrop.swap(wanted);
            }
        }
    }

    pub fn backdrop(&mut self, s: Style) -> Div {
        let height = s.px((s.units.0 * 0.36).clamp(640., 800.));
        let ground = rgb(s.theme.ground);
        let (old, new) = (self.backdrop.previous.clone(), self.backdrop.current.clone());
        let mut layer = |path: Option<PathBuf>| {
            self.picture(&path, ArtKind::Hero)
                .map(|image| div().absolute().size_full().child(image.size_full().object_fit(ObjectFit::Cover)))
        };
        let (previous, current) = (layer(old), layer(new));
        let fade = Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint());
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(height)
            // As artes da Epic são mais altas que esta faixa e vazariam por baixo dela.
            .overflow_hidden()
            .children(previous.map(|layer| {
                layer.with_animation(("saindo", self.backdrop.swaps), fade.clone(), |layer, t| layer.opacity(1. - t))
            }))
            .children(current.map(|layer| {
                layer.with_animation(("entrando", self.backdrop.swaps), fade, |layer, t| layer.opacity(t))
            }))
            .child(div().absolute().size_full().bg(linear_gradient(
                90.,
                linear_color_stop(alpha(ground, if s.theme.light { 0.92 } else { 0.82 }), 0.),
                linear_color_stop(alpha(ground, 0.), if s.theme.light { 0.8 } else { 0.62 }),
            )))
            // Dois véus juntos chegam ao fim devagar; um só deixaria uma linha onde a arte acaba.
            .children([0.25, 0.4].map(|start| {
                div().absolute().size_full().bg(linear_gradient(
                    180.,
                    linear_color_stop(alpha(ground, 0.), start),
                    linear_color_stop(ground, 1.),
                ))
            }))
            // Mantém as abas e o relógio legíveis sobre fundos claros.
            .when(!self.has_page(), |d| {
                d.child(div().absolute().top_0().w_full().h(s.px(190.)).bg(linear_gradient(
                    180.,
                    linear_color_stop(
                        alpha(ground, if s.theme.light { 1. } else { 0.85 }),
                        if s.theme.light { 0.35 } else { 0. },
                    ),
                    linear_color_stop(alpha(ground, 0.), 1.),
                )))
            })
            // A tela de detalhes, aberta pela grade, mostra o fundo inteiro.
            .when(self.grid && !self.has_page(), |d| d.child(div().absolute().size_full().bg(alpha(ground, 0.8))))
    }

    /// Uma tela de detalhes, da biblioteca ou da loja, está aberta.
    fn has_page(&self) -> bool {
        self.panels.iter().any(|panel| matches!(panel, Panel::Page { .. } | Panel::Product { .. }))
    }

    pub fn picture(&mut self, path: &Option<PathBuf>, kind: ArtKind) -> Option<gpui::Img> {
        self.images.get(path.as_ref()?, kind).map(img)
    }
}
