//! SteamGridDB: capas, fundos e logos feitos pela comunidade. Como no Hatband, usa a API oficial
//! quando há uma chave e a busca pública do site quando não há.
use crate::{
    http::{self, Reply, escape},
    model::ArtKind,
    storage::Storage,
    t,
};
use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

const API: &str = "https://www.steamgriddb.com/api/v2";
const SITE: &str = "https://www.steamgriddb.com";
const SECRET: &str = "steamgriddb";

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub url: String,
    pub thumb: String,
}

pub fn has_key(storage: &Storage) -> bool {
    storage.has_secret(SECRET)
}

/// Só guarda a chave depois de o site aceitar.
pub fn save_key(storage: &Storage, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!(t!("isso não parece uma chave do SteamGridDB"));
    }
    body(http::get(&format!("{API}/games/steam/620"), &[], Some(key))?)?;
    storage.save_secret(SECRET, &key)
}

pub fn delete_key(storage: &Storage) -> Result<()> {
    storage.delete_secret(SECRET)
}

pub fn assets(storage: &Storage, appid: Option<u32>, title: &str, kind: ArtKind, limit: usize) -> Result<Vec<Asset>> {
    // Sem a chave, a busca pública ainda serve.
    let key: Option<String> = storage.load_secret(SECRET).unwrap_or_default();
    let key = key.as_deref();
    let Some(game) = find(key, appid, title)? else { return Ok(Vec::new()) };
    let reply = match key {
        Some(key) => {
            let endpoint = match kind {
                ArtKind::Cover | ArtKind::Square => "grids",
                ArtKind::Hero => "heroes",
                ArtKind::Logo => "logos",
            };
            let limit = limit.to_string();
            let mut query = vec![
                ("limit", limit.as_str()),
                ("types", "static"),
                ("mimes", if kind == ArtKind::Logo { "image/png" } else { "image/png,image/jpeg" }),
                ("nsfw", "false"),
                ("epilepsy", "false"),
                ("humor", "false"),
            ];
            let dimensions = dimensions(kind).join(",");
            if !dimensions.is_empty() {
                query.push(("dimensions", dimensions.as_str()));
            }
            http::get(&format!("{API}/{endpoint}/game/{game}"), &query, Some(key))?
        }
        None => {
            let name = match kind {
                ArtKind::Cover | ArtKind::Square => "grid",
                ArtKind::Hero => "hero",
                ArtKind::Logo => "logo",
            };
            let dimensions = if dimensions(kind).is_empty() { &["all"] } else { dimensions(kind) };
            let mime = if kind == ArtKind::Logo { vec!["image/png"] } else { vec!["image/png", "image/jpeg"] };
            let search = json!({
                "asset_type": name, "game_id": [game], "page": 0, "limit": limit, "styles": ["all"],
                "languages": ["all"], "dimensions": dimensions, "mime": mime, "order": "score_desc",
                "static": true, "animated": false, "nsfw": false, "epilepsy": false, "humor": false,
                "untagged": true,
            });
            http::post_json(&format!("{SITE}/api/public/search/assets"), &search)?
        }
    };
    if reply.status == 404 {
        return Ok(Vec::new());
    }
    Ok(parse_assets(&body(reply)?, kind))
}

/// Tamanhos pedidos ao site; vazio aceita qualquer um.
fn dimensions(kind: ArtKind) -> &'static [&'static str] {
    match kind {
        ArtKind::Cover => &["600x900"],
        ArtKind::Square => &["512x512", "1024x1024"],
        ArtKind::Hero | ArtKind::Logo => &[],
    }
}

fn find(key: Option<&str>, appid: Option<u32>, title: &str) -> Result<Option<u64>> {
    if let Some(appid) = appid {
        return match key {
            Some(key) => {
                let reply = http::get(&format!("{API}/games/steam/{appid}"), &[], Some(key))?;
                if reply.status == 404 { Ok(None) } else { Ok(body(reply)?["data"]["id"].as_u64()) }
            }
            // O site redireciona o número da Steam para a página dele.
            None => Ok(http::final_url(&format!("{SITE}/steam/{appid}"))?.and_then(|url| page_id(&url))),
        };
    }
    Ok(exact_match(&autocomplete(key, title)?, title))
}

