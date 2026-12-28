//! Painel com os ajustes de um emulador: cada linha é uma opção, e a última volta tudo ao padrão.
use crate::ui::{
    Launcher,
    panels::{Panel, Row, row},
    plain,
};
use infinity::{
    emulators::{System, tuning::Tuner},
    gamepad::Action,
    language::translate,
    t,
};

pub fn tuning_rows(tuner: &Tuner) -> Vec<Row> {
    let options = tuner.options().map(|option| row(translate(&option.label), tuner.value(option)));
    options.chain([row(t!("Voltar ao padrão"), t!("só estes ajustes"))]).collect()
}

/// O título e a explicação da opção em foco.
pub fn tuning_text(system: &System, tuner: &Tuner, selected: usize) -> (String, String) {
    let about = match tuner.options().nth(selected) {
        Some(option) => translate(&option.about).into(),
        None => t!("O controle e as outras opções do emulador ficam como estão.").into(),
    };
    (t!("Ajustes do {emulator}", emulator = system.emulator), about)
}

impl Launcher {
    pub fn open_tuning(&mut self, system: &'static System) {
        match plain(system.tuner(&self.emulators_root())) {
            Ok(tuner) => self.panels.push(Panel::Tuning { system, tuner, selected: 0 }),
            Err(problem) => self.notify_user(problem),
        }
    }

    /// Confirmar e direita passam para a escolha seguinte; esquerda, para a anterior.
    pub fn tune(&mut self, action: Action) {
        let Some(Panel::Tuning { tuner, selected, .. }) = self.panels.last_mut() else { return };
        let option = tuner.options().nth(*selected);
        let result = match option {
            Some(option) => tuner.step(option, action != Action::Left),
            None if action == Action::Confirm => tuner.reset(),
            None => return,
        };
        if let Err(problem) = plain(result) {
            self.notify_user(problem);
        }
    }
}
