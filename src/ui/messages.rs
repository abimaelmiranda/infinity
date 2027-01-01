//! O que as threads de trabalho contam para a interface.
use crate::ui::{
    Launcher,
    images::{Decoded, Size},
    monitor::Reading,
    panels::{
        achievements::{Candidate, Found},
        question::Question,
    },
    shop::ShopMsg,
    web::WebMsg,
};
use gpui::{Context, Window};
use infinity::{
    achievements::Board,
    download::Download,
    emulators::System,
    files,
    gamepad::{Action, Model},
    home::Rivals,
    launch, manual, media,
    model::{Art, ArtKind, Game, Source, now},
    package::Outcome,
    recomps::Recomp,
    saves,
    settings::CounterPlace,
    store::{Catalog, Installation, Removal},
    t,
    update::Update,
    watch,
};
use std::path::PathBuf;

/// Resultados que chegam das threads de trabalho.
pub enum Msg {
    Pad(Action, Model),
    /// Botão Home do controle, com qualquer programa na frente.
    Home,
    /// Medição do jogo aberto, uma por segundo.
    Reading(u64, Reading),
    /// Resposta ao pedido de permissão para medir FPS.
    FpsAllowed(Result<(), String>),
    /// O ajudante da temperatura entrou ou saiu, ou o motivo de não ter dado certo.
    Heat(Result<&'static str, String>),
    /// Quem mais responde ao Home, depois de procurar ou de mudar.
    Rivals(Rivals, Result<(), String>),
    Decoded(PathBuf, Size, Option<Decoded>),
    /// Já há internet, ou não vale mais esperar: hora de sincronizar.
    Online,
    Synced(u64, Source, Catalog),
    Art(String, ArtKind, PathBuf),
    /// Jogos procurados no SteamGridDB.
    ArtFinished(Vec<(String, ArtKind)>),
    Play(u64, String, launch::Event),
    PlayFailed(u64, String),
    SteamCode(u64, String),
    SteamLogin(u64, Result<String, String>),
    EpicLogin(Result<String, String>),
    Scanned(Vec<manual::Candidate>),
    /// O nome da conta conectada no RetroAchievements.
    RetroLogin(Result<String, String>),
    Matches(String, Result<Vec<Candidate>, String>),
    /// Jogos com o nome escrito ao adicionar um executável.
    Suggestions(String, Result<Vec<media::Suggestion>, String>),
    Details(String, Box<Game>),
    /// O jogo desta abertura é de fora das lojas e sem anti-cheat: pode parar com o painel aberto.
    Pausable(u64),
    Notice(String),
    Disk(watch::Change),
    /// Espaço que a loja pede para o jogo.
    Needed(String, u64),
    /// O jogo saiu do disco, ou o motivo de não ter saído.
    Removed(String, Result<Removal, String>),
    /// Andamento de uma instalação ou atualização pedida aqui.
    Progress(String, Download),
    DownloadCenter(infinity::download_center::Snapshot),
    Installed(String, Result<Installation, String>),
    /// O programa que faltava a uma loja.
    ToolReady(Source, Result<Outcome, String>),
    /// Espaço que a pasta de um jogo ocupa.
    Measured(String, Option<u64>),
    /// Pasta lida, com o item que deve ficar selecionado.
    Listed(Option<PathBuf>, Option<PathBuf>, Result<Vec<files::Entry>, String>),
    ArtFound(u64, media::Image),
    ArtSearched(u64, Option<String>),
    ArtChosen(String, ArtKind, Result<PathBuf, String>),
    Enriched(String, Option<media::Details>),
    EnrichFinished,
    /// O tradutor chegou; falso se o download foi cancelado.
    TranslatorReady(Result<bool, String>),
    /// Jogo, descrição original e tradução, se ela ficou boa.
    Translated(String, String, Option<String>),
    TranslateFinished,
    /// A versão nova do app, se há uma, e se foi a pessoa que pediu a procura.
    CatalogFound(&'static infinity::catalog::Catalog),
    UpdateFound(bool, Result<Option<Update>, String>),
    /// Porcentagem baixada dela.
    UpdateProgress(i16),
    UpdateReady(Result<(), String>),
    /// O anti-cheat de um jogo que vai ter o contador dentro dele.
    AntiCheat(String, Option<&'static str>),
    /// Cópia do save de um jogo, e se foi a pessoa que pediu.
    SaveKept(String, bool, Result<saves::Outcome, String>),
    SaveRestored(String, Result<(), String>),
    /// O que as fontes dizem de um jogo corrigido à mão.
    FactsRestored(String, Result<Option<media::Details>, String>),
    DetailsFound(String, Vec<media::Details>, Option<String>),
    KeySaved(Result<(), String>),
    EmulatorInstalled(&'static System, Result<Outcome, String>),
    RecompRemoved(&'static Recomp, Result<(), String>),
    RecompInstalled(&'static Recomp, Result<Outcome, String>),
    /// Jogos na pasta de um console, se ela abriu, e se foi o jogador que pediu a procura.
    Roms(&'static System, Option<Vec<Game>>, bool),
    Achievements(u64, Result<Found, String>),
    /// Jogo, página da Steam, conquista e arquivo.
    AchievementIcon(String, Board, String, PathBuf),
    Shop(ShopMsg),
    Web(WebMsg),
}

impl Launcher {
    pub(super) fn receive(&mut self, msg: Msg, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            Msg::Reading(epoch, reading) => self.measured(epoch, reading, cx),
            Msg::FpsAllowed(result) => self.fps_allowed(result),
            Msg::Heat(result) => self.heat_changed(result),
            Msg::Home => self.home_pressed(window, cx),
            Msg::Pausable(epoch) => {
                if let Some(running) = self.running.as_mut().filter(|running| running.epoch == epoch) {
                    running.pausable = true;
                }
            }
            Msg::Rivals(found, result) => self.rivals_found(found, result),
            Msg::Pad(action, model) if self.overlay.is_some() => {
                self.pad = Some(model);
                self.hide_cursor = true;
                self.overlay_action(action, cx);
            }
            Msg::Pad(..) if self.web.is_echo() => {}
            Msg::Pad(action, model) => {
                // Com o jogo na frente, o controle é dele.
                if window.is_window_active() {
                    self.pad_action(action, model, window, cx);
                }
            }
            Msg::Decoded(path, size, decoded) => self.images.loaded(path, size, decoded, window),
            Msg::Online => self.sync_all(),
            Msg::Synced(epoch, source, catalog) => self.synced(epoch, source, catalog),
            Msg::Art(id, kind, path) => {
                // Uma imagem escolhida enquanto esta baixava continua valendo.
                if let Some(game) = self.library.get_mut(&id)
                    && !game.art.has(kind)
                {
                    *game.art.file_mut(kind) = Some(path);
                    self.dirty = true;
                }
            }
            Msg::ArtFinished(searched) => {
                for (id, kind) in searched {
                    if let Some(game) = self.library.get_mut(&id) {
                        match kind {
                            ArtKind::Square => game.square_searched_at = now(),
                            _ => game.art_searched_at = now(),
                        }
                        self.dirty = true;
                    }
                }
                if self.downloading.finish() {
                    self.download_art();
                }
            }
            Msg::Listed(dir, focus, result) => self.show_folder(dir, focus, result),
            Msg::ArtFound(epoch, image) => self.art_found(epoch, image),
            Msg::ArtSearched(epoch, problem) => self.art_searched(epoch, problem),
            Msg::ArtChosen(id, kind, result) => self.art_chosen(&id, kind, result),
            Msg::Enriched(id, details) => self.enriched(&id, details),
            Msg::FactsRestored(id, result) => self.facts_restored(&id, result),
            Msg::EnrichFinished => {
                if self.enriching.finish() {
                    self.enrich();
                }
                self.translate_descriptions();
            }
            Msg::TranslatorReady(result) => self.translator_ready(result),
            Msg::Translated(id, original, text) => self.translated(&id, &original, text),
            Msg::TranslateFinished => {
                if self.translating.finish() {
                    self.translate_descriptions();
                }
            }
            Msg::CatalogFound(catalog) => self.catalog_found(catalog),
            Msg::UpdateFound(asked, result) => self.update_found(asked, result),
            Msg::UpdateProgress(done) => self.update_progress(done),
            Msg::UpdateReady(result) => self.update_ready(result),
            Msg::AntiCheat(id, Some(name)) => self.ask(Question::Inject(name), &id),
            Msg::AntiCheat(id, None) => self.set_place(&id, Some(CounterPlace::Inside)),
            Msg::SaveKept(id, asked, result) => self.save_kept(&id, asked, result),
            Msg::SaveRestored(id, result) => self.save_restored(&id, result),
            Msg::DetailsFound(id, found, problem) => self.details_found(&id, found, problem),
            Msg::KeySaved(result) => self.key_saved(result),
            Msg::EmulatorInstalled(system, result) => self.emulator_installed(system, result),
            Msg::RecompInstalled(recomp, result) => self.recomp_installed(recomp, result),
            Msg::RecompRemoved(recomp, result) => self.recomp_removed(recomp, result),
            Msg::Roms(system, found, asked) => self.roms_found(system, found, asked),
            Msg::Achievements(epoch, result) => self.achievements_found(epoch, result),
            Msg::Web(message) => self.web_answered(message, window, cx),
            Msg::Shop(message) => self.shop_answered(message),
            Msg::AchievementIcon(game, board, item, path) => self.icon_ready(&game, board, item, path),
            Msg::Play(epoch, id, event) => self.play_event(epoch, id, event, window, cx),
            Msg::PlayFailed(epoch, error) => {
                if self.running.as_ref().is_some_and(|running| running.epoch == epoch) {
                    self.running = None;
                }
                self.notify_user(t!("Não foi possível abrir: {error}", error));
            }
            Msg::SteamCode(epoch, url) => self.steam_code(epoch, &url),
            Msg::SteamLogin(epoch, result) => self.steam_logged(epoch, result),
            Msg::EpicLogin(result) => self.epic_logged(result),
            Msg::Scanned(found) => self.show_candidates(found),
            Msg::Suggestions(term, result) => self.show_suggestions(&term, result),
            Msg::RetroLogin(result) => self.retro_logged(result),
            Msg::Matches(term, result) => self.show_matches(&term, result),
            Msg::Details(id, details) => {
                if let Some(game) = self.library.get_mut(&id) {
                    game.description = details.description;
                    game.developer = details.developer;
                    game.steam_appid = details.steam_appid;
                    // A arte escolhida enquanto isso continua valendo.
                    let Art { cover, square, hero, logo, .. } = std::mem::take(&mut game.art);
                    game.art = Art { cover, square, hero, logo, ..details.art };
                    self.dirty = true;
                    self.download_art();
                    self.enrich_one(&id);
                }
            }
            Msg::Notice(text) => self.notify_user(text),
            Msg::Disk(watch::Change::Downloads(downloads)) => self.transfers.set_from_stores(downloads),
            Msg::Disk(watch::Change::Installed(source)) => self.sync(source),
            Msg::Needed(id, space) => self.space_found(&id, space),
            Msg::Removed(id, result) => self.removed(&id, result),
            Msg::Measured(id, size) => self.page_measured(&id, size),
            Msg::Progress(id, download) => self.transfers.progress(&id, download),
            Msg::DownloadCenter(snapshot) => self.download_snapshot(snapshot),
            Msg::Installed(id, result) => self.installed(&id, result),
            Msg::ToolReady(source, result) => self.tool_ready(source, result),
        }
    }
}
