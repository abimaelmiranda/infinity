//! Ensaios com arquivos gerados no teste e servidor local; exigem o binário aria2.
use super::{Input, Policy, Status};
use crate::download_center::engine::Engine;
use ring::digest::{SHA1_FOR_LEGACY_USE_ONLY, digest};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

fn binary() -> PathBuf {
    std::env::var_os("INFINITY_ARIA2").map(PathBuf::from).expect("INFINITY_ARIA2 deve apontar para aria2c")
}

fn server(data: Vec<u8>, delay: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let data = Arc::new(data);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let data = data.clone();
            thread::spawn(move || {
                let mut stream = stream;
                let mut lines = BufReader::new(&stream).lines();
                let Some(Ok(request)) = lines.next() else { return };
                let mut range = None;
                for line in lines.map_while(Result::ok) {
                    if line.is_empty() {
                        break;
                    }
                    if let Some((_, value)) = line.split_once(':').filter(|(key, _)| key.eq_ignore_ascii_case("Range"))
                    {
                        range = value.trim().strip_prefix("bytes=").and_then(|value| value.split_once('-')).map(
                            |(start, end)| {
                                (
                                    start.parse::<usize>().unwrap_or(0),
                                    end.parse::<usize>().unwrap_or(data.len() - 1).min(data.len() - 1),
                                )
                            },
                        );
                    }
                }
                let (start, end) = range.unwrap_or((0, data.len() - 1));
                if start > end {
                    return;
                }
                let head = if range.is_some() {
                    format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\n", data.len())
                } else {
                    "HTTP/1.1 200 OK\r\n".into()
                };
                if write!(stream,"{head}Content-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"fixture\"\r\nConnection: close\r\n\r\n",end-start+1).is_err() || request.starts_with("HEAD") { return; }
                for chunk in data[start..=end].chunks(16 * 1024) {
                    if stream.write_all(chunk).is_err() {
                        break;
                    }
                    if delay {
                        thread::sleep(Duration::from_millis(10));
                    }
                }
            });
        }
    });
    format!("http://{address}/fixture.bin")
}

fn until(engine: &Engine, gid: &str, predicate: impl Fn(&super::Item) -> bool) -> super::Item {
    let started = Instant::now();
    loop {
        let items = engine.list().unwrap();
        if let Some(item) = items.iter().find(|item| item.gid == gid) {
            assert_ne!(item.status, Status::Error, "aria2: {:?}", item);
            if predicate(item) {
                return item.clone();
            }
        }
        assert!(started.elapsed() < Duration::from_secs(30), "aria2 não chegou ao estado esperado: {items:?}");
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "precisa do binário aria2 indicado em INFINITY_ARIA2"]
fn http_pausa_continua_e_reabre_sessao() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let out = temp.path().join("output");
    let data: Vec<u8> = (0..(4 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
    let url = server(data.clone(), true);
    let engine = Engine::start(&binary(), &state, &out, Policy::default()).unwrap();
    let gid = engine.add(&Input::Link(url), &out, Policy::default()).unwrap();
    until(&engine, &gid, |item| item.status == Status::Active && item.done > 0);
    engine.rpc("forcePause", vec![serde_json::json!(gid)]).unwrap();
    let paused = until(&engine, &gid, |item| item.status == Status::Paused);
    assert!(paused.done < paused.total);
    engine.save().unwrap();
    drop(engine);
    let engine = Engine::start(&binary(), &state, &out, Policy::default()).unwrap();
    let current = until(&engine, &gid, |item| {
        matches!(item.status, Status::Paused | Status::Active | Status::Waiting | Status::Complete)
    });
    if current.status == Status::Paused {
        engine.rpc("unpause", vec![serde_json::json!(gid)]).unwrap();
    }
    until(&engine, &gid, |item| item.status == Status::Complete);
    assert_eq!(fs::read(out.join("fixture.bin")).unwrap(), data);
}

fn torrent_info(data: &[u8]) -> Vec<u8> {
    let mut info = format!(
        "d6:lengthi{}e4:name11:fixture.bin12:piece lengthi16384e6:pieces{}:",
        data.len(),
        data.len().div_ceil(16384) * 20
    )
    .into_bytes();
    for piece in data.chunks(16384) {
        info.extend_from_slice(digest(&SHA1_FOR_LEGACY_USE_ONLY, piece).as_ref());
    }
    info.extend_from_slice(b"7:privatei1ee");
    info
}

fn torrent(url: &str, data: &[u8]) -> Vec<u8> {
    let info = torrent_info(data);
    let tracker = format!("{}/announce", url.rsplit_once('/').unwrap().0);
    let mut result = format!("d8:announce{}:{tracker}4:info", tracker.len()).into_bytes();
    result.extend_from_slice(&info);
    result.extend_from_slice(format!("8:url-list{}:{url}e", url.len()).as_bytes());
    result
}

#[test]
#[ignore = "precisa do binário aria2 indicado em INFINITY_ARIA2"]
fn torrent_local_confere_as_partes() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let out = temp.path().join("output");
    let data = vec![123; 65536];
    let url = server(data.clone(), false);
    let file = temp.path().join("fixture.torrent");
    fs::write(&file, torrent(&url, &data)).unwrap();
    let engine = Engine::start(&binary(), &state, &out, Policy::default()).unwrap();
    let gid = engine.add(&Input::Torrent(file), &out, Policy::default()).unwrap();
    until(&engine, &gid, |item| item.status == Status::Complete);
    assert_eq!(fs::read(out.join("fixture.bin")).unwrap(), data);
}

#[test]
#[ignore = "precisa do binário aria2 indicado em INFINITY_ARIA2"]
fn http_usa_conexoes_paralelas() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("output");
    let data = vec![31; 16 * 1024 * 1024];
    let url = server(data.clone(), true);
    let engine = Engine::start(&binary(), &temp.path().join("state"), &out, Policy::default()).unwrap();
    let gid = engine.add(&Input::Link(url), &out, Policy::default()).unwrap();
    until(&engine, &gid, |item| item.peers > 1);
    until(&engine, &gid, |item| item.status == Status::Complete);
    assert_eq!(fs::read(out.join("fixture.bin")).unwrap(), data);
}

#[test]
#[ignore = "precisa do binário aria2 indicado em INFINITY_ARIA2"]
fn magnet_com_metadados_guardados_baixa_o_conteudo() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("output");
    fs::create_dir(&out).unwrap();
    let data = vec![77; 65536];
    let url = server(data.clone(), false);
    let info = torrent_info(&data);
    let hash: String =
        digest(&SHA1_FOR_LEGACY_USE_ONLY, &info).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    fs::write(out.join(format!("{hash}.torrent")), torrent(&url, &data)).unwrap();
    let engine = Engine::start(&binary(), &temp.path().join("state"), &out, Policy::default()).unwrap();
    engine.add(&Input::Link(format!("magnet:?xt=urn:btih:{hash}")), &out, Policy::default()).unwrap();
    let started = Instant::now();
    loop {
        if fs::read(out.join("fixture.bin")).is_ok_and(|bytes| bytes == data) {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "aria2 não carregou os metadados do magnet: {:?}",
            engine.list().unwrap()
        );
        thread::sleep(Duration::from_millis(100));
    }
}
