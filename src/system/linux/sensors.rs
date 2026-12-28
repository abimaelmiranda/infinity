//! Uso do processador e da memória.
use super::text;
use crate::system::sensors::Memory;
use std::fs;

pub fn cpu_times() -> Option<(u64, u64)> {
    text::cpu_times(&fs::read_to_string("/proc/stat").ok()?)
}

pub fn memory() -> Option<Memory> {
    let (total, available) = text::memory(&fs::read_to_string("/proc/meminfo").ok()?)?;
    Some(Memory { used: total.saturating_sub(available), total })
}
