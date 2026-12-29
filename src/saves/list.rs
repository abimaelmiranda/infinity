//! A lista de onde cada jogo salva: <https://github.com/mtkennerly/ludusavi-manifest>, feita da PCGamingWiki.
//!
//! É um YAML de 18 MB, sempre com o mesmo recuo. Aqui ele é lido por linhas, só na parte do jogo procurado.
use crate::{http, model::Game, shop::matching::key, storage::Storage, storage::write_atomic, system::compat, t};
use anyhow::{Result, bail};
use std::{fs, time::Duration};

const URL: &str = "https://raw.githubusercontent.com/mtkennerly/ludusavi-manifest/data/data/manifest.yaml";
const FRESH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A lista guardada, baixada de novo uma vez por mês. Sem internet, a antiga serve.
pub fn load(storage: &Storage) -> Result<String> {
    let file = storage.root.join("cache").join("saves.yaml");
    let fresh = fs::metadata(&file).and_then(|data| data.modified()).is_ok_and(|date| {
        // Uma data no futuro, de um relógio acertado depois, também conta como nova.
        date.elapsed().map_or(true, |age| age < FRESH)
    });
    if !fresh {
        match download() {
            Ok(text) => {
                fs::create_dir_all(storage.root.join("cache"))?;
                write_atomic(&file, text.as_bytes())?;
                return Ok(text);
            }
            Err(problem) if !file.exists() => {
                return Err(problem.context(t!("não foi possível baixar a lista de saves")));
            }
            Err(_) => {}
        }
    }
    Ok(fs::read_to_string(file)?)
}

fn download() -> Result<String> {
    let text = String::from_utf8(http::bytes(URL)?)?;
    if !text.contains("\n  files:\n") {
        bail!(t!("a lista veio em um formato inesperado"));
    }
    Ok(text)
}

/// Os caminhos do save deste jogo, como `<base>/saves/*.sav`. `None` se ele não está na lista.
pub fn patterns(list: &str, game: &Game) -> Option<Vec<String>> {
    let mut entry =
        find(list, |entry| matches_id(entry, game.steam_appid)).or_else(|| find_title(list, &game.title))?;
    // Outro nome do mesmo jogo aponta para o principal, no máximo uma vez.
    if let Some(alias) = entry.lines().find_map(|line| line.strip_prefix("  alias: ")) {
        let name = unquote(alias);
        entry = find(list, |entry| name_of(entry) == name)?;
    }
    let found = paths(entry, compat::SAVES_AS);
    (!found.is_empty()).then_some(found)
}

fn find_title<'a>(list: &'a str, title: &str) -> Option<&'a str> {
    let wanted = key(title);
    (!wanted.is_empty()).then(|| find(list, |entry| key(&name_of(entry)) == wanted)).flatten()
}

/// O primeiro jogo que serve, com todas as linhas dele.
fn find(list: &str, serves: impl Fn(&str) -> bool) -> Option<&str> {
    let mut rest = list.strip_prefix("---\n").unwrap_or(list);
    while !rest.is_empty() {
        let mut end = rest.find('\n').map_or(rest.len(), |at| at + 1);
        while rest[end..].starts_with(' ') {
            end += rest[end..].find('\n').map_or(rest.len() - end, |at| at + 1);
        }
        let (entry, next) = rest.split_at(end);
        if serves(entry) {
            return Some(entry);
        }
        rest = next;
    }
    None
}

fn name_of(entry: &str) -> String {
    unquote(entry.lines().next().unwrap_or_default().trim_end_matches([':', ' ']))
}

/// O texto entre aspas segue as regras do JSON.
fn unquote(text: &str) -> String {
    let text = text.trim();
    if text.starts_with('"') { serde_json::from_str(text).unwrap_or_default() } else { text.into() }
}

fn matches_id(entry: &str, appid: Option<u32>) -> bool {
    let Some(appid) = appid else { return false };
    let mut section = "";
    entry.lines().skip(1).any(|line| {
        if let Some(name) = line.strip_prefix("  ").filter(|name| !name.starts_with(' ')) {
            section = name;
        }
        let number = match section {
            "steam:" => line.strip_prefix("    id: "),
            "id:" => line.strip_prefix("      - "),
            _ => None,
        };
        number.and_then(|number| number.trim().parse().ok()) == Some(appid)
    })
}

