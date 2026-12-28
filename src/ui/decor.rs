//! Desenhos de fundo dos temas, e o relógio que os move.
use crate::ui::{Launcher, theme::CORE, view::style::Style};
use gpui::{
    Bounds, Context, Div, PathBuilder, Pixels, Point, Rgba, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgb, size,
};
use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

/// Movimentos lentos ficam suaves com metade dos quadros, e pela metade do trabalho.
pub const FRAME: Duration = Duration::from_millis(33);
const RESTING: Duration = Duration::from_millis(400);

/// Desenho de fundo, atrás dos jogos.
#[derive(Clone, Copy, PartialEq)]
pub enum Decor {
    /// Faíscas subindo; parado, não há o que mostrar.
    Sparks,
    /// Lâminas curvas sobrepostas.
    Blades,
    /// Fitas onduladas.
    Waves,
    /// Linhas finas de TV.
    Lines,
    /// Anéis em volta de um núcleo.
    Rings,
    /// Poeira de luz flutuando.
    Dust,
}

/// Tempo do desenho, em segundos. Parado, continua de onde estava.
pub struct Clock {
    time: f32,
    last: Option<Instant>,
}

impl Clock {
    pub fn new() -> Self {
        Self { time: 0., last: None }
    }

    pub fn advance(&mut self, moving: bool) {
        let now = Instant::now();
        // Um quadro atrasado não vira um salto.
        let elapsed = self.last.map_or(0., |last| (now - last).as_secs_f32().min(0.1));
        self.last = moving.then_some(now);
        self.time += if moving { elapsed } else { 0. };
    }
}

impl Launcher {
    /// Redesenha enquanto há o que mover.
    pub fn move_decor(window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let moving = this.update_in(cx, |launcher, window, cx| {
                    let moving = launcher.decor_moves(window);
                    if moving {
                        cx.notify();
                    }
                    moving
                });
                let Ok(moving) = moving else { return };
                cx.background_executor().timer(if moving { FRAME } else { RESTING }).await;
            }
        })
        .detach();
    }

    /// Atrás de outra janela, de uma página ou com um jogo aberto, a placa de vídeo é dos outros.
    fn decor_moves(&self, window: &Window) -> bool {
        self.settings.moving_background && self.running.is_none() && !self.on_web() && window.is_window_active()
    }

    pub fn advance_decor(&mut self, window: &Window) {
        self.clock.advance(self.decor_moves(window));
    }

    pub fn decor(&self, s: Style) -> Div {
        backdrop(&self.clock, self.settings.moving_background, s)
    }
}

/// O desenho do tema na janela inteira.
pub fn backdrop(clock: &Clock, moving: bool, s: Style) -> Div {
    let time = clock.time;
    let paint = canvas(|_, _, _| (), move |bounds, _, window, _| Scene { s, bounds, time }.paint(window));
    // Faíscas paradas não têm o que mostrar.
    let shown = s.theme.decor != Decor::Sparks || moving;
    // Um véu de cor, que nasce no alto à direita e some no canto oposto.
    let veil = s.blend(45., 0., if s.theme.light { 0.16 } else { 0.18 });
    div().absolute().size_full().bg(veil).when(shown, |d| d.child(paint.size_full()))
}

struct Scene {
    s: Style,
    bounds: Bounds<Pixels>,
    time: f32,
}

impl Scene {
    fn paint(&self, window: &mut Window) {
        match self.s.theme.decor {
            Decor::Sparks => self.sparks(window),
            Decor::Blades => self.blades(window),
            Decor::Waves => self.waves(window),
            Decor::Lines => self.lines(window),
            Decor::Rings => self.rings(window),
            Decor::Dust => self.dust(window),
        }
    }

