//! Preenche o arquivo de ajustes de um projeto, para ele não perguntar o que a pessoa já respondeu aqui.
use super::install::fill;
use crate::{storage::write_atomic, t};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::{fs, path::Path};

/// Troca só estes valores. Um arquivo que não dá para entender fica como está.
pub(super) fn write(file: &Path, set: &Map<String, Value>, chosen: Option<&Path>) -> Result<()> {
    let mut all: Map<String, Value> = match fs::read(file) {
        Ok(data) => {
            serde_json::from_slice(&data).context(t!("os ajustes deste projeto estão em um formato desconhecido"))?
        }
        Err(_) => Map::new(),
    };
    for (name, value) in set {
        let value = match value {
            Value::String(text) => Value::String(fill(text, chosen)?),
            other => other.clone(),
        };
        all.insert(name.clone(), value);
    }
    // Alguns projetos só criam a pasta dos ajustes na primeira vez que abrem.
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_atomic(file, &serde_json::to_vec_pretty(&all)?)
        .with_context(|| t!("não foi possível salvar {path}", path = file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn preenche_sem_perder_o_resto() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("user/settings.json");
        let set = json!({ "game_dir": "{jogo}" });
        let set = set.as_object().unwrap();
        write(&file, set, Some(Path::new("jogo antigo"))).unwrap();
        fs::write(&file, r#"{ "volume": 3, "game_dir": "jogo antigo" }"#).unwrap();
        write(&file, set, Some(Path::new("jogo novo"))).unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(saved, json!({ "volume": 3, "game_dir": "jogo novo" }));
        fs::write(&file, "ilegível").unwrap();
        assert!(write(&file, set, Some(Path::new("a"))).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "ilegível");
    }
}
