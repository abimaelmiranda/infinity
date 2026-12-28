//! Busca as conquistas na Steam ou no RetroAchievements. Roda fora da thread da interface.
use crate::ui::plain;
use anyhow::Result;
use infinity::{
    achievements::{self, Achievement, Board, Unlocked},
    retro,
    steam::{self, store::Match},
    storage::Storage,
};

/// O que chegou para um jogo.
#[derive(Default)]
pub struct Found {
    /// Vazio quando nenhum jogo do site tem o mesmo nome.
    pub(super) board: Option<Board>,
    pub(super) list: Vec<Achievement>,
    pub(super) unlocked: Unlocked,
    /// A lista veio, mas o progresso não.
    pub(super) problem: Option<String>,
}

/// Um jogo do site das conquistas que pode ser este.
#[derive(Clone)]
pub struct Candidate {
    pub(super) board: Board,
    pub name: String,
}

/// Procura no RetroAchievements, para os jogos de um console, ou na Steam.
pub fn candidates(storage: &Storage, system: Option<&str>, term: &str) -> Result<Vec<Candidate>> {
    let Some(system) = system else {
        let found = steam::store::search(term)?;
        return Ok(found
            .into_iter()
            .map(|Match { appid, name }| Candidate { board: Board::Steam(appid), name })
            .collect());
    };
    let found = retro::search(&retro::titles(storage, system)?, term);
    Ok(found.into_iter().map(|title| Candidate { board: Board::Retro(title.id), name: title.name }).collect())
}

/// `marks` são as conquistas marcadas à mão; sem elas, o progresso vem da conta.
pub(super) fn load(storage: &Storage, board: Board, marks: Option<Unlocked>) -> Result<Found> {
    match board {
        Board::Steam(appid) => from_steam(storage, appid, marks),
        Board::Retro(id) => from_retro(storage, id),
    }
}

/// Um jogo emulado que ainda não foi identificado.
pub(super) fn load_by_name(storage: &Storage, system: &str, title: &str) -> Result<Found> {
    match retro::find(&retro::titles(storage, system)?, title) {
        Some(id) => from_retro(storage, id),
        None => Ok(Found::default()),
    }
}

fn from_steam(storage: &Storage, appid: u32, marks: Option<Unlocked>) -> Result<Found> {
    let mut list = steam::achievements::list(storage, appid)?;
    let progress = match marks {
        _ if list.is_empty() => Ok(Unlocked::new()),
        Some(marks) => Ok(marks),
        None => steam::achievements::unlocked(storage, appid, &list),
    };
    let (unlocked, problem) = match plain(progress) {
        Ok(unlocked) => (unlocked, None),
        Err(problem) => (Unlocked::new(), Some(problem)),
    };
    achievements::sort(&mut list, &unlocked);
    Ok(Found { board: Some(Board::Steam(appid)), list, unlocked, problem })
}

fn from_retro(storage: &Storage, id: u32) -> Result<Found> {
    let (mut list, unlocked) = retro::progress(storage, id)?;
    achievements::sort(&mut list, &unlocked);
    Ok(Found { board: Some(Board::Retro(id)), list, unlocked, problem: None })
}
