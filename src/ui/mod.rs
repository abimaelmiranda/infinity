//! Estado da interface. Quem muda o estado fica em `browse`, `input`, `playing` e `panels`; o desenho, em `view`.
mod browse;
mod closing;
mod decor;
mod heat;
mod icons;
mod images;
mod injection;
mod input;
pub mod installer;
mod job;
mod keyboard;
mod logo;
mod messages;
mod monitor;
mod motion;
mod overlay;
mod panels;
mod playing;
mod reports;
mod shop;
mod sync;
mod theme;
mod tool;
mod transfers;
mod translation;
mod typing;
mod update;
mod view;
mod web;

use async_channel::Sender;
use gpui::{AnyWindowHandle, Context, FocusHandle, Window};
use heat::Heat;
use images::Images;
use infinity::{
    crash::Reports,
    gamepad::{self, Model},
    home::Rivals,
    model::{Library, Source},
    settings::Settings,
    sound::{Cue, Player},
    storage::Storage,
    store::Stores,
    system::pad,
    t,
    tab::Tab,
    watch,
};
use job::Job;
use keyboard::Keyboard;
use messages::Msg;
use monitor::{FpsAccess, Monitor};
use motion::{Backdrop, Motion};
use overlay::Overlay;
use panels::{achievements::Achievements, stack::Panels};
use playing::Running;
use shop::Storefront;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use transfers::Transfers;
use update::Updates;
use web::Web;

/// Quanto a seleção precisa ficar parada para o fundo trocar.
pub const SETTLE: Duration = Duration::from_millis(140);

/// Duração da abertura.
pub const BOOT: Duration = Duration::from_millis(2300);

const TOAST: Duration = Duration::from_secs(5);

/// O erro como texto, do jeito que aparece na tela.
pub fn plain<T>(result: anyhow::Result<T>) -> Result<T, String> {
    result.map_err(|error| format!("{error:#}"))
}

pub struct Launcher {
    storage: Storage,
    stores: Stores,
    library: Library,
    tx: Sender<Msg>,
    /// A janela principal; o painel do jogo é outra.
    window: AnyWindowHandle,
    overlay: Option<Overlay>,
    monitor: Option<Monitor>,
    fps_access: FpsAccess,
    heat: Heat,
    /// `None` até a primeira procura.
    rivals: Option<Rivals>,
    changing_rivals: bool,
    images: Images,
    focus: FocusHandle,
    tab: Tab,
    grid: bool,
    /// Ids na ordem em que aparecem na tela.
    order: Vec<String>,
    selected: usize,
    selected_at: Instant,
    motion: Motion,
    clock: decor::Clock,
    backdrop: Backdrop,
    columns: usize,
    query: String,
    searching: bool,
    panels: Panels,
    running: Option<Running>,
    epoch: u64,
    toast: Option<(String, Instant)>,
    syncing: usize,
    /// A sincronização mais nova que já chegou de cada loja.
    synced: HashMap<Source, u64>,
    downloading: Job,
    enriching: Job,
    translating: Job,
    transfers: Transfers,
    downloads: panels::downloads::Center,
    updates: Updates,
    /// Jogos que já avisaram, nesta sessão, que ninguém sabe onde eles salvam.
    unknown_saves: Vec<String>,
    achievements: Achievements,
    shop: Storefront,
    web: Web,
    dirty: bool,
    /// A biblioteca está no disco, mas não abriu: gravar por cima apagaria tudo.
    read_only: bool,
    /// Aberto só com o controle em uso e um campo de texto na tela.
    keyboard: Option<Keyboard>,
    /// Controle que mandou o último comando; `None` se foi o teclado ou o mouse.
    pad: Option<Model>,
    hide_cursor: bool,
    login_cancel: Arc<AtomicBool>,
    latest_search: Arc<AtomicU64>,
    /// Falhas guardadas. Só muda quando o app fecha por uma.
    crashes: usize,
    settings: Settings,
    player: Player,
    boot: Instant,
    /// Conta trocas de tela e de painel; cada número novo dispara uma animação de entrada.
    scene: usize,
    scene_direction: f32,
    panel_scene: usize,
}

