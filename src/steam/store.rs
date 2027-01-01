//! Catálogo público da Steam: nomes, descrições e arte. Não precisa de login.
use crate::{
    http,
    language::Language,
    media::{Details, plain_text},
    model::{Art, ArtKind},
};
use anyhow::Result;
use serde_json::{Value, json};

const ITEMS: &str = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/";
const SEARCH: &str = "https://store.steampowered.com/api/storesearch/";
const DETAILS: &str = "https://store.steampowered.com/api/appdetails";
const ASSETS: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
const TYPE_GAME: u64 = 0;
const ADULT: u64 = 3;
/// Mais do que isso a loja não devolve de uma vez.
const LIMIT: usize = 10;

#[derive(Clone, Debug)]
pub struct Item {
    pub appid: u32,
    pub name: String,
    pub is_game: bool,
    pub is_free: bool,
    /// `None` quando não está à venda.
    pub price: Option<Price>,
    /// A Steam marca como conteúdo sexual só para adultos.
    pub adult: bool,
    pub description: String,
    pub developer: String,
    pub art: Art,
}

/// Em centavos, no pacote que a loja recomenda.
#[derive(Clone, Debug, PartialEq)]
pub struct Price {
    pub full: u64,
    pub now: u64,
    pub package: String,
    pub formatted_full: String,
    pub formatted_now: String,
}

/// Jogos retirados da loja não voltam na resposta.
pub fn items(appids: &[u32]) -> Result<Vec<Item>> {
    let mut found = Vec::new();
    for chunk in appids.chunks(50) {
        found.extend(parse(&catalog(chunk)?));
    }
    Ok(found)
}

fn catalog(appids: &[u32]) -> Result<Value> {
    let input = json!({
        "ids": appids.iter().map(|id| json!({ "appid": id })).collect::<Vec<_>>(),
        "context": { "language": Language::active().steam(), "country_code": crate::system::language::country() },
        "data_request": { "include_assets": true, "include_basic_info": true },
    });
    http::get(ITEMS, &[("input_json", &input.to_string())], None)?.ok()
}

fn resolve(assets: &Value, keys: &[&str]) -> Vec<String> {
    let format = assets["asset_url_format"].as_str().unwrap_or_default();
    keys.iter()
        .filter_map(|key| assets[*key].as_str())
        .filter(|_| format.contains("${FILENAME}"))
        .map(|file| format!("{ASSETS}{}", format.replace("${FILENAME}", file)))
        .collect()
}

fn parse(body: &Value) -> Vec<Item> {
    let items = body["response"]["store_items"].as_array();
    items.into_iter().flatten().filter_map(item).collect()
}

fn item(value: &Value) -> Option<Item> {
    if value["success"].as_u64() != Some(1) {
        return None;
    }
    let appid = value["appid"].as_u64()? as u32;
    let assets = &value["assets"];
    let resolve = |keys: &[&str]| resolve(assets, keys);
    Some(Item {
        appid,
        name: value["name"].as_str()?.trim().to_string(),
        is_game: value["type"].as_u64() == Some(TYPE_GAME),
        is_free: value["is_free"].as_bool() == Some(true),
        price: price(&value["best_purchase_option"]),
        adult: value["content_descriptorids"].as_array().is_some_and(|list| list.contains(&json!(ADULT))),
        description: value["basic_info"]["short_description"].as_str().unwrap_or_default().trim().into(),
        developer: value["basic_info"]["developers"][0]["name"].as_str().unwrap_or_default().into(),
        art: Art {
            cover_urls: resolve(&["library_capsule_2x", "library_capsule"]),
            hero_urls: resolve(&["library_hero", "library_hero_2x", "page_background"]),
            // O catálogo não informa o logo; este endereço antigo vale para boa parte dos jogos.
            logo_urls: vec![format!("{ASSETS}steam/apps/{appid}/logo.png")],
            ..Art::default()
        },
    })
}

