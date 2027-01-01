//! Gerenciador de arquivos HTTP e BitTorrent. A interface usa um trabalhador próprio, sem bloquear o GPUI.
mod engine;
mod installer;
mod worker;

use crate::{storage::Storage, t};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Link(String),
    Torrent(PathBuf),
}

impl Input {
    pub fn link(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty()
            && !text.chars().any(char::is_whitespace)
            && (text.starts_with("https://") || text.starts_with("http://") || text.starts_with("magnet:?")))
        .then(|| Self::Link(text.into()))
    }
    /// Exibe somente o nome do arquivo, sem a consulta ou credenciais do endereço.
    pub fn name(&self) -> String {
        match self {
            Self::Torrent(path) => {
                path.file_name().and_then(|name| name.to_str()).unwrap_or(t!("Arquivo torrent")).into()
            }
            Self::Link(link) if link.starts_with("magnet:?") => link
                .strip_prefix("magnet:?")
                .into_iter()
                .flat_map(|params| params.split('&'))
                .find_map(|param| param.strip_prefix("dn="))
                .map(decode_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| t!("Torrent magnet").into()),
            Self::Link(link) => link
                .split_once("://")
                .and_then(|(_, rest)| rest.split_once('/'))
                .map(|(_, path)| path.split(['?', '#']).next().unwrap_or_default())
                .and_then(|path| path.rsplit('/').find(|name| !name.is_empty()))
                .map(decode_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| t!("Arquivo HTTP").into()),
        }
    }

    pub fn torrent(&self) -> bool {
        match self {
            Self::Torrent(_) => true,
            Self::Link(link) => link.starts_with("magnet:?"),
        }
    }
}

fn decode_name(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        if first == b'%'
            && let Some(pair) = tail.get(..2)
            && let Ok(hex) = std::str::from_utf8(pair)
            && let Ok(value) = u8::from_str_radix(hex, 16)
        {
            bytes.push(value);
            rest = &tail[2..];
        } else {
            bytes.push(first);
            rest = tail;
        }
    }
    String::from_utf8_lossy(&bytes).chars().filter(|c| !c.is_control()).take(200).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Waiting,
    Active,
    Seeding,
    Paused,
    Complete,
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => t!("Na fila"),
            Self::Active => t!("Baixando"),
            Self::Seeding => t!("Semeando"),
            Self::Paused => t!("Pausado"),
            Self::Complete => t!("Concluído"),
            Self::Error => t!("Falhou"),
        }
    }
    pub fn terminal(self) -> bool {
        matches!(self, Self::Complete | Self::Error)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub gid: String,
    pub name: String,
    pub status: Status,
    pub total: u64,
    pub done: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub peers: u64,
    pub seeders: u64,
    pub torrent: bool,
    pub folder: PathBuf,
    pub error_code: String,
    pub followed_by: Vec<String>,
}

impl Item {
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            if self.status == Status::Complete { 1. } else { 0. }
        } else {
            (self.done as f64 / self.total as f64).clamp(0., 1.) as f32
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub concurrent: u8,
    /// Limite global em MiB/s, zero = ilimitado.
    pub download_limit: u32,
    pub upload_limit: u32,
    /// Permite concluir até a proporção de envio 1:1.
    pub seed: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self { concurrent: 3, download_limit: 0, upload_limit: 0, seed: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub ready: bool,
    pub installing: bool,
    pub available: bool,
    pub problem: Option<String>,
    pub items: Vec<Item>,
    pub policy: Policy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pause,
    Resume,
    Retry,
    Remove,
    PauseAll,
    ResumeAll,
}

pub enum Request {
    Install,
    Refresh,
    Add(Input, PathBuf),
    Act(Action, String),
    Policy(Policy),
}

pub const INSTALLABLE: bool = installer::INSTALLABLE;
pub const INSTALL_SIZE: u64 = installer::SIZE;

/// Há fila a continuar, mesmo quando a tela não é aberta nesta sessão.
pub fn has_session(storage: &Storage) -> bool {
    directory(storage).join("session.txt").metadata().is_ok_and(|file| file.len() > 0)
}
fn directory(storage: &Storage) -> PathBuf {
    storage.root.join("downloads")
}
pub fn default_destination(storage: &Storage) -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| storage.root.join("arquivos-baixados"))
}

pub fn start(storage: Storage, notify: impl Fn(Snapshot) + Send + 'static) -> Sender<Request> {
    worker::spawn(storage, notify)
}

fn valid_folder(dir: &Path) -> bool {
    dir.is_absolute() && dir.is_dir()
}

#[cfg(test)]
mod integration;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_aceitam_apenas_http_e_magnet() {
        assert!(Input::link("https://example.com/arquivo.zip").is_some());
        assert!(Input::link("magnet:?xt=urn:btih:123").unwrap().torrent());
        assert!(Input::link("file:///C:/a").is_none());
        assert_eq!(
            Input::link("https://example.com/Meu%20Arquivo.zip?token=secreto").unwrap().name(),
            "Meu Arquivo.zip"
        );
        assert_eq!(Input::link("magnet:?xt=urn:btih:123&dn=Nome%20Torrent").unwrap().name(), "Nome Torrent");
        assert!(Input::link("https://a\nhttps://b").is_none());
    }
}
