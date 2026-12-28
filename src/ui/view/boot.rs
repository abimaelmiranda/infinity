//! A abertura: o infinito se desenha e o nome aparece embaixo.
use crate::ui::{BOOT, Launcher, view::style::Style};
use gpui::{Background, Div, PathBuilder, Window, canvas, div, point, prelude::*, rgb};
use std::f32::consts::TAU;

const STEPS: usize = 120;

impl Launcher {
    pub fn boot_view(&self, s: Style, window: &Window) -> Option<Div> {
        let t = self.boot.elapsed().as_secs_f32() / BOOT.as_secs_f32();
        if t >= 1. {
            return None;
        }
        window.request_animation_frame();
        let phase = |from: f32, to: f32| {
            let x = ((t - from) / (to - from)).clamp(0., 1.);
            1. - (1. - x).powi(3)
        };
        let (draw, name, leave) = (phase(0.04, 0.56), phase(0.34, 0.66), phase(0.8, 1.));
        let color = Style { accent: rgb(s.theme.accent), ..s }.glow();
        Some(
            div()
                .absolute()
                .size_full()
                .occlude()
                .bg(rgb(s.theme.ground))
                .opacity(1. - leave)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(s.px(34.))
                .child(symbol(draw, color, 520., s))
                .child(
                    div()
                        .relative()
                        .top(s.px(20. * (1. - name)))
                        .opacity(name)
                        .font_family(s.theme.display)
                        .text_size(s.px(74.))
                        .line_height(s.px(92.))
                        .child("Infinity"),
                ),
        )
    }
}

/// O símbolo do app com esta largura; `draw`, de 0 a 1, é quanto do traço já saiu.
pub(super) fn symbol(draw: f32, color: Background, width: f32, s: Style) -> impl IntoElement {
    let (radius, line) = (width * 0.442, width * 0.042);
    let paint = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path = PathBuilder::stroke(s.px(line));
            for step in 0..=((STEPS as f32 * draw) as usize).max(1) {
                let (x, y) = infinity(step as f32 / STEPS as f32);
                let spot = center + point(s.px(radius * x), s.px(radius * y));
                if step == 0 { path.move_to(spot) } else { path.line_to(spot) }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    );
    paint.flex_shrink_0().w(s.px(width)).h(s.px(width * 0.4))
}

/// Ponto da curva do infinito (a lemniscata), com `t` de 0 a 1 dando a volta inteira a partir do meio.
fn infinity(t: f32) -> (f32, f32) {
    let angle = t * TAU + TAU / 4.;
    let scale = 1. / (1. + angle.sin().powi(2));
    (angle.cos() * scale, angle.sin() * angle.cos() * scale * 1.15)
}
