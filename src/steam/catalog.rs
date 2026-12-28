//! Monta os jogos da Steam com o que está no disco, na conta e na loja.
use super::{local, online, store};
use crate::{model::Game, storage::Storage, store::Catalog};
use anyhow::Result;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

/// O que o disco e a conta dizem de um jogo.
#[derive(Default)]
struct Record {
    name: Option<String>,
    minutes: u64,
    last: u64,
    /// Pasta, quando está instalado.
    dir: Option<PathBuf>,
}

pub(super) fn collect(storage: &Storage, known: &[Game]) -> Catalog {
    let root = local::root();
    let mut warning = None;
    let mut fail = |error: anyhow::Error| warning = Some(format!("Steam: {error:#}"));

    let owned = online::owned(storage).unwrap_or_else(|error| {
        fail(error);
        None
    });
    let records = records(root.as_deref(), owned.unwrap_or_default());

    let known: HashMap<&str, &Game> = known.iter().map(|game| (game.id.as_str(), game)).collect();
    let known = |appid: u32| known.get(super::id(appid).as_str()).copied();
    // Só pergunta à loja sobre o que ainda não tem detalhes.
    let is_new = |appid: &u32| known(*appid).is_none_or(|game| game.art.cover_urls.is_empty());
    let unknown: Vec<u32> = records.keys().copied().filter(is_new).collect();
    let items = store::items(&unknown).unwrap_or_else(|error| {
        fail(error);
        Vec::new()
    });
    let mut items: HashMap<u32, store::Item> = items.into_iter().map(|item| (item.appid, item)).collect();

    let mut games = Vec::new();
    for (appid, record) in records {
        let Some(mut game) = build(appid, record, items.remove(&appid), known(appid)) else { continue };
        if let Some(root) = &root {
            let cached = local::cached_art(root, appid);
            game.art.cover = cached.cover;
            game.art.hero = cached.hero;
            game.art.logo = cached.logo;
        }
        games.push(game);
    }
    Catalog { games, warning }
}

/// Um registro por jogo. O tempo que vale é o maior entre o deste PC e o da conta.
fn records(root: Option<&Path>, owned: Vec<online::Owned>) -> BTreeMap<u32, Record> {
    let mut records: BTreeMap<u32, Record> = BTreeMap::new();
    for (appid, played) in root.map(local::played).unwrap_or_default() {
        let record = records.entry(appid).or_default();
        (record.minutes, record.last) = (played.minutes, played.last);
    }
    for game in owned {
        let record = records.entry(game.appid).or_default();
        record.minutes = record.minutes.max(game.minutes);
        record.last = record.last.max(game.last);
        record.name = Some(game.name);
    }
    for game in root.map(local::installed).unwrap_or_default() {
        let record = records.entry(game.appid).or_default();
        record.name = Some(game.name);
        record.dir = Some(game.dir);
    }
    records
}

fn build(appid: u32, record: Record, item: Option<store::Item>, known: Option<&Game>) -> Option<Game> {
    // Servidores de teste, trailers e ferramentas entram no histórico, mas não são jogos.
    if record.dir.is_none() && item.as_ref().is_some_and(|item| !item.is_game) {
        return None;
    }
    let title = record
        .name
        .or_else(|| item.as_ref().map(|item| item.name.clone()))
        .or_else(|| known.map(|game| game.title.clone()))
        .filter(|title| !title.is_empty())?;
    let mut game = super::game(appid, title);
    game.installed = record.dir.is_some();
    game.install_dir = record.dir;
    game.playtime_secs = record.minutes * 60;
    game.last_played = record.last;
    if let Some(item) = item {
        game.description = item.description;
        game.developer = item.developer;
        game.art = item.art;
    }
    Some(game)
}

/// Usa a arte e a descrição de um jogo da Steam em um jogo adicionado à mão.
pub fn borrow_details(game: &mut Game, appid: u32) -> Result<()> {
    if let Some(item) = store::items(&[appid])?.pop() {
        game.description = item.description;
        game.developer = item.developer;
        game.art = item.art;
        game.steam_appid = Some(appid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Art;

    fn item(name: &str, is_game: bool) -> store::Item {
        let text = |text: &str| text.to_string();
        store::Item {
            appid: 1,
            name: text(name),
            is_game,
            is_free: false,
            price: None,
            adult: false,
            description: text("Sobre"),
            developer: text("Estúdio"),
            art: Art::default(),
        }
    }

    #[test]
    fn ferramenta_so_entra_se_estiver_instalada() {
        assert!(build(1, Record::default(), Some(item("Servidor", false)), None).is_none());
        let installed = Record { dir: Some("C:/Servidor".into()), ..Record::default() };
        assert!(build(1, installed, Some(item("Servidor", false)), None).is_some_and(|game| game.installed));
    }

    #[test]
    fn titulo_vem_da_conta_depois_da_loja_depois_do_que_ja_se_sabia() {
        let named = Record { name: Some("Conta".into()), minutes: 2, ..Record::default() };
        let game = build(1, named, Some(item("Loja", true)), None).unwrap();
        assert_eq!((game.title.as_str(), game.playtime_secs, game.description.as_str()), ("Conta", 120, "Sobre"));
        assert_eq!(build(1, Record::default(), Some(item("Loja", true)), None).unwrap().title, "Loja");
        let known = super::super::game(1, "Antigo".into());
        assert_eq!(build(1, Record::default(), None, Some(&known)).unwrap().title, "Antigo");
        assert!(build(1, Record::default(), None, None).is_none());
    }
}
