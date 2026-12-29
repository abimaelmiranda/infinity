//! Medições durante o jogo e o contador que fica no canto da tela.
use crate::ui::{
    Launcher, Msg,
    injection::{Injector, Inside, Link},
    overlay::remove,
    plain,
};
use gpui::{
    Bounds, Context, DisplayId, Entity, Render, Subscription, WeakEntity, Window, WindowBackgroundAppearance,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use infinity::{
    settings::{Corner, CounterStyle},
    system::{
        desktop,
        fps::{self, Fps},
        heat::Thermometer,
        sensors::{self, Gpu, Memory, Sensors},
    },
    t,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const EVERY: Duration = Duration::from_secs(1);
/// Um minuto de gráfico.
pub const HISTORY: usize = 60;
/// Daqui para cima a placa e o processador começam a se segurar para não esquentar mais.
pub const HOT: u32 = 85;

#[derive(Clone, Copy, Default)]
pub struct Reading {
    pub gpu: Option<Gpu>,
    pub cpu: Option<u32>,
    /// Graus Celsius; só com o ajudante instalado.
    pub cpu_heat: Option<u32>,
    pub memory: Option<Memory>,
    pub fps: Option<Fps>,
    /// O jogo estava na frente.
    pub in_front: bool,
    /// O contador está dentro do jogo.
    pub inside: Inside,
}

/// Mede enquanto o valor existir.
pub struct Monitor {
    epoch: u64,
    pids: Arc<Mutex<Vec<u32>>>,
    stop: Arc<AtomicBool>,
    pub history: VecDeque<Reading>,
    pub link: Link,
    /// Esta medição pode entrar no jogo.
    enters: bool,
    counter: Option<WindowHandle<CounterScreen>>,
    /// Tamanho com que o contador abriu: muda se uma medição aparece ou some.
    size: (f32, f32),
    /// A janela do contador foi pedida e ainda não chegou.
    opening: bool,
}

impl Monitor {
    pub fn latest(&self) -> Reading {
        self.history.back().copied().unwrap_or_default()
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn lock(pids: &Mutex<Vec<u32>>) -> std::sync::MutexGuard<'_, Vec<u32>> {
    pids.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn measure(
    pids: &Mutex<Vec<u32>>,
    stop: &AtomicBool,
    mut injector: Option<Injector>,
    report: impl Fn(String),
    send: impl Fn(Reading) -> bool,
) {
    let mut sensors = Sensors::open();
    let thermometer = Thermometer::start();
    // Sem permissão não há contagem; o resto não depende dela.
    let counter = fps::is_allowed().then(fps::Counter::start).and_then(Result::ok);
    while !stop.load(Ordering::Relaxed) {
        let pids = lock(pids).clone();
        let front = desktop::in_front(&pids);
        let in_front = front.is_some();
        let (inside, exact) = injector.as_mut().map(|injector| injector.step(front, &report)).unwrap_or_default();
        // Lido sempre: assim ele já tem a média se o contador voltar para a janela.
        let outside = counter.as_ref().and_then(|counter| counter.read(&pids, in_front));
        let reading = Reading {
            gpu: sensors.gpu(),
            cpu: sensors.cpu(),
            cpu_heat: thermometer.as_ref().and_then(Thermometer::read),
            memory: sensors::memory(),
            fps: exact.or(outside),
            in_front,
            inside,
        };
        if !send(reading) {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

/// Raiz da janela do contador. Só desenha; o estado fica no `Launcher`.
pub struct CounterScreen {
    launcher: WeakEntity<Launcher>,
    /// A escala vem do monitor, porque esta janela é pequena.
    factor: f32,
    _subscriptions: [Subscription; 2],
}

impl CounterScreen {
    fn new(launcher: Entity<Launcher>, factor: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.observe(&launcher, |_, _, cx| cx.notify()),
            cx.observe_release_in(&launcher, window, |_, _, window, _| window.remove_window()),
        ];
        Self { launcher: launcher.downgrade(), factor, _subscriptions: subscriptions }
    }
}

impl Render for CounterScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let factor = self.factor;
        let content = self.launcher.update(cx, |launcher, _| launcher.counter_view(factor, window)).ok();
        gpui::div().size_full().children(content)
    }
}

impl Launcher {
    /// O jogo abriu ou seus processos mudaram.
    pub fn monitor_game(&mut self, epoch: u64, pids: &[u32]) {
        if let Some(monitor) = self.monitor.as_ref().filter(|monitor| monitor.epoch == epoch) {
            *lock(&monitor.pids) = pids.to_vec();
            return;
        }
        let mut monitor = Monitor {
            epoch,
            pids: Arc::new(Mutex::new(pids.to_vec())),
            stop: Arc::default(),
            history: VecDeque::new(),
            link: Link::default(),
            enters: false,
            counter: None,
            size: (0., 0.),
            opening: false,
        };
        let (pids, stop) = (monitor.pids.clone(), monitor.stop.clone());
        let game = self.running.as_ref().and_then(|running| self.library.get(&running.id));
        let game = game.filter(|game| self.goes_inside(game)).cloned();
        monitor.enters = game.is_some();
        let link = monitor.link.clone();
        self.background(move |_, tx| {
            let report = |text| _ = tx.send_blocking(Msg::Notice(text));
            let injector = game.and_then(|game| Injector::new(link, &game, report));
            let send = |reading| tx.send_blocking(Msg::Reading(epoch, reading)).is_ok();
            measure(&pids, &stop, injector, report, send);
        });
        self.monitor = Some(monitor);
    }

    /// O contador foi ligado com o jogo já aberto: a medição recomeça para poder entrar nele, sem perder o gráfico.
    pub fn enter_late(&mut self) {
        let Some(running) = &self.running else { return };
        let wants = self.library.get(&running.id).is_some_and(|game| self.goes_inside(game));
        let (epoch, pids) = (running.epoch, running.pids.clone());
        // Quem já entrou só precisa voltar a mostrar.
        let Some(old) = self.monitor.take_if(|monitor| wants && !monitor.enters) else { return };
        self.monitor_game(epoch, &pids);
        if let Some(monitor) = &mut self.monitor {
            monitor.history = old.history.clone();
        }
    }

    pub fn stop_monitor(&mut self, cx: &mut Context<Self>) {
        self.hide_counter(cx);
        self.monitor = None;
    }

    pub fn measured(&mut self, epoch: u64, reading: Reading, cx: &mut Context<Self>) {
        let Some(monitor) = self.monitor.as_mut().filter(|monitor| monitor.epoch == epoch) else { return };
        if monitor.history.len() == HISTORY {
            monitor.history.pop_front();
        }
        monitor.history.push_back(reading);
        // O contador é do jogo: some quando outro programa vem para a frente.
        let resized = self.counter_size() != self.monitor.as_ref().map(|monitor| monitor.size);
        if resized {
            self.close_counter(cx);
        }
        if self.show_inside(&reading) {
            self.close_counter(cx);
        } else if reading.in_front && self.overlay.is_none() && self.settings.counter != CounterStyle::Off {
            self.open_counter(cx);
        } else {
            self.close_counter(cx);
        }
    }

    fn close_counter(&mut self, cx: &mut Context<Self>) {
        if let Some(counter) = self.monitor.as_mut().and_then(|monitor| monitor.counter.take()) {
            remove(counter, cx);
        }
    }

    /// Tira o contador da frente, esteja onde estiver.
    pub fn hide_counter(&mut self, cx: &mut Context<Self>) {
        self.close_counter(cx);
        if let Some(monitor) = &self.monitor {
            monitor.link.hide();
        }
    }

    fn open_counter(&mut self, cx: &mut Context<Self>) {
        const GAP: f32 = 24.;
        let Some((width, height)) = self.counter_size() else { return };
        let Some(monitor) = self.monitor.as_mut().filter(|m| m.counter.is_none() && !m.opening) else { return };
        let Some(id) = desktop::front_monitor().map(DisplayId::new) else { return };
        let Some(display) = cx.displays().into_iter().find(|display| display.id() == id) else { return };
        monitor.opening = true;
        monitor.size = (width, height);
        let epoch = monitor.epoch;
        let area = display.bounds();
        let factor = f32::from(area.size.height) / 1080.;
        let size = size(px(width * factor), px(height * factor));
        let gap = px(GAP * factor);
        let (left, top) = (area.left() + gap, area.top() + gap);
        let (right, bottom) = (area.right() - gap - size.width, area.bottom() - gap - size.height);
        let origin = match self.settings.corner {
            Corner::TopLeft => point(left, top),
            Corner::TopRight => point(right, top),
            Corner::BottomLeft => point(left, bottom),
            Corner::BottomRight => point(right, bottom),
        };
        let launcher = cx.entity();
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size })),
                titlebar: None,
                kind: WindowKind::PopUp,
                focus: false,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                display_id: Some(id),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                if let Some(handle) = desktop::handle(window) {
                    desktop::make_ghost(handle);
                }
                cx.new(|cx| CounterScreen::new(launcher, factor, window, cx))
            },
        );
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            _ = this.update(cx, |launcher, cx| {
                let monitor = launcher.monitor.as_mut().filter(|monitor| monitor.epoch == epoch);
                match (opened, monitor) {
                    (Ok(screen), Some(monitor)) => {
                        monitor.opening = false;
                        monitor.counter = Some(screen);
                        // O painel pode ter sido aberto nesse meio-tempo.
                        if launcher.overlay.is_some() {
                            launcher.close_counter(cx);
                        }
                    }
                    (Ok(screen), None) => remove(screen, cx),
                    // Tenta de novo na próxima leitura.
                    (Err(_), Some(monitor)) => monitor.opening = false,
                    (Err(_), None) => {}
                }
            });
        })
        .detach();
    }

    /// Pede ao Windows a permissão de medir FPS. O pedido de administrador é do próprio Windows.
    pub fn allow_fps(&mut self) {
        if self.fps_access != FpsAccess::Missing {
            return;
        }
        self.fps_access = FpsAccess::Asking;
        self.background(|_, tx| {
            _ = tx.send_blocking(Msg::FpsAllowed(plain(fps::request_access())));
        });
    }

    pub fn fps_allowed(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.fps_access = FpsAccess::NextLogin;
                self.notify_user(t!("Pronto. Saia da sua conta do Windows e entre de novo para o FPS aparecer"));
            }
            Err(problem) => {
                self.fps_access = FpsAccess::Missing;
                self.notify_user(t!("O FPS continua desligado: {problem}", problem));
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FpsAccess {
    Granted,
    Missing,
    Asking,
    /// Liberado, mas o Windows só aplica quando a pessoa entra na conta.
    NextLogin,
}

impl FpsAccess {
    pub fn find() -> Self {
        if fps::is_allowed() { FpsAccess::Granted } else { FpsAccess::Missing }
    }

    pub fn label(self) -> &'static str {
        match self {
            FpsAccess::Granted => t!("liberado"),
            FpsAccess::Missing => t!("precisa de permissão"),
            FpsAccess::Asking => t!("aguardando o Windows"),
            FpsAccess::NextLogin => t!("saia da conta do Windows e entre de novo"),
        }
    }
}
