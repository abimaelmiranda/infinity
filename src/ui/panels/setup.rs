//! O assistente do primeiro início: um passo por tela, todos com um jeito de seguir sem mudar nada.
use crate::ui::{
    Launcher,
    panels::{
        Panel,
        commands::{Command, Commands},
        row,
        settings::{Look, Section, Switch},
        switch,
    },
    translation::can_translate,
    view::text::middle,
};
use infinity::{
    gamepad::Action,
    language::Language,
    system::{self, startup},
    t,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    Language,
    Folders,
    Accounts,
    Look,
    Habits,
    Ready,
}

/// O que as linhas próprias do assistente fazem.
#[derive(Clone, Copy, PartialEq)]
pub enum Task {
    /// Abre o assistente de novo, pelas configurações.
    Start,
    Speak(Language),
    Next,
    Finish,
}

impl Step {
    pub const LIST: [Step; 6] = [Step::Language, Step::Folders, Step::Accounts, Step::Look, Step::Habits, Step::Ready];

    pub fn title(self) -> &'static str {
        match self {
            Step::Language => t!("Boas-vindas ao Infinity"),
            Step::Folders => t!("Onde guardar os jogos"),
            Step::Accounts => t!("Suas contas"),
            Step::Look => t!("Do seu jeito"),
            Step::Habits => t!("Últimos detalhes"),
            Step::Ready => t!("Tudo pronto"),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Step::Language => t!("Vamos deixar tudo pronto em alguns passos. Para começar, em que idioma?"),
            Step::Folders => t!("Os emuladores e as recompilações que você baixar ficam aqui."),
            Step::Accounts => {
                t!("Os jogos já instalados aparecem sem login. Entrando na conta, vem a biblioteca inteira.")
            }
            Step::Look => t!("Confirme em uma linha para passar à próxima opção; a mudança aparece na hora."),
            Step::Habits => t!("O que o Infinity faz sozinho. Tudo isso também fica nas configurações."),
            Step::Ready => t!("Seus jogos já estão chegando. Se quiser, comece trazendo mais alguns."),
        }
    }

    /// A linha em que o passo abre.
    fn first_row(self) -> usize {
        match self {
            Step::Language => Language::ALL.iter().position(|language| *language == Language::active()).unwrap_or(0),
            _ => 0,
        }
    }
}

impl Launcher {
    pub fn setup_commands(&self, step: Step) -> Commands {
        let next = (Command::Setup(Task::Next), row(t!("Continuar"), ""));
        let mut list = match step {
            Step::Language => {
                let speak = |language: Language| (Command::Setup(Task::Speak(language)), row(language.label(), ""));
                return Language::ALL.map(speak).into();
            }
            Step::Ready => {
                return vec![
                    (Command::Setup(Task::Finish), row(t!("Ir para a biblioteca"), "")),
                    (Command::Add, row(t!("Adicionar jogos de fora das lojas"), "")),
                    (Command::Emulators, row(t!("Instalar emuladores"), "")),
                    (Command::Recomps, row(t!("Ver as recompilações"), "")),
                ];
            }
            Step::Folders => {
                let folder = |path: std::path::PathBuf| middle(&path.display().to_string(), 46);
                vec![
                    (Command::EmulatorsFolder, row(t!("Emuladores"), folder(self.emulators_root()))),
                    (Command::RecompsFolder, row(t!("Recompilações"), folder(self.recomps_root()))),
                ]
            }
            Step::Accounts => self.settings_commands(Section::Accounts),
            Step::Look => {
                let mut rows = self.settings_commands(Section::Look);
                rows.retain(|(command, _)| {
                    matches!(
                        command,
                        Command::Cycle(Look::Theme | Look::Accent | Look::Menus) | Command::Toggle(Switch::Background)
                    )
                });
                rows
            }
            Step::Habits => self.habit_commands(),
        };
        list.push(next);
        list
    }

    fn habit_commands(&self) -> Commands {
        let toggle = |which, label, on| (Command::Toggle(which), switch(label, on));
        let settings = &self.settings;
        let startup_label = t!("Iniciar com o {system}, em tela cheia", system = system::NAME);
        let mut list = vec![
            toggle(Switch::Saves, t!("Guardar os saves de fora da Steam"), settings.backup_saves),
            toggle(Switch::Startup, &startup_label, startup::enabled()),
            toggle(Switch::Fullscreen, t!("Abrir em tela cheia"), settings.fullscreen),
            toggle(Switch::Sounds, t!("Sons da interface"), settings.sounds),
        ];
        if can_translate() {
            let label = t!("Traduzir descrições em inglês");
            let line = match self.translation_label() {
                Some(progress) => (Command::Toggle(Switch::Translate), row(label, progress)),
                None if self.translates() => toggle(Switch::Translate, label, true),
                None => (Command::Toggle(Switch::Translate), row(label, t!("baixa 23 MB, funciona neste PC"))),
            };
            list.insert(0, line);
        }
        list
    }

    pub fn open_setup(&mut self) {
        self.panels.push(Panel::Setup { step: Step::Language, selected: Step::Language.first_row() });
    }

    pub(super) fn run_setup(&mut self, task: Task) {
        match task {
            Task::Start => self.open_setup(),
            Task::Speak(language) => {
                language.activate();
                self.settings.language = Some(language);
                self.report(self.storage.save_settings(&self.settings));
                self.walk_setup(true);
            }
            Task::Next => self.walk_setup(true),
            Task::Finish => self.panels.clear(),
        }
    }

    /// Botões que só valem no assistente. Falso para os que ele trata como os outros painéis.
    pub(super) fn setup_action(&mut self, action: Action) -> bool {
        if !matches!(self.panels.last(), Some(Panel::Setup { .. })) {
            return false;
        }
        match action {
            Action::Back | Action::PreviousTab => self.walk_setup(false),
            Action::NextTab => self.walk_setup(true),
            Action::Menu => {
                self.finish_setup();
                self.panels.pop();
            }
            _ => return false,
        }
        true
    }

    fn walk_setup(&mut self, forward: bool) {
        let Some(Panel::Setup { step, selected }) = self.panels.last_mut() else { return };
        let place = Step::LIST.iter().position(|known| known == step).unwrap_or(0);
        let next = if forward { place + 1 } else { place.wrapping_sub(1) };
        let Some(next) = Step::LIST.get(next).copied() else {
            // Na primeira vez não há para onde voltar.
            if !forward && self.settings.welcomed {
                self.panels.pop();
            }
            return;
        };
        (*step, *selected) = (next, next.first_row());
        self.scene += 1;
        self.scene_direction = if forward { 1. } else { -1. };
        // O último passo leva a outras telas, e nem todas voltam para cá.
        if next == Step::Ready {
            self.finish_setup();
        }
    }

    fn finish_setup(&mut self) {
        if !self.settings.welcomed {
            self.settings.welcomed = true;
            self.report(self.storage.save_settings(&self.settings));
        }
    }
}
