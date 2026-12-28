//! Quadros por segundo de um jogo. A conta é daqui; quem avisa cada quadro é o sistema, e nada entra no jogo.
//!
//! O Linux não tem um aviso assim para todos os jogos; o caminho conhecido lá é o MangoHud, que grava os tempos.
use super::os;
use anyhow::Result;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

/// Os horários são em unidades de 100 ns.
const SECOND: i64 = 10_000_000;
/// Os avisos chegam em blocos; uma leitura vazia não quer dizer que o jogo parou.
const MISSES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fps {
    pub now: f32,
    /// Média desde que o jogo abriu.
    pub average: f32,
    /// O 1% de quadros mais lentos: os engasgos que a média esconde.
    pub low: f32,
}

/// Por onde o quadro foi avisado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(target_os = "linux", allow(dead_code, reason = "lá ninguém avisa os quadros ainda"))]
pub(super) enum Route {
    /// Pelo jogo, dizendo a qual janela dele o quadro pertence.
    Game(u64),
    /// Pelo núcleo de vídeo: pega qualquer jogo, mas repete os que já vieram pelo outro caminho.
    Kernel,
}

/// Duração dos quadros da sessão, em décimos de milissegundo.
struct Session {
    counts: Vec<u32>,
    frames: u64,
    time: i64,
}

impl Session {
    const STEP: i64 = SECOND / 10_000;

    fn add(&mut self, duration: i64) {
        let slot = ((duration / Self::STEP) as usize).min(self.counts.len() - 1);
        self.counts[slot] += 1;
        self.frames += 1;
        self.time += duration;
    }

    fn average(&self) -> f32 {
        (self.frames as f64 * SECOND as f64 / self.time.max(1) as f64) as f32
    }

    fn low(&self) -> f32 {
        let mut left = self.frames.div_ceil(100);
        for (slot, count) in self.counts.iter().enumerate().rev() {
            left = left.saturating_sub(u64::from(*count));
            if left == 0 {
                return 10_000. / slot.max(1) as f32;
            }
        }
        0.
    }
}

/// Junta os avisos dos processos do jogo.
pub(super) struct Meter {
    pids: Vec<u32>,
    /// Horários ainda não lidos; o primeiro de cada um é o último da leitura anterior.
    times: HashMap<(u32, Route), Vec<i64>>,
    session: Session,
    latest: Option<f32>,
    misses: u32,
}

impl Meter {
    fn new() -> Self {
        let session = Session { counts: vec![0; 10_001], frames: 0, time: 0 };
        Self { pids: Vec::new(), times: HashMap::new(), session, latest: None, misses: 0 }
    }

    #[cfg_attr(target_os = "linux", allow(dead_code, reason = "lá ninguém avisa os quadros ainda"))]
    pub(super) fn frame(&mut self, pid: u32, route: Route, time: i64) {
        if self.pids.contains(&pid) {
            self.times.entry((pid, route)).or_default().push(time);
        }
    }

    /// `playing` é falso com outra janela na frente: aí o jogo costuma se limitar, e isso não conta na média.
    fn read(&mut self, playing: bool) -> Option<Fps> {
        // Um jogo pode ter mais de uma janela; vale a que mais desenha. O núcleo só serve se não houver outra.
        let busiest = self
            .times
            .iter()
            .filter(|(_, times)| times.len() > 1)
            .max_by_key(|((_, route), times)| (*route != Route::Kernel, times.len()))
            .map(|(_, times)| times);
        match busiest {
            Some(times) => {
                let frames: Vec<i64> =
                    times.windows(2).map(|pair| pair[1] - pair[0]).filter(|d| (1..SECOND).contains(d)).collect();
                let total: i64 = frames.iter().sum();
                self.latest = (total > 0).then(|| (frames.len() as f64 * SECOND as f64 / total as f64) as f32);
                self.misses = 0;
                if playing {
                    frames.into_iter().for_each(|duration| self.session.add(duration));
                }
            }
            None => {
                self.misses += 1;
                if self.misses > MISSES {
                    self.latest = None;
                }
            }
        }
        for times in self.times.values_mut() {
            times.drain(..times.len().saturating_sub(1));
        }
        let now = self.latest?;
        (self.session.frames > 0).then(|| Fps { now, average: self.session.average(), low: self.session.low() })
    }
}

/// A mesma conta, com os quadros vindos de dentro do jogo.
pub struct Direct(Meter);

impl Default for Direct {
    fn default() -> Self {
        Self(Meter::new())
    }
}

impl Direct {
    /// Os horários desde a última leitura, em unidades de 100 ns. Leia uma vez por segundo.
    pub fn read(&mut self, times: Vec<i64>, playing: bool) -> Option<Fps> {
        self.0.times.entry((0, Route::Game(0))).or_default().extend(times);
        self.0.read(playing)
    }
}

