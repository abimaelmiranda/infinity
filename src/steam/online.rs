//! Login por QR code e biblioteca completa da conta. Mesmo fluxo do Hatband, mas por
//! HTTPS em vez do SteamKit: a senha nunca passa por aqui.
use crate::{http, language::Language, model::now, steam::renewal, storage::Storage, system::browser::Cookie, t};
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Mutex, time::Duration};

const AUTH: &str = "https://api.steampowered.com/IAuthenticationService";
const OWNED: &str = "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/";
const ACHIEVEMENTS: &str = "https://api.steampowered.com/IPlayerService/GetTopAchievementsForGames/v1/";
const SECRET: &str = "steam";
/// Tempo que a sessão precisa ter pela frente para uma compra não parar no meio.
const PURCHASE: u64 = 60 * 60;
/// Entra como o site. O acesso do programa da Steam só se renova pela conexão dele, que não temos.
const PLATFORM_WEB: u8 = 2;

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub account: String,
    pub steamid: String,
    access_token: String,
    /// O acesso à página de pagamento, separado do da loja. Sessões antigas não têm.
    #[serde(default)]
    checkout_token: String,
    refresh_token: String,
}

pub struct Login {
    pub challenge_url: String,
    client_id: String,
    request_id: String,
    pub interval: Duration,
}

pub enum Poll {
    Waiting,
    /// A Steam troca o QR de tempos em tempos.
    NewCode,
    Done(Session),
}

fn call(method: &str, input: Value) -> Result<Value> {
    let url = format!("{AUTH}/{method}/v1/");
    let mut body = http::post_form(&url, &[("input_json", &input.to_string())], None)?.ok()?;
    Ok(body["response"].take())
}

/// A Steam manda inteiros de 64 bits ora como texto, ora como número.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn begin_login() -> Result<Login> {
    let reply = call(
        "BeginAuthSessionViaQR",
        json!({
            "device_friendly_name": "Infinity",
            "platform_type": PLATFORM_WEB,
            "device_details": { "device_friendly_name": "Infinity", "platform_type": PLATFORM_WEB },
            "website_id": "Community",
        }),
    )?;
    Ok(Login {
        challenge_url: text(&reply["challenge_url"]).context(t!("a Steam não devolveu o QR code"))?,
        client_id: text(&reply["client_id"]).context(t!("a Steam não iniciou o login"))?,
        request_id: text(&reply["request_id"]).context(t!("a Steam não iniciou o login"))?,
        interval: Duration::from_secs_f64(reply["interval"].as_f64().unwrap_or(5.).clamp(1., 30.)),
    })
}

impl Login {
    pub fn poll(&mut self) -> Result<Poll> {
        let reply =
            call("PollAuthSessionStatus", json!({ "client_id": self.client_id, "request_id": self.request_id }))?;
        self.apply(&reply)
    }

    fn apply(&mut self, reply: &Value) -> Result<Poll> {
        if let Some(refresh_token) = text(&reply["refresh_token"]) {
            return Ok(Poll::Done(Session {
                account: text(&reply["account_name"]).unwrap_or_else(|| "Steam".into()),
                steamid: claims(&refresh_token)
                    .and_then(|claims| text(&claims["sub"]))
                    .context(t!("a Steam não identificou a conta"))?,
                // O primeiro uso pede os acessos da loja, como qualquer renovação.
                access_token: String::new(),
                checkout_token: String::new(),
                refresh_token,
            }));
        }
        // Resposta vazia: o QR expirou ou foi recusado no celular.
        if reply.as_object().is_none_or(|fields| fields.is_empty()) {
            bail!(t!("o QR code expirou ou foi recusado"));
        }
        if let Some(id) = text(&reply["new_client_id"]) {
            self.client_id = id;
        }
        if let Some(url) = text(&reply["new_challenge_url"]) {
            self.challenge_url = url;
            return Ok(Poll::NewCode);
        }
        Ok(Poll::Waiting)
    }
}

/// Lê o conteúdo do JWT para saber conta e validade. Não valida assinatura.
fn claims(token: &str) -> Option<Value> {
    let payload = token.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?).ok()
}

fn expired(token: &str) -> bool {
    expires_within(token, 60)
}

fn expires_within(token: &str, seconds: u64) -> bool {
    claims(token).and_then(|claims| claims["exp"].as_u64()).is_none_or(|exp| exp < now() + seconds)
}

pub fn save(storage: &Storage, session: &Session) -> Result<()> {
    storage.save_secret(SECRET, session)
}

