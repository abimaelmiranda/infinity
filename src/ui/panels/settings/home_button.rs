//! Seção Controle: quem responde ao botão Home.
use crate::ui::{
    Launcher, Msg,
    panels::{
        commands::{Command, Commands},
        row,
        settings::{Look, Switch},
        switch,
    },
    plain,
};
use infinity::{home::Rivals, t};

impl Launcher {
    pub(super) fn controller_commands(&self) -> Commands {
        let label = t!("Só o Infinity responde ao Home");
        let alone = match self.rivals {
            _ if self.changing_rivals => row(label, t!("mudando")),
            None => row(label, t!("conferindo")),
            Some(Rivals { steam: false, game_bar: false }) => switch(label, true),
            Some(Rivals { steam: true, game_bar: true }) => row(label, t!("não: a Steam e a Game Bar também")),
            Some(Rivals { steam: true, .. }) => row(label, t!("não: a Steam também")),
            Some(_) => row(label, t!("não: a Game Bar também")),
        };
        vec![
            (Command::Cycle(Look::Buttons), row(t!("Desenho dos botões"), self.buttons_label())),
            (Command::Toggle(Switch::Home), switch(t!("Usar o botão Home"), self.settings.home_button)),
            (Command::TakeHome, alone),
        ]
    }

    pub fn find_rivals(&self) {
        if self.changing_rivals {
            return;
        }
        self.background(|_, tx| _ = tx.send_blocking(Msg::Rivals(Rivals::find(), Ok(()))));
    }

    pub fn take_home(&mut self) {
        let Some(rivals) = self.rivals.filter(|_| !self.changing_rivals) else { return };
        self.changing_rivals = true;
        let wanted = if rivals.any() {
            self.settings.home_before = Some(rivals);
            self.report(self.storage.save_settings(&self.settings));
            Rivals::default()
        } else {
            self.settings.home_before.unwrap_or(Rivals { steam: true, game_bar: true })
        };
        self.background(move |_, tx| {
            let result = plain(wanted.apply());
            _ = tx.send_blocking(Msg::Rivals(Rivals::find(), result));
        });
    }

    pub fn rivals_found(&mut self, found: Rivals, result: Result<(), String>) {
        self.rivals = Some(found);
        self.changing_rivals = false;
        if let Err(problem) = result {
            self.notify_user(t!("O botão Home não mudou: {problem}", problem));
        }
    }
}
