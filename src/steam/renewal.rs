//! Renova o acesso à Steam sem pedir o QR code de novo, pelo mesmo caminho do site: o código que dura meses vira um
//! acesso de cerca de um dia para cada endereço da loja.
use crate::{http, language::translate, later, t};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::time::Duration;

const FINALIZE: &str = "https://login.steampowered.com/jwt/finalizelogin";
/// Onde a biblioteca é lida e onde a compra acontece. A sessão do app não vai para nenhum outro site.
pub(super) const STORE: &str = "store.steampowered.com";
pub(super) const CHECKOUT: &str = "checkout.steampowered.com";
/// Só isto pede o QR code de novo. Sem internet ou com a Steam fora do ar, a sessão continua boa.
const EXPIRED: &str = later!("a sessão da Steam expirou: conecte de novo pelo QR code");
/// Respostas da Steam para um código vencido, revogado ou que ela não aceita mais.
const REFUSED: [u64; 4] = [5, 15, 26, 27];

#[derive(Debug, PartialEq)]
pub(super) struct Access {
    pub store: String,
    pub checkout: String,
}

/// Envia um formulário e devolve a resposta com os cookies dela.
type Post<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> Result<(http::Reply, Vec<String>)>;

pub(super) fn expired() -> anyhow::Error {
    anyhow::anyhow!(translate(EXPIRED))
}

pub(super) fn renew(steamid: &str, refresh_token: &str) -> Result<Access> {
    renew_with(steamid, refresh_token, &|url, form| http::post_form_cookies(url, form, "https://steamcommunity.com"))
}

fn renew_with(steamid: &str, refresh_token: &str, post: Post) -> Result<Access> {
    let mut id = [0; 12];
    getrandom(&mut id)?;
    let id: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
    let form =
        [("nonce", refresh_token), ("sessionid", &id), ("redir", "https://steamcommunity.com/login/home/?goto=")];
    let reply = post(FINALIZE, &form)?.0.ok()?;
    if let Some(error) = reply["error"].as_u64() {
        if REFUSED.contains(&error) {
            return Err(expired());
        }
        bail!(t!("a Steam não renovou a sessão agora (erro {error}); tente de novo mais tarde", error));
    }
    let access = |host| transfer(&reply, host, steamid, post);
    Ok(Access { store: access(STORE)?, checkout: access(CHECKOUT)? })
}

/// Troca a autorização de um endereço pelo acesso dele, que vem em um cookie.
fn transfer(reply: &Value, host: &str, steamid: &str, post: Post) -> Result<String> {
    const TRIES: usize = 3;
    let missing = || t!("a Steam não renovou o acesso à loja; tente de novo mais tarde");
    let start = format!("https://{host}/");
    let transfers = reply["transfer_info"].as_array().into_iter().flatten();
    let (url, params) = transfers
        .filter_map(|transfer| Some((transfer["url"].as_str()?, &transfer["params"])))
        .find(|(url, _)| url.starts_with(&start))
        .with_context(missing)?;
    let param = |name: &str| params[name].as_str().with_context(missing);
    let form = [("steamID", steamid), ("nonce", param("nonce")?), ("auth", param("auth")?)];
    for attempt in 1..=TRIES {
        let token = post(url, &form).map(|(_, cookies)| cookies.iter().find_map(|cookie| login_token(cookie)));
        match token {
            Ok(Some(token)) => return Ok(token),
            Err(error) if attempt == TRIES => return Err(error),
            _ if attempt < TRIES => std::thread::sleep(Duration::from_millis(500)),
            _ => {}
        }
    }
    bail!(missing())
}

/// De `steamLoginSecure=<conta>||<acesso>; Path=/…`, com as barras escritas como `%7C`.
fn login_token(cookie: &str) -> Option<String> {
    let value = cookie.strip_prefix("steamLoginSecure=")?.split(';').next()?.replace("%7C", "|");
    let (_, token) = value.split_once("||")?;
    (!token.is_empty()).then(|| token.into())
}

fn getrandom(bytes: &mut [u8]) -> Result<()> {
    use ring::rand::{SecureRandom, SystemRandom};
    SystemRandom::new().fill(bytes).ok().context(t!("o sistema não gerou um número aleatório"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    fn answer(body: Value) -> Result<(http::Reply, Vec<String>)> {
        Ok((http::Reply { status: 200, body }, Vec::new()))
    }

    #[test]
    fn cada_endereco_recebe_o_seu_acesso() {
        let calls = RefCell::new(Vec::new());
        let access = renew_with("765", "longo", &|url, form| {
            calls.borrow_mut().push(url.to_string());
            if url == FINALIZE {
                assert_eq!(form[0], ("nonce", "longo"));
                let to = |host: &str| {
                    json!({ "url": format!("https://{host}/login/settoken"),
                    "params": { "nonce": host, "auth": "a" } })
                };
                let hosts = ["steam.tv", "store.steampowered.com.outro.site", STORE, CHECKOUT];
                return answer(json!({ "steamID": "765", "transfer_info": hosts.map(to) }));
            }
            assert_eq!(form[0], ("steamID", "765"));
            let cookie = format!("steamLoginSecure=765%7C%7C{}; Path=/; Secure", form[1].1);
            Ok((http::Reply { status: 200, body: json!({ "result": 1 }) }, vec!["outro=1".into(), cookie]))
        });
        assert_eq!(access.unwrap(), Access { store: STORE.into(), checkout: CHECKOUT.into() });
        assert_eq!(calls.borrow().len(), 3, "nenhum outro site recebe a sessão");
    }

    #[test]
    fn so_a_recusa_pede_o_qr_code() {
        let error = |body: Value| renew_with("765", "longo", &|_, _| answer(body.clone())).unwrap_err().to_string();
        assert!(error(json!({ "success": false, "error": 15 })).contains("QR code"));
        assert!(!error(json!({ "success": false, "error": 20 })).contains("QR code"));
        assert!(!error(json!({ "transfer_info": [] })).contains("QR code"));
        let offline = renew_with("765", "longo", &|_, _| bail!("sem conexão")).unwrap_err();
        assert_eq!(offline.to_string(), "sem conexão");
    }

    /// A Steam de verdade, com um código inventado: confere o endereço e o formato da recusa.
    #[test]
    #[ignore = "precisa de internet"]
    fn a_steam_recusa_um_codigo_inventado() {
        // O formato é o de um código de verdade, com uma assinatura que não vale.
        const INVENTED: &str = "eyJhbGciOiJFZERTQSJ9.eyJzdWIiOiI3NjU2MTE5Nzk2MDI4NzkzMCIsImV4cCI6MTg5MDAwMDAwMH0.AAAA";
        assert!(renew("76561197960287930", INVENTED).unwrap_err().to_string().contains("QR code"));
    }
}
