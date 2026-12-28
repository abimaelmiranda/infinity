//! Conquistas: a lista de cada jogo é pública; o que foi desbloqueado vem do cache da própria Steam
//! ou, sem ele, da conta conectada.
use super::{local, online};
use crate::{
    achievements::{Achievement, Board, FRESH, Unlocked, cached},
    http,
    language::Language,
    storage::Storage,
    t,
};
use anyhow::{Context, Result};
use serde_json::Value;
use std::{collections::BTreeMap, fs};

const LIST: &str = "https://api.steampowered.com/IPlayerService/GetGameAchievements/v1/";
/// Vazia quando o jogo não tem conquistas na Steam.
pub fn list(storage: &Storage, appid: u32) -> Result<Vec<Achievement>> {
    let file = format!("list-{}.json", Language::active().steam());
    cached(&Board::Steam(appid).folder(storage).join(file), FRESH, || download(appid))
}

fn download(appid: u32) -> Result<Vec<Achievement>> {
    let query = [("appid", &*appid.to_string()), ("language", Language::active().steam())];
    Ok(parse_list(&http::get(LIST, &query, None)?.ok()?))
}

fn parse_list(body: &Value) -> Vec<Achievement> {
    let text = |value: &Value| value.as_str().unwrap_or_default().trim().to_string();
    let items = body["response"]["achievements"].as_array();
    items
        .into_iter()
        .flatten()
        .filter(|item| !item["archived"].as_bool().unwrap_or(false))
        .filter_map(|item| {
            Some(Achievement {
                id: item["internal_name"].as_str()?.into(),
                key: item["internal_key"].as_u64()? as u32,
                title: text(&item["localized_name"]),
                about: text(&item["localized_desc"]),
                icon: text(&item["icon"]),
                secret: item["hidden"].as_bool().unwrap_or(false),
                percent: text(&item["player_percent_unlocked"]).parse().unwrap_or(0.),
            })
        })
        .collect()
}

/// O que o dono da conta já desbloqueou.
pub fn unlocked(storage: &Storage, appid: u32, list: &[Achievement]) -> Result<Unlocked> {
    let found = match on_disk(storage, appid) {
        Some(found) => found,
        None => online::achievements(storage, appid)?
            .context(t!("a Steam ainda não guardou o progresso neste PC; conecte a conta em Configurações"))?,
    };
    let ids = list.iter().filter_map(|item| Some((item.id.clone(), *found.get(&item.key)?)));
    Ok(ids.collect())
}

/// Lê `appcache/stats`, que o cliente da Steam mantém em dia.
fn on_disk(storage: &Storage, appid: u32) -> Option<BTreeMap<u32, u64>> {
    let root = local::root()?;
    let account = online::account(storage).or_else(|| local::account(&root))?;
    let file = root.join("appcache/stats").join(format!("UserGameStats_{account}_{appid}.bin"));
    times(&fs::read(file).ok()?)
}

/// Percorre o VDF binário: tipo, nome e valor, com 8 fechando cada grupo.
fn times(data: &[u8]) -> Option<BTreeMap<u32, u64>> {
    const GROUP: u8 = 0;
    const TEXT: u8 = 1;
    const INT: u8 = 2;
    const FLOAT: u8 = 3;
    const WIDE: u8 = 7;
    const END: u8 = 8;

    fn take<'a>(rest: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
        let (head, tail) = rest.split_at_checked(count)?;
        *rest = tail;
        Some(head)
    }
    fn name(rest: &mut &[u8]) -> Option<String> {
        let end = rest.iter().position(|byte| *byte == 0)?;
        let text = String::from_utf8_lossy(take(rest, end)?).into_owned();
        take(rest, 1)?;
        Some(text)
    }

    let mut rest = data;
    let mut path: Vec<String> = Vec::new();
    let mut found = BTreeMap::new();
    while let Some(kind) = take(&mut rest, 1) {
        if kind[0] == END {
            if path.pop().is_none() {
                break;
            }
            continue;
        }
        let key = name(&mut rest)?;
        match kind[0] {
            GROUP => path.push(key),
            TEXT => _ = name(&mut rest)?,
            FLOAT => _ = take(&mut rest, 4)?,
            WIDE => _ = take(&mut rest, 8)?,
            INT => {
                let value = u32::from_le_bytes(take(&mut rest, 4)?.try_into().ok()?);
                // cache / número da estatística / AchievementTimes / bit
                if let [.., stat, group] = &path[..]
                    && group == "AchievementTimes"
                    && let (Ok(stat), Ok(bit)) = (stat.parse::<u32>(), key.parse::<u32>())
                {
                    found.insert(stat * 256 + bit, value.into());
                }
            }
            _ => return None,
        }
    }
    path.is_empty().then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn le_a_lista() {
        let body = json!({ "response": { "achievements": [
            { "internal_name": "A", "localized_name": " Oi ", "localized_desc": "x", "icon": "a.jpg", "hidden": true,
              "player_percent_unlocked": "73.9", "internal_key": 257, "archived": false },
            { "internal_name": "B", "internal_key": 2, "archived": true }] } });
        let list = parse_list(&body);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].title.as_str(), list[0].key, list[0].secret, list[0].percent), ("Oi", 257, true, 73.9));
        assert!(parse_list(&json!({ "response": {} })).is_empty());
    }

    #[test]
    fn le_os_desbloqueios_do_cache_da_steam() {
        let int = |name: &str, value: u32| [&[2], name.as_bytes(), &[0], &value.to_le_bytes()[..]].concat();
        let file = [
            b"\0cache\0".to_vec(),
            int("crc", 9),
            b"\x002\0".to_vec(),
            int("data", 24576),
            b"\0AchievementTimes\0".to_vec(),
            int("13", 1796858455),
            vec![8, 8, 8, 8],
        ]
        .concat();
        assert_eq!(times(&file).unwrap(), BTreeMap::from([(2 * 256 + 13, 1796858455)]));
        assert!(times(&file[..file.len() - 6]).is_none(), "arquivo cortado não vale");
    }

    /// Usa a conta conectada de verdade: `cargo test conta_de_verdade -- --ignored --nocapture`.
    #[test]
    #[ignore = "precisa de internet e de conta conectada"]
    fn conta_de_verdade() {
        let storage = Storage::open().unwrap();
        for appid in [2625420, 312660] {
            let (disk, account) = (on_disk(&storage, appid), online::achievements(&storage, appid).unwrap());
            let keys = |found: Option<BTreeMap<u32, u64>>| found.map(|found| found.into_keys().collect::<Vec<_>>());
            println!("{appid}: disco {:?}", keys(disk.clone()));
            assert_eq!(keys(disk), keys(account));
        }
    }
}
