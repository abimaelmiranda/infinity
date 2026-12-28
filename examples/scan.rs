//! Mostra no terminal o que a sincronização encontra, sem abrir a interface.
//! `INFINITY_HOME=pasta cargo run --example scan`
use infinity::{model::Library, storage::Storage, store::Stores};

fn main() -> anyhow::Result<()> {
    let storage = Storage::open()?;
    let mut library: Library = storage.load_library()?;
    for store in Stores::open(&storage).iter() {
        let (source, outcome) = (store.source(), store.sync(&library.games));
        println!("{}: {} jogos, aviso: {:?}", source.label(), outcome.games.len(), outcome.warning);
        library.merge(source, outcome.games);
    }
    library.games.sort_by_key(|game| std::cmp::Reverse(game.playtime_secs));
    for game in &library.games {
        println!(
            "{:<14} {:>6.1}h {} capa={} fundo={} logo={}  {}",
            game.id,
            game.playtime_secs as f64 / 3600.,
            if game.installed { "instalado" } else { "-" },
            game.art.cover.is_some(),
            game.art.hero.is_some(),
            game.art.logo.is_some(),
            game.title
        );
    }
    Ok(())
}
