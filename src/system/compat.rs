//! Programas feitos para Windows. No Windows é só abrir; no Linux quem os roda é o Proton, pelo UMU.
use super::os;
use crate::{model::ExecutionProfile, t};
use anyhow::Result;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// De qual sistema são os caminhos onde os jogos salvam. Pelo Proton, continuam sendo os do Windows.
pub const SAVES_AS: &str = "windows";

/// As pastas da pessoa como este jogo as vê, com o nome que a lista do Ludusavi dá a cada uma.
pub fn folders(id: &str, data: &Path) -> Vec<(&'static str, PathBuf)> {
    os::compat::folders(id, data)
}

/// Abre o programa de um jogo e devolve o processo. `data` é a pasta de dados do app, onde cada jogo pode precisar de
/// um lugar só dele, achado pelo `id`.
pub fn run(id: &str, program: &Path, args: &str, data: &Path) -> Result<Option<u32>> {
    run_profile(id, program, args, data, &ExecutionProfile::default())
}

/// Abre diretamente com as escolhas pessoais de execução.
pub fn run_profile(
    id: &str,
    program: &Path,
    args: &str,
    data: &Path,
    profile: &ExecutionProfile,
) -> Result<Option<u32>> {
    if let Some(dir) = &profile.working_dir
        && !dir.is_dir()
    {
        anyhow::bail!(t!("A pasta de trabalho não foi encontrada: {path}", path = dir.display()));
    }
    os::compat::run_profile(id, program, args, data, profile)
}

/// Prepara o comando do Legendary que vai abrir um jogo.
pub fn wrap_legendary(command: &mut Command, id: &str, data: &Path) -> Result<()> {
    os::compat::wrap_legendary(command, id, data)
}
