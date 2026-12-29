//! Cópias dos saves, para jogos de fora da Steam: ela já guarda os dela na nuvem.
//!
//! Onde cada jogo salva vem da lista do Ludusavi ou de uma pasta que a pessoa escolheu. Cada cópia é um `.zip` em
//! `saves/<jogo>`, e nenhuma é feita se nada mudou desde a última.
mod archive;
mod list;
mod locate;

use crate::{
    model::{Game, Source, now},
    storage::Storage,
    t,
};
use anyhow::{Context, Result};
use locate::{Found, Roots};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// Cópias que ficam de cada jogo.
const KEEP: usize = 10;
/// Espaço que elas podem ocupar; as duas mais novas ficam sempre.
const ROOM: u64 = 2 << 30;

/// Uma por vez: fechar um jogo e pedir uma cópia ao mesmo tempo gravaria duas vezes.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    /// Quando foi feita, em segundos Unix.
    pub at: u64,
    pub size: u64,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Saved,
    /// A última cópia é igual ao que está no disco.
    Same,
    /// O jogo é conhecido, mas ainda não salvou nada.
    Empty,
    /// Ninguém sabe onde ele salva: a pessoa pode escolher a pasta.
    Unknown,
}

/// Os emulados guardam os saves na pasta do emulador, que não está na lista.
pub fn covers(game: &Game) -> bool {
    game.source != Source::Steam && !game.is_rom()
}

/// Se esta pasta pode ser só do save. Uma maior traria, e apagaria ao voltar, o que não é dele.
pub fn acceptable(storage: &Storage, game: &Game, folder: &Path) -> bool {
    !Roots::of(storage, game).is_broad(folder)
}

fn folder(storage: &Storage, id: &str) -> PathBuf {
    let safe = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' });
    storage.root.join("saves").join(safe.collect::<String>())
}

fn file(folder: &Path, at: u64) -> PathBuf {
    folder.join(format!("{at}.zip"))
}

/// Da mais nova para a mais antiga.
pub fn backups(storage: &Storage, id: &str) -> Vec<Backup> {
    let files = fs::read_dir(folder(storage, id)).into_iter().flatten().flatten();
    let mut list: Vec<Backup> = files
        .filter_map(|entry| {
            let at = entry.file_name().to_str()?.strip_suffix(".zip")?.parse().ok()?;
            Some(Backup { at, size: entry.metadata().ok()?.len() })
        })
        .collect();
    list.sort_by_key(|backup| std::cmp::Reverse(backup.at));
    list
}

/// Guarda uma cópia. A primeira vez baixa a lista, de uns 2 MB: rode em uma thread própria.
pub fn back_up(storage: &Storage, game: &Game) -> Result<Outcome> {
    let _turn = turn();
    match patterns(storage, game)? {
        Some(patterns) => store(storage, game, &patterns),
        None => Ok(Outcome::Unknown),
    }
}

/// O que procurar no disco. `None` quando ninguém sabe.
fn patterns(storage: &Storage, game: &Game) -> Result<Option<Vec<String>>> {
    if game.save_dir.is_some() {
        return Ok(Some(vec![locate::CHOSEN.into()]));
    }
    Ok(list::patterns(&list::load(storage)?, game))
}

fn store(storage: &Storage, game: &Game, patterns: &[String]) -> Result<Outcome> {
    keep(storage, game, Roots::of(storage, game).find(patterns)?)
}

fn keep(storage: &Storage, game: &Game, files: Vec<Found>) -> Result<Outcome> {
    if files.is_empty() {
        return Ok(Outcome::Empty);
    }
    let print = archive::fingerprint(&files)?;
    let folder = folder(storage, &game.id);
    let known = backups(storage, &game.id);
    let last = known.first();
    if last.is_some_and(|last| archive::print_of(&file(&folder, last.at)).is_ok_and(|saved| saved == print)) {
        return Ok(Outcome::Same);
    }
    fs::create_dir_all(&folder)?;
    // Nunca por cima de outra, mesmo com o relógio do PC atrasado.
    let at = last.map_or(0, |last| last.at + 1).max(now());
    archive::write(&file(&folder, at), &files, print).context(t!("não foi possível guardar a cópia do save"))?;
    let mut room = ROOM;
    for (index, copy) in backups(storage, &game.id).iter().enumerate() {
        room = room.saturating_sub(copy.size);
        if index >= KEEP || (index >= 2 && room == 0) {
            _ = fs::remove_file(file(&folder, copy.at));
        }
    }
    Ok(Outcome::Saved)
}

/// Volta para uma cópia, guardando antes o que está no disco. O jogo precisa estar fechado.
pub fn restore(storage: &Storage, game: &Game, at: u64) -> Result<()> {
    let _turn = turn();
    let folder = folder(storage, &game.id);
    // Aberta inteira antes de mexer em qualquer save: uma cópia estragada para aqui.
    let work = work_folder(&folder)?;
    let result = archive::extract(&file(&folder, at), &work).and_then(|files| put_back(storage, game, files));
    _ = fs::remove_dir_all(&work);
    result
}

