//! Abre o arquivo do catálogo. Uma ficha que esta versão não entende não derruba as outras.
use super::{Catalog, Waiting};
use crate::{emulators::System, recomps::Recomp};
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::HashMap;

/// A cópia que vai dentro do app.
pub(super) const EMBEDDED: &str = include_str!("../../assets/catalog.json");

/// Muda só quando um app antigo não puder ler nem o começo do arquivo.
pub(super) const FORMAT: u32 = 1;

#[derive(Deserialize)]
pub(super) struct Raw {
    pub format: u32,
    pub number: u64,
    pub recomps: Vec<Value>,
    pub emulators: Vec<Value>,
    pub translator: Value,
    pub texts: HashMap<String, HashMap<String, String>>,
}

impl Raw {
    // Sem `t!`: a tradução pergunta ao catálogo, que ainda está abrindo.
    pub fn open(text: &str) -> Result<Self> {
        let raw: Self = serde_json::from_str(text).context("o catálogo está em um formato desconhecido")?;
        ensure!(raw.format == FORMAT, "o catálogo é de outra versão do app");
        Ok(raw)
    }
}

/// O que uma ficha descreve.
pub(crate) trait Entry: DeserializeOwned {
    fn name(&self) -> &str;
    /// O que há de errado nela.
    fn problem(&self) -> Option<String>;
    /// Os textos que a pessoa lê e que precisam de tradução.
    fn texts(&self) -> Vec<&String>;
}

/// Abre uma ficha: `Ok(None)` quando ela pede um Infinity mais novo.
pub(super) fn entry<T: Entry>(value: &Value) -> Result<Option<T>> {
    let mut value = value.clone();
    let needed = value.as_object_mut().context("a ficha não é um objeto")?.remove("requires");
    if let Some(needed) = needed {
        let needed = Version::parse(needed.as_str().unwrap_or_default()).context("`requires` não é uma versão")?;
        if needed > Version::parse(env!("CARGO_PKG_VERSION"))? {
            return Ok(None);
        }
    }
    let entry: T = serde_json::from_value(value)?;
    match entry.problem() {
        Some(problem) => anyhow::bail!(problem),
        None => Ok(Some(entry)),
    }
}

/// As fichas que servem. No lugar de uma que não serve fica a do app, se ele a tiver.
fn entries<T: Entry>(values: &[Value], own: &[Value], waiting: &mut Vec<Waiting>) -> Vec<T> {
    let mut found = Vec::new();
    for value in values {
        let result = entry(value);
        let too_new = matches!(result, Ok(None));
        let older = || own.iter().find(|one| one["id"] == value["id"]).and_then(|one| entry(one).ok().flatten());
        match result.ok().flatten().or_else(older) {
            Some(entry) => found.push(entry),
            None if too_new => waiting.extend(Waiting::of(value)),
            None => {}
        }
    }
    found
}

impl Waiting {
    fn of(value: &Value) -> Option<Self> {
        let text = |name: &str| value[name].as_str().map(String::from);
        Some(Self { name: text("game").or_else(|| text("name"))?, console: text("console") })
    }
}

/// `own` é o catálogo do app, de onde vem o que faltar.
pub(super) fn read(text: &str, own: Option<&str>) -> Result<Catalog> {
    let raw = Raw::open(text)?;
    let own = own.map(Raw::open).transpose()?;
    let of_app = |list: fn(&Raw) -> &Vec<Value>| own.as_ref().map_or(&[][..], |own| list(own));
    let mut waiting = Vec::new();
    let mut recomps: Vec<Recomp> = entries(&raw.recomps, of_app(|own| &own.recomps), &mut waiting);
    // Quem divide o programa com outro não funciona sem ele.
    let ids: Vec<_> = recomps.iter().map(|recomp| recomp.id.clone()).collect();
    recomps.retain(|recomp| recomp.shares().is_none_or(|other| ids.contains(other)));
    recomps.sort_by_cached_key(|recomp| (!recomp.is_completable(), recomp.game.to_lowercase()));
    let mut emulators: Vec<System> = entries(&raw.emulators, of_app(|own| &own.emulators), &mut waiting);
    emulators.sort_by_cached_key(|system| system.name.to_lowercase());
    let translator = entry(&raw.translator).ok().flatten();
    let translator = translator.or_else(|| entry(&own.as_ref()?.translator).ok().flatten());
    Ok(Catalog {
        number: raw.number,
        recomps,
        emulators,
        translator: translator.context("falta o tradutor")?,
        waiting,
        texts: raw.texts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(change: impl FnOnce(&mut Value)) -> Catalog {
        let mut value: Value = serde_json::from_str(EMBEDDED).unwrap();
        change(&mut value);
        read(&value.to_string(), Some(EMBEDDED)).unwrap()
    }

    #[test]
    fn ficha_nova_ou_quebrada_usa_a_do_app() {
        let whole = read(EMBEDDED, None).unwrap();
        for (name, value) in [("requires", "99.0.0"), ("campo_novo", "a"), ("page", "http://a")] {
            let catalog = changed(|all| all["recomps"][0][name] = value.into());
            assert_eq!(catalog.recomps, whole.recomps, "{name}");
            assert!(catalog.waiting.is_empty(), "{name}");
        }
    }

    #[test]
    fn jogo_que_pede_outra_versao_fica_esperando() {
        let catalog = changed(|all| {
            let mut game = all["recomps"][0].clone();
            game["id"] = "novo".into();
            game["game"] = "Jogo novo".into();
            game["requires"] = "99.0.0".into();
            game["install"] = "algo que ainda não existe".into();
            all["recomps"].as_array_mut().unwrap().push(game.clone());
            game["id"] = "quebrado".into();
            game["requires"] = "1.0.0-beta.1".into();
            all["recomps"].as_array_mut().unwrap().push(game);
        });
        assert_eq!(catalog.waiting.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Jogo novo"]);
        assert!(catalog.waiting[0].console.is_some());
        assert!(!catalog.recomps.iter().any(|recomp| recomp.game == "Jogo novo"));
    }

    #[test]
    fn catalogo_ilegivel_e_recusado() {
        assert!(read("<html>", Some(EMBEDDED)).is_err());
        assert!(read(&EMBEDDED.replacen("\"format\": 1", "\"format\": 2", 1), Some(EMBEDDED)).is_err());
    }
}
