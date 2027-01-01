//! O que cada linha de um painel faz. As linhas do menu e das opções estão em `menus.rs`.
use crate::ui::{
    Launcher,
    panels::{
        Panel, Row,
        downloads::Preference,
        edit::Edit,
        emulators::Task,
        execution::ExecutionField,
        explorer::Purpose,
        question::Question,
        recomps,
        settings::{Look, Switch},
        setup,
    },
};
use gpui::{Context, Window};
use infinity::{
    epic, manual,
    model::{ArtKind, FilterKind, Source},
    recomps::Recomp,
    retro, sgdb, steam,
    system::{self, power::Power},
    t,
    tab::Tab,
    web::SITES,
};

/// Linhas de um painel, cada uma com o que ela faz.
pub type Commands = Vec<(Command, Row)>;

#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    /// As formas de adicionar um jogo.
    Add,
    AddFile,
    ScanUsual,
    ScanFolder,
    /// Mostra a aba dos ocultos até a pessoa sair dela.
    Hidden,
    Search,
    Downloads,
    DownloadInstall,
    DownloadRefresh,
    DownloadAdd,
    DownloadLink,
    DownloadTorrent,
    DownloadEntry(usize),
    DownloadTransfer(usize),
    DownloadAct(infinity::download_center::Action),
    DownloadFolder,
    DownloadPreferences,
    DownloadDefaultFolder,
    DownloadPolicy(Preference),
    LibraryTools,
    Filter(FilterKind),
    FilterValue(usize),
    ClearFilters,
    GroupVersions,
    Versions,
    PickVersion(usize),
    Collections,
    ToggleCollection(usize),
    Sync,
    Steam,
    Epic,
    Retro,
    Fullscreen,
    Emulators,
    /// Uma tarefa do emulador de um console.
    Emulator(Task, &'static str),
    EmulatorsFolder,
    Recomps,
    /// Os projetos de um console.
    RecompsOf(&'static str),
    RecompsFolder,
    /// Uma tarefa de um projeto.
    Recomp(recomps::Task, &'static Recomp),
    /// Abre a página de um projeto.
    Visit(&'static str),
    Pages,
    /// Uma das páginas prontas.
    Site(usize),
    Address,
    ResumePage,
    ClosePage,
    /// O programa que falta para instalar os jogos desta loja por aqui.
    Tool(Source),
    /// Apaga logins e cookies das páginas.
    ErasePages,
    /// Abre o menu de energia.
    Energy,
    Power(Power),
    Quit,
    Play,
    Install,
    Favorite,
    Hide,
    /// Imagens, nome e informações do jogo.
    Customize,
    Execution,
    ExecutionPath(ExecutionField),
    ScriptConsole,
    Runner,
    /// As informações do jogo, para corrigir à mão.
    Facts,
    /// Abre o campo de uma delas, do título ou dos argumentos.
    Edit(Edit),
    Entrypoint,
    RestoreFacts,
    /// As cópias do save.
    Saves,
    KeepSave,
    SaveFolder,
    ForgetSaveFolder,
    /// Volta para a cópia feita nesta hora.
    Restore(u64),
    /// Como o contador é desenhado neste jogo.
    CounterPlace,
    Cover,
    Square,
    OpenFolder,
    Remove,
    Uninstall,
    /// Procura uma versão nova de um jogo da Epic.
    Update,
    Settings,
    /// Um passo do assistente do primeiro início.
    Setup(setup::Task),
    GridKey,
    /// O que ficou guardado quando o app fechou por erro.
    Reports,
    /// Passa para a próxima opção de aparência.
    Cycle(Look),
    /// Liga ou desliga uma preferência.
    Toggle(Switch),
    /// Tira o Home da Steam e da Game Bar, ou devolve.
    TakeHome,
    /// Pede a permissão do Windows para medir FPS.
    AllowFps,
    /// Abre a lista do que o contador mostra.
    Metrics,
    /// Instala ou tira quem mede a temperatura do processador.
    Heat,
    HeatDriver,
    Refetch,
    /// Tela de detalhes do jogo.
    Page,
    Achievements,
    /// Opções do jogo em foco.
    Options,
    Hero,
    Logo,
    Details,
    /// Próximo passo da versão nova do app.
    Upgrade,
    /// Linha só informativa.
    Info,
}

impl Launcher {
    pub fn open_menu(&mut self) {
        self.panels.push(Panel::Menu { selected: 0 });
    }

    pub fn open_options(&mut self) {
        if let Some(id) = self.focused().map(|game| game.id.clone()) {
            self.panels.push(Panel::Options { id, selected: 0 });
        }
    }

    pub fn run(&mut self, command: Command, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let id = id.unwrap_or_default();
        match command {
            Command::Add => self.panels.push(Panel::AddMenu { selected: 0 }),
            Command::Execution => self.panels.push(Panel::Execution { id, selected: 0 }),
            Command::ExecutionPath(field) => self.open_execution_path(id, field),
            Command::ScriptConsole => self.toggle_script_console(&id),
            Command::Runner => self.cycle_runner(&id),
            Command::Customize => self.panels.push(Panel::Customize { id, selected: 0 }),
            Command::AddFile => self.open_files(Purpose::Game),
            Command::ScanUsual => {
                self.panels.clear();
                let folders = manual::usual_folders();
                if folders.is_empty() {
                    return self.notify_user(t!("Nenhum disco tem uma pasta Games ou Jogos na raiz"));
                }
                self.scan(folders);
            }
            Command::ScanFolder => self.open_files(Purpose::Folder),
            Command::Hidden => {
                self.panels.clear();
                self.set_tab(Tab::Hidden);
            }
            Command::Downloads => self.open_downloads(),
            Command::DownloadInstall => self.request_download(infinity::download_center::Request::Install),
            Command::DownloadRefresh => self.request_download(infinity::download_center::Request::Refresh),
            Command::DownloadAdd => self.panels.push(Panel::DownloadAdd { selected: 0 }),
            Command::DownloadLink => self.panels.push(Panel::DownloadLink { value: String::new() }),
            Command::DownloadTorrent => self.open_files(Purpose::TorrentFile),
            Command::DownloadEntry(index) => self.open_download_item(index),
            Command::DownloadTransfer(index) => self.open_store_transfer(index),
            Command::DownloadAct(action) => self.download_action(action, id),
            Command::DownloadFolder => self.download_open_folder(&id),
            Command::DownloadPreferences => self.panels.push(Panel::DownloadPreferences { selected: 0 }),
            Command::DownloadDefaultFolder => self.open_download_default_folder(),
            Command::DownloadPolicy(preference) => self.download_policy(preference),
            Command::LibraryTools => self.open_library_tools(),
            Command::Filter(kind) => self.open_filter(kind),
            Command::FilterValue(index) => self.pick_filter(index),
            Command::ClearFilters => self.clear_filters(),
            Command::GroupVersions => self.toggle_grouping(),
            Command::Versions => self.open_versions(id),
            Command::PickVersion(index) => self.pick_version(&id, index),
            Command::Collections => self.panels.push(Panel::Collections { id, selected: 0 }),
            Command::ToggleCollection(index) => self.toggle_collection(&id, index),
            Command::Search => {
                self.panels.clear();
                if self.in_shop() {
                    self.set_tab(Tab::Games);
                }
                self.start_search();
            }
            Command::Sync => {
                self.panels.retain(|panel| matches!(panel, Panel::Settings { .. }));
                if self.syncing == 0 {
                    self.sync_all();
                }
            }
            Command::Steam if steam::online::connected(&self.storage) => self.ask(Question::Steam, &id),
            Command::Steam => {
                self.start_steam_login();
                self.panels.push(Panel::Steam { epoch: self.epoch, code: None, error: None });
            }
            Command::Epic if epic::online::connected(&self.storage) => self.ask(Question::Epic, &id),
            Command::Epic if self.uses_web() => self.open_epic_login(window),
            Command::Epic => {
                self.panels.push(Panel::Epic { busy: false, error: None });
                self.open_epic_page();
            }
            Command::Tool(source) => self.choose_tool(source),
            Command::Retro if retro::connected(&self.storage) => self.ask(Question::Retro, &id),
            Command::Retro => self.open_retro(),
            Command::Fullscreen => window.toggle_fullscreen(),
            Command::Toggle(which) => self.toggle(which),
            Command::Cycle(look) => self.cycle(look),
            Command::Emulators => self.panels.push(Panel::Emulators { selected: 0 }),
            Command::Emulator(task, system) => self.run_emulator(task, system),
            Command::Pages => self.panels.push(Panel::Pages { selected: 0 }),
            Command::Site(index) => {
                if let Some((_, url)) = SITES.get(index) {
                    self.open_site((*url).into(), window);
                }
            }
            Command::Address => self.panels.push(Panel::Address { value: String::new() }),
            Command::ResumePage => self.resume_web(),
            Command::ClosePage => {
                self.close_web();
                self.notify_user(t!("Página fechada"));
            }
            Command::ErasePages => self.ask(Question::Pages, &id),
            Command::EmulatorsFolder => self.open_emulators_folder(),
            Command::Recomps => self.panels.push(Panel::Recomps { selected: 0 }),
            Command::RecompsOf(console) => self.panels.push(Panel::RecompsOf { console, selected: 0 }),
            Command::RecompsFolder => self.open_recomps_folder(),
            Command::Recomp(task, recomp) => self.run_recomp(task, recomp),
            Command::Visit(url) => self.visit(url, window),
            Command::Settings => {
                self.find_rivals();
                self.panels.push(Panel::Settings { section: 0, inside: false, selected: 0 });
            }
            Command::Reports => self.choose_reports(),
            Command::Setup(task) => self.run_setup(task),
            Command::GridKey if sgdb::has_key(&self.storage) => self.ask(Question::GridKey, &id),
            Command::GridKey => self.panels.push(Panel::Key { value: String::new(), busy: false, error: None }),
            Command::AllowFps => self.allow_fps(),
            Command::Metrics => self.panels.push(Panel::Metrics { selected: 0 }),
            Command::Heat => self.choose_heat(),
            Command::HeatDriver => self.ask(Question::RemoveHeat(true), ""),
            Command::TakeHome => self.take_home(),
            Command::Refetch => self.refetch(),
            Command::Upgrade => self.advance_update(),
            Command::Info => {}
            Command::Page => self.open_page(id),
            Command::Achievements => {
                self.panels.close_drawers();
                self.open_achievements(id);
            }
            Command::Options => self.open_options(),
            Command::Square => self.open_artwork(id, ArtKind::Square),
            Command::Hero => self.open_artwork(id, ArtKind::Hero),
            Command::Logo => self.open_artwork(id, ArtKind::Logo),
            Command::Details => self.open_details(id),
            Command::Energy => self.panels.push(Panel::Power { selected: 0 }),
            Command::Power(power) => self.choose_power(power),
            Command::Quit => cx.quit(),
            Command::Play | Command::Install => {
                self.panels.close_drawers();
                self.play_selected();
            }
            Command::Favorite => {
                self.panels.close_drawers();
                self.toggle_favorite();
            }
            Command::Hide => {
                self.panels.clear();
                if let Some(game) = self.library.get_mut(&id) {
                    game.hidden = !game.hidden;
                    self.dirty = true;
                }
                self.reorder(None);
            }
            Command::Facts => self.panels.push(Panel::Facts { id, selected: 0 }),
            Command::Edit(field) => self.open_edit(id, field),
            Command::Entrypoint => self.open_entrypoint(id),
            Command::RestoreFacts => self.restore_facts(&id),
            Command::Saves => self.open_saves(id),
            Command::KeepSave => self.keep_save_now(&id),
            Command::SaveFolder => self.open_save_folder(id),
            Command::ForgetSaveFolder => self.choose_save_folder(&id, None),
            Command::CounterPlace => self.cycle_place(&id),
            Command::Restore(at) => self.ask_restore(&id, at),
            Command::Cover => self.open_artwork(id, ArtKind::Cover),
            Command::OpenFolder => {
                self.panels.close_drawers();
                let folder = self.library.get(&id).and_then(|game| game.install_dir.clone());
                if let Some(folder) = folder {
                    self.report(system::open(folder, "", None));
                }
            }
            Command::Update => {
                self.panels.close_drawers();
                self.update(&id);
            }
            Command::Uninstall => self.ask(Question::Files, &id),
            Command::Remove => self.ask(Question::Game, &id),
        }
    }
}
