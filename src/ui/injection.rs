//! O contador dentro do jogo: quando entrar nele, o que mostrar e quando desistir e voltar para a janela por cima.
use crate::ui::{Launcher, Msg, monitor::Reading};
use infinity::{
    anticheat,
    model::Game,
    settings::{Corner, CounterPlace, CounterStyle},
    system::{
        fps::{Direct, Fps},
        overlay::{self, Line, Overlay, Status},
    },
    t,
};
use std::sync::{Arc, Mutex, MutexGuard};

/// Segundos na frente sem o contador aparecer até ele voltar para a janela por cima.
const PATIENCE: u32 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Inside {
    /// A janela por cima é que mostra o contador.
    #[default]
    No,
    /// Entrando: ainda não apareceu nada.
    Entering,
    Drawing,
}

/// O contador do jogo aberto. A medição entra nele, e a interface manda o que mostrar.
#[derive(Clone, Default)]
pub struct Link(Arc<Mutex<Option<Overlay>>>);

impl Link {
    fn lock(&self) -> MutexGuard<'_, Option<Overlay>> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn hide(&self) {
        if let Some(overlay) = &*self.lock() {
            overlay.hide();
        }
    }
}

/// O lado da medição, que roda fora da interface.
pub struct Injector {
    link: Link,
    /// Um launcher pode ficar na frente antes do jogo; cada processo só é tentado uma vez.
    tried: Vec<u32>,
    /// Segundos que o jogo passou na frente desde que o módulo entrou.
    waited: u32,
    state: Inside,
    /// O jogo desenha, mas não aceitou o contador.
    refused: bool,
    frames: Direct,
}

impl Injector {
    /// Avisa por `report` quando o jogo tem anti-cheat e a pessoa não escolheu o modo para ele.
    pub fn new(link: Link, game: &Game, report: impl Fn(String)) -> Option<Self> {
        if game.counter_place.is_none()
            && let Some(name) = anticheat::find(game)
        {
            report(t!("{title} usa {name}: contador no modo seguro", title = game.title, name));
            return None;
        }
        Some(Self { link, tried: Vec::new(), waited: 0, state: Inside::No, refused: false, frames: Direct::default() })
    }

    /// Uma vez por segundo, com o processo do jogo que está na frente.
    pub fn step(&mut self, front: Option<u32>, report: impl Fn(String)) -> (Inside, Option<Fps>) {
        if let Some(pid) = front.filter(|pid| !self.tried.contains(pid)) {
            self.tried.push(pid);
            match Overlay::enter(pid) {
                Ok(overlay) => {
                    (self.waited, self.state, self.frames) = (0, Inside::Entering, Direct::default());
                    self.refused = false;
                    *self.link.lock() = Some(overlay);
                }
                Err(problem) => {
                    self.state = Inside::No;
                    *self.link.lock() = None;
                    report(t!("Contador no modo seguro: {problem}", problem = format!("{problem:#}")));
                }
            }
        }
        let mut link = self.link.lock();
        let Some(overlay) = link.as_mut() else { return (Inside::No, None) };
        let times = overlay.frames();
        let moving = !times.is_empty();
        let fps = self.frames.read(times, front.is_some());
        self.waited += u32::from(front.is_some());
        let late = self.waited > PATIENCE;
        match overlay.status() {
            Status::Drawing => self.state = Inside::Drawing,
            status if self.state == Inside::Entering && (status == Status::Failed || late) => {
                // Com quadros e sem contador, insistir não adianta.
                (self.state, self.refused) = (Inside::No, moving);
                overlay.hide();
                // Sem quadro nenhum pode ser só um vídeo de abertura: a janela cobre a espera, e não há o que avisar.
                if moving || status == Status::Failed {
                    report(t!("Contador no modo seguro: este jogo desenha de um jeito que ele não conhece").into());
                }
            }
            // Demorou, mas começou: um jogo pode passar um bom tempo carregando antes do primeiro quadro.
            Status::Waiting if self.state == Inside::No && moving && !self.refused => {
                (self.state, self.waited) = (Inside::Entering, 0);
            }
            _ => {}
        }
        (self.state, fps)
    }
}

impl Launcher {
    /// Se o contador deste jogo vai dentro dele.
    pub fn goes_inside(&self, game: &Game) -> bool {
        let place = game.counter_place.unwrap_or(self.settings.counter_place);
        self.settings.counter != CounterStyle::Off && place == CounterPlace::Inside && overlay::is_available()
    }

    /// Manda ao jogo o que mostrar. Falso quando quem mostra é a janela por cima.
    pub fn show_inside(&self, reading: &Reading) -> bool {
        let Some(monitor) = self.monitor.as_ref().filter(|_| reading.inside != Inside::No) else { return false };
        let lines: Vec<Line> = self
            .counter_lines()
            .into_iter()
            .map(|(label, value, hot)| Line { label: label.into(), value, hot })
            .collect();
        let visible = self.overlay.is_none() && self.settings.counter != CounterStyle::Off;
        match (&*monitor.link.lock(), self.counter_size()) {
            (Some(overlay), Some((width, _))) if visible => {
                let corner = self.settings.corner;
                let right = matches!(corner, Corner::TopRight | Corner::BottomRight);
                let bottom = matches!(corner, Corner::BottomLeft | Corner::BottomRight);
                overlay.show(&lines, width, right, bottom);
            }
            (Some(overlay), _) => overlay.hide(),
            (None, _) => {}
        }
        true
    }

    pub fn place_label(place: CounterPlace) -> &'static str {
        match place {
            CounterPlace::Above => t!("seguro"),
            CounterPlace::Inside => t!("injetado"),
        }
    }

    /// Como o geral, injetado, seguro, e de volta. Antes de injetar, procura um anti-cheat.
    pub fn cycle_place(&mut self, id: &str) {
        let Some(game) = self.library.get(id).cloned() else { return };
        match game.counter_place {
            None => self.background(move |_, tx| {
                _ = tx.send_blocking(Msg::AntiCheat(game.id.clone(), anticheat::find(&game)));
            }),
            Some(CounterPlace::Inside) => self.set_place(id, Some(CounterPlace::Above)),
            Some(CounterPlace::Above) => self.set_place(id, None),
        }
    }

    pub fn set_place(&mut self, id: &str, place: Option<CounterPlace>) {
        if let Some(game) = self.library.get_mut(id) {
            game.counter_place = place;
            self.dirty = true;
        }
    }
}
