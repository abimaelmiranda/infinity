//! RetroAchievements: conquistas dos jogos emulados. Quem desbloqueia é o emulador, com a conta conectada nele; aqui só
//! se lê o progresso, pela API oficial.
use crate::{
    achievements::{Achievement, Board, FRESH, Unlocked, cached},
    http,
    shop::matching::{key, mentions},
    storage::{Storage, write_atomic},
    t,
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;

const API: &str = "https://retroachievements.org/API";
/// Onde a pessoa copia a chave.
pub const KEY_PAGE: &str = "https://retroachievements.org/settings";
const SECRET: &str = "retroachievements";

#[derive(Serialize, Deserialize)]
struct Account {
    /// O nome pode mudar; este código, não.
    id: String,
    key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Title {
    pub id: u32,
    pub name: String,
}

/// Números do console no site. Só entram os que têm um emulador que avisa o RetroAchievements: o mGBA e o melonDS não
/// avisam.
fn consoles(system: &str) -> &'static [u32] {
    match system {
        "ps1" => &[12],
        "ps2" => &[21],
        "psp" => &[41],
        // GameCube e Wii.
        "wii" => &[16, 19],
        _ => &[],
    }
}

pub fn covers(system: &str) -> bool {
    !consoles(system).is_empty()
}

pub fn connected(storage: &Storage) -> bool {
    storage.has_secret(SECRET)
}

pub fn disconnect(storage: &Storage) -> Result<()> {
    storage.delete_secret(SECRET)
}

/// Só guarda a conta depois de o site aceitar. Devolve o nome como ele escreve.
pub fn connect(storage: &Storage, name: &str, key: &str) -> Result<String> {
    let (name, key) = (name.trim(), key.trim());
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!(t!("isso não parece uma chave do RetroAchievements"));
    }
    let reply = http::get(&format!("{API}/API_GetUserProfile.php"), &[("u", name), ("y", key)], None)?;
    if reply.status == 404 {
        bail!(t!("o site não conhece {name}", name));
    }
    let profile = accepted(reply)?;
    let text = |field: &str| profile[field].as_str().filter(|text| !text.is_empty()).map(String::from);
    let shown = text("User").with_context(|| t!("o site não conhece {name}", name))?;
    let id = text("ULID").unwrap_or_else(|| shown.clone());
    storage.save_secret(SECRET, &Account { id, key: key.into() })?;
    Ok(shown)
}

fn accepted(reply: http::Reply) -> Result<Value> {
    if matches!(reply.status, 401 | 403) {
        bail!(t!("o RetroAchievements recusou a chave"));
    }
    reply.ok()
}

fn account(storage: &Storage) -> Result<Account> {
    storage.load_secret(SECRET).ok().flatten().context(t!("conecte o RetroAchievements em Configurações > Contas"))
}

/// Os jogos de um console que têm conquistas. A lista é grande e o site pede para guardá-la.
pub fn titles(storage: &Storage, system: &str) -> Result<Vec<Title>> {
    let key = account(storage)?.key;
    let mut all = Vec::new();
    for console in consoles(system) {
        let path = storage.root.join("cache/achievements").join(format!("retro-console-{console}.json"));
        let list = cached(&path, FRESH, || {
            let query = [("i", &*console.to_string()), ("f", "1"), ("y", &key)];
            Ok(parse_titles(&accepted(http::get(&format!("{API}/API_GetGameList.php"), &query, None)?)?))
        })?;
        all.extend(list);
    }
    Ok(all)
}

fn parse_titles(body: &Value) -> Vec<Title> {
    let title = |item: &Value| Some(Title { id: number(&item["ID"])? as u32, name: item["Title"].as_str()?.into() });
    // Um "subset" é uma lista extra de um jogo que já está aqui.
    body.as_array().into_iter().flatten().filter_map(title).filter(|title| !title.name.contains("[Subset")).collect()
}

/// O jogo com este nome, se só existe um.
pub fn find(titles: &[Title], name: &str) -> Option<u32> {
    let wanted = plain(name);
    let mut same = titles.iter().filter(|title| names(&title.name).any(|own| own == wanted));
    let found = same.next()?;
    (!wanted.is_empty() && same.next().is_none()).then_some(found.id)
}

/// Os jogos que citam o que foi escrito, com os mais parecidos primeiro.
pub fn search(titles: &[Title], term: &str) -> Vec<Title> {
    let wanted = plain(term);
    let mut found: Vec<Title> = titles.iter().filter(|title| mentions(&title.name, term)).cloned().collect();
    found.sort_by_cached_key(|title| {
        let starts = names(&title.name).any(|own| own.starts_with(&wanted));
        (!starts, title.name.len())
    });
    found
}

/// Um jogo com nomes diferentes por região vem como "Um | Outro".
fn names(title: &str) -> impl Iterator<Item = String> {
    title.split('|').map(plain)
}

/// O artigo muda de lugar: "Getaway, The" e "The Getaway".
fn plain(title: &str) -> String {
    let words = title.split(|c: char| c.is_whitespace() || c == ',' || c == ':');
    words.filter(|word| !["the", "a", "an"].iter().any(|article| word.eq_ignore_ascii_case(article))).map(key).collect()
}

