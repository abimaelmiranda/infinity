//! Volume pelo PipeWire, o som padrão dos Linux atuais.
use super::{answer, text};
use anyhow::Result;

const OUTPUT: &str = "@DEFAULT_AUDIO_SINK@";

pub fn get() -> Option<u8> {
    text::volume(&answer("wpctl", &["get-volume", OUTPUT]).ok()?)
}

pub fn set(level: u8) -> Result<()> {
    answer("wpctl", &["set-volume", OUTPUT, &format!("{level}%")]).map(drop)
}
