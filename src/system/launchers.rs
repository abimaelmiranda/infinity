//! Onde estão a Steam e o Epic Games Launcher neste PC, e como falar com o programa da Steam.
//!
//! No Linux a Steam pode ser um Flatpak: por isso quem chama não monta o caminho do programa, só pede.
use super::os;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Pasta da Steam. `None` quando ela não está instalada.
pub fn steam() -> Option<PathBuf> {
    os::launchers::steam().filter(|root| root.is_dir())
}

pub fn is_steam_open(root: &Path) -> bool {
    os::launchers::is_steam_open(root)
}

/// Há um jogo aberto pela Steam agora.
pub fn is_steam_playing() -> bool {
    os::launchers::is_steam_playing()
}

/// Chama o programa da Steam com esses argumentos, sem esperar.
pub fn run_steam(root: &Path, args: &str) -> Result<()> {
    os::launchers::run_steam(root, args)
}

/// Pasta de dados do Epic Games Launcher. Pode não existir.
pub fn epic_data() -> Option<PathBuf> {
    os::launchers::epic_data()
}
