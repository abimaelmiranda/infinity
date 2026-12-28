//! Falta contar quadros. O caminho é ler os tempos que o MangoHud grava.
use crate::{system::fps::Shared, t};
use anyhow::{Result, bail};

pub struct Listener;

impl Listener {
    pub fn start(_meter: Shared) -> Result<Self> {
        bail!(t!("ainda não sei medir FPS no Linux"))
    }
}
