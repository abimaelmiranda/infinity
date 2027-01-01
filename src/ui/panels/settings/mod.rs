//! Seções das configurações e o que cada linha muda. As opções com vários valores ficam em `look`.
mod home_button;
mod look;
mod performance;

pub use look::Look;

use crate::ui::{
    Launcher,
    panels::{
        commands::{Command, Commands},
        row, setup, switch,
    },
    translation::can_translate,
    view::text::middle,
};
use infinity::{
    epic,
    model::Source,
    retro,
    settings::Metric,
    sgdb, steam,
    system::{self, browser, heat, startup},
    t,
    tab::Tab,
};

/// Seções das configurações.
#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Accounts,
    Library,
    Tabs,
    Look,
    Controller,
    Performance,
    Web,
    Screen,
    About,
}

impl Section {
    pub const LIST: [Section; 9] = [
        Section::Accounts,
        Section::Library,
        Section::Tabs,
        Section::Look,
        Section::Controller,
        Section::Performance,
        Section::Web,
        Section::Screen,
        Section::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Accounts => t!("Contas"),
            Section::Library => t!("Biblioteca"),
            Section::Tabs => t!("Abas"),
            Section::Look => t!("Aparência"),
            Section::Controller => t!("Controle"),
            Section::Performance => t!("Desempenho"),
            Section::Web => t!("Páginas da web"),
            Section::Screen => t!("Som e tela"),
            Section::About => t!("Sobre"),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Section::Accounts => {
                t!(
                    "As lojas trazem os jogos; o RetroAchievements, as conquistas dos emulados; o SteamGridDB, as artes."
                )
            }
            Section::Library => {
                t!("Como a lista é organizada e o que o Infinity busca sozinho para completar cada jogo.")
            }
            Section::Tabs => t!("O que aparece no alto da tela. Jogos está sempre lá."),
            Section::Look => t!("Confirme em uma linha para passar à próxima opção; a mudança aparece na hora."),
            Section::Controller => {
                t!("No jogo, o Home abre um painel. Ao mudar quem responde a ele, a Steam reabre sozinha.")
            }
            Section::Performance if !heat::NEEDS_HELPER => t!("O que o Infinity mede enquanto um jogo está aberto."),
            Section::Performance => {
                t!(
                    "O Windows pede permissão de administrador para medir FPS e a temperatura do processador, uma vez cada."
                )
            }
            Section::Web => t!("Usam o motor do Edge, e só gastam memória enquanto há uma página aberta."),
            Section::Screen => {
                t!("Ao iniciar com o PC, tudo pode ser feito só pelo controle. Para desligar, use Menu > Energia.")
            }
            Section::About => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Switch {
    Sounds,
    Fullscreen,
    /// Fica no registro do Windows, e não nas preferências.
    Startup,
    Boot,
    Background,
    Sync,
    Updates,
    Details,
    Grid,
    Ign,
    Translate,
    Saves,
    Home,
    Web,
    BuyInside,
    Tab(Tab),
    Metric(Metric),
}

/// Marca o que não estava na lista e desmarca o que estava.
fn flip<T: PartialEq>(list: &mut Vec<T>, item: T) {
    match list.iter().position(|chosen| *chosen == item) {
        Some(index) => _ = list.remove(index),
        None => list.push(item),
    }
}

impl Launcher {
    pub fn settings_commands(&self, section: Section) -> Commands {
        let account = |connected: bool| if connected { t!("conectada") } else { t!("conectar") };
        let toggle = |which, label, on| (Command::Toggle(which), switch(label, on));
        let settings = &self.settings;
        match section {
            Section::Accounts => {
                let mut list = vec![
                    (Command::Steam, row("Steam", account(steam::online::connected(&self.storage)))),
                    (Command::Epic, row("Epic Games", account(epic::online::connected(&self.storage)))),
                    (Command::Retro, row("RetroAchievements", account(retro::connected(&self.storage)))),
                    (
                        Command::GridKey,
                        row(
                            t!("Chave do SteamGridDB"),
                            if sgdb::has_key(&self.storage) { t!("guardada no cofre") } else { t!("opcional") },
                        ),
                    ),
                ];
                if let Some(tool) = self.tool_command(Source::Epic) {
                    // Logo abaixo da conta da Epic.
                    list.insert(2, tool);
                }
                list
            }
            Section::Library => {
                let mut list = vec![
                    (Command::Cycle(Look::Sort), row(t!("Ordem dos jogos"), self.sort_label())),
                    (Command::Hidden, row(t!("Ver jogos ocultos"), self.hidden_count())),
                    toggle(Switch::Sync, t!("Sincronizar as lojas ao abrir"), settings.sync_on_start),
                    toggle(Switch::Details, t!("Buscar gênero, ano e descrição"), settings.details),
                    toggle(Switch::Grid, t!("Completar arte com o SteamGridDB"), settings.steamgriddb),
                    toggle(Switch::Ign, t!("Usar a IGN como fonte extra"), settings.ign),
                    toggle(Switch::Saves, t!("Guardar os saves de fora da Steam"), settings.backup_saves),
                    (
                        Command::Refetch,
                        row(
                            t!("Buscar de novo o que falta"),
                            if self.enriching.is_running() { t!("em andamento") } else { "" },
                        ),
                    ),
                ];
                if can_translate() {
                    let label = t!("Traduzir descrições em inglês");
                    list.insert(
                        list.len() - 2,
                        match self.translation_label() {
                            Some(progress) => (Command::Toggle(Switch::Translate), row(label, progress)),
                            None => toggle(Switch::Translate, label, self.translates()),
                        },
                    );
                }
                list
            }
            Section::Tabs => self.tab_commands(),
            Section::Look => self.look_commands(),
            Section::Controller => self.controller_commands(),
            Section::Performance => self.performance_commands(),
            Section::Web => {
                let place =
                    if settings.buy_inside { t!("na página, dentro do Infinity") } else { t!("no programa da loja") };
                let mut list = vec![toggle(Switch::Web, t!("Páginas da web e login da Epic no app"), self.uses_web())];
                if self.uses_web() {
                    list.push((Command::Toggle(Switch::BuyInside), row(t!("Comprar jogos"), place)));
                }
                list.push((Command::ErasePages, row(t!("Apagar dados das páginas"), t!("logins e cookies"))));
                list
            }
            Section::Screen => vec![
                toggle(Switch::Sounds, t!("Sons da interface"), settings.sounds),
                (Command::Fullscreen, row(t!("Alternar tela cheia agora"), "F11")),
                toggle(Switch::Fullscreen, t!("Abrir em tela cheia"), settings.fullscreen),
                toggle(
                    Switch::Startup,
                    &t!("Iniciar com o {system}, em tela cheia", system = system::NAME),
                    startup::enabled(),
                ),
            ],
            Section::About => {
                let mut list = vec![(Command::Info, row(t!("Versão"), env!("CARGO_PKG_VERSION")))];
                if let Some(label) = self.updates.label() {
                    list.push((Command::Upgrade, row(t!("Atualização"), label)));
                    list.push(toggle(Switch::Updates, t!("Procurar versões novas ao abrir"), settings.check_updates));
                }
                list.push((Command::Setup(setup::Task::Start), row(t!("Refazer a configuração inicial"), "")));
                list.push((Command::Reports, row(t!("Relatórios de falha"), self.reports_label())));
                list.push((Command::Info, row(t!("Jogos na biblioteca"), self.library.games.len().to_string())));
                let folder = middle(&self.storage.root.display().to_string(), 50);
                list.push((Command::Info, row(t!("Pasta de dados"), folder)));
                list
            }
        }
    }

    fn tab_commands(&self) -> Commands {
        let optional = Tab::ALL.into_iter().filter(|tab| !matches!(tab, Tab::Games | Tab::Hidden));
        let tabs = optional
            .map(|tab| (Command::Toggle(Switch::Tab(tab)), switch(tab.label(), self.settings.tabs.contains(&tab))));
        tabs.collect()
    }

    fn toggle_tab(&mut self, tab: Tab) {
        flip(&mut self.settings.tabs, tab);
        if self.tab == tab && !self.settings.tabs.contains(&tab) {
            self.set_tab(Tab::Games);
        }
        self.motion.tabs = self.tab_index() as f32;
        self.report(self.storage.save_settings(&self.settings));
    }

    pub fn toggle(&mut self, which: Switch) {
        let settings = &mut self.settings;
        let value = match which {
            Switch::Tab(tab) => return self.toggle_tab(tab),
            Switch::Metric(metric) => return self.toggle_metric(metric),
            Switch::Translate if settings.translate => return self.turn_translation_off(),
            Switch::Translate => return self.turn_translation_on(),
            Switch::Startup => return self.report(startup::set(!startup::enabled())),
            Switch::Sounds => &mut settings.sounds,
            Switch::Fullscreen => &mut settings.fullscreen,
            Switch::Background => &mut settings.moving_background,
            Switch::Boot => &mut settings.boot_animation,
            Switch::Sync => &mut settings.sync_on_start,
            Switch::Updates => &mut settings.check_updates,
            Switch::Details => &mut settings.details,
            Switch::Grid => &mut settings.steamgriddb,
            Switch::Ign => &mut settings.ign,
            Switch::Saves => &mut settings.backup_saves,
            Switch::Web if !browser::SUPPORTED => {
                return self
                    .notify_user(t!("As páginas da web ainda não abrem no app no {system}", system = system::NAME));
            }
            Switch::Web => &mut settings.web,
            Switch::BuyInside => &mut settings.buy_inside,
            Switch::Home => &mut settings.home_button,
        };
        *value = !*value;
        self.report(self.storage.save_settings(&self.settings));
        match which {
            Switch::Details => self.enrich(),
            Switch::Grid => self.download_art(),
            Switch::Web if !self.settings.web => self.close_web(),
            _ => {}
        }
    }
}
