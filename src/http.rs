use crate::{
    download::{Download, Phase},
    t,
};
use anyhow::{Result, anyhow, bail};
use ring::digest::{Context, SHA256};
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent("Infinity/0.1")
            .http_status_as_error(false)
            .build()
            .into()
    })
}

/// Erro sem a URL: algumas levam token na query e não podem ir para a tela ou log.
pub fn network(error: ureq::Error) -> anyhow::Error {
    match error {
        ureq::Error::Timeout(_) => anyhow!(t!("a conexão demorou demais")),
        ureq::Error::HostNotFound => anyhow!(t!("sem conexão com a internet")),
        _ => anyhow!(t!("falha de rede")),
    }
}

/// Deixa um texto seguro para entrar em um endereço.
pub(crate) fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

pub struct Reply {
    pub status: u16,
    pub body: Value,
}

impl Reply {
    pub fn ok(self) -> Result<Value> {
        if !(200..300).contains(&self.status) {
            bail!(t!("o servidor respondeu {status}", status = self.status));
        }
        Ok(self.body)
    }
}

fn read(mut response: ureq::http::Response<ureq::Body>) -> Result<Reply> {
    let status = response.status().as_u16();
    let bytes = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(network)?;
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Ok(Reply { status, body })
}

/// GET com novas tentativas em 429 e 5xx.
pub fn get(url: &str, query: &[(&str, &str)], bearer: Option<&str>) -> Result<Reply> {
    match bearer {
        Some(token) => get_with(url, query, &[("Authorization", &format!("Bearer {token}"))]),
        None => get_with(url, query, &[]),
    }
}

pub fn get_with(url: &str, query: &[(&str, &str)], headers: &[(&str, &str)]) -> Result<Reply> {
    for attempt in 1..=4 {
        let mut request = agent().get(url).query_pairs(query.iter().copied());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let reply = read(request.call().map_err(network)?)?;
        if attempt < 4 && (reply.status == 429 || reply.status >= 500) {
            std::thread::sleep(Duration::from_secs(attempt * 2));
            continue;
        }
        return Ok(reply);
    }
    unreachable!()
}

pub fn post_json(url: &str, body: &Value) -> Result<Reply> {
    read(agent().post(url).send_json(body).map_err(network)?)
}

/// Endereço final depois dos redirecionamentos.
pub fn final_url(url: &str) -> Result<Option<String>> {
    use ureq::ResponseExt;
    let response = agent().get(url).call().map_err(network)?;
    Ok(response.status().is_success().then(|| response.get_uri().to_string()))
}

pub fn post_form(url: &str, form: &[(&str, &str)], authorization: Option<&str>) -> Result<Reply> {
    let mut request = agent().post(url);
    if let Some(value) = authorization {
        request = request.header("Authorization", value);
    }
    read(request.send_form(form.iter().copied()).map_err(network)?)
}

/// Para as páginas que respondem com cookies: envia o formulário como se viesse de `origin`.
pub fn post_form_cookies(url: &str, form: &[(&str, &str)], origin: &str) -> Result<(Reply, Vec<String>)> {
    let request = agent().post(url).header("Origin", origin).header("Referer", &format!("{origin}/"));
    let response = request.send_form(form.iter().copied()).map_err(network)?;
    let cookies = response.headers().get_all("set-cookie").iter();
    let cookies = cookies.filter_map(|cookie| Some(cookie.to_str().ok()?.to_string())).collect();
    Ok((read(response)?, cookies))
}

/// Grava em `path` avisando o andamento e devolve o SHA-256. `None` quando foi cancelado.
pub fn download(
    url: &str,
    path: &Path,
    cancel: &AtomicBool,
    notify: &mut dyn FnMut(Download),
) -> Result<Option<String>> {
    // O limite comum, de segundos, não serve para um arquivo grande.
    let request = agent().get(url).config().timeout_global(Some(Duration::from_secs(2 * 60 * 60))).build();
    let mut response = request.call().map_err(network)?;
    if !response.status().is_success() {
        bail!(t!("o servidor respondeu {status}", status = response.status().as_u16()));
    }
    let total = response.body().content_length().unwrap_or(0);
    let mut reader = response.body_mut().with_config().limit(2 << 30).reader();
    let mut file = File::create(path)?;
    let mut digest = Context::new(&SHA256);
    let mut buffer = vec![0; 128 * 1024];
    let (mut done, mut seen, mut since) = (0u64, 0u64, Instant::now());
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let count = reader.read(&mut buffer).map_err(|_| anyhow!(t!("a conexão caiu no meio do download")))?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        digest.update(&buffer[..count]);
        done += count as u64;
        let elapsed = since.elapsed();
        if elapsed >= Duration::from_millis(500) {
            let speed = ((done - seen) as f64 / elapsed.as_secs_f64()) as u64;
            let fraction = if total > 0 { done as f32 / total as f32 } else { 0. };
            notify(Download { phase: Phase::Downloading, fraction, total, speed });
            (seen, since) = (done, Instant::now());
        }
    }
    if total > 0 && done != total {
        bail!(t!("o download veio incompleto"));
    }
    Ok(Some(digest.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect()))
}

pub fn bytes(url: &str) -> Result<Vec<u8>> {
    let mut response = agent().get(url).call().map_err(network)?;
    if !response.status().is_success() {
        bail!(t!("o servidor respondeu {status}", status = response.status().as_u16()));
    }
    response.body_mut().with_config().limit(32 * 1024 * 1024).read_to_vec().map_err(network)
}
