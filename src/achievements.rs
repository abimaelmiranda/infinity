//! Conquistas de um jogo, venham da Steam ou do RetroAchievements: a lista, os ícones e a ordem na tela.
use crate::{
    media,
    storage::{Storage, write_atomic},
};
use anyhow::Result;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

/// A lista muda pouco; as porcentagens, devagar.
pub const FRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const WORKERS: usize = 4;

/// O site que guarda as conquistas, com o número do jogo nele.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Board {
    Steam(u32),
    Retro(u32),
}

impl Board {
    pub fn folder(self, storage: &Storage) -> PathBuf {
        let name = match self {
            Board::Steam(id) => id.to_string(),
            Board::Retro(id) => format!("retro-{id}"),
        };
        storage.root.join("cache").join("achievements").join(name)
    }

    fn icon_url(self, file: &str) -> String {
        match self {
            Board::Steam(id) => {
                format!("https://cdn.cloudflare.steamstatic.com/steamcommunity/public/images/apps/{id}/{file}")
            }
            Board::Retro(_) => format!("https://media.retroachievements.org/Badge/{file}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Achievement {
    pub id: String,
    /// Na Steam, número da estatística × 256 + bit: é assim que ela guarda o desbloqueio.
    pub key: u32,
    pub title: String,
    pub about: String,
    pub icon: String,
    /// O jogo pede para não contar o que é antes da hora.
    pub secret: bool,
    /// Quantos jogadores já têm, de 0 a 100.
    pub percent: f32,
}

/// Quando cada conquista saiu, em segundos Unix. Zero quando a data não é conhecida.
pub type Unlocked = BTreeMap<String, u64>;

/// O que está no disco, se ainda é recente; senão, baixa de novo.
pub fn cached<T: Serialize + DeserializeOwned>(
    path: &Path,
    fresh: Duration,
    download: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let saved = || serde_json::from_slice(&fs::read(path).ok()?).ok();
    let age = fs::metadata(path).and_then(|data| data.modified()).ok().and_then(|at| at.elapsed().ok());
    if age.is_some_and(|age| age < fresh)
        && let Some(value) = saved()
    {
        return Ok(value);
    }
    match download() {
        Ok(value) => {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            write_atomic(path, &serde_json::to_vec(&value)?)?;
            Ok(value)
        }
        // Sem internet, o antigo serve.
        Err(error) => saved().ok_or(error),
    }
}

/// Entrega o ícone de cada conquista, baixando os que faltam.
pub fn icons(storage: &Storage, board: Board, list: &[Achievement], ready: impl Fn(&str, PathBuf) + Sync) {
    let dir = board.folder(storage);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(item) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(path) = icon(&dir, board, &item.icon) {
                        ready(&item.id, path);
                    }
                }
            });
        }
    });
}

fn icon(dir: &Path, board: Board, file: &str) -> Option<PathBuf> {
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let name = Path::new(file).file_stem()?.to_str()?;
    if name.is_empty() || !name.chars().all(safe) {
        return None;
    }
    let saved = ["jpg", "png"].map(|extension| dir.join(format!("{name}.{extension}")));
    saved.into_iter().find(|path| path.is_file()).or_else(|| media::save(dir, name, &board.icon_url(file)).ok())
}

/// Ordem da tela: o que saiu por último, depois o que falta, do mais comum ao mais raro.
pub fn sort(list: &mut [Achievement], unlocked: &Unlocked) {
    list.sort_by(|a, b| {
        let (at, bt) = (unlocked.get(&a.id), unlocked.get(&b.id));
        bt.cmp(&at).then(b.percent.total_cmp(&a.percent))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, percent: f32) -> Achievement {
        let text = String::new;
        Achievement { id: id.into(), key: 0, title: text(), about: text(), icon: text(), secret: false, percent }
    }

    #[test]
    fn recentes_primeiro_e_depois_as_comuns() {
        let mut list = vec![item("rara", 1.), item("velha", 50.), item("comum", 80.), item("nova", 2.)];
        sort(&mut list, &Unlocked::from([("velha".into(), 1), ("nova".into(), 9)]));
        assert_eq!(list.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["nova", "velha", "comum", "rara"]);
    }

    #[test]
    fn icone_com_nome_estranho_nao_vira_caminho() {
        assert!(icon(Path::new("."), Board::Steam(1), "..").is_none());
        assert!(icon(Path::new("."), Board::Steam(1), "a b.jpg").is_none());
    }
}
