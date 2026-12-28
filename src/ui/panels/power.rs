//! Menu de energia: suspender ou hibernar, reiniciar e desligar o PC pelo controle.
use crate::ui::{
    Launcher, Msg,
    panels::{
        commands::{Command, Commands},
        question::Question,
        row,
    },
    plain,
};
use infinity::{system::power::Power, t};

impl Launcher {
    pub(super) fn power_commands(&self) -> Commands {
        let rest = Power::rest().map(|power| {
            let label = if power == Power::Hibernate { t!("Hibernar") } else { t!("Suspender") };
            (Command::Power(power), row(label, t!("volta de onde parou")))
        });
        let others = [
            (Command::Power(Power::Restart), row(t!("Reiniciar"), "")),
            (Command::Power(Power::ShutDown), row(t!("Desligar"), "")),
        ];
        rest.into_iter().chain(others).collect()
    }

    /// Suspender e hibernar não perdem nada; o resto pede confirmação.
    pub(super) fn choose_power(&mut self, power: Power) {
        if matches!(power, Power::Restart | Power::ShutDown) {
            return self.ask(Question::Power(power), "");
        }
        self.panels.clear();
        self.apply_power(power);
    }

    pub(super) fn apply_power(&mut self, power: Power) {
        self.save();
        self.background(move |_, tx| {
            if let Err(problem) = plain(power.apply()) {
                _ = tx.send_blocking(Msg::Notice(problem));
            }
        });
    }

    /// O que se perde ao desligar agora.
    pub fn power_warning(&self) -> String {
        if let Some(running) = &self.running {
            return t!("{title} ainda está aberto: o que não foi salvo no jogo se perde.", title = running.title);
        }
        if self.transfers.any_ours() {
            return t!("Há uma instalação em andamento, e ela para agora.").into();
        }
        t!("Os outros programas abertos também fecham.").into()
    }
}
