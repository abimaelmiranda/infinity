//! Ligar e desligar a medição da temperatura do processador, que é opcional.
use crate::ui::{Launcher, Msg, panels::question::Question, plain};
use anyhow::{Result, bail};
use infinity::{
    http,
    settings::Metric,
    system::heat::{self, Finish},
    t,
};
use std::sync::atomic::AtomicBool;

/// O que este PC tem agora.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heat {
    supported: bool,
    installed: bool,
    driver: bool,
    /// Instalando ou removendo.
    busy: bool,
}

impl Heat {
    pub fn find() -> Self {
        Self {
            supported: heat::is_supported(),
            installed: heat::is_installed(),
            driver: heat::has_driver(),
            busy: false,
        }
    }

    pub fn has_driver(self) -> bool {
        self.driver && !self.busy
    }

    pub fn label(self) -> &'static str {
        match self {
            Self { busy: true, .. } => t!("esperando o Windows"),
            Self { installed: true, .. } => t!("ligado"),
            Self { supported: false, .. } => t!("só em processadores Ryzen"),
            _ => t!("opcional, precisa de permissão"),
        }
    }
}

impl Launcher {
    pub fn choose_heat(&mut self) {
        match self.heat {
            Heat { busy: true, .. } => {}
            Heat { installed: true, .. } => self.ask(Question::RemoveHeat(false), ""),
            Heat { supported: true, .. } => self.ask(Question::AddHeat, ""),
            _ => self.notify_user(t!("Por enquanto, disponível só para processadores Ryzen")),
        }
    }

    pub fn heat_explanation(&self) -> String {
        let driver = if self.heat.driver {
            t!("O driver PawnIO já está neste PC.")
        } else {
            t!("Baixa e instala o PawnIO, um driver aberto e assinado; alguns anti-cheats podem reclamar dele.")
        };
        t!(
            "{driver} O Windows vai pedir permissão para o ajudante que lê a temperatura; o \
             Infinity continua sem ser administrador.",
            driver
        )
    }

    pub fn add_heat(&mut self) {
        self.change_heat(t!("Pronto. A temperatura aparece no próximo jogo"), add);
    }

    pub fn remove_heat(&mut self, driver: bool) {
        let done = if driver { t!("Ajudante e driver removidos") } else { t!("Ajudante removido") };
        self.change_heat(done, move || heat::remove(driver));
    }

    fn change_heat(&mut self, done: &'static str, change: impl FnOnce() -> Result<Finish> + Send + 'static) {
        if self.heat.busy {
            return;
        }
        self.heat.busy = true;
        self.background(move |_, tx| {
            let result = plain(change()).map(|finish| match finish {
                Finish::Ready => done,
                Finish::NeedsRestart => t!("Falta só reiniciar o PC para o driver terminar de mudar"),
            });
            _ = tx.send_blocking(Msg::Heat(result));
        });
    }

    pub fn heat_changed(&mut self, result: Result<&'static str, String>) {
        self.heat = Heat::find();
        // Quem acabou de instalar quer ver o número no contador.
        let metrics = &mut self.settings.metrics;
        if result.is_ok() && self.heat.installed && !metrics.contains(&Metric::CpuTemperature) {
            metrics.push(Metric::CpuTemperature);
            self.report(self.storage.save_settings(&self.settings));
        }
        self.notify_user(match result {
            Ok(done) => done.into(),
            Err(problem) => t!("Algo deu errado: {problem}", problem),
        });
    }
}

fn add() -> Result<Finish> {
    if heat::has_driver() {
        return heat::install(None);
    }
    let file = std::env::temp_dir().join(format!("infinity-pawnio-{}.exe", std::process::id()));
    let result = http::download(heat::DRIVER.url, &file, &AtomicBool::new(false), &mut |_| {}).and_then(|digest| {
        // O ajudante confere de novo, já como administrador.
        if digest.as_deref() != Some(heat::DRIVER.sha256) {
            bail!(t!("o driver baixado não é o esperado"));
        }
        heat::install(Some(&file))
    });
    _ = std::fs::remove_file(&file);
    result
}