/// As conquistas do jogo e quando cada uma saiu.
pub fn progress(storage: &Storage, game: u32) -> Result<(Vec<Achievement>, Unlocked)> {
    let account = account(storage)?;
    let path = Board::Retro(game).folder(storage).join("progress.json");
    let query = [("g", &*game.to_string()), ("u", &account.id), ("y", &account.key)];
    let body = match http::get(&format!("{API}/API_GetGameInfoAndUserProgress.php"), &query, None) {
        Ok(reply) => {
            let body = accepted(reply)?;
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            write_atomic(&path, &serde_json::to_vec(&body)?)?;
            body
        }
        // Sem internet, vale o que foi visto por último.
        Err(error) => fs::read(&path).ok().and_then(|data| serde_json::from_slice(&data).ok()).ok_or(error)?,
    };
    Ok(parse_progress(&body))
}

fn parse_progress(body: &Value) -> (Vec<Achievement>, Unlocked) {
    let text = |value: &Value| value.as_str().unwrap_or_default().trim().to_string();
    let players = number(&body["NumDistinctPlayers"]).unwrap_or(0).max(1) as f32;
    let (mut list, mut unlocked) = (Vec::new(), Unlocked::new());
    // Sem conquistas, o site manda uma lista vazia em vez de um objeto.
    for item in body["Achievements"].as_object().into_iter().flat_map(|items| items.values()) {
        let Some(id) = number(&item["ID"]) else { continue };
        if let Some(earned) = item["DateEarned"].as_str().filter(|date| !date.is_empty()) {
            unlocked.insert(id.to_string(), seconds(earned).unwrap_or(0));
        }
        list.push(Achievement {
            id: id.to_string(),
            key: id as u32,
            title: text(&item["Title"]),
            about: text(&item["Description"]),
            icon: format!("{}.png", text(&item["BadgeName"])),
            secret: false,
            percent: (number(&item["NumAwarded"]).unwrap_or(0) as f32 * 100. / players).min(100.),
        });
    }
    (list, unlocked)
}

/// O site manda números ora como número, ora como texto.
fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

/// "2016-03-12 17:47:29", em UTC, vira segundos Unix.
fn seconds(date: &str) -> Option<u64> {
    let mut parts = date.split(['-', ' ', ':', 'T']).map(|part| part.parse::<u64>().ok());
    let mut next = || parts.next().flatten();
    let (year, month, day) = (next()?, next()?, next()?);
    let (hour, minute, second) = (next()?, next()?, next()?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Conta o ano a partir de março, para o dia a mais do bissexto cair no fim.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn title(id: u32, name: &str) -> Title {
        Title { id, name: name.into() }
    }

    #[test]
    fn data_do_site_vira_segundos() {
        assert_eq!(seconds("1970-01-01 00:00:00"), Some(0));
        assert_eq!(seconds("2016-03-12 17:47:29"), Some(1_457_804_849));
        assert_eq!(seconds("2024-02-29 12:00:00"), Some(1_709_208_000));
        assert_eq!(seconds("ontem"), None);
    }

    #[test]
    fn le_a_lista_e_o_que_saiu() {
        let body = json!({ "NumDistinctPlayers": 200, "Achievements": {
            "9": { "ID": 9, "NumAwarded": 50, "Title": "Oi", "Description": "x", "BadgeName": "250336",
                   "DateEarned": "2016-03-12 17:47:29" },
            "10": { "ID": "10", "NumAwarded": "2", "Title": "Falta", "BadgeName": "1" } } });
        let (list, unlocked) = parse_progress(&body);
        assert_eq!(unlocked, Unlocked::from([("9".into(), 1_457_804_849)]));
        let first = list.iter().find(|item| item.id == "9").unwrap();
        assert_eq!((first.percent, first.icon.as_str()), (25., "250336.png"));
        assert_eq!(list.len(), 2);
        assert!(parse_progress(&json!({ "Achievements": [] })).0.is_empty());
    }

    #[test]
    fn acha_pelo_nome_so_quando_nao_ha_duvida() {
        let list = [
            title(1, "Getaway, The"),
            title(2, "God of War"),
            title(3, "God of War II"),
            title(4, "Resident Evil 4 | Biohazard 4"),
            title(5, "Bully"),
            title(6, "Bully"),
            title(7, "~Hack~ God of War"),
        ];
        assert_eq!(find(&list, "The Getaway"), Some(1));
        assert_eq!(find(&list, "GOD OF WAR"), Some(2));
        assert_eq!(find(&list, "Biohazard 4"), Some(4));
        assert_eq!(find(&list, "Bully"), None, "dois iguais: a pessoa escolhe");
        assert_eq!(find(&list, ""), None);
        let found: Vec<u32> = search(&list, "god war").into_iter().map(|title| title.id).collect();
        assert_eq!(found, [2, 3, 7]);
    }

    #[test]
    fn listas_extras_ficam_de_fora() {
        let body = json!([{ "ID": 1, "Title": "Jogo" }, { "ID": 2, "Title": "Jogo [Subset - Bônus]" }]);
        assert_eq!(parse_titles(&body), [title(1, "Jogo")]);
    }

    #[test]
    fn todo_console_daqui_existe_no_catalogo() {
        assert!(["ps1", "ps2", "psp", "wii"].iter().all(|id| covers(id) && crate::emulators::find(id).is_some()));
        assert!(!covers("gba"));
    }
}
