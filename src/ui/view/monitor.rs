//! Desenho das medições: cartões do painel.
use crate::ui::{
    Launcher,
    monitor::{FpsAccess, HISTORY, HOT, Monitor, Reading},
    view::{
        style::{Style, alpha},
        text::bytes,
    },
};
use gpui::{Div, FontWeight, PathBuilder, Rgba, canvas, div, point, prelude::*, rgb};
use infinity::{system::sensors::Memory, t};

const ALERT: u32 = 0xe5484d;

struct Card {
    label: &'static str,
    value: String,
    detail: String,
    hot: bool,
    /// Altura do gráfico em cada leitura, de 0 a 1.
    line: Vec<Option<f32>>,
}

/// Curva do último minuto; a leitura mais nova fica na borda direita.
fn graph(line: Vec<Option<f32>>, color: Rgba, s: Style) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let step = bounds.size.width / (HISTORY - 1) as f32;
            let start = HISTORY - line.len();
            let spots: Vec<_> = line
                .iter()
                .enumerate()
                .filter_map(|(index, value)| {
                    let x = step * (start + index) as f32;
                    Some(bounds.origin + point(x, bounds.size.height * (1. - value.as_ref()?.clamp(0., 1.))))
                })
                .collect();
            let [first, .., last] = spots.as_slice() else { return };
            let mut area = PathBuilder::fill();
            let mut stroke = PathBuilder::stroke(s.px(3.));
            area.move_to(point(first.x, bounds.bottom()));
            for (index, spot) in spots.iter().enumerate() {
                area.line_to(*spot);
                if index == 0 { stroke.move_to(*spot) } else { stroke.line_to(*spot) }
            }
            area.line_to(point(last.x, bounds.bottom()));
            area.close();
            for (path, color) in [(area.build(), alpha(color, 0.18)), (stroke.build(), color)] {
                if let Ok(path) = path {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
}

impl Launcher {
    /// O que este PC informa sobre a partida. O que ele não informa não aparece.
    fn cards(&self, monitor: &Monitor) -> Vec<Card> {
        let now = monitor.latest();
        let line = |value: fn(&Reading) -> Option<f32>| monitor.history.iter().map(value).collect::<Vec<_>>();
        let percent = |value: u32| value as f32 / 100.;
        let of = |memory: Memory| t!("de {total}", total = bytes(memory.total));
        let gpu = now.gpu.unwrap_or_default();
        let mut cards = Vec::new();
        if let Some(fps) = now.fps {
            let top = monitor.history.iter().filter_map(|r| r.fps).fold(1f32, |top, fps| top.max(fps.now));
            cards.push(Card {
                label: t!("FPS médio"),
                value: format!("{:.0}", fps.average),
                detail: t!("piores momentos {fps}", fps = format!("{:.0}", fps.low)),
                hot: false,
                line: monitor.history.iter().map(|r| Some(r.fps?.now / (top * 1.1))).collect(),
            });
        } else if self.fps_access != FpsAccess::Granted {
            cards.push(Card {
                label: "FPS",
                value: "–".into(),
                detail: t!("libere em Configurações").into(),
                hot: false,
                line: Vec::new(),
            });
        }
        if let Some(temperature) = gpu.temperature {
            let power = gpu.watts.map(|watts| format!("{watts} W"));
            let fan =
                gpu.fan.map(|fan| if fan == 0 { t!("ventoinha parada").into() } else { t!("ventoinha {fan}%", fan) });
            cards.push(Card {
                label: t!("Temperatura da placa"),
                value: format!("{temperature} °C"),
                detail: power.into_iter().chain(fan).collect::<Vec<_>>().join(" · "),
                hot: temperature >= HOT,
                // De 20 a 100 graus.
                line: line(|reading| Some((reading.gpu?.temperature? as f32 - 20.) / 80.)),
            });
        }
        if let Some(usage) = gpu.usage {
            cards.push(Card {
                label: t!("Placa de vídeo"),
                value: format!("{usage}%"),
                detail: t!("em uso").into(),
                hot: false,
                line: monitor.history.iter().map(|r| Some(percent(r.gpu?.usage?))).collect(),
            });
        }
        if let Some(memory) = gpu.memory {
            cards.push(Card {
                label: t!("Memória de vídeo"),
                value: bytes(memory.used),
                detail: of(memory),
                hot: false,
                line: line(|reading| Some(reading.gpu?.memory?.fraction())),
            });
        }
        if let Some(usage) = now.cpu {
            cards.push(Card {
                label: t!("Processador"),
                value: format!("{usage}%"),
                detail: t!("em uso").into(),
                hot: false,
                line: monitor.history.iter().map(|r| r.cpu.map(percent)).collect(),
            });
        }
        if let Some(temperature) = now.cpu_heat {
            cards.push(Card {
                label: t!("Temperatura do processador"),
                value: format!("{temperature} °C"),
                detail: String::new(),
                hot: temperature >= HOT,
                line: line(|reading| Some((reading.cpu_heat? as f32 - 20.) / 80.)),
            });
        }
        if let Some(memory) = now.memory {
            cards.push(Card {
                label: t!("Memória"),
                value: bytes(memory.used),
                detail: of(memory),
                hot: false,
                line: line(|reading| Some(reading.memory?.fraction())),
            });
        }
        cards
    }

    pub fn monitor_cards(&self, s: Style) -> Option<Div> {
        let cards = self.cards(self.monitor.as_ref()?).into_iter().map(|card| {
            let color = if card.hot { rgb(ALERT) } else { s.accent };
            div()
                .w(s.px(330.))
                .h(s.px(236.))
                .flex()
                .flex_col()
                .justify_between()
                .overflow_hidden()
                .rounded(s.px(s.theme.radius))
                .bg(alpha(rgb(s.theme.panel), 0.92))
                .child(
                    div()
                        .px(s.px(24.))
                        .pt(s.px(20.))
                        .flex()
                        .flex_col()
                        .child(div().text_size(s.px(20.)).text_color(rgb(s.theme.muted)).child(card.label))
                        .child(
                            div()
                                .font_family(s.theme.display)
                                .font_weight(FontWeight::BOLD)
                                .text_size(s.px(46.))
                                .line_height(s.px(58.))
                                .when(card.hot, |d| d.text_color(color))
                                .child(card.value),
                        )
                        .child(div().truncate().text_size(s.px(19.)).text_color(rgb(s.theme.soft)).child(card.detail)),
                )
                .child(div().h(s.px(76.)).w_full().child(graph(card.line, color, s)))
        });
        Some(div().flex().flex_wrap().gap(s.px(20.)).children(cards))
    }
}
