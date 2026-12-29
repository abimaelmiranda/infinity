//! Início automático pela pasta `autostart`, que todo ambiente gráfico respeita.
use super::text;
use crate::t;
use anyhow::{Context, Result};
use std::{fs, io::ErrorKind, path::Path};

fn file() -> Option<std::path::PathBuf> {
    Some(dirs::config_dir()?.join("autostart/infinity.desktop"))
}

fn entry(exe: &Path, flag: &str) -> String {
    let exe = text::desktop_quoted(&exe.to_string_lossy());
    format!("[Desktop Entry]\nType=Application\nName=Infinity\nExec={exe} {flag}\nTerminal=false\n")
}

/// Um ambiente que desliga a entrada acrescenta uma linha, e aí ela não é mais a nossa.
pub fn enabled(exe: &Path, flag: &str) -> bool {
    file().and_then(|file| fs::read_to_string(file).ok()).is_some_and(|saved| saved == entry(exe, flag))
}

pub fn set(exe: &Path, flag: &str, on: bool) -> Result<()> {
    let file = file().context(t!("a pasta de configurações não foi encontrada"))?;
    if on {
        fs::create_dir_all(file.parent().context(t!("pasta de configurações inválida"))?)?;
        return Ok(fs::write(file, entry(exe, flag))?);
    }
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
