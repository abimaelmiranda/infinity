//! As falhas guardadas: avisar depois de uma e entregar os arquivos a quem quiser mandar.
use crate::ui::{Launcher, Msg, panels::question::Question, plain};
use infinity::{crash::Reports, system, t};

impl Launcher {
    /// Na abertura seguinte a uma falha, conta que há um relatório.
    pub(super) fn tell_last_crash(&mut self) {
        if Reports::at(&self.storage.root).take_unseen() {
            self.notify_user(t!("O Infinity fechou por erro. O relatório está em Configurações > Sobre"));
        }
    }

    pub fn reports_label(&self) -> String {
        match self.crashes {
            0 => t!("nenhum").into(),
            1 => t!("1 guardado").into(),
            count => t!("{count} guardados", count),
        }
    }

    pub fn choose_reports(&mut self) {
        if self.crashes == 0 {
            return self.notify_user(t!("Nenhuma falha guardada"));
        }
        self.ask(Question::Reports, "");
    }

    /// Junta os arquivos e mostra a pasta. Quem manda é a pessoa.
    pub fn pack_reports(&mut self) {
        self.background(|storage, tx| {
            let reports = Reports::at(&storage.root);
            let result = plain(reports.pack().and_then(|folder| system::open(folder, "", None)));
            _ = tx.send_blocking(Msg::Notice(match result {
                Ok(_) => t!("Pronto: mande o arquivo Infinity-falhas.zip").into(),
                Err(problem) => t!("Não foi possível reunir os relatórios: {problem}", problem),
            }));
        });
    }
}
