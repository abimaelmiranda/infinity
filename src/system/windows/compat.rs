//! Nada a adaptar: os jogos já são daqui.
use super::open;
use anyhow::Result;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn run(_id: &str, program: &Path, args: &str, _data: &Path) -> Result<Option<u32>> {
    open(program.as_os_str(), args, program.parent())
}

pub fn wrap_legendary(_command: &mut Command, _id: &str, _data: &Path) -> Result<()> {
    Ok(())
}

pub fn folders(_id: &str, _data: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = dirs::home_dir();
    let low = home.as_ref().map(|home| home.join("AppData").join("LocalLow"));
    let folders = [
        ("home", home),
        ("winAppData", dirs::data_dir()),
        ("winLocalAppData", dirs::data_local_dir()),
        ("winLocalAppDataLow", low),
        // Pode estar no OneDrive ou em outro disco.
        ("winDocuments", dirs::document_dir()),
        ("winPublic", dirs::public_dir()),
        ("winProgramData", std::env::var_os("ProgramData").map(PathBuf::from)),
    ];
    folders.into_iter().filter_map(|(name, folder)| Some((name, folder?))).collect()
}
