//! Login pelo navegador e biblioteca da conta Epic. Porte do conector do Hatband.
use super::Identity;
use crate::{
    http::{self, escape},
    language::Language,
    model::{Art, Game, now},
    storage::Storage,
    t,
};
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

const TOKEN: &str = "https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token";
const LIBRARY: &str = "https://library-service.live.use1a.on.epicgames.com/library/api/public/items";
const PLAYTIME: &str = "https://library-service.live.use1a.on.epicgames.com/library/api/public/playtime/account";
const CATALOG: &str = "https://catalog-public-service-prod06.ol.epicgames.com/catalog/api/shared/namespace";
// Identidade pública do próprio Epic Games Launcher, a mesma que o Hatband usa.
const CLIENT_ID: &str = "34a02cf8f4414e29b15921876da36f9a";
const CLIENT_SECRET: &str = "daafbccc737745039dffe53d94fc76cf";
const SECRET: &str = "epic";
const WORKERS: usize = 4;
/// O Legendary renovaria sozinho uma sessão com menos de dez minutos.
const MIN_LIFE: u64 = 20 * 60;

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub name: String,
    pub(super) account_id: String,
    pub(super) access_token: String,
    refresh_token: String,
    pub(super) expires_at: u64,
}

/// Começo do endereço da página que traz o código depois do login.
pub const LOGIN_END: &str = "https://www.epicgames.com/id/api/redirect";

pub fn login_url() -> String {
    let redirect = format!("{LOGIN_END}?clientId={CLIENT_ID}&responseType=code");
    format!("https://www.epicgames.com/id/login?redirectUrl={}", escape(&redirect))
}

/// Aceita o código puro ou a página JSON inteira que a Epic mostra depois do login.
pub fn extract_code(pasted: &str) -> Result<String> {
    let pasted = pasted.trim();
    let code = match serde_json::from_str::<Value>(pasted) {
        Ok(Value::String(code)) => code,
        Ok(Value::Object(fields)) => fields
            .get("authorizationCode")
            .and_then(Value::as_str)
            .context(t!("a página copiada não tem o código: faça login na Epic primeiro"))?
            .into(),
        _ => pasted.into(),
    };
    // O código é hexadecimal; barra qualquer outra coisa que estivesse copiada.
    if code.len() < 16 || code.len() > 512 || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!(t!("o que está copiado não é o código da Epic"));
    }
    Ok(code)
}

pub fn login(storage: &Storage, code: &str) -> Result<Session> {
    let session = token(&[("grant_type", "authorization_code"), ("code", code), ("token_type", "eg1")])?;
    storage.save_secret(SECRET, &session)?;
    Ok(session)
}

pub fn connected(storage: &Storage) -> bool {
    storage.has_secret(SECRET)
}

pub fn disconnect(storage: &Storage) -> Result<()> {
    storage.delete_secret(SECRET)
}

fn token(form: &[(&str, &str)]) -> Result<Session> {
    let basic = format!("Basic {}", STANDARD.encode(format!("{CLIENT_ID}:{CLIENT_SECRET}")));
    let reply = http::post_form(TOKEN, form, Some(&basic))?;
    if reply.status != 200 {
        let code = reply.body["errorCode"].as_str().unwrap_or_default();
        bail!(t!("a Epic recusou o login ({status} {code})", status = reply.status, code));
    }
    let field = |name: &str| -> Result<String> {
        Ok(reply.body[name].as_str().context(t!("a Epic devolveu um login incompleto"))?.into())
    };
    Ok(Session {
        name: reply.body["displayName"].as_str().unwrap_or("Epic Games").into(),
        account_id: field("account_id")?,
        access_token: field("access_token")?,
        refresh_token: field("refresh_token")?,
        expires_at: now() + reply.body["expires_in"].as_u64().unwrap_or(0),
    })
}