    /// Frações da janela viram pontos na tela.
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.bounds.origin + point(self.bounds.size.width * x, self.bounds.size.height * y)
    }

    fn tint(&self, a: f32) -> Rgba {
        Rgba { a, ..self.s.accent }
    }

    fn dot(&self, window: &mut Window, center: Point<Pixels>, radius: f32, color: Rgba) {
        let radius = self.s.px(radius);
        let square = Bounds::new(center - point(radius, radius), size(radius * 2., radius * 2.));
        window.paint_quad(fill(square, color).corner_radii(radius));
    }

    fn sparks(&self, window: &mut Window) {
        for index in 0..34 {
            let [place, speed, phase, weight] = [1., 2., 3., 4.].map(|salt| scatter(index as f32, salt));
            let life = (phase + self.time * (0.035 + 0.05 * speed)).fract();
            let sway = 0.012 * (self.time * (0.5 + speed) + phase * TAU).sin();
            // Acende depois de nascer e apaga antes de chegar ao alto.
            let glow = (life * 5.).min(1.) * (1. - life).powi(2);
            self.dot(window, self.at(place + sway, 1.02 - 0.75 * life), 2. + 3.4 * weight, self.tint(0.95 * glow));
        }
    }

    fn dust(&self, window: &mut Window) {
        let warm = rgb(0xf3d9a4);
        for index in 0..70 {
            let [x, y, speed, phase] = [5., 6., 7., 8.].map(|salt| scatter(index as f32, salt));
            let x = (x + self.time * (0.002 + 0.006 * speed)).fract();
            let y = y + 0.03 * (self.time * (0.12 + 0.2 * speed) + phase * TAU).sin();
            let twinkle = 0.5 + 0.5 * (self.time * (0.4 + speed) + phase * TAU * 2.).sin();
            let color = Rgba { a: 0.12 + 0.5 * twinkle * phase, ..if index % 3 == 0 { warm } else { self.s.accent } };
            self.dot(window, self.at(x, y), 1.4 + 3.2 * speed * phase, color);
        }
    }

    fn blades(&self, window: &mut Window) {
        let light = self.s.theme.light;
        let glow = |a: f32| if light { Rgba { r: 1., g: 1., b: 1., a: a * 3. } } else { self.tint(a) };
        for (index, color) in [glow(0.12), self.tint(0.10), glow(0.16), self.tint(0.16)].into_iter().enumerate() {
            let sway = 0.022 * (self.time * 0.42 + index as f32 * 1.1).sin();
            let shift = index as f32 * 0.085 + sway;
            let mut path = PathBuilder::fill();
            path.move_to(self.at(0.56 + shift, 0.));
            path.curve_to(self.at(0.50 + shift, 1.), self.at(0.78 + shift + sway, 0.5));
            path.line_to(self.at(1., 1.));
            path.line_to(self.at(1., 0.));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }

    fn waves(&self, window: &mut Window) {
        const STEPS: usize = 56;
        for (top, thick, bend, a, speed) in
            [(0.62, 0.13, 0.085, 0.10, 0.22), (0.68, 0.085, -0.065, 0.13, 0.31), (0.71, 0.05, 0.10, 0.16, -0.26)]
        {
            let height = |x: f32| top - 0.03 * x - bend * (x * TAU - self.time * speed).sin();
            // A fita engorda e afina ao longo do caminho, como se girasse.
            let width = |x: f32| thick * (0.72 + 0.28 * (x * TAU * 0.8 + self.time * speed * 0.7).cos());
            let mut path = PathBuilder::fill();
            path.move_to(self.at(0., height(0.)));
            let steps = || (0..=STEPS).map(|step| step as f32 / STEPS as f32);
            steps().skip(1).for_each(|x| path.line_to(self.at(x, height(x))));
            steps().rev().for_each(|x| path.line_to(self.at(x, height(x) + width(x))));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, self.tint(a));
            }
        }
    }

    fn lines(&self, window: &mut Window) {
        let (width, height) = (self.bounds.size.width, self.bounds.size.height);
        let gap = self.s.px(9.);
        for index in 0..(height / gap) as usize {
            let origin = self.bounds.origin + point(px(0.), gap * index as f32);
            window.paint_quad(fill(Bounds::new(origin, size(width, px(1.))), Rgba { a: 0.05, ..rgb(0x20404f) }));
        }
        // A varredura de um tubo, que desce devagar.
        let band = height * 0.22;
        let top = (height + band) * (self.time / 11.).fract() - band;
        let sweep = linear_gradient(
            180.,
            linear_color_stop(self.tint(0.), 0.),
            linear_color_stop(self.tint(if self.time > 0. { 0.14 } else { 0. }), 1.),
        );
        window.paint_quad(fill(Bounds::new(self.bounds.origin + point(px(0.), top), size(width, band)), sweep));
    }

    fn rings(&self, window: &mut Window) {
        let center = self.at(CORE.0, CORE.1);
        for index in 0..6 {
            let radius = self.s.px(120. + index as f32 * 92.);
            let mut path = PathBuilder::stroke(self.s.px(if index % 2 == 0 { 3. } else { 16. }));
            // Vizinhos giram ao contrário, e os de dentro mais depressa.
            let turn = self.time * (0.034 - index as f32 * 0.004) * if index % 2 == 0 { 1. } else { -1. };
            for step in 0..=72 {
                // Cada anel abre em um lugar diferente.
                let angle = (step as f32 / 72. * 0.86 + index as f32 * 0.17 + turn) * TAU;
                let spot = center + point(radius * angle.cos(), radius * angle.sin());
                if step == 0 { path.move_to(spot) } else { path.line_to(spot) }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, self.tint(0.13 - index as f32 * 0.015));
            }
        }
    }
}

/// Número entre 0 e 1 que parece sorteado, mas é sempre o mesmo para cada ponto.
fn scatter(index: f32, salt: f32) -> f32 {
    ((index * 12.9898 + salt * 78.233).sin() * 43758.547).rem_euclid(1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relogio_para_e_continua_sem_salto() {
        let mut clock = Clock::new();
        clock.advance(true);
        std::thread::sleep(Duration::from_millis(20));
        clock.advance(true);
        let stopped = clock.time;
        assert!(stopped >= 0.02);
        clock.advance(false);
        std::thread::sleep(Duration::from_millis(20));
        clock.advance(true);
        assert_eq!(clock.time, stopped, "o tempo parado não conta");
    }

    #[test]
    fn pontos_espalhados() {
        let places: Vec<f32> = (0..70).map(|index| scatter(index as f32, 1.)).collect();
        assert!(places.iter().all(|place| (0. ..1.).contains(place)));
        assert!((0..4).all(|part| places.iter().filter(|place| (**place * 4.) as i32 == part).count() > 6));
    }
}
