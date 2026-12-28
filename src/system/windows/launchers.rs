//! Steam e Epic pelo registro.
use super::{
    open,
    registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, registry_number, registry_string},
};
use crate::system;
use anyhow::Result;
use std::path::{Path, PathBuf};

const STEAM: &str = r"Software\Valve\Steam";

pub fn steam() -> Option<PathBuf> {
    registry_string(HKEY_CURRENT_USER, STEAM, "SteamPath")
        .or_else(|| registry_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))
        // `components` normaliza as barras "/" que a Steam grava no registro.
        .map(|path| Path::new(&path).components().collect())
}

fn program(root: &Path) -> PathBuf {
    root.join("steam.exe")
}

pub fn is_steam_open(root: &Path) -> bool {
    system::process::is_running(&program(root))
}

pub fn is_steam_playing() -> bool {
    registry_number(HKEY_CURRENT_USER, STEAM, "RunningAppID").unwrap_or(0) != 0
}

pub fn run_steam(root: &Path, args: &str) -> Result<()> {
    open(program(root).as_os_str(), args, None).map(drop)
}

pub fn epic_data() -> Option<PathBuf> {
    let saved =
        registry_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Epic Games\EpicGamesLauncher", "AppDataPath");
    Some(saved.map(PathBuf::from).unwrap_or_else(|| {
        let data = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
        PathBuf::from(data).join(r"Epic\EpicGamesLauncher\Data")
    }))
}
