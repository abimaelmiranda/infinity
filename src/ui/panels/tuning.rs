//! Painel com os ajustes de um emulador ou de uma recompilação: cada linha é uma opção, e as últimas voltam tudo ao
//! padrão e abrem as opções do próprio programa.
use crate::ui::{
    Launcher,
    panels::{Panel, Row, row},
    plain,
};
use infinity::{emulators::System, gamepad::Action, language::translate, recomps::Recomp, system, t, tuning::Tuner};

pub fn tuning_rows(tuner: &Tuner, has_launcher: bool) -> Vec<Row> {
    let options = tuner.options().map(|option| row(translate(&option.label), tuner.value(option)));
    let reset = row(t!("Voltar ao padrão"), t!("só estes ajustes"));
    let launcher = has_launcher.then(|| row(t!("Todas as opções"), t!("na janela do projeto")));
    options.chain([reset]).chain(launcher).collect()
}

/// A explicação da opção em foco.
pub fn tuning_about(tuner: &Tuner, selected: usize) -> String {
    match tuner.options().nth(selected) {
        Some(option) => translate(&option.about).into(),
        None => t!("O controle e as outras opções ficam como estão.").into(),
    }
}

impl Launcher {
    pub fn open_tuning(&mut self, system: &'static System) {
        match plain(system.tuner(&self.emulators_root())) {
            Ok(tuner) => {
                let title = t!("Ajustes do {emulator}", emulator = system.emulator);
                self.panels.push(Panel::Tuning { title, launcher: None, tuner, selected: 0 });
            }
            Err(problem) => self.notify_user(problem),
        }
    }

    pub(super) fn tune_row() -> Row {
        row(t!("Opções da recompilação"), t!("tela, imagem e desempenho"))
    }

    pub(super) fn can_tune(&self, recomp: &Recomp) -> bool {
        recomp.is_tunable() && recomp.installed(&self.recomps_root()).is_some()
    }

    pub(super) fn open_recomp_tuning(&mut self, recomp: &'static Recomp) {
        let root = self.recomps_root();
        match plain(recomp.tuner(&root)) {
            Ok(tuner) => {
                let title = t!("Opções de {game}", game = recomp.game);
                self.panels.push(Panel::Tuning { title, launcher: recomp.launcher(&root), tuner, selected: 0 });
            }
            Err(problem) => self.notify_user(problem),
        }
    }

    /// Confirmar e direita passam para a escolha seguinte; esquerda, para a anterior.
    pub fn tune(&mut self, action: Action) {
        let Some(Panel::Tuning { tuner, selected, launcher, .. }) = self.panels.last_mut() else { return };
        let last = tuner.options().count();
        let option = tuner.options().nth(*selected);
        let result = match (option, &*launcher) {
            (Some(option), _) => tuner.step(option, action != Action::Left),
            (None, _) if action != Action::Confirm => return,
            (None, Some(program)) if *selected > last => {
                let opened = system::open(program, "", program.parent()).map(drop);
                // Essa janela muda o mesmo arquivo; o que está neste painel ficaria velho.
                self.panels.pop();
                opened
            }
            (None, _) => tuner.reset(),
        };
        if let Err(problem) = plain(result) {
            self.notify_user(problem);
        }
    }
}
