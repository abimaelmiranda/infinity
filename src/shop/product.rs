//! Um jogo à venda, com as ofertas de cada loja.
use super::{Offer, Sale};
use crate::{media::Details, model::Art};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Product {
    /// Único entre as lojas: "steam-1145350" ou "epic-hades".
    pub id: String,
    pub title: String,
    pub about: String,
    pub developer: String,
    pub publisher: String,
    pub genres: String,
    pub released: String,
    pub appid: Option<u32>,
    pub art: Art,
    /// Da mais barata para a mais cara.
    pub offers: Vec<Offer>,
}

impl Product {
    /// A oferta mais barata, se dá para comprar em alguma loja.
    pub fn best(&self) -> Option<&Offer> {
        self.offers.first().filter(|offer| offer.sale != Sale::Closed)
    }

    /// Soma a oferta de outra loja e aproveita o que ela sabe a mais.
    pub(super) fn absorb(&mut self, other: Product) {
        self.offers.extend(other.offers);
        let mut currencies = self.offers.iter().filter_map(|offer| match &offer.sale {
            Sale::Paid(price) => Some(price.currency.as_str()),
            _ => None,
        });
        let comparable =
            currencies.next().is_some_and(|first| !first.is_empty() && currencies.all(|other| other == first));
        self.offers.sort_by_key(|offer| offer.rank(comparable));
        for (mine, theirs) in [
            (&mut self.about, other.about),
            (&mut self.developer, other.developer),
            (&mut self.publisher, other.publisher),
            (&mut self.genres, other.genres),
            (&mut self.released, other.released),
        ] {
            if mine.is_empty() {
                *mine = theirs;
            }
        }
        self.appid = self.appid.or(other.appid);
        self.art.cover_urls.extend(other.art.cover_urls);
        self.art.hero_urls.extend(other.art.hero_urls);
    }

    /// Completa com a página da loja, que sabe mais do que a busca.
    pub fn describe(&mut self, details: Details) {
        for (mine, theirs) in [
            (&mut self.about, details.description),
            (&mut self.developer, details.developer),
            (&mut self.publisher, details.publisher),
            (&mut self.genres, details.genres),
            (&mut self.released, details.released),
        ] {
            if !theirs.is_empty() {
                *mine = theirs;
            }
        }
    }
}
