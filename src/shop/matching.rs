//! Reconhece o mesmo jogo em lojas diferentes e decide a ordem dos resultados.
use super::Product;
use crate::model::fold;

/// As lojas não conhecem a sigla.
pub fn expand(term: &str) -> String {
    let words = term.split_whitespace();
    words
        .map(|word| if word.eq_ignore_ascii_case("gta") { "Grand Theft Auto" } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Só letras e números: "Hades II™" e "HADES II" são o mesmo jogo.
pub fn key(title: &str) -> String {
    fold(title).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Todas as palavras do termo aparecem no título.
pub fn mentions(title: &str, term: &str) -> bool {
    let title = key(title);
    term.split_whitespace().map(key).all(|word| title.contains(&word))
}

/// Junta as listas. Primeiro o título igual ao termo, depois os que começam com ele, os que o citam e o resto.
pub fn merge(lists: Vec<Vec<Product>>, term: &str) -> Vec<Product> {
    let mut all: Vec<Product> = Vec::new();
    for product in lists.into_iter().flatten() {
        let same = key(&product.title);
        match all.iter_mut().find(|known| key(&known.title) == same) {
            Some(known) => known.absorb(product),
            None => all.push(product),
        }
    }
    let wanted = key(term);
    all.sort_by_key(|product| match key(&product.title) {
        title if title == wanted => 0,
        title if title.starts_with(&wanted) => 1,
        _ if mentions(&product.title, term) => 2,
        _ => 3,
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::Source,
        shop::{Offer, Price, Sale},
    };

    fn product(title: &str, source: Source, cents: u64) -> Product {
        let sale = Sale::Paid(Price::regional(cents, cents, "BRL", 2));
        let offer = Offer { source, sale, bundle: None, app: String::new(), web: String::new() };
        Product { title: title.into(), offers: vec![offer], ..Product::default() }
    }

    #[test]
    fn junta_o_mesmo_jogo_e_poe_o_mais_barato_na_frente() {
        let steam = vec![product("Hades II", Source::Steam, 8899), product("Hades", Source::Steam, 7399)];
        let epic = vec![product("HADES II™", Source::Epic, 6229), product("Hades' Star", Source::Epic, 100)];
        let found = merge(vec![steam, epic], "hades");
        let titles: Vec<_> = found.iter().map(|product| product.title.as_str()).collect();
        assert_eq!(titles, ["Hades", "Hades II", "Hades' Star"]);
        let sources: Vec<_> = found[1].offers.iter().map(|offer| offer.source).collect();
        assert_eq!(sources, [Source::Epic, Source::Steam]);
    }

    #[test]
    fn entende_sigla_e_acentos() {
        assert_eq!(expand("gta vice city"), "Grand Theft Auto vice city");
        assert!(mentions("Pokémon: Édition", "edition pokemon"));
        assert!(!mentions("AI Copilot", "fortnite"));
    }
}