/// Os valores vêm como texto; sem desconto, só o atual vem.
fn price(option: &Value) -> Option<Price> {
    let cents = |key: &str| option[key].as_str()?.parse::<u64>().ok();
    let now = cents("final_price_in_cents")?;
    let package = option["purchase_option_name"].as_str().unwrap_or_default().into();
    let formatted = |key: &str| option[key].as_str().unwrap_or_default().to_string();
    Some(Price {
        full: cents("original_price_in_cents").unwrap_or(now),
        now,
        package,
        formatted_full: formatted("formatted_original_price"),
        formatted_now: formatted("formatted_final_price"),
    })
}

/// Informações da página da loja, no idioma do app quando existe.
pub fn details(appid: u32) -> Result<Option<Details>> {
    let id = appid.to_string();
    let country = crate::system::language::country();
    let query = [("appids", id.as_str()), ("l", Language::active().steam()), ("cc", country.as_str())];
    let body = http::get(DETAILS, &query, None)?.ok()?;
    Ok(parse_details(&body[&id], appid))
}

fn parse_details(body: &Value, appid: u32) -> Option<Details> {
    let data = body["data"].as_object().filter(|_| body["success"].as_bool() == Some(true))?;
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or_default();
    let names = |key: &str| {
        let list = data.get(key).and_then(Value::as_array).into_iter().flatten();
        // Estúdios vêm como texto; gêneros, como objeto.
        list.filter_map(|item| item.as_str().or(item["description"].as_str())).collect::<Vec<_>>().join(", ")
    };
    Some(Details {
        source: "Steam",
        name: text("name").trim().into(),
        description: plain_text(text("short_description")),
        developer: names("developers"),
        publisher: names("publishers"),
        genres: names("genres"),
        released: data.get("release_date").and_then(|date| date["date"].as_str()).unwrap_or_default().into(),
        appid: Some(appid),
    })
}

/// Toda a arte que a loja oferece, da mais adequada para a menos. Alguns endereços podem não existir.
pub fn artwork(appid: u32, kind: ArtKind) -> Result<Vec<String>> {
    let assets = catalog(&[appid])?["response"]["store_items"][0]["assets"].clone();
    let keys: &[&str] = match kind {
        ArtKind::Cover => &["library_capsule_2x", "library_capsule", "hero_capsule_2x", "hero_capsule"],
        ArtKind::Hero => {
            &["library_hero_2x", "library_hero", "raw_page_background", "page_background", "header_2x", "header"]
        }
        ArtKind::Square | ArtKind::Logo => &[],
    };
    let legacy: &[&str] = match kind {
        ArtKind::Cover => &["library_600x900_2x.jpg", "hero_capsule.jpg"],
        ArtKind::Hero => &["library_hero.jpg"],
        ArtKind::Square => &[],
        ArtKind::Logo => &["logo_2x.png", "logo.png"],
    };
    let mut urls = resolve(&assets, keys);
    urls.extend(legacy.iter().map(|file| format!("{ASSETS}steam/apps/{appid}/{file}")));
    Ok(urls)
}

/// Espaço em disco que a página da loja pede, em bytes. É a única estimativa pública de tamanho.
pub fn required_space(appid: u32) -> Result<Option<u64>> {
    let id = appid.to_string();
    let query = [("appids", id.as_str()), ("l", "english"), ("filters", "basic")];
    let body = http::get(DETAILS, &query, None)?.ok()?;
    Ok(body[&id]["data"]["pc_requirements"]["minimum"].as_str().and_then(parse_space))
}