/// Sessão pronta para usar, renovada se estiver perto de vencer. `None` sem conta conectada.
pub fn session(storage: &Storage) -> Result<Option<Session>> {
    // Renovar troca o token: duas threads ao mesmo tempo invalidariam uma à outra.
    static RENEWING: Mutex<()> = Mutex::new(());
    let _turn = RENEWING.lock().unwrap_or_else(|broken| broken.into_inner());
    let session = storage.load_secret::<Session>(SECRET).context(t!("conecte a conta de novo"))?;
    let Some(session) = session else { return Ok(None) };
    if session.expires_at >= now() + MIN_LIFE {
        return Ok(Some(session));
    }
    let session =
        token(&[("grant_type", "refresh_token"), ("refresh_token", &session.refresh_token), ("token_type", "eg1")])
            .context(t!("a sessão da Epic expirou: conecte de novo"))?;
    storage.save_secret(SECRET, &session)?;
    Ok(Some(session))
}

/// `None` quando não há conta conectada.
pub fn library(storage: &Storage) -> Result<Option<Vec<Game>>> {
    let Some(session) = session(storage)? else { return Ok(None) };
    let bearer = Some(session.access_token.as_str());

    let mut identities = Vec::new();
    let mut cursors = HashSet::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut query = vec![("includeMetadata", "true")];
        if let Some(cursor) = &cursor {
            query.push(("cursor", cursor));
        }
        let page = http::get(LIBRARY, &query, bearer)?;
        if page.status == 401 {
            bail!(t!("a sessão não vale mais: conecte a conta de novo"));
        }
        let page = page.ok()?;
        identities.extend(assets(&page));
        cursor = page["responseMetadata"]["nextCursor"].as_str().filter(|c| !c.is_empty()).map(Into::into);
        match &cursor {
            Some(next) if cursors.insert(next.clone()) => {}
            _ => break,
        }
    }
    let mut seen = HashSet::new();
    identities.retain(|identity| seen.insert(identity.app.clone()));

    // Tempo jogado é um extra: sem ele a biblioteca ainda serve.
    let playtime = http::get(&format!("{PLAYTIME}/{}/all", escape(&session.account_id)), &[], bearer)
        .and_then(http::Reply::ok)
        .map(|body| parse_playtime(&body))
        .unwrap_or_default();

    let next = AtomicUsize::new(0);
    let failures = AtomicUsize::new(0);
    let games = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(identity) = identities.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match catalog(identity, bearer) {
                        Ok(Some(mut game)) => {
                            game.playtime_secs = playtime.get(&identity.app).copied().unwrap_or(0);
                            games.lock().expect("nenhuma busca entra em pânico").push(game);
                        }
                        Ok(None) => {}
                        Err(_) => {
                            failures.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    let games = games.into_inner().expect("nenhuma busca entra em pânico");
    if games.is_empty() && failures.into_inner() > 0 {
        bail!(t!("o catálogo da Epic não respondeu"));
    }
    Ok(Some(games))
}

fn assets(page: &Value) -> Vec<Identity> {
    let records = page["records"].as_array();
    records
        .into_iter()
        .flatten()
        .filter(|record| record["sandboxType"].as_str() != Some("PRIVATE"))
        .filter(|record| record["namespace"].as_str() != Some("ue"))
        .filter_map(|record| {
            Some(Identity {
                namespace: record["namespace"].as_str()?.into(),
                item: record["catalogItemId"].as_str()?.into(),
                app: record["appName"].as_str().filter(|app| !app.is_empty())?.into(),
            })
        })
        .collect()
}

fn parse_playtime(body: &Value) -> HashMap<String, u64> {
    let items = body.as_array();
    items
        .into_iter()
        .flatten()
        .filter_map(|item| Some((item["artifactId"].as_str()?.into(), item["totalTime"].as_u64()?)))
        .collect()
}

fn catalog(identity: &Identity, bearer: Option<&str>) -> Result<Option<Game>> {
    let url = format!("{CATALOG}/{}/bulk/items", escape(&identity.namespace));
    let query = [
        ("id", identity.item.as_str()),
        ("includeMainGameDetails", "true"),
        ("country", "BR"),
        ("locale", Language::active().locale()),
    ];
    let body = http::get(&url, &query, bearer)?.ok()?;
    Ok(parse_item(identity, &body[&identity.item]))
}

/// Descarta DLC, trilhas sonoras, plugins e ferramentas da Unreal.
fn parse_item(identity: &Identity, item: &Value) -> Option<Game> {
    let categories: Vec<&str> =
        item["categories"].as_array()?.iter().filter_map(|category| category["path"].as_str()).collect();
    let has = |path: &str| categories.iter().any(|category| category.eq_ignore_ascii_case(path));
    let engine = item["compatibleApps"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|app| app.as_str().is_some_and(|app| app.starts_with("UE_")));
    let addon = !item["mainGameItem"].is_null() && !has("addons/launchable");
    if !has("applications") || has("digitalextras") || has("plugins") || has("plugins/engine") || engine || addon {
        return None;
    }
    let images = |kinds: &[&str]| -> Vec<String> {
        kinds
            .iter()
            .flat_map(|kind| {
                let list = item["keyImages"].as_array();
                list.into_iter().flatten().filter(move |image| image["type"].as_str() == Some(kind))
            })
            .filter_map(|image| image["url"].as_str())
            .filter(|url| url.starts_with("https://"))
            .map(|url| url.replace(' ', "%20"))
            .collect()
    };
    let mut game = super::game(identity, item["title"].as_str()?.trim().into());
    game.description = item["description"].as_str().unwrap_or_default().trim().into();
    game.developer = item["developer"].as_str().unwrap_or_default().into();
    game.art = Art {
        cover_urls: images(&["DieselStoreFrontTall", "DieselGameBoxTall", "OfferImageTall"]),
        hero_urls: images(&["DieselStoreFrontWide", "DieselGameBoxWide", "OfferImageWide", "DieselGameBox"]),
        logo_urls: images(&["ProductLogo", "DieselGameBoxLogo", "DieselGameBoxWideLogo"]),
        ..Art::default()
    };
    Some(game)
}

#[cfg(test)]
pub(super) fn save_test_session(storage: &Storage) {
    let session = Session {
        name: "Teste".into(),
        account_id: "conta".into(),
        access_token: "acesso-1".into(),
        refresh_token: "renova-1".into(),
        expires_at: now() + 7200,
    };
    storage.save_secret(SECRET, &session).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn identity() -> Identity {
        Identity { namespace: "n".into(), item: "i".into(), app: "App".into() }
    }

    #[test]
    fn extrai_codigo_da_pagina_ou_puro() {
        let code = "0123456789abcdef0123456789abcdef";
        let page = json!({ "redirectUrl": "x", "authorizationCode": code, "sid": null }).to_string();
        assert_eq!(extract_code(&page).unwrap(), code);
        assert_eq!(extract_code(&format!("  {code}\n")).unwrap(), code);
        assert!(extract_code(r#"{"authorizationCode":null}"#).is_err());
        assert!(extract_code("uma senha qualquer!").is_err());
    }

    #[test]
    fn filtra_o_que_nao_e_jogo() {
        let page = json!({ "records": [
            { "namespace": "ue", "catalogItemId": "1", "appName": "a" },
            { "namespace": "n", "catalogItemId": "2", "appName": "b", "sandboxType": "PRIVATE" },
            { "namespace": "n", "catalogItemId": "3", "appName": "" },
            { "namespace": "n", "catalogItemId": "4", "appName": "ok", "sandboxType": "PUBLIC" }] });
        assert_eq!(assets(&page).len(), 1);

        let item = |extra: Value| {
            let mut item = json!({ "title": "Jogo", "categories": [{ "path": "games" }, { "path": "applications" }],
                "keyImages": [{ "type": "OfferImageTall", "url": "https://x/b.jpg" }, { "type": "DieselGameBoxTall", "url": "https://x/a b.jpg" }] });
            item.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            parse_item(&identity(), &item)
        };
        let game = item(json!({})).unwrap();
        assert_eq!(game.art.cover_urls, ["https://x/a%20b.jpg", "https://x/b.jpg"]);
        assert!(item(json!({ "mainGameItem": { "id": "z" } })).is_none());
        assert!(item(json!({ "compatibleApps": ["UE_5.1"] })).is_none());
        assert!(item(json!({ "categories": [{ "path": "digitalextras" }, { "path": "applications" }] })).is_none());
    }
}
