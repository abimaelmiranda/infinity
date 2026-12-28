//! Busca um jogo nas lojas e compara os preços. A compra em si acontece sempre na loja.
//!
//! Cada loja cumpre [`Shop`]. Para somar uma, crie o arquivo dela e inclua em [`SHOPS`].
mod art;
mod epic;
pub mod matching;
mod price;
mod product;
mod steam;

pub use art::{covers, hero};
pub use price::{Offer, Price, Sale, reais};
pub use product::Product;

use crate::{model::Source, storage::Storage};
use anyhow::{Result, bail};

/// País dos preços, que por enquanto saem sempre em reais.
const COUNTRY: &str = "BR";

const SHOPS: [&dyn Shop; 2] = [&steam::SteamShop, &epic::EpicShop];

/// O que uma loja precisa saber fazer para entrar na busca.
trait Shop: Sync {
    fn source(&self) -> Source;

    /// Só jogos, sem DLC nem trilha sonora, do mais parecido com o termo para o menos.
    fn search(&self, term: &str) -> Result<Vec<Product>>;
}

#[derive(Default)]
pub struct Found {
    pub products: Vec<Product>,
    /// Loja que não respondeu enquanto outra respondeu.
    pub warning: Option<String>,
}

/// Pergunta a todas as lojas ao mesmo tempo e junta o mesmo jogo em um produto só. Bloqueia.
pub fn search(term: &str) -> Result<Found> {
    let term = matching::expand(term);
    let answers: Vec<_> = std::thread::scope(|scope| {
        let calls: Vec<_> = SHOPS.iter().map(|shop| scope.spawn(|| shop.search(&term))).collect();
        calls.into_iter().map(|call| call.join().expect("a busca não entra em pânico")).collect()
    });
    let mut lists = Vec::new();
    let mut failed = Vec::new();
    for (shop, answer) in SHOPS.iter().zip(answers) {
        match answer {
            Ok(products) => lists.push(products),
            Err(error) => failed.push(format!("{}: {error:#}", shop.source().label())),
        }
    }
    let warning = (!failed.is_empty()).then(|| failed.join("; "));
    match warning {
        Some(problem) if lists.is_empty() => bail!(problem),
        warning => Ok(Found { products: matching::merge(lists, &term), warning }),
    }
}

/// Apaga as imagens das buscas de outras sessões.
pub fn clear_cache(storage: &Storage) {
    _ = std::fs::remove_dir_all(storage.shop_dir());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "precisa de internet"]
    fn lojas_de_verdade() {
        for term in ["hades", "gta vice city", "fortnite"] {
            let found = search(term).unwrap();
            println!("== {term} {:?}", found.warning);
            for product in found.products {
                println!("{} · {:?}", product.title, product.offers);
                assert!(!product.offers.is_empty());
            }
        }
    }
}
