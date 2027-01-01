//! Binário oficial do aria2, instalado só após aceite no app. O pacote fixado foi obtido do GitHub oficial.
use crate::{
    download::Download,
    package::{Installed, Package, Place},
    storage::Storage,
    t,
};
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

const VERSION: &str = "1.37.0";
const FILE: &str = "aria2-1.37.0-win-64bit-build1.zip";
// SHA-256 calculado a partir do artefato oficial, que não publica um digest no release.
const SHA256: &str = "67d015301eef0b612191212d564c5bb0a14b5b9c4796b76454276a4d28d9b288";
pub const SIZE: u64 = 2_475_379;
pub const INSTALLABLE: bool = cfg!(all(windows, target_arch = "x86_64"));

fn folder(storage: &Storage) -> PathBuf {
    storage.root.join("tools/aria2")
}

pub fn find(storage: &Storage) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("INFINITY_ARIA2").map(PathBuf::from).filter(|path| path.is_file()) {
        return Some(path);
    }
    let dir = folder(storage);
    if let Some(installed) = Installed::read(&dir) {
        return Some(dir.join(installed.program));
    }
    let executable = if cfg!(windows) { "aria2c.exe" } else { "aria2c" };
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(executable))
        .find(|path| path.is_file())
}

pub fn install(storage: &Storage, notify: &mut dyn FnMut(Download)) -> Result<PathBuf> {
    if let Some(path) = find(storage) {
        return Ok(path);
    }
    if !INSTALLABLE {
        anyhow::bail!(t!("Instale o aria2 pela loja de programas do sistema."));
    }
    let dir = folder(storage);
    let package = Package {
        version: VERSION.into(),
        file: FILE.into(),
        url: format!("https://github.com/aria2/aria2/releases/download/release-{VERSION}/{FILE}"),
        sha256: Some(SHA256.into()),
    };
    let locate = |root: &Path| root.join("aria2c.exe").is_file().then(|| PathBuf::from("aria2c.exe"));
    let installed = package
        .unpack_into(&Place { name: "aria2", dir: &dir, locate: &locate, keep: &[] }, &AtomicBool::new(false), notify)?
        .context(t!("A instalação do motor foi interrompida"))?;
    installed.save(&dir)?;
    Ok(dir.join(installed.program))
}
