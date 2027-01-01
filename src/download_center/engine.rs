//! Cliente JSON-RPC privado do aria2. O processo termina junto com o Infinity e mantém a fila em disco.
use super::{Input, Item, Policy, Status};
use crate::{system::process, t};
use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

pub struct Engine {
    child: Child,
    endpoint: String,
    token: String,
    client: ureq::Agent,
}

impl Engine {
    pub fn start(program: &Path, root: &Path, destination: &Path, policy: Policy) -> Result<Self> {
        fs::create_dir_all(root)?;
        fs::create_dir_all(destination)?;
        let session = root.join("session.txt");
        if !session.exists() {
            fs::write(&session, "")?;
        }
        let secret = random_hex()?;
        let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
        let mut command = Command::new(program);
        command
            .current_dir(root)
            .args([
                "--no-conf=true",
                "--enable-rpc=true",
                "--rpc-listen-all=false",
                "--rpc-allow-origin-all=false",
                "--rpc-max-request-size=16M",
                "--continue=true",
                "--always-resume=true",
                "--allow-overwrite=false",
                "--auto-file-renaming=true",
                "--split=8",
                "--max-connection-per-server=8",
                "--min-split-size=4M",
                "--file-allocation=none",
                "--save-session-interval=5",
                "--auto-save-interval=5",
                "--max-download-result=200",
                "--bt-save-metadata=true",
                "--bt-load-saved-metadata=true",
                "--rpc-save-upload-metadata=true",
                "--follow-torrent=false",
                "--bt-enable-lpd=false",
                "--quiet=true",
                "--check-certificate=true",
            ])
            .arg(format!("--rpc-listen-port={port}"))
            .arg(format!("--rpc-secret={secret}"))
            .arg(format!("--stop-with-process={}", std::process::id()))
            .arg(format!("--dir={}", destination.display()))
            .arg(format!("--input-file={}", session.display()))
            .arg(format!("--save-session={}", session.display()))
            .arg(format!("--dht-file-path={}", root.join("dht.dat").display()))
            .arg(format!("--dht-file-path6={}", root.join("dht6.dat").display()))
            .arg(format!("--max-concurrent-downloads={}", policy.concurrent.clamp(1, 8)))
            .arg(format!("--max-overall-download-limit={}M", policy.download_limit))
            .arg(format!("--max-overall-upload-limit={}M", policy.upload_limit))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        process::hide_window(&mut command);
        let child = command.spawn().context(t!("O motor de downloads não abriu"))?;
        let client = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(3)))
            .http_status_as_error(false)
            .build()
            .into();
        let mut engine = Self {
            child,
            endpoint: format!("http://127.0.0.1:{port}/jsonrpc"),
            token: format!("token:{secret}"),
            client,
        };
        for _ in 0..30 {
            if engine.child.try_wait()?.is_some() {
                bail!(t!("O motor de downloads fechou antes de iniciar"));
            }
            if engine.rpc("getVersion", vec![]).is_ok() {
                return Ok(engine);
            }
            thread::sleep(Duration::from_millis(100));
        }
        bail!(t!("O motor de downloads não respondeu"))
    }

    pub fn rpc(&self, method: &str, params: Vec<Value>) -> Result<Value> {
        let mut args = vec![json!(self.token)];
        args.extend(params);
        let mut response = self
            .client
            .post(&self.endpoint)
            .send_json(json!({"jsonrpc":"2.0", "id":"infinity", "method":format!("aria2.{method}"), "params":args}))
            .map_err(crate::http::network)?;
        let body: Value = response.body_mut().read_json().map_err(crate::http::network)?;
        if let Some(result) = body.get("result") {
            return Ok(result.clone());
        }
        // Não mostra endereços ou valores secretos que o servidor possa ter incluído no erro.
        let code = body["error"]["code"].as_i64().unwrap_or_default();
        bail!(t!("O motor recusou a operação (código {code})", code))
    }

    pub fn add(&self, input: &Input, folder: &Path, policy: Policy) -> Result<String> {
        let mut options = json!({"dir": folder.to_string_lossy(), "continue":"true"});
        if input.torrent() && !policy.seed {
            options["seed-time"] = json!("0");
        }
        let value = match input {
            Input::Link(link) => self.rpc("addUri", vec![json!([link]), options])?,
            Input::Torrent(path) => {
                if fs::metadata(path)?.len() > 8 * 1024 * 1024 {
                    bail!(t!("O arquivo torrent é grande demais"));
                }
                let bytes = fs::read(path)?;
                self.rpc("addTorrent", vec![json!(STANDARD.encode(bytes)), json!([]), options])?
            }
        };
        value.as_str().map(String::from).context(t!("O motor não devolveu o identificador do download"))
    }

    pub fn apply_policy(&self, policy: Policy) -> Result<()> {
        self.rpc(
            "changeGlobalOption",
            vec![json!({
                "max-concurrent-downloads": policy.concurrent.clamp(1,8).to_string(),
                "max-overall-download-limit": format!("{}M",policy.download_limit),
                "max-overall-upload-limit": format!("{}M",policy.upload_limit),
            })],
        )
        .map(drop)
    }

    pub fn list(&self) -> Result<Vec<Item>> {
        let keys = json!([
            "gid",
            "status",
            "totalLength",
            "completedLength",
            "downloadSpeed",
            "uploadSpeed",
            "connections",
            "numSeeders",
            "seeder",
            "dir",
            "files",
            "bittorrent",
            "errorCode",
            "followedBy"
        ]);
        let active = self.rpc("tellActive", vec![keys.clone()])?;
        let waiting = self.rpc("tellWaiting", vec![json!(0), json!(1000), keys.clone()])?;
        let stopped = self.rpc("tellStopped", vec![json!(0), json!(1000), keys])?;
        Ok([active, waiting, stopped]
            .iter()
            .flat_map(|value| value.as_array().into_iter().flatten())
            .filter_map(parse)
            .collect())
    }

    pub fn alive(&mut self) -> bool {
        self.child.try_wait().is_ok_and(|status| status.is_none())
    }

    pub fn save(&self) -> Result<()> {
        self.rpc("saveSession", vec![]).map(drop)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        _ = self.save();
        _ = self.rpc("shutdown", vec![]);
        for _ in 0..10 {
            if self.child.try_wait().is_ok_and(|status| status.is_some()) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

pub(super) fn random_hex() -> Result<String> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| anyhow::anyhow!(t!("Não foi possível criar a chave de conexão local")))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn parse(value: &Value) -> Option<Item> {
    let text = |key: &str| value[key].as_str().unwrap_or_default();
    let number = |key: &str| text(key).parse().unwrap_or(0);
    let status = match text("status") {
        "active" if text("seeder") == "true" => Status::Seeding,
        "active" => Status::Active,
        "waiting" => Status::Waiting,
        "paused" => Status::Paused,
        "complete" => Status::Complete,
        "error" => Status::Error,
        _ => return None,
    };
    let gid = value["gid"].as_str()?.to_string();
    let files = &value["files"];
    let name = value["bittorrent"]["info"]["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or_else(|| {
            files[0]["path"]
                .as_str()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
        })
        .map(str::to_string)
        .or_else(|| files[0]["uris"][0]["uri"].as_str().and_then(Input::link).map(|input| input.name()))
        .unwrap_or_else(|| t!("Preparando arquivo").into());
    Some(Item {
        gid,
        status,
        name,
        total: number("totalLength"),
        done: number("completedLength"),
        download_speed: number("downloadSpeed"),
        upload_speed: number("uploadSpeed"),
        peers: number("connections"),
        seeders: number("numSeeders"),
        torrent: value.get("bittorrent").is_some(),
        folder: PathBuf::from(text("dir")),
        error_code: text("errorCode").into(),
        followed_by: value["followedBy"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entende_progresso_do_torrent() {
        let item = parse(&json!({"gid":"abc","status":"active","totalLength":"1000","completedLength":"400","downloadSpeed":"50","uploadSpeed":"10","numSeeders":"3","dir":"D:/downloads","bittorrent":{"info":{"name":"Teste"}}})).unwrap();
        assert_eq!(item.name, "Teste");
        assert_eq!(item.fraction(), 0.4);
        assert!(item.torrent);
        assert_eq!(item.seeders, 3);
    }
}
