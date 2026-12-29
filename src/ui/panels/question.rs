//! O que só acontece depois de uma confirmação.
use crate::ui::{Launcher, Msg, panels::Panel, plain};
use gpui::{Context, Window};
use infinity::{
    epic, model::Source, recomps::Recomp, retro, settings::CounterPlace, sgdb, steam, system::power::Power, t, web,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Question {
    Game,
    /// Os arquivos do jogo no disco.
    Files,
    /// Os arquivos de uma recompilação.
    Recomp(&'static Recomp),
    Steam,
    Epic,
    Retro,
    GridKey,
    /// Logins e cookies das páginas da web.
    Pages,
    /// Reiniciar ou desligar o PC.
    Power(Power),
    /// Medir a temperatura do processador.
    AddHeat,
    /// Baixar o programa que falta para instalar os jogos desta loja por aqui.
    Tool(Source),
    /// Tirar o ajudante; com `true`, também o driver.
    RemoveHeat(bool),
    /// Trocar o save atual pela cópia feita nesta hora.
    Restore(u64),
    /// Juntar as falhas guardadas para a pessoa mandar.
    Reports,
    /// Fechar o app e reabrir na versão nova.
    Update,
    /// Pôr o contador dentro de um jogo com este anti-cheat.
    Inject(&'static str),
}

impl Launcher {
    /// Pede confirmação antes de fazer algo que não dá para desfazer.
    pub fn ask(&mut self, what: Question, id: &str) {
        self.panels.push(Panel::Confirm { what, id: id.into(), selected: 0 });
    }

    /// O que foi confirmado no painel de confirmação.
    pub(super) fn answer_yes(&mut self, what: Question, id: &str, window: &Window, cx: &mut Context<Self>) {
        let result = match what {
            Question::Game => {
                self.library.games.retain(|game| game.id != id);
                self.dirty = true;
                self.reorder(None);
                return;
            }
            Question::Files => return self.uninstall(id),
            Question::Recomp(recomp) => return self.uninstall_recomp(recomp),
            Question::Power(power) => return self.apply_power(power),
            Question::AddHeat => return self.add_heat(),
            Question::Tool(source) => return self.add_tool(source),
            Question::RemoveHeat(driver) => return self.remove_heat(driver),
            Question::Restore(at) => return self.restore_save(id, at),
            Question::Inject(_) => return self.set_place(id, Some(CounterPlace::Inside)),
            Question::Reports => return self.pack_reports(),
            Question::Update => return self.apply_update(cx),
            Question::Pages => {
                self.close_web();
                return self.background(|storage, tx| {
                    let text = match plain(web::erase_data(&storage)) {
                        Ok(()) => t!("Dados das páginas apagados").into(),
                        Err(problem) => t!("Nem tudo foi apagado: {problem}", problem),
                    };
                    _ = tx.send_blocking(Msg::Notice(text));
                });
            }
            Question::Steam => {
                self.leave_shop_account(Source::Steam, window);
                steam::online::disconnect(&self.storage)
            }
            Question::Epic => {
                self.leave_shop_account(Source::Epic, window);
                epic::online::disconnect(&self.storage)
            }
            Question::Retro => retro::disconnect(&self.storage),
            Question::GridKey => sgdb::delete_key(&self.storage),
        };
        if result.is_ok() {
            self.notify_user(if what == Question::GridKey { t!("Chave apagada") } else { t!("Conta desconectada") });
        }
        self.report(result);
    }
}
