//! Loja da Steam: a busca dá os números e o catálogo, os preços e a arte.
use super::{COUNTRY, Offer, Price, Product, Sale, Shop, matching::key};
use crate::{language::Language, model::Source, steam::store};
use anyhow::Result;

pub struct SteamShop;

impl Shop for SteamShop {
    fn source(&self) -> Source {
        Source::Steam
    }

    fn search(&self, term: &str) -> Result<Vec<Product>> {
        let appids: Vec<u32> = store::search(term)?.into_iter().map(|found| found.appid).collect();
        let mut items = store::items(&appids)?;
        items.retain(|item| item.is_game && !item.adult);
        // O catálogo não garante a ordem da busca.
        items.sort_by_key(|item| appids.iter().position(|appid| *appid == item.appid));
        Ok(items.into_iter().map(product).collect())
    }
}

fn product(item: store::Item) -> Product {
    let appid = item.appid;
    let sale = match &item.price {
        Some(price) if price.now > 0 => Sale::Paid(Price { full: price.full, now: price.now }),
        Some(_) => Sale::Free,
        None if item.is_free => Sale::Free,
        None => Sale::Closed,
    };
    let offer = Offer {
        source: Source::Steam,
        sale,
        bundle: item.price.map(|price| price.package).filter(|name| !key(name).starts_with(&key(&item.name))),
        app: format!("steam://store/{appid}"),
        web: format!("https://store.steampowered.com/app/{appid}/?cc={COUNTRY}&l={}", Language::active().steam()),
    };
    Product {
        id: format!("steam-{appid}"),
        title: item.name,
        about: item.description,
        developer: item.developer,
        appid: Some(appid),
        art: item.art,
        offers: vec![offer],
        ..Product::default()
    }
}