pub(super) type Shared = Arc<Mutex<Meter>>;

pub(super) fn lock(meter: &Mutex<Meter>) -> MutexGuard<'_, Meter> {
    meter.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Mede enquanto o valor existir.
pub struct Counter {
    meter: Shared,
    _listener: os::fps::Listener,
}

impl Counter {
    pub fn start() -> Result<Self> {
        let meter: Shared = Arc::new(Mutex::new(Meter::new()));
        Ok(Self { _listener: os::fps::Listener::start(meter.clone())?, meter })
    }

    /// Leia uma vez por segundo.
    pub fn read(&self, pids: &[u32], playing: bool) -> Option<Fps> {
        let mut meter = lock(&self.meter);
        if meter.pids != pids {
            meter.pids = pids.to_vec();
            meter.times.retain(|(pid, _), _| pids.contains(pid));
        }
        meter.read(playing)
    }
}

/// O sistema deixa medir. `true` onde não é preciso pedir.
pub fn is_allowed() -> bool {
    os::permission::has_performance_access()
}

/// Pede a permissão e espera a resposta da pessoa. Pode só valer na próxima vez que ela entrar na conta.
pub fn request_access() -> Result<()> {
    os::permission::request_performance_access()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: u32 = 7;

    fn play(meter: &mut Meter, route: Route, from: i64, frames: i64, duration: i64) -> i64 {
        (0..frames).for_each(|index| meter.frame(GAME, route, from + index * duration));
        from + frames * duration
    }

    fn meter() -> Meter {
        Meter { pids: vec![GAME], ..Meter::new() }
    }

    #[test]
    fn conta_quadros_de_um_jogo_a_60() {
        let mut meter = meter();
        let mut time = SECOND;
        for _ in 0..3 {
            time = play(&mut meter, Route::Game(1), time, 60, SECOND / 60);
            // O núcleo avisa os mesmos quadros; não podem contar em dobro.
            play(&mut meter, Route::Kernel, time - SECOND, 90, SECOND / 120);
            meter.frame(99, Route::Game(1), time);
            let fps = meter.read(true).unwrap();
            assert!((fps.now - 60.).abs() < 0.1 && (fps.average - 60.).abs() < 0.1, "{fps:?}");
        }
        assert_eq!(meter.session.frames, 179, "o intervalo entre leituras também conta");
    }

    #[test]
    fn conta_os_quadros_vindos_de_dentro_do_jogo() {
        let mut direct = Direct::default();
        let times = |from: i64| (0..60).map(|index| from + index * SECOND / 60).collect();
        direct.read(times(SECOND), true);
        let fps = direct.read(times(2 * SECOND), true).unwrap();
        assert!((fps.now - 60.).abs() < 0.1 && (fps.average - 60.).abs() < 0.1, "{fps:?}");
    }

    #[test]
    fn sem_aviso_do_jogo_vale_o_nucleo() {
        let mut meter = meter();
        play(&mut meter, Route::Kernel, SECOND, 145, SECOND / 144);
        assert!((meter.read(true).unwrap().now - 144.).abs() < 0.1);
    }

    #[test]
    fn engasgos_aparecem_no_pior_e_a_pausa_nao() {
        let mut meter = meter();
        let mut time = play(&mut meter, Route::Game(1), SECOND, 980, SECOND / 100);
        time = play(&mut meter, Route::Game(1), time, 20, SECOND / 20);
        // Uma tela de carregamento de 30 segundos não é um quadro.
        play(&mut meter, Route::Game(1), time + 30 * SECOND, 2, SECOND / 100);
        let fps = meter.read(true).unwrap();
        assert!((fps.low - 20.).abs() < 0.5, "{fps:?}");
        assert!(fps.average > 80., "{fps:?}");
    }

    #[test]
    fn fora_da_frente_nao_entra_na_media() {
        let mut meter = meter();
        let time = play(&mut meter, Route::Game(1), SECOND, 61, SECOND / 60);
        meter.read(true);
        play(&mut meter, Route::Game(1), time, 10, SECOND / 10);
        let fps = meter.read(false).unwrap();
        assert!(fps.now < 11. && fps.average > 59., "{fps:?}");
        assert!(meter.read(false).is_some() && meter.read(false).is_some(), "blocos atrasados não apagam o número");
        assert!(meter.read(false).is_none());
    }

    #[test]
    fn abre_ou_explica_por_que_nao() {
        match Counter::start() {
            Ok(counter) => assert!(is_allowed() && counter.read(&[0], true).is_none()),
            Err(error) => {
                let reason = error.to_string();
                assert!(reason.contains("permissão") || reason.contains("no Linux"), "{error:#}");
            }
        }
    }
}
