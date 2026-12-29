//! A pasta de cada download: o nome, e a marca que diz que ela é nossa e pode ser apagada.
use crate::t;
use anyhow::{Context, Result, bail};
use std::{fs, path::Path};

/// Marca as pastas que nós criamos, para nunca apagar uma que já existia.
pub(super) const MARKER: &str = ".infinity-download";

pub(super) fn folder_name(title: &str, app: &str) -> String {
    let clean: String = title.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*™®"#.contains(*c)).collect();
    // O Windows não aceita ponto ou espaço no fim.
    let clean = clean.trim().trim_end_matches(['.', ' ']);
    if clean.is_empty() { app.into() } else { clean.into() }
}

/// Cria e marca a pasta do jogo. Uma pasta com conteúdo que não é nosso é recusada.
pub(super) fn claim(folder: &Path) -> Result<()> {
    let marker = folder.join(MARKER);
    let occupied = fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some());
    if occupied && !marker.exists() {
        bail!(t!("a pasta {path} já existe e tem arquivos", path = folder.display()));
    }
    fs::create_dir_all(folder).with_context(|| t!("não foi possível criar {path}", path = folder.display()))?;
    fs::write(marker, "Download em andamento pelo Infinity.")?;
    Ok(())
}

/// Apaga um download cancelado, só se a pasta foi criada por nós.
pub(super) fn release(folder: &Path) {
    if folder.join(MARKER).is_file() {
        _ = fs::remove_dir_all(folder);
    }
}
