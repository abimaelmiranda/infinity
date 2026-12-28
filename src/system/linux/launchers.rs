//! A Steam do sistema ou em Flatpak. A Epic não tem launcher para Linux.
use super::{start, text};
use crate::{system::process, t};
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const FLATPAK: &str = ".var/app/com.valvesoftware.Steam";

pub fn steam() -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let folders = [".local/share/Steam", ".steam/steam", ".steam/debian-installation"].map(|folder| home.join(folder));
    let flatpak = home.join(FLATPAK).join(".local/share/Steam");
    // Uma pasta que sobrou de outra instalação não tem os jogos.
    folders.into_iter().chain([flatpak]).find(|root| root.join("steamapps").is_dir())
}

pub fn is_steam_open(root: &Path) -> bool {
    ["ubuntu12_32/steam", "linux64/steam", "ubuntu12_64/steam"]
        .iter()
        .map(|program| root.join(program))
        .any(|program| program.is_file() && process::is_running(&program))
}

/// A Steam abre cada jogo dentro de um processo com esta marca.
pub fn is_steam_playing() -> bool {
    process::list().iter().any(|process| {
        let command = fs::read(format!("/proc/{}/cmdline", process.pid)).unwrap_or_default();
        command.split(|byte| *byte == 0).any(|part| part == b"SteamLaunch")
    })
}

pub fn run_steam(root: &Path, args: &str) -> Result<()> {
    let mut command = if root.components().any(|part| part.as_os_str() == "com.valvesoftware.Steam") {
        let mut command = Command::new("flatpak");
        command.args(["run", "com.valvesoftware.Steam"]);
        command
    } else {
        Command::new("steam")
    };
    command.args(text::split_args(args).unwrap_or_default());
    start(&mut command).context(t!("a Steam não abriu")).map(drop)
}

pub fn epic_data() -> Option<PathBuf> {
    None
}
