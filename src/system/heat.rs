//! Temperatura do processador. É opcional, porque ler esse sensor pode exigir um driver e permissão de administrador.
//!
//! O app nunca roda como administrador, porque os jogos abertos por ele também rodariam. Quem lê é um programa à
//! parte, o ajudante, que não recebe ordens: só informa a temperatura. No Linux o próprio sistema informa, em
//! `/sys/class/hwmon`, e nada disso é preciso.
use super::os;
use anyhow::Result;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

/// O driver, para baixar quando este PC ainda não o tem.
pub struct Driver {
    pub url: &'static str,
    pub sha256: &'static str,
}

/// Como terminou uma instalação ou remoção que deu certo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    Ready,
    /// O driver só muda de verdade depois de reiniciar o PC.
    NeedsRestart,
}

pub const DRIVER: Driver = os::heat::DRIVER;
/// `false` onde o próprio sistema informa a temperatura, e não há o que instalar.
pub const NEEDS_HELPER: bool = os::heat::NEEDS_HELPER;

/// O ajudante conhece este processador.
pub fn is_supported() -> bool {
    os::heat::is_supported()
}

pub fn is_installed() -> bool {
    os::heat::is_installed()
}

pub fn has_driver() -> bool {
    os::heat::has_driver()
}

/// Instala o ajudante e, se vier, o driver baixado. O sistema pede a permissão; a chamada espera a resposta.
pub fn install(driver: Option<&Path>) -> Result<Finish> {
    os::heat::install(driver)
}

/// Tira o ajudante. O driver só sai se pedido: outros programas podem usar o mesmo.
pub fn remove(driver: bool) -> Result<Finish> {
    os::heat::remove(driver)
}

/// O programa do ajudante. Devolve o código de saída.
pub fn helper() -> i32 {
    os::heat::helper()
}

/// Acompanha a temperatura enquanto o valor existir.
pub struct Thermometer(Arc<AtomicU32>);

/// Ninguém mediu ainda.
const UNKNOWN: u32 = u32::MAX;

impl Thermometer {
    /// `None` se o ajudante não foi instalado. Ele leva um instante para começar.
    pub fn start() -> Option<Self> {
        if !is_installed() {
            return None;
        }
        let latest = Arc::new(AtomicU32::new(UNKNOWN));
        // Sem o termômetro, a referência morre e a thread para na leitura seguinte.
        let target = Arc::downgrade(&latest);
        std::thread::spawn(move || {
            os::heat::follow(|degrees| {
                target.upgrade().is_some_and(|latest| {
                    latest.store(degrees, Ordering::Relaxed);
                    true
                })
            });
            // O ajudante parou: melhor não mostrar nada do que um valor velho.
            if let Some(latest) = target.upgrade() {
                latest.store(UNKNOWN, Ordering::Relaxed);
            }
        });
        Some(Self(latest))
    }

    /// Graus Celsius.
    pub fn read(&self) -> Option<u32> {
        Some(self.0.load(Ordering::Relaxed)).filter(|degrees| *degrees != UNKNOWN)
    }
}
