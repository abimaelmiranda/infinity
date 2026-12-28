//! Programas de Windows pelo Proton. Os do próprio Linux abrem direto.
use super::{open, proton, start, text};
use crate::t;
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn run(id: &str, program: &Path, args: &str, data: &Path) -> Result<Option<u32>> {
    let folder = program.parent();
    let windows =
        program.extension().is_some_and(|kind| ["exe", "bat"].iter().any(|known| kind.eq_ignore_ascii_case(known)));
    if !windows {
        return open(program.as_os_str(), args, folder);
    }
    let mut command = Command::new(proton::launcher(data)?);
    command.arg(program).args(text::split_args(args).context(t!("falta fechar uma aspa nos parâmetros"))?);
    if let Some(folder) = folder {
        command.current_dir(folder).env("STEAM_COMPAT_INSTALL_PATH", folder);
    }
    proton::prepare(&mut command, id, data)?;
    start(&mut command).map(Some)
}

pub fn wrap_legendary(command: &mut Command, id: &str, data: &Path) -> Result<()> {
    let launcher = proton::launcher(data)?;
    // O Legendary separa este texto como um terminal faria.
    let quoted = format!("'{}'", launcher.display().to_string().replace('\'', r#"'"'"'"#));
    command.args(["--no-wine", "--wrapper", &quoted]).env("STORE", "egs");
    proton::prepare(command, id, data)
}

/// Dentro do Windows de mentira do jogo.
pub fn folders(id: &str, data: &Path) -> Vec<(&'static str, PathBuf)> {
    let drive = proton::prefix(id, data).join("drive_c");
    let home = drive.join("users/steamuser");
    vec![
        ("winAppData", home.join("AppData/Roaming")),
        ("winLocalAppData", home.join("AppData/Local")),
        ("winLocalAppDataLow", home.join("AppData/LocalLow")),
        ("winDocuments", home.join("Documents")),
        ("winPublic", drive.join("users/Public")),
        ("winProgramData", drive.join("ProgramData")),
        ("home", home),
    ]
}
