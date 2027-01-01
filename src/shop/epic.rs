//! Loja da Epic Games. Usa a mesma consulta do site, que não é uma API oficial e pode mudar.
use super::{Offer, Price, Product, Sale, Shop, matching::mentions};
use crate::{
    http,
    language::Language,
    model::{Art, Source, day},
    t,
};
use anyhow::{Context, Result};
use serde_json::{Value, json};

const URL: &str = "https://store.epicgames.com/graphql";

const QUERY: &str = "query($term: String!, $country: String!, $locale: String!) { Catalog { searchStore(
    keywords: $term, country: $country, locale: $locale, count: 12, category: \"games/edition/base\") { elements {
        title description releaseDate effectiveDate productSlug seller { name } keyImages { type url }
        customAttributes { key value }
        catalogNs { mappings(pageType: \"productHome\") { pageSlug } }
        price(country: $country) { totalPrice { originalPrice discountPrice currencyCode currencyInfo { decimals } fmtPrice { originalPrice discountPrice } } } } } } }";

pub struct EpicShop;

impl Shop for EpicShop {
    fn source(&self) -> Source {
        Source::Epic
    }

    fn search(&self, term: &str) -> Result<Vec<Product>> {
        let body = json!({ "query": QUERY, "variables": { "term": term, "country": crate::system::language::country(), "locale": Language::active().locale() } });
        let answer = http::post_json(URL, &body)?.ok()?;
        let elements = answer["data"]["Catalog"]["searchStore"]["elements"].as_array();
        let today = day(crate::model::now());
        let products = elements
            .context(t!("a loja respondeu de forma inesperada"))?
            .iter()
            .filter_map(|item| product(item, &today));
        // A busca da Epic completa a página com jogos que não têm a ver.
        Ok(products.filter(|product| mentions(&product.title, term)).collect())
    }
}

/// `None` para o que não tem página própria.
fn product(item: &Value, today: &str) -> Option<Product> {
    let text = |key: &str| item[key].as_str().unwrap_or_default();
    let slug = item["catalogNs"]["mappings"][0]["pageSlug"].as_str().or(item["productSlug"].as_str())?;
    let slug = slug.trim_end_matches("/home");
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
        return None;
    }
    let images = |kinds: &[&str], size: &str| {
        let list = item["keyImages"].as_array().into_iter().flatten();
        let wanted = list.filter(|image| kinds.contains(&image["type"].as_str().unwrap_or_default()));
        let urls = wanted.filter_map(|image| image["url"].as_str()).filter(|url| url.starts_with("https://"));
        // O original passa de 2000 pixels; o servidor entrega menor.
        urls.map(|url| format!("{url}?{size}&resize=1")).collect::<Vec<_>>()
    };
    let developer =
        item["customAttributes"].as_array().into_iter().flatten().find(|item| item["key"] == "developerName");
    Some(Product {
        id: format!("epic-{slug}"),
        title: text("title").trim().into(),
        about: text("description").trim().into(),
        developer: developer.and_then(|item| item["value"].as_str()).unwrap_or_default().into(),
        publisher: item["seller"]["name"].as_str().unwrap_or_default().into(),
        released: released(text("releaseDate")),
        art: Art {
            cover_urls: images(&["OfferImageTall", "DieselStoreFrontTall"], "w=450&h=600"),
            hero_urls: images(&["OfferImageWide", "DieselStoreFrontWide"], "w=1920&h=1080"),
            ..Art::default()
        },
        offers: vec![Offer {
            source: Source::Epic,
            sale: sale(item, today),
            bundle: None,
            app: format!("com.epicgames.launcher://store/p/{slug}"),
            web: format!("https://store.epicgames.com/{}/p/{slug}", Language::active().locale()),
        }],
        ..Product::default()
    })
}

fn sale(item: &Value, today: &str) -> Sale {
    let price = &item["price"]["totalPrice"];
    let (full, now) = (price["originalPrice"].as_u64(), price["discountPrice"].as_u64());
    // O que não está à venda também vem com preço zero, mas começa a vender só em 2099.
    let opens = item["effectiveDate"].as_str().and_then(|date| date.get(..10)).unwrap_or_default();
    match (full, now) {
        _ if opens > today => Sale::Closed,
        (Some(full), Some(now)) if now > 0 => {
            let currency = price["currencyCode"].as_str().unwrap_or_default();
            let decimals =
                price["currencyInfo"]["decimals"].as_u64().filter(|value| *value <= 3).map_or(2, |value| value as u8);
            let mut paid = Price::regional(full, now, currency, decimals);
            if let Some(label) = price["fmtPrice"]["originalPrice"].as_str().filter(|label| !label.is_empty()) {
                paid.full_label = label.into();
            }
            if let Some(label) = price["fmtPrice"]["discountPrice"].as_str().filter(|label| !label.is_empty()) {
                paid.now_label = label.into();
            }
            Sale::Paid(paid)
        }
        (Some(_), Some(_)) => Sale::Free,
        _ => Sale::Closed,
    }
}

/// "2020-09-17T15:00:00.000Z" vira "17/09/2020". Datas inventadas pela loja, como 2099, ficam de fora.
fn released(date: &str) -> String {
    match date.get(..10).map(|day| day.split('-').collect::<Vec<_>>()).as_deref() {
        Some([year, month, day]) if *year < "2090" => format!("{day}/{month}/{year}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(effective: &str, full: u64, now: u64) -> Value {
        json!({
            "title": "Hades", "description": "Desafie o deus", "effectiveDate": effective,
            "releaseDate": "2020-09-17T15:00:00.000Z", "productSlug": "hades/home", "seller": { "name": "Supergiant" },
            "keyImages": [{ "type": "OfferImageTall", "url": "https://cdn1.epicgames.com/a" }],
            "catalogNs": { "mappings": [] },
            "price": { "totalPrice": { "originalPrice": full, "discountPrice": now, "currencyCode": "BRL", "currencyInfo": { "decimals": 2 } } }
        })
    }

    #[test]
    fn le_um_jogo() {
        let found = product(&item("2020-09-17T15:00:00.000Z", 7399, 3699), "2026-12-27").unwrap();
        assert_eq!((found.id.as_str(), found.released.as_str()), ("epic-hades", "17/09/2020"));
        assert_eq!(found.offers[0].sale, Sale::Paid(Price::regional(7399, 3699, "BRL", 2)));
        assert_eq!(found.offers[0].web, "https://store.epicgames.com/pt-BR/p/hades");
        assert_eq!(found.art.cover_urls, ["https://cdn1.epicgames.com/a?w=450&h=600&resize=1"]);
    }

    #[test]
    fn preco_zero_so_e_gratis_se_esta_a_venda() {
        assert_eq!(sale(&item("2017-09-20T13:00:00.000Z", 0, 0), "2026-12-27"), Sale::Free);
        assert_eq!(sale(&item("2099-02-15T14:00:00.000Z", 0, 0), "2026-12-27"), Sale::Closed);
    }

    #[test]
    fn endereco_estranho_fica_de_fora() {
        let mut strange = item("2020-09-17T15:00:00.000Z", 1, 1);
        strange["productSlug"] = json!("../x?y=\" --z");
        assert!(product(&strange, "2026-12-27").is_none());
    }
}