fn autocomplete(key: Option<&str>, title: &str) -> Result<Value> {
    let reply = match key {
        Some(key) => http::get(&format!("{API}/search/autocomplete/{}", escape(title)), &[], Some(key))?,
        None => http::get(&format!("{SITE}/api/public/search/autocomplete"), &[("term", title)], None)?,
    };
    if reply.status == 404 { Ok(Value::Null) } else { body(reply) }
}

/// Nomes de jogos parecidos com o que foi escrito.
pub fn names(storage: &Storage, title: &str) -> Result<Vec<String>> {
    let key: Option<String> = storage.load_secret(SECRET).unwrap_or_default();
    let found = autocomplete(key.as_deref(), title)?;
    let list = found["data"].as_array().into_iter().flatten();
    Ok(list.filter_map(|game| game["name"].as_str()).map(|name| name.trim().into()).collect())
}

fn page_id(url: &str) -> Option<u64> {
    url.split_once("/game/")?.1.split('/').next()?.parse().ok()
}

fn body(reply: Reply) -> Result<Value> {
    if matches!(reply.status, 401 | 403) {
        bail!(t!("o SteamGridDB recusou o acesso"));
    }
    let body = reply.ok()?;
    if body["success"].as_bool() != Some(true) {
        return Err(anyhow!(t!("o SteamGridDB respondeu algo inesperado")));
    }
    Ok(body)
}

/// Só letras e números, para "Hades™" bater com "hades".
pub fn normalize(title: &str) -> String {
    crate::model::fold(title).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Aceita apenas um resultado com o mesmo nome; na dúvida, nenhum.
fn exact_match(body: &Value, title: &str) -> Option<u64> {
    let wanted = normalize(title);
    let mut ids: Vec<u64> = body["data"]
        .as_array()?
        .iter()
        .filter(|game| game["name"].as_str().is_some_and(|name| normalize(name) == wanted))
        .filter_map(|game| game["id"].as_u64())
        .collect();
    ids.dedup();
    if ids.len() == 1 { ids.pop() } else { None }
}

fn parse_assets(body: &Value, kind: ArtKind) -> Vec<Asset> {
    let list = body["data"]["assets"].as_array().or(body["data"].as_array());
    list.into_iter()
        .flatten()
        .filter(|item| {
            let flagged = ["animated", "is_animated", "nsfw", "epilepsy", "humor", "is_deleted", "processing"];
            !flagged.iter().any(|flag| item[*flag].as_bool() == Some(true))
        })
        .filter(|item| {
            let (width, height) = (item["width"].as_u64().unwrap_or(0), item["height"].as_u64().unwrap_or(0));
            match kind {
                ArtKind::Cover => (width, height) == (600, 900),
                ArtKind::Square => width == height && width > 0,
                ArtKind::Hero => width > height,
                ArtKind::Logo => true,
            }
        })
        .filter_map(|item| {
            let url = item["url"].as_str().filter(|url| url.starts_with("https://"))?;
            let thumb = item["thumb"].as_str().filter(|url| url.starts_with("https://")).unwrap_or(url);
            Some(Asset { url: url.into(), thumb: thumb.into() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_aceita_nome_igual_e_unico() {
        let body = json!({ "data": [{ "id": 1, "name": "Hades™" }, { "id": 2, "name": "Hades II" }] });
        assert_eq!(exact_match(&body, "HADES"), Some(1));
        assert_eq!(exact_match(&body, "Had"), None);
        let twice = json!({ "data": [{ "id": 1, "name": "Prey" }, { "id": 2, "name": "Prey" }] });
        assert_eq!(exact_match(&twice, "Prey"), None);
        assert_eq!(page_id("https://www.steamgriddb.com/game/4997889"), Some(4997889));
    }

    #[test]
    fn filtra_arte_nos_dois_formatos() {
        let good = json!({ "url": "https://x/a.png", "thumb": "https://x/t.jpg", "width": 600, "height": 900 });
        let mut unsafe_one = good.clone();
        unsafe_one["nsfw"] = true.into();
        let mut wide = good.clone();
        wide["width"] = 920.into();
        let list = json!([good, unsafe_one, wide]);
        for body in [json!({ "data": list }), json!({ "data": { "assets": list } })] {
            let found = parse_assets(&body, ArtKind::Cover);
            assert_eq!(found, [Asset { url: "https://x/a.png".into(), thumb: "https://x/t.jpg".into() }]);
            assert!(parse_assets(&body, ArtKind::Square).is_empty());
        }
    }
}
