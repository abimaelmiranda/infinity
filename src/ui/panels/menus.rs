//! As linhas do menu e das opções de um jogo.
use crate::ui::{
    Launcher,
    panels::{
        commands::{Command, Commands},
        recomps::Task,
        row,
    },
};
use infinity::{
    model::{Launch, Source},
    recomps, saves,
    settings::{CounterStyle, Sort},
    system::overlay,
    t,
};

impl Launcher {
    pub(super) fn menu_commands(&self) -> Commands {
        let syncing = if self.syncing > 0 { t!("em andamento") } else { "" };
        let mut list = vec![
            (Command::LibraryTools, row(t!("Buscar e filtrar"), self.filter_badge())),
            (Command::Add, row(t!("Adicionar jogo"), t!("arquivo ou pasta"))),
            (Command::Emulators, row(t!("Emuladores"), t!("consoles e portáteis"))),
            (Command::Recomps, row(t!("Recompilações"), t!("jogos de console refeitos para PC"))),
            (Command::Downloads, row(t!("Downloads"), self.download_badge())),
            (Command::Sync, row(t!("Sincronizar lojas"), syncing)),
            (Command::Settings, row(t!("Configurações"), "")),
            (Command::Energy, row(t!("Energia"), t!("suspender, reiniciar e desligar"))),
            (Command::Quit, row(t!("Sair do Infinity"), "")),
        ];
        if self.uses_web() {
            let detail = if self.web.is_playing() { t!("tocando") } else { t!("música e vídeo") };
            list.insert(4, (Command::Pages, row(t!("Páginas da web"), detail)));
        }
        list
    }

    pub(super) fn add_commands(&self) -> Commands {
        vec![
            (Command::AddFile, row(t!("Escolher arquivo de início"), "")),
            (Command::ScanUsual, row(t!("Procurar neste PC"), t!("pastas Games e Jogos"))),
            (Command::ScanFolder, row(t!("Procurar em uma pasta"), "")),
        ]
    }

    pub(super) fn sort_label(&self) -> &'static str {
        match self.settings.sort {
            Sort::Recent => t!("mais recentes"),
            Sort::Name => t!("de A a Z"),
        }
    }

    pub(super) fn hidden_count(&self) -> String {
        match self.library.games.iter().filter(|game| game.hidden).count() {
            0 => t!("nenhum").into(),
            1 => t!("1 jogo").into(),
            count => t!("{games} jogos", games = count),
        }
    }

    pub(super) fn option_commands(&self, id: &str) -> Commands {
        let Some(game) = self.library.get(id) else { return Vec::new() };
        let mut list = Vec::new();
        if self.panels.page().is_none() {
            list.push((Command::Page, row(t!("Ver detalhes"), "")));
        }
        list.push((Command::Achievements, row(t!("Conquistas"), "")));
        let favorite = if game.favorite { t!("Tirar dos favoritos") } else { t!("Favoritar") };
        list.push((Command::Favorite, row(favorite, "")));
        list.push((Command::Customize, row(t!("Personalizar"), t!("imagens e informações"))));
        if saves::covers(game) {
            list.push((Command::Saves, row(t!("Saves"), t!("guardar e voltar a uma cópia"))));
        }
        if self.settings.counter != CounterStyle::Off && overlay::is_available() {
            let place = match game.counter_place {
                Some(place) => Self::place_label(place).into(),
                None => t!("como o geral, {place}", place = Self::place_label(self.settings.counter_place)),
            };
            list.push((Command::CounterPlace, row(t!("Modo do contador"), place)));
        }
        if game.install_dir.is_some() {
            list.push((Command::OpenFolder, row(t!("Abrir pasta do jogo"), "")));
        }
        list.push((Command::Hide, row(if game.hidden { t!("Mostrar na biblioteca") } else { t!("Ocultar") }, "")));
        if game.source != Source::Manual && !self.transfers.removing(id) {
            if game.installed && self.transfers.installing(id) {
                list.push((Command::Install, row(t!("Ver atualização"), "")));
            } else if game.installed {
                if self.stores.of(game.source).is_some_and(|store| store.can_update(game)) {
                    list.push((Command::Update, row(t!("Procurar atualização"), "")));
                }
                list.push((Command::Uninstall, row(t!("Desinstalar"), game.source.label())));
            } else if self.transfers.download(id).is_some() {
                list.push((Command::Uninstall, row(t!("Cancelar instalação"), game.source.label())));
            }
        }
        if let Some(recomp) = recomps::in_library(id).find(|recomp| self.can_tune(recomp)) {
            list.push((Command::Recomp(Task::Tune, recomp), Self::tune_row()));
        }
        if let Some(recomp) = recomps::in_library(id).next().filter(|recomp| self.can_uninstall(recomp)) {
            list.push((Command::Recomp(Task::Uninstall, recomp), row(t!("Desinstalar"), "")));
        }
        // Um jogo que ainda está na pasta do console voltaria na próxima procura.
        if game.source == Source::Manual && !(game.is_rom() && game.installed) {
            list.push((Command::Remove, row(t!("Remover da biblioteca"), "")));
        }
        list
    }

    pub(super) fn customize_commands(&self, id: &str) -> Commands {
        let mut list = vec![
            (Command::Cover, row(t!("Trocar capa"), "")),
            (Command::Hero, row(t!("Trocar fundo"), "")),
            (Command::Logo, row(t!("Trocar logo"), "")),
            (Command::Details, row(t!("Buscar informações"), t!("na Steam e na IGN"))),
            (Command::Facts, row(t!("Editar informações"), t!("nome, descrição, gênero e data"))),
        ];
        if self.library.versions(id).len() > 1 {
            list.push((Command::Versions, row(t!("Versão preferida"), t!("escolher a loja"))));
        }
        if self.shows_squares() {
            list.insert(1, (Command::Square, row(t!("Trocar capa quadrada"), "")));
        }
        if self.library.get(id).is_some_and(|game| matches!(game.launch, Launch::Exe { .. })) {
            list.push((Command::Execution, row(t!("Opções de inicialização"), "")));
        }
        list
    }
}
