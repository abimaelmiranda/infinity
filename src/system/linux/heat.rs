//! O próprio Linux informa a temperatura do processador: não há ajudante nem driver para instalar.
use crate::{
    system::heat::{Driver, Finish},
    t,
};
use anyhow::{Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub const NEEDS_HELPER: bool = false;
pub const DRIVER: Driver = Driver { url: "", sha256: "" };
const EVERY: Duration = Duration::from_secs(1);

/// O sensor do processador: AMD e Intel, nesta ordem.
fn sensor() -> Option<PathBuf> {
    let chips = fs::read_dir("/sys/class/hwmon").ok()?.flatten().map(|chip| chip.path());
    let known = |chip: &PathBuf| {
        let name = fs::read_to_string(chip.join("name")).unwrap_or_default();
        ["k10temp", "zenpower", "coretemp"].contains(&name.trim())
    };
    chips.filter(known).map(|chip| chip.join("temp1_input")).find(|sensor| sensor.is_file())
}

pub fn is_supported() -> bool {
    sensor().is_some()
}

pub fn is_installed() -> bool {
    is_supported()
}

pub fn has_driver() -> bool {
    false
}

pub fn install(_driver: Option<&Path>) -> Result<Finish> {
    Ok(Finish::Ready)
}

pub fn remove(_driver: bool) -> Result<Finish> {
    bail!(t!("no Linux não há nada para remover"))
}

pub fn follow(mut send: impl FnMut(u32) -> bool) {
    let Some(sensor) = sensor() else { return };
    // Vem em milésimos de grau.
    while let Some(value) = fs::read_to_string(&sensor).ok().and_then(|text| text.trim().parse::<u32>().ok()) {
        if !send((value + 500) / 1000) {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

pub fn helper() -> i32 {
    eprintln!("no Linux o ajudante não é necessário");
    1
}
