//! Seção Desempenho: as permissões para medir e o contador que aparece durante o jogo.
use super::{Look, Switch, flip};
use crate::ui::{
    Launcher,
    panels::{
        commands::{Command, Commands},
        row, switch,
    },
};
use infinity::{
    settings::{Corner, CounterStyle, Metric},
    system::{heat, overlay},
    t,
};

impl Launcher {
    pub fn counter_label(&self) -> &'static str {
        match self.settings.counter {
            CounterStyle::Off => t!("desligado"),
            CounterStyle::Fps => t!("só o FPS"),
            CounterStyle::Full => t!("completo"),
        }
    }

    pub(super) fn performance_commands(&self) -> Commands {
        let corner = match self.settings.corner {
            Corner::TopLeft => t!("em cima, à esquerda"),
            Corner::TopRight => t!("em cima, à direita"),
            Corner::BottomRight => t!("embaixo, à direita"),
            Corner::BottomLeft => t!("embaixo, à esquerda"),
        };
        let mut list = vec![
            (Command::AllowFps, row(t!("Medir FPS"), self.fps_access.label())),
            (Command::Cycle(Look::Counter), row(t!("Contador durante o jogo"), self.counter_label())),
            (Command::Cycle(Look::Corner), row(t!("Canto do contador"), corner)),
        ];
        if overlay::is_available() {
            let place = Self::place_label(self.settings.counter_place);
            list.push((Command::Cycle(Look::Place), row(t!("Modo do contador"), place)));
        }
        if heat::NEEDS_HELPER {
            list.insert(1, (Command::Heat, row(t!("Medir temperatura do processador"), self.heat.label())));
        }
        if self.settings.counter == CounterStyle::Full {
            let chosen = match self.settings.metrics.len() {
                1 => t!("1 medição").into(),
                count => t!("{count} medições", count),
            };
            list.push((Command::Metrics, row(t!("O que o contador mostra"), chosen)));
        }
        if self.heat.has_driver() {
            list.push((
                Command::HeatDriver,
                row(t!("Remover o driver PawnIO"), t!("mede a temperatura do processador")),
            ));
        }
        list
    }

    pub(in crate::ui::panels) fn metrics_commands(&self) -> Commands {
        let metrics = Metric::ALL.into_iter().map(|metric| {
            let on = self.settings.metrics.contains(&metric);
            (Command::Toggle(Switch::Metric(metric)), switch(metric.label(), on))
        });
        metrics.collect()
    }

    pub(super) fn toggle_metric(&mut self, metric: Metric) {
        flip(&mut self.settings.metrics, metric);
        self.report(self.storage.save_settings(&self.settings));
    }
}