fn parse_space(requirements: &str) -> Option<u64> {
    let text = plain_text(requirements).to_ascii_lowercase();
    // Páginas antigas usam "Hard Drive" ou "Hard Disk Space".
    let start = ["storage:", "hard drive:", "hard disk space:"].iter().find_map(|label| text.find(label))?;
    let rest = &text[start..];
    let digits = rest.find(|c: char| c.is_ascii_digit())?;
    let rest = &rest[digits..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    let amount: f64 = rest[..end].parse().ok()?;
    let unit = match rest[end..].trim_start().get(..2)? {
        "tb" => 40,
        "gb" => 30,
        "mb" => 20,
        _ => return None,
    };
    Some((amount * (1u64 << unit) as f64) as u64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub appid: u32,
    pub name: String,
}

/// A busca da loja exige as palavras certas, então afrouxa até achar algo.
pub fn search(term: &str) -> Result<Vec<Match>> {
    for attempt in attempts(term) {
        let found = search_exact(&attempt)?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

fn attempts(term: &str) -> Vec<String> {
    let words: Vec<&str> = term.split_whitespace().collect();
    let full = words
        .iter()
        .map(|word| if word.eq_ignore_ascii_case("gta") { "Grand Theft Auto" } else { word })
        .collect::<Vec<_>>()
        .join(" ");
    let head = full.split([':', '–']).next().unwrap_or(&full);
    let head = head.split(" - ").next().unwrap_or(head).trim().to_string();
    let mut list = vec![full, head];
    list.retain(|text| !text.is_empty());
    list.dedup();
    list
}

fn search_exact(term: &str) -> Result<Vec<Match>> {
    let country = crate::system::language::country();
    let body = http::get(SEARCH, &[("term", term), ("l", Language::active().steam()), ("cc", country.as_str())], None)?
        .ok()?;
    let items = body["items"].as_array().cloned().unwrap_or_default();
    Ok(items
        .iter()
        .filter_map(|item| Some(Match { appid: item["id"].as_u64()? as u32, name: item["name"].as_str()?.into() }))
        .take(LIMIT)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn afrouxa_a_busca() {
        assert_eq!(attempts("GTA - The Trilogy"), ["Grand Theft Auto - The Trilogy", "Grand Theft Auto"]);
        assert_eq!(attempts("Celeste"), ["Celeste"]);
    }

    #[test]
    fn le_informacoes() {
        let body = json!({ "success": true, "data": {
            "name": "Hades", "short_description": "Desafie &quot;o deus&quot;", "developers": ["Supergiant"],
            "genres": [{ "id": "1", "description": "Ação" }, { "id": "3", "description": "RPG" }],
            "release_date": { "date": "17/set./2020" } } });
        let details = parse_details(&body, 7).unwrap();
        assert_eq!(details.description, "Desafie \"o deus\"");
        assert_eq!((details.genres.as_str(), details.released.as_str()), ("Ação, RPG", "17/set./2020"));
        assert_eq!(parse_details(&json!({ "success": false }), 7), None);
    }

    #[test]
    fn le_espaco_pedido() {
        let page = |text: &str| format!("<li><strong>Memory:</strong> 8 GB RAM<br></li><li>{text}</li>");
        assert_eq!(parse_space(&page("<strong>Storage:</strong> 20 GB available space")), Some(20 << 30));
        assert_eq!(parse_space(&page("<strong>Hard Drive:</strong> 1.5GB HD space")), Some(3 << 29));
        assert_eq!(parse_space(&page("<strong>Storage:</strong> 700 MB")), Some(700 << 20));
        assert_eq!(parse_space(&page("")), None, "não confunde com a memória");
    }

    #[test]
    fn monta_urls_de_arte() {
        let body = json!({ "response": { "store_items": [
            { "success": 1, "appid": 620, "type": 0, "name": "Portal 2",
              "basic_info": { "developers": [{ "name": "Valve" }] },
              "best_purchase_option": { "final_price_in_cents": "2079", "purchase_option_name": "Valve" },
              "assets": { "asset_url_format": "steam/apps/620/${FILENAME}?t=1", "library_capsule": "c.jpg", "library_hero": "h/x.jpg" } },
            { "success": 15, "appid": 7 }
        ] } });
        let items = parse(&body);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].developer, "Valve");
        assert_eq!(
            items[0].price,
            Some(Price {
                full: 2079,
                now: 2079,
                package: "Valve".into(),
                formatted_full: String::new(),
                formatted_now: String::new()
            })
        );
        assert_eq!(items[0].art.cover_urls, [format!("{ASSETS}steam/apps/620/c.jpg?t=1")]);
        assert_eq!(items[0].art.hero_urls.len(), 1);
    }
}