pub fn connected(storage: &Storage) -> bool {
    storage.has_secret(SECRET)
}

pub fn disconnect(storage: &Storage) -> Result<()> {
    storage.delete_secret(SECRET)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Owned {
    pub appid: u32,
    pub name: String,
    pub minutes: u64,
    pub last: u64,
}

/// Número curto da conta conectada, usado nos nomes de arquivo da Steam.
pub fn account(storage: &Storage) -> Option<u32> {
    let session = storage.load_secret::<Session>(SECRET).ok()??;
    // A parte baixa do SteamID de 64 bits.
    session.steamid.parse::<u64>().ok().map(|id| id as u32)
}

/// O que faz a página da loja abrir já na conta conectada; vazio quando não há uma.
pub fn shop_cookies(storage: &Storage) -> Result<Vec<Cookie>> {
    let session = storage.load_secret::<Session>(SECRET).context(t!("conecte a conta de novo"))?;
    let Some(mut session) = session else { return Ok(Vec::new()) };
    if expires_within(&session.access_token, PURCHASE) {
        refresh(storage, &mut session)?;
    }
    let checkout = [&session.checkout_token, &session.access_token].into_iter().find(|token| !token.is_empty());
    let cookie = |host, token: &str| {
        let value = format!("{}%7C%7C{token}", session.steamid);
        Cookie { host, name: "steamLoginSecure", value }
    };
    let checkout = checkout.map(|token| cookie(renewal::CHECKOUT, token));
    Ok(checkout.into_iter().chain([cookie(renewal::STORE, &session.access_token)]).collect())
}

/// Faz o pedido com a sessão guardada, renovando o acesso quando vence. `None` quando não há conta conectada.
fn authorized(storage: &Storage, request: impl Fn(&Session) -> Result<http::Reply>) -> Result<Option<Value>> {
    let session = storage.load_secret::<Session>(SECRET).context(t!("conecte a conta de novo"))?;
    let Some(mut session) = session else { return Ok(None) };
    let mut fresh = false;
    if expired(&session.access_token) {
        refresh(storage, &mut session)?;
        fresh = true;
    }
    let mut reply = request(&session)?;
    if matches!(reply.status, 401 | 403) && !fresh {
        refresh(storage, &mut session)?;
        reply = request(&session)?;
    }
    reply.ok().map(Some)
}

/// `None` quando não há conta conectada.
pub fn owned(storage: &Storage) -> Result<Option<Vec<Owned>>> {
    authorized(storage, request_owned)?.map(|body| parse_owned(&body)).transpose()
}

/// Conquistas desbloqueadas pela conta, sem data. `None` quando não há conta conectada.
pub fn achievements(storage: &Storage, appid: u32) -> Result<Option<BTreeMap<u32, u64>>> {
    let appid = appid.to_string();
    let body = authorized(storage, |session| {
        let query = [
            ("access_token", &*session.access_token),
            ("steamid", &session.steamid),
            ("max_achievements", "10000"),
            ("appids[0]", &appid),
        ];
        http::get(ACHIEVEMENTS, &query, None)
    })?;
    body.map(|body| parse_achievements(&body)).transpose()
}

fn parse_achievements(body: &Value) -> Result<BTreeMap<u32, u64>> {
    let game = body["response"]["games"].get(0).context(t!("a Steam não devolveu o progresso"))?;
    let unlocked = game["achievements"].as_array().into_iter().flatten();
    let key = |item: &Value| Some((item["statid"].as_u64()? * 256 + item["bit"].as_u64()?) as u32);
    Ok(unlocked.filter_map(|item| Some((key(item)?, 0))).collect())
}

fn request_owned(session: &Session) -> Result<http::Reply> {
    http::get(
        OWNED,
        &[
            ("access_token", &session.access_token),
            ("steamid", &session.steamid),
            ("include_appinfo", "true"),
            ("include_played_free_games", "true"),
            ("include_free_sub", "true"),
            ("language", Language::active().steam()),
        ],
        None,
    )
}

fn refresh(storage: &Storage, session: &mut Session) -> Result<()> {
    // Quem esperou a vez aproveita o que a outra thread já renovou.
    static RENEWING: Mutex<()> = Mutex::new(());
    let _turn = RENEWING.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some(saved) = storage.load_secret::<Session>(SECRET)?
        && saved.access_token != session.access_token
    {
        *session = saved;
        return Ok(());
    }
    if expired(&session.refresh_token) {
        return Err(renewal::expired());
    }
    let access = renewal::renew(&session.steamid, &session.refresh_token)?;
    (session.access_token, session.checkout_token) = (access.store, access.checkout);
    save(storage, session)
}

fn parse_owned(body: &Value) -> Result<Vec<Owned>> {
    let response = &body["response"];
    let count = response["game_count"].as_u64().context(t!("a Steam não devolveu a biblioteca"))?;
    let games: Vec<Owned> = response["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|game| {
            Some(Owned {
                appid: game["appid"].as_u64()? as u32,
                name: game["name"].as_str()?.trim().to_string(),
                minutes: game["playtime_forever"].as_u64().unwrap_or(0),
                last: game["rtime_last_played"].as_u64().unwrap_or(0),
            })
        })
        .collect();
    if count > 0 && games.is_empty() {
        bail!(t!("a Steam informou {count} jogos, mas não mandou a lista", count));
    }
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jwt(claims: Value) -> String {
        format!("x.{}.y", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    fn login() -> Login {
        Login { challenge_url: "a".into(), client_id: "1".into(), request_id: "r".into(), interval: Duration::ZERO }
    }

    #[test]
    fn acompanha_o_qr_ate_o_login() {
        let mut login = login();
        assert!(matches!(login.apply(&json!({ "had_remote_interaction": false })).unwrap(), Poll::Waiting));
        let new = json!({ "new_client_id": "2", "new_challenge_url": "b" });
        assert!(matches!(login.apply(&new).unwrap(), Poll::NewCode));
        assert_eq!((login.client_id.as_str(), login.challenge_url.as_str()), ("2", "b"));
        let done = json!({ "refresh_token": jwt(json!({ "sub": "765" })), "access_token": "t", "account_name": "eu" });
        let Poll::Done(session) = login.apply(&done).unwrap() else { panic!() };
        assert_eq!((session.steamid.as_str(), session.account.as_str()), ("765", "eu"));
        assert!(login.apply(&json!({})).is_err());
    }

    #[test]
    fn validade_do_token() {
        assert!(expired(""));
        assert!(expired(&jwt(json!({ "exp": 1 }))));
        assert!(!expired(&jwt(json!({ "exp": now() + 3600 }))));
    }

    #[test]
    fn conquistas_da_conta() {
        let body = json!({ "response": { "games": [{ "appid": 1, "achievements": [{ "statid": 1, "bit": 5 }] }] } });
        assert_eq!(parse_achievements(&body).unwrap(), BTreeMap::from([(261, 0)]));
        assert!(parse_achievements(&json!({ "response": { "games": [{ "appid": 1 }] } })).unwrap().is_empty());
        assert!(parse_achievements(&json!({ "response": {} })).is_err());
    }

    #[test]
    fn biblioteca_da_conta() {
        let body = json!({ "response": { "game_count": 1, "games": [
            { "appid": 620, "name": "Portal 2", "playtime_forever": 90, "rtime_last_played": 7 }] } });
        assert_eq!(parse_owned(&body).unwrap()[0].minutes, 90);
        assert!(parse_owned(&json!({ "response": {} })).is_err());
        assert!(parse_owned(&json!({ "response": { "game_count": 0 } })).unwrap().is_empty());
        assert!(parse_owned(&json!({ "response": { "game_count": 3 } })).is_err());
    }

    #[test]
    fn a_loja_abre_na_conta_conectada() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        assert!(shop_cookies(&storage).unwrap().is_empty(), "sem conta, a página pede o login");
        let access_token = jwt(json!({ "exp": now() + 2 * PURCHASE }));
        let mut session = Session {
            account: "eu".into(),
            steamid: "765".into(),
            access_token: access_token.clone(),
            checkout_token: "pagar".into(),
            refresh_token: "r".into(),
        };
        save(&storage, &session).unwrap();
        let cookies = shop_cookies(&storage).unwrap();
        let value = |cookies: &[Cookie], host| cookies.iter().find(|cookie| cookie.host == host).unwrap().value.clone();
        assert_eq!(value(&cookies, renewal::STORE), format!("765%7C%7C{access_token}"));
        assert_eq!(value(&cookies, renewal::CHECKOUT), "765%7C%7Cpagar");
        // Uma sessão de antes desta separação usa o mesmo acesso nos dois.
        session.checkout_token.clear();
        save(&storage, &session).unwrap();
        let old = shop_cookies(&storage).unwrap();
        disconnect(&storage).unwrap();
        assert_eq!(value(&old, renewal::CHECKOUT), format!("765%7C%7C{access_token}"));
    }
}
