//! Baixa a arte que falta para dentro da pasta de dados.
use crate::{
    media,
    model::{ArtKind, Game, now},
    sgdb,
    storage::Storage,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

const WORKERS: usize = 6;
/// Quem não achou arte no SteamGridDB tenta de novo depois disto.
const RETRY_SECS: u64 = 7 * 24 * 3600;
const KINDS: [ArtKind; 4] = [ArtKind::Cover, ArtKind::Square, ArtKind::Hero, ArtKind::Logo];

/// O que baixar: as capas quadradas só entram quando o tema em uso as mostra.
pub fn kinds(squares: bool) -> impl Iterator<Item = ArtKind> {
    KINDS.into_iter().filter(move |kind| squares || *kind != ArtKind::Square)
}

/// `community` libera o SteamGridDB para o que a loja não tem.
pub fn missing(game: &Game, kind: ArtKind, community: bool) -> bool {
    !game.art.has(kind) && (!game.art.urls(kind).is_empty() || (community && may_search(game, kind)))
}

fn may_search(game: &Game, kind: ArtKind) -> bool {
    let last = if kind == ArtKind::Square { game.square_searched_at } else { game.art_searched_at };
    now().saturating_sub(last) > RETRY_SECS
}

/// Todas as capas primeiro, depois fundos e logos. Devolve o que foi procurado no SteamGridDB.
pub fn download(
    storage: &Storage,
    games: &[Game],
    squares: bool,
    community: bool,
    done: impl Fn(&str, ArtKind, PathBuf) + Sync,
) -> Vec<(String, ArtKind)> {
    let jobs: Vec<(usize, ArtKind)> = kinds(squares)
        .flat_map(|kind| (0..games.len()).map(move |index| (index, kind)))
        .filter(|(index, kind)| missing(&games[*index], *kind, community))
        .collect();
    let next = AtomicUsize::new(0);
    let searched: Vec<AtomicBool> = jobs.iter().map(|_| AtomicBool::new(false)).collect();
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let job = next.fetch_add(1, Ordering::Relaxed);
                    let Some((index, kind)) = jobs.get(job) else { return };
                    let game = &games[*index];
                    let dir = storage.art_dir(&game.id);
                    let save = |url: &String| media::save_art(&dir, kind.name(), *kind, url).ok();
                    let mut path = game.art.urls(*kind).iter().find_map(save);
                    if path.is_none() && community && may_search(game, *kind) {
                        // Falha de rede não conta como "procurado".
                        if let Ok(assets) = sgdb::assets(storage, game.appid(), &game.title, *kind, 3) {
                            searched[job].store(true, Ordering::Relaxed);
                            path = assets.iter().find_map(|asset| save(&asset.url));
                        }
                    }
                    if let Some(path) = path {
                        done(&game.id, *kind, path);
                    }
                }
            });
        }
    });
    let searched = searched.iter().map(|flag| flag.load(Ordering::Relaxed));
    jobs.iter()
        .zip(searched)
        .filter(|(_, searched)| *searched)
        .map(|((index, kind), _)| (games[*index].id.clone(), *kind))
        .collect()
}
