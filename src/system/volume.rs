//! Volume geral do PC.
use super::os;
use anyhow::Result;

/// De 0 a 100. `None` sem saída de som.
pub fn get() -> Option<u8> {
    os::volume::get()
}

pub fn set(level: u8) -> Result<()> {
    os::volume::set(level.min(100))
}