impl Launcher {
    pub fn new(storage: Storage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::unbounded::<Msg>();
        let (library, problem) = match storage.load_library() {
            Ok(library) => (library, None),
            Err(error) => (Library::default(), Some(format!("{error:#}"))),
        };
        let read_only = problem.is_some() && storage.has_library();
        let settings = storage.load_settings();
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        cx.spawn_in(window, async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let handled = this.update_in(cx, |launcher, window, cx| {
                    launcher.receive(msg, window, cx);
                    cx.notify();
                });
                if handled.is_err() {
                    return;
                }
            }
        })
        .detach();
        Self::move_decor(window, cx);
        // Relógio, avisos vencidos e gravação em disco.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                if this.update(cx, |launcher, cx| launcher.tick(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        // Fechar a janela solta o estado antes do `on_app_quit`.
        cx.on_release(|launcher, _| {
            launcher.login_cancel.store(true, Ordering::Relaxed);
            launcher.save();
        })
        .detach();
        cx.on_app_quit(|launcher, _| {
            launcher.login_cancel.store(true, Ordering::Relaxed);
            launcher.save();
            async {}
        })
        .detach();

        let pad = tx.clone();
        std::thread::spawn(move || gamepad::run(|action, model| pad.send_blocking(Msg::Pad(action, model)).is_ok()));

        let button = tx.clone();
        std::thread::spawn(move || pad::watch_home(|| button.send_blocking(Msg::Home).is_ok()));

        let stores = Stores::open(&storage);
        let (disk, watched) = (tx.clone(), stores.clone());
        std::thread::spawn(move || watch::watch(&watched, |change| disk.send_blocking(Msg::Disk(change)).is_ok()));

        let root = storage.root.clone();
        let mut launcher = Self {
            images: Images::new(tx.clone()),
            storage,
            stores,
            library,
            tx,
            window: window.window_handle(),
            overlay: None,
            monitor: None,
            fps_access: FpsAccess::find(),
            heat: Heat::find(),
            rivals: None,
            changing_rivals: false,
            focus,
            tab: Tab::Games,
            grid: false,
            order: Vec::new(),
            selected: 0,
            selected_at: Instant::now() - SETTLE,
            motion: Motion::new(),
            clock: decor::Clock::new(),
            backdrop: Backdrop::default(),
            columns: 7,
            query: String::new(),
            searching: false,
            panels: Panels::default(),
            running: None,
            epoch: 0,
            toast: None,
            syncing: 0,
            synced: HashMap::new(),
            downloading: Job::default(),
            enriching: Job::default(),
            translating: Job::default(),
            transfers: Transfers::default(),
            downloads: panels::downloads::Center::default(),
            updates: Updates::find_support(),
            unknown_saves: Vec::new(),
            achievements: Achievements::default(),
            shop: Storefront::default(),
            web: Web::default(),
            dirty: false,
            read_only,
            keyboard: None,
            pad: None,
            hide_cursor: false,
            login_cancel: Arc::default(),
            latest_search: Arc::default(),
            crashes: Reports::at(&root).count(),
            settings,
            player: Player::start(),
            boot: Instant::now(),
            scene: 0,
            scene_direction: 0.,
            panel_scene: 0,
        };
        if launcher.settings.boot_animation {
            launcher.cue(Cue::Boot);
        } else {
            launcher.boot -= BOOT;
        }
        // Imagens temporárias da sessão passada.
        infinity::shop::clear_cache(&launcher.storage);
        _ = std::fs::remove_dir_all(launcher.storage.thumbs_dir());
        if infinity::download_center::has_session(&launcher.storage) {
            launcher.ensure_downloads();
        }
        launcher.reorder(None);
        if launcher.settings.sync_on_start {
            launcher.first_sync();
        }
        launcher.find_all_roms();
        launcher.prepare_translation();
        launcher.first_update_check();
        launcher.tell_last_crash();
        if !launcher.settings.welcomed {
            launcher.open_setup();
        }
        if let Some(problem) = problem {
            launcher.notify_user(if read_only {
                t!("Não foi possível abrir a biblioteca: {problem}. Feche e abra o Infinity de novo; até lá, nada é salvo", problem)
            } else {
                problem
            });
        }
        launcher
    }

    pub fn cue(&self, cue: Cue) {
        if self.settings.sounds {
            self.player.play(cue);
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.toast.as_ref().is_some_and(|(_, since)| since.elapsed() > TOAST) {
            self.toast = None;
        }
        self.save();
        cx.notify();
    }

    pub fn save(&mut self) {
        if !self.dirty || self.read_only {
            return;
        }
        // Se falhar continua pendente, e o próximo `tick` tenta de novo.
        match self.storage.save_library(&self.library) {
            Ok(()) => self.dirty = false,
            Err(error) => {
                self.notify_user(t!("Não foi possível salvar a biblioteca: {problem}", problem = format!("{error:#}")))
            }
        }
    }

    pub fn notify_user(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// Avisa se deu errado; quando dá certo, não há o que dizer.
    pub fn report<T>(&mut self, result: anyhow::Result<T>) {
        if let Err(problem) = plain(result) {
            self.notify_user(problem);
        }
    }

    pub fn background(&self, work: impl FnOnce(Storage, Sender<Msg>) + Send + 'static) {
        let (storage, tx) = (self.storage.clone(), self.tx.clone());
        std::thread::spawn(move || work(storage, tx));
    }
}