/// Os caminhos da parte `files` que são de save e deste sistema. Os sem marca podem ser as duas coisas, e entram.
fn paths(entry: &str, system: &str) -> Vec<String> {
    struct Path {
        text: String,
        tags: Vec<String>,
        systems: Vec<String>,
        /// Alguma condição não fala de sistema: vale em qualquer um.
        anywhere: bool,
    }
    let files =
        entry.lines().skip_while(|line| *line != "  files:").skip(1).take_while(|line| line.starts_with("    "));
    let mut list: Vec<Path> = Vec::new();
    let mut part = "";
    // A condição em leitura já disse o sistema?
    let mut named = true;
    for line in files {
        let text = line.trim_start();
        match line.len() - text.len() {
            4 => {
                if let Some(last) = list.last_mut() {
                    last.anywhere |= !named;
                }
                named = true;
                let (path, _) = text.rsplit_once(':').unwrap_or((text, ""));
                list.push(Path { text: unquote(path), tags: vec![], systems: vec![], anywhere: false });
            }
            6 => part = text,
            _ => {
                let Some(last) = list.last_mut() else { continue };
                if let Some(first) = text.strip_prefix("- ") {
                    if part == "tags:" {
                        last.tags.push(first.into());
                        continue;
                    }
                    last.anywhere |= !named;
                    named = false;
                }
                if let Some(os) = text.trim_start_matches("- ").strip_prefix("os: ") {
                    named = true;
                    last.systems.push(os.into());
                }
            }
        }
    }
    if let Some(last) = list.last_mut() {
        last.anywhere |= !named;
    }
    let ours = |path: &Path| path.anywhere || path.systems.is_empty() || path.systems.iter().any(|os| os == system);
    let saves = |path: &Path| path.tags.is_empty() || path.tags.iter().any(|tag| tag == "save");
    list.into_iter().filter(|path| ours(path) && saves(path)).map(|path| path.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Launch, Source};

    const LIST: &str = r#"---
"\"A\": o Jogo":
  files:
    "<base>/config.ini":
      tags:
        - config
    "<base>/mac":
      when:
        - os: mac
    "<winDocuments>/My Games/A: B/*.sav":
      tags:
        - config
        - save
      when:
        - os: linux
          store: steam
        - os: windows
          store: epic
    <home>/loja:
      when:
        - store: steam
    <base>/sem-marca: {}
  id:
    steamExtra:
      - 11
  steam:
    id: 10
Outro Jogo™:
  alias: "\"A\": o Jogo"
Só o Número:
  steam:
    id: 30
"#;

    fn game(title: &str, appid: Option<u32>) -> Game {
        let launch = Launch::Exe { path: "a.exe".into(), args: String::new() };
        let mut game = Game::new("manual:1".into(), Source::Manual, title.into(), launch);
        game.steam_appid = appid;
        game
    }

    #[test]
    fn acha_pelo_numero_pelo_nome_e_pelo_outro_nome() {
        let wanted = ["<winDocuments>/My Games/A: B/*.sav", "<home>/loja", "<base>/sem-marca"];
        let entry = find(LIST, |entry| matches_id(entry, Some(10))).unwrap();
        assert_eq!(paths(entry, "windows"), wanted);
        assert_eq!(paths(entry, "mac"), ["<base>/mac", "<home>/loja", "<base>/sem-marca"]);
        for game in [game("x", Some(11)), game("A: O JOGO®", None), game("outro jogo", None)] {
            assert!(patterns(LIST, &game).is_some(), "{}", game.title);
        }
        assert_eq!(patterns(LIST, &game("Só o Número", None)), None, "conhecido, mas sem os caminhos");
        assert_eq!(patterns(LIST, &game("Jogo", Some(99))), None);
        assert_eq!(patterns(LIST, &game("™", None)), None);
    }

    #[test]
    #[ignore = "baixa a lista de verdade"]
    fn a_lista_de_verdade_tem_os_jogos_conhecidos() {
        let list = download().unwrap();
        for title in ["The Witcher 3: Wild Hunt", "Hades", "Alan Wake", "Sifu", "Grand Theft Auto V Legacy"] {
            let found = patterns(&list, &game(title, None));
            println!("{title}: {found:?}");
        }
        assert!(patterns(&list, &game("Hades", None)).is_some_and(|paths| !paths.is_empty()));
        assert!(patterns(&list, &game("x", Some(292030))).is_some());
    }
}