fn work_folder(folder: &Path) -> Result<PathBuf> {
    let work = folder.join(".restaurando");
    // Sobra de uma tentativa interrompida.
    _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;
    Ok(work)
}

fn put_back(storage: &Storage, game: &Game, files: Vec<archive::Extracted>) -> Result<()> {
    let roots = Roots::of(storage, game);
    let targets = files.iter().map(|file| roots.path(&file.name)).collect::<Option<Vec<_>>>();
    let targets = targets.context(t!("a pasta deste save não foi encontrada: escolha-a de novo"))?;
    let patterns = patterns(storage, game)?.unwrap_or_default();
    let current = roots.find(&patterns)?;
    let mut safe: Vec<Found> = targets
        .iter()
        .filter(|target| target.is_file() && !current.iter().any(|found| found.path == **target))
        .filter_map(|target| roots.found(target.clone()))
        .collect();
    let extra: Vec<PathBuf> =
        current.iter().map(|found| found.path.clone()).filter(|path| !targets.contains(path)).collect();
    safe.extend(current);
    safe.sort_by(|a, b| a.path.cmp(&b.path));
    keep(storage, game, safe).context(t!("nada foi alterado, porque não foi possível guardar o save atual"))?;
    // Um save feito depois da cópia não pode se misturar com ela; ele acabou de ser guardado.
    for path in extra {
        fs::remove_file(&path).with_context(|| t!("não foi possível substituir {path}", path = path.display()))?;
    }
    for (file, target) in files.iter().zip(&targets) {
        let problem = || t!("não foi possível substituir {path}", path = target.display());
        fs::create_dir_all(target.parent().with_context(problem)?)?;
        fs::copy(&file.path, target).with_context(problem)?;
        // Alguns jogos usam a data para saber qual save é o mais novo.
        fs::File::options().write(true).open(target)?.set_modified(file.modified)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Launch;

    fn setup(dir: &Path) -> (Storage, Game, PathBuf) {
        let saves = dir.join("Meus saves");
        fs::create_dir_all(saves.join("perfil")).unwrap();
        let launch = Launch::Exe { path: dir.join("jogo.exe"), args: String::new() };
        let mut game = Game::new("manual:7".into(), Source::Manual, "Jogo".into(), launch);
        game.save_dir = Some(saves.clone());
        (Storage::at(dir.join("dados")).unwrap(), game, saves)
    }

    #[test]
    fn guarda_so_o_que_mudou_e_volta_exatamente_ao_que_era() {
        let dir = tempfile::tempdir().unwrap();
        let (storage, game, saves) = setup(dir.path());
        assert_eq!(back_up(&storage, &game).unwrap(), Outcome::Empty);
        fs::write(saves.join("perfil/a.sav"), "fase 1").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(9999);
        fs::File::options().write(true).open(saves.join("perfil/a.sav")).unwrap().set_modified(old).unwrap();
        assert_eq!(back_up(&storage, &game).unwrap(), Outcome::Saved);
        assert_eq!(back_up(&storage, &game).unwrap(), Outcome::Same);
        let first = backups(&storage, &game.id)[0].at;

        fs::write(saves.join("perfil/a.sav"), "fase 9, estragada").unwrap();
        fs::write(saves.join("novo.sav"), "outro").unwrap();
        restore(&storage, &game, first).unwrap();
        assert_eq!(fs::read_to_string(saves.join("perfil/a.sav")).unwrap(), "fase 1");
        let date = fs::metadata(saves.join("perfil/a.sav")).unwrap().modified().unwrap();
        assert!(date.duration_since(old).unwrap_or_default().as_secs() < 2, "a data do save também volta");
        assert!(!saves.join("novo.sav").exists());

        // O que estava antes de voltar foi guardado, e dá para desfazer.
        let undo = backups(&storage, &game.id)[0].at;
        assert!(undo > first);
        restore(&storage, &game, undo).unwrap();
        assert_eq!(fs::read_to_string(saves.join("novo.sav")).unwrap(), "outro");
        assert_eq!(fs::read_to_string(saves.join("perfil/a.sav")).unwrap(), "fase 9, estragada");
    }

    #[test]
    fn copia_estragada_nao_mexe_no_save() {
        let dir = tempfile::tempdir().unwrap();
        let (storage, game, saves) = setup(dir.path());
        fs::write(saves.join("a.sav"), "atual").unwrap();
        let folder = folder(&storage, &game.id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(file(&folder, 5), "não é um zip").unwrap();
        assert!(restore(&storage, &game, 5).is_err() && restore(&storage, &game, 6).is_err());
        assert_eq!(fs::read_to_string(saves.join("a.sav")).unwrap(), "atual");
    }

    #[test]
    fn as_mais_antigas_saem() {
        let dir = tempfile::tempdir().unwrap();
        let (storage, game, saves) = setup(dir.path());
        for turn in 0..KEEP + 3 {
            fs::write(saves.join("a.sav"), format!("fase {turn}")).unwrap();
            assert_eq!(back_up(&storage, &game).unwrap(), Outcome::Saved);
        }
        let list = backups(&storage, &game.id);
        assert!(list.len() == KEEP && list.is_sorted_by(|a, b| a.at > b.at));
    }
}
