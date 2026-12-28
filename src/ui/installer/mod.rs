//! O instalador: a licença, a pasta e pronto. Quem atualiza já aceitou a licença e começa na pasta. `steps` diz o que cada passo mostra e oferece; aqui ele anda.
//!
//! É outra janela do mesmo executável, aberta quando ele leva o pacote junto.
//!
//! Não usa o `Launcher`, porque ainda não há pasta de dados. O desenho está em `view/installer.rs`.
mod steps;

pub use steps::{MARKS, Step};

use crate::ui::{
    decor::{self, Clock},
    input::action_of,
    plain,
};
use async_channel::Sender;
use gpui::{Context, FocusHandle, KeyDownEvent, Window};
use infinity::{
    files,
    gamepad::{self, Action, Model},
    installer::{self, Payload, Place},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use steps::Choice;

enum Msg {
    Pad(Action, Model),
    Places(Vec<Place>),
    Listed(Vec<PathBuf>, Result<Vec<files::Entry>, String>),
    Installed(Result<(), String>),
    Opened(Result<(), String>),
}

pub struct Installer {
    payload: Payload,
    pub(super) step: Step,
    pub(super) selected: usize,
    /// `None` enquanto os discos respondem.
    places: Option<Vec<Place>>,
    entries: Vec<files::Entry>,
    pub(super) loading: bool,
    /// Onde está sendo ou foi instalado.
    folder: PathBuf,
    pub(super) problem: Option<String>,
    pub(super) pad: Option<Model>,
    pub(super) focus: FocusHandle,
    pub(super) clock: Clock,
    /// Conta as trocas de passo; cada uma entra deslizando.
    pub(super) scene: usize,
    pub(super) direction: f32,
    /// Quando o passo atual começou.
    started: Instant,
    tx: Sender<Msg>,
}

impl Installer {
    /// `installed` diz onde já há um Infinity, que este vai atualizar.
    pub fn new(payload: Payload, installed: Option<Place>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::unbounded();
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let handled = this.update(cx, |installer, cx| {
                    installer.receive(msg, cx);
                    cx.notify();
                });
                if handled.is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            // Atrás de outra janela, a placa de vídeo é dos outros.
            let draw = |installer: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let moving = window.is_window_active();
                installer.clock.advance(moving);
                if moving || installer.busy() {
                    cx.notify();
                }
            };
            while this.update_in(cx, draw).is_ok() {
                cx.background_executor().timer(decor::FRAME).await;
            }
        })
        .detach();
        let pad = tx.clone();
        std::thread::spawn(move || gamepad::run(|action, model| pad.send_blocking(Msg::Pad(action, model)).is_ok()));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let installer = Self {
            payload,
            step: if installed.is_some() { Step::Folder } else { Step::License },
            selected: 0,
            places: installed.map(|place| vec![place]),
            entries: Vec::new(),
            loading: false,
            folder: PathBuf::new(),
            problem: None,
            pad: None,
            focus,
            clock: Clock::new(),
            scene: 0,
            direction: 0.,
            started: Instant::now(),
            tx,
        };
        // Um disco dormindo demora a responder; a pessoa lê a licença enquanto isso.
        if installer.places.is_none() {
            installer.background(|| Msg::Places(installer::places()));
        }
        installer
    }

    fn background(&self, work: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        std::thread::spawn(move || _ = tx.send_blocking(work()));
    }

    fn receive(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            // Com outro programa na frente, o controle é dele.
            Msg::Pad(..) if cx.active_window().is_none() => {}
            Msg::Pad(action, model) => {
                self.pad = Some(model);
                self.act(action, cx);
            }
            Msg::Places(places) => self.places = Some(places),
            Msg::Listed(trail, result) => {
                // A resposta de uma pasta de onde a pessoa já saiu.
                if self.step != Step::Browse(trail) {
                    return;
                }
                self.loading = false;
                match result {
                    Ok(entries) => self.entries = entries,
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Msg::Installed(Ok(())) => self.go(Step::Done, 1.),
            Msg::Installed(Err(problem)) => {
                self.go(Step::Folder, -1.);
                self.problem = Some(problem);
            }
            Msg::Opened(Ok(())) => cx.quit(),
            Msg::Opened(Err(problem)) => {
                self.go(Step::Done, -1.);
                self.problem = Some(problem);
            }
        }
    }

    pub fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        self.pad = None;
        if key == "f11" {
            window.toggle_fullscreen();
        } else if let Some(action) = action_of(key) {
            self.act(action, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let last = self.choices().len().saturating_sub(1);
        match action {
            Action::Up => self.selected = self.selected.saturating_sub(1),
            Action::Down => self.selected = (self.selected + 1).min(last),
            Action::PreviousLetter => self.selected = self.selected.saturating_sub(10),
            Action::NextLetter => self.selected = (self.selected + 10).min(last),
            Action::Confirm => self.confirm(self.selected, cx),
            Action::Back => self.back(),
            _ => {}
        }
    }

    pub fn confirm(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((choice, _)) = self.choices().into_iter().nth(index) else { return };
        match choice {
            Choice::Accept => self.go(Step::Folder, 1.),
            Choice::Quit => cx.quit(),
            Choice::Install(folder) => self.install(folder),
            Choice::Browse => self.browse(Vec::new(), 1.),
            Choice::Here(folder) => match plain(installer::choose(&folder)) {
                Ok(folder) => self.install(folder),
                Err(problem) => self.problem = Some(problem),
            },
            Choice::Enter(folder) => {
                let Step::Browse(trail) = &self.step else { return };
                self.browse(trail.iter().cloned().chain([folder]).collect(), 1.);
            }
            Choice::Open => {
                self.go(Step::Opening, 1.);
                let folder = self.folder.clone();
                self.background(move || Msg::Opened(plain(installer::open(&folder))));
            }
        }
    }

    fn back(&mut self) {
        match &self.step {
            Step::Folder if !self.updates() => self.go(Step::License, -1.),
            Step::Browse(trail) => match trail.split_last() {
                Some((_, above)) => self.browse(above.to_vec(), -1.),
                None => self.go(Step::Folder, -1.),
            },
            Step::Folder | Step::License | Step::Working | Step::Done | Step::Opening => {}
        }
    }

    fn go(&mut self, step: Step, direction: f32) {
        (self.step, self.direction, self.selected, self.problem) = (step, direction, 0, None);
        self.scene += 1;
        self.started = Instant::now();
    }

    fn browse(&mut self, trail: Vec<PathBuf>, direction: f32) {
        self.go(Step::Browse(trail.clone()), direction);
        self.entries.clear();
        self.loading = true;
        self.background(move || {
            let result = match trail.last() {
                Some(folder) => plain(files::list(folder, &[])),
                None => Ok(files::places()),
            };
            Msg::Listed(trail, result)
        });
    }

    fn install(&mut self, folder: PathBuf) {
        self.folder.clone_from(&folder);
        self.go(Step::Working, 1.);
        let payload = self.payload.clone();
        self.background(move || Msg::Installed(plain(installer::run(&payload, &folder))));
    }

    /// Sem nada para a pessoa fazer além de esperar.
    fn busy(&self) -> bool {
        matches!(self.step, Step::Working | Step::Opening)
    }

    /// Quanto do símbolo está desenhado enquanto trabalha: vai e volta.
    pub fn stroke(&self) -> f32 {
        const LAP: Duration = Duration::from_millis(1600);
        if !self.busy() {
            return 1.;
        }
        let lap = self.started.elapsed().as_secs_f32() / LAP.as_secs_f32();
        1. - (lap.fract() * 2. - 1.).abs() * 0.92
    }
}
