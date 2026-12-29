//! O Proton pelo UMU, que o usa fora da Steam: <https://github.com/Open-Wine-Components/umu-launcher>.
//! A escolha do Proton e as variáveis seguem o Hatband.
use super::{find_program, launchers, text};
use crate::{steam::local, t};
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// O `umu-run` da pasta de dados ou o instalado no sistema.
pub fn launcher(data: &Path) -> Result<PathBuf> {
    let ours = data.join("tools/umu/umu-run");
    let found = ours.is_file().then_some(ours).or_else(|| find_program("umu-run"));
    found.context(t!("para abrir jogos de Windows, instale o umu-launcher pela loja de programas do seu Linux"))
}

/// Cada jogo tem o próprio Windows de mentira: o que um instala não quebra o outro.
pub fn prefix(id: &str, data: &Path) -> PathBuf {
    let name: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    data.join("prefixes").join(name)
}

pub fn prepare(command: &mut Command, id: &str, data: &Path) -> Result<()> {
    let prefix = prefix(id, data);
    fs::create_dir_all(&prefix).with_context(|| t!("não foi possível criar {path}", path = prefix.display()))?;
    command
        .env("WINEPREFIX", prefix)
        .env("GAMEID", "umu-default")
        // Continua aberto enquanto o jogo estiver.
        .env("PROTON_VERB", "waitforexitandrun");
    // Sem um Proton aqui, o UMU baixa o dele.
    if std::env::var_os("PROTONPATH").is_none()
        && let Some(proton) = newest(data)
    {
        command.env("PROTONPATH", proton);
    }
    Ok(())
}

fn newest(data: &Path) -> Option<PathBuf> {
    let mut folders = vec![data.join("tools/proton")];
    if let Some(root) = launchers::steam().filter(|root| root.is_dir()) {
        folders.push(root.join("compatibilitytools.d"));
        folders.extend(local::libraries(&root).into_iter().map(|(_, library)| library.join("steamapps/common")));
    }
    let tools = folders.iter().filter_map(|folder| fs::read_dir(folder).ok()).flatten().flatten();
    let tools = tools.map(|entry| entry.path()).filter(|tool| tool.join("proton").is_file());
    tools.max_by_key(|tool| text::proton_rank(&tool.file_name().unwrap_or_default().to_string_lossy()))
}
