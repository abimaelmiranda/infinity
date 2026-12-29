//! Junta as fichas do infinity-deps em um arquivo, depois de conferir todas:
//! `cargo run --example catalogo -- ../infinity-deps`. Também renova a cópia que vai dentro do app.
use anyhow::{Context, Result, bail};
use infinity::catalog;
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const EMBEDDED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/catalog.json");

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).context("diga a pasta do infinity-deps")?;
    let folder = Path::new(&folder);
    let target = folder.join("catalog.json");
    let old: Value =
        fs::read_to_string(&target).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let mut new = json!({
        "format": 1,
        "number": old["number"],
        "translator": read(&folder.join("translator.json"))?,
        "emulators": entries(&folder.join("emulators"))?,
        "recomps": entries(&folder.join("recomps"))?,
        "texts": { "en": read(&folder.join("texts/en.json"))?, "es": read(&folder.join("texts/es.json"))? },
    });
    if new != old {
        // A hora serve de número: sempre cresce, mesmo depois de desfazer uma publicação.
        new["number"] = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs().into();
    }
    let text = write(&new);
    let problems = catalog::check(&text);
    if !problems.is_empty() {
        bail!("nada foi gravado:\n{}", problems.join("\n"));
    }
    fs::write(&target, &text)?;
    fs::write(EMBEDDED, &text)?;
    let count = |name: &str| new[name].as_array().map_or(0, Vec::len);
    println!("{} recompilações e {} emuladores em {} KB", count("recomps"), count("emulators"), text.len() / 1024);
    Ok(())
}

fn read(file: &Path) -> Result<Value> {
    let text = fs::read_to_string(file).with_context(|| file.display().to_string())?;
    serde_json::from_str(&text).with_context(|| file.display().to_string())
}

/// Cada arquivo é uma ficha, e o nome dele é o identificador.
fn entries(folder: &Path) -> Result<Vec<Value>> {
    let mut files: Vec<_> = fs::read_dir(folder)?.map(|entry| Ok(entry?.path())).collect::<Result<_>>()?;
    files.sort();
    let entry = |file: &std::path::PathBuf| {
        let mut entry = read(file)?;
        entry["id"] = file.file_stem().and_then(|name| name.to_str()).context("nome de arquivo inválido")?.into();
        Ok(entry)
    };
    files.iter().map(entry).collect()
}

/// Uma ficha ou tradução por linha: pequeno, e o Git mostra só o que mudou.
fn write(catalog: &Value) -> String {
    let lines = |list: Vec<String>, open, close| format!("{open}\n{}\n{close}", list.join(",\n"));
    let list = |name: &str| {
        let items = catalog[name].as_array().into_iter().flatten().map(Value::to_string).collect();
        lines(items, '[', ']')
    };
    let texts = |language: &str| {
        let none = Map::new();
        let all = catalog["texts"][language].as_object().unwrap_or(&none);
        lines(all.iter().map(|(key, text)| format!("{}: {text}", json!(key))).collect(), '{', '}')
    };
    format!(
        "{{\n\"format\": {},\n\"number\": {},\n\"translator\": {},\n\"emulators\": {},\n\"recomps\": {},\n\"texts\": {{\n\"en\": {},\n\"es\": {}\n}}\n}}\n",
        catalog["format"],
        catalog["number"],
        catalog["translator"],
        list("emulators"),
        list("recomps"),
        texts("en"),
        texts("es"),
    )
}
