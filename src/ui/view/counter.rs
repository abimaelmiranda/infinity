//! Desenho do contador no canto da tela, com as linhas que a pessoa escolheu.
use crate::ui::{
    Launcher,
    injection::Inside,
    monitor::{FpsAccess, HOT, Monitor, Reading},
    view::{
        style::{Style, alpha},
        text::bytes,
    },
};
use gpui::{Div, FontWeight, Window, div, prelude::*, rgb};
use infinity::{
    settings::{CounterStyle, Metric},
    system::clock,
    t,
};

const HOT_INK: u32 = 0xff7b7f;

/// O nome curto e o valor. `None` quando este PC não informa.
fn line(metric: Metric, now: &Reading, access: FpsAccess) -> Option<(&'static str, String)> {
    let gpu = now.gpu.unwrap_or_default();
    let fps = |read: fn(f32) -> String, value: Option<f32>| value.map_or_else(|| "–".into(), read);
    let whole = |value: f32| format!("{value:.0}");
    Some(match metric {
        // Diz só aqui que falta a permissão, em vez de repetir em cada linha.
        Metric::Fps if now.fps.is_none() && access != FpsAccess::Granted => ("FPS", t!("sem permissão").into()),
        Metric::Fps => ("FPS", fps(whole, now.fps.map(|fps| fps.now))),
        Metric::AverageFps => (t!("Média"), fps(whole, now.fps.map(|fps| fps.average))),
        Metric::LowFps => (t!("1% pior"), fps(whole, now.fps.map(|fps| fps.low))),
        Metric::FrameTime => {
            (t!("Quadro"), fps(|fps| format!("{:.1} ms", 1000. / fps.max(0.1)), now.fps.map(|fps| fps.now)))
        }
        Metric::GpuUsage => (t!("Placa"), format!("{}%", gpu.usage?)),
        Metric::GpuTemperature => (t!("Placa"), format!("{} °C", gpu.temperature?)),
        Metric::VideoMemory => (t!("Vídeo"), bytes(gpu.memory?.used)),
        Metric::GpuPower => (t!("Consumo"), format!("{} W", gpu.watts?)),
        Metric::GpuFan => (t!("Ventoinha"), format!("{}%", gpu.fan?)),
        Metric::Cpu => (t!("Processador"), format!("{}%", now.cpu?)),
        Metric::CpuTemperature => (t!("Processador"), format!("{} °C", now.cpu_heat?)),
        Metric::Memory => (t!("Memória"), bytes(now.memory?.used)),
        Metric::Clock => (t!("Hora"), clock::read().0),
    })
}

fn is_hot(metric: Metric, now: &Reading) -> bool {
    let degrees = match metric {
        Metric::GpuTemperature => now.gpu.and_then(|gpu| gpu.temperature),
        Metric::CpuTemperature => now.cpu_heat,
        _ => None,
    };
    degrees.is_some_and(|degrees| degrees >= HOT)
}

impl Launcher {
    pub fn counter_lines(&self) -> Vec<(&'static str, String, bool)> {
        let now = self.monitor.as_ref().map(Monitor::latest).unwrap_or_default();
        // Dentro do jogo, os quadros não dependem da permissão.
        let access = if now.inside == Inside::No { self.fps_access } else { FpsAccess::Granted };
        let chosen = |metric: &Metric| match self.settings.counter {
            CounterStyle::Off => false,
            CounterStyle::Fps => *metric == Metric::Fps,
            CounterStyle::Full => self.settings.metrics.contains(metric),
        };
        let lines = Metric::ALL.into_iter().filter(chosen);
        lines
            .filter_map(|metric| {
                let (label, value) = line(metric, &now, access)?;
                Some((label, value, is_hot(metric, &now)))
            })
            .collect()
    }

    /// Largura e altura em unidades de 1080p. `None` sem nada para mostrar.
    pub fn counter_size(&self) -> Option<(f32, f32)> {
        let lines = self.counter_lines().len();
        let width = match self.settings.counter {
            CounterStyle::Full => 300.,
            // "sem permissão" ocupa mais que um número.
            _ if self.fps_access != FpsAccess::Granted => 260.,
            _ => 170.,
        };
        (lines > 0).then_some((width, 32. + 36. * lines as f32))
    }

    pub fn counter_view(&self, factor: f32, window: &Window) -> Div {
        let s = Style { factor, ..self.style(window) };
        let lines = self.counter_lines().into_iter().map(|(label, value, hot)| {
            div()
                .flex()
                .justify_between()
                .child(div().text_color(rgb(0xb8b8b8)).child(label))
                .child(div().font_weight(FontWeight::BOLD).when(hot, |d| d.text_color(rgb(HOT_INK))).child(value))
        });
        // Sempre claro sobre escuro: atrás dele pode haver qualquer cor.
        div()
            .size_full()
            .px(s.px(18.))
            .py(s.px(12.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(s.px(4.))
            .rounded(s.px(10.))
            .bg(alpha(rgb(0x000000), 0.62))
            .text_color(rgb(0xffffff))
            .font_family(super::BODY)
            .text_size(s.px(23.))
            .line_height(s.px(32.))
            .children(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use infinity::system::{fps::Fps, sensors::Gpu};

    #[test]
    fn mostra_o_que_o_pc_informa() {
        let gpu = Gpu { temperature: Some(HOT), ..Gpu::default() };
        let fps = Fps { now: 50., average: 60., low: 30. };
        let now = Reading { gpu: Some(gpu), fps: Some(fps), ..Reading::default() };
        let value = |metric| line(metric, &now, FpsAccess::Granted).map(|(_, value)| value);
        assert_eq!(value(Metric::FrameTime).unwrap(), "20.0 ms");
        assert_eq!(value(Metric::GpuTemperature).unwrap(), format!("{HOT} °C"));
        assert_eq!(value(Metric::GpuFan), None);
        assert!(is_hot(Metric::GpuTemperature, &now) && !is_hot(Metric::GpuUsage, &now));
        let blocked = |metric| line(metric, &Reading::default(), FpsAccess::Missing).unwrap().1;
        assert_eq!(blocked(Metric::Fps), "sem permissão");
        assert_eq!(blocked(Metric::LowFps), "–");
    }
}
