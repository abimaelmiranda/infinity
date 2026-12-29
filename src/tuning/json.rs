//! Lê e troca um valor em um arquivo JSON. O que não conhecemos fica.
use crate::t;
use anyhow::{Context, Result};
use serde_json::{Map, Value};

/// Os objetos por onde passar até chegar à chave.
fn steps(section: &str) -> impl Iterator<Item = &str> {
    section.split('.').filter(|step| !step.is_empty())
}

pub fn get(text: &str, section: &str, key: &str) -> Option<String> {
    let all: Value = serde_json::from_str(text).ok()?;
    let object = steps(section).try_fold(&all, |object, step| object.get(step))?;
    object.get(key).map(Value::to_string)
}

/// `value` também é JSON. Um arquivo que não dá para entender fica como está.
pub fn set(text: &str, section: &str, key: &str, value: &str) -> Result<String> {
    let unknown = || t!("os ajustes deste projeto estão em um formato desconhecido");
    let mut all: Value = serde_json::from_str(text).with_context(unknown)?;
    let mut object = all.as_object_mut().with_context(unknown)?;
    for step in steps(section) {
        let inner = object.entry(step).or_insert_with(|| Map::new().into());
        object = inner.as_object_mut().with_context(unknown)?;
    }
    object.insert(key.into(), serde_json::from_str(value).with_context(unknown)?);
    Ok(serde_json::to_string_pretty(&all)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chega_ao_valor_de_dentro() {
        let text = r#"{ "CVars": { "gVsync": 1 }, "video.modo": "Janela" }"#;
        assert_eq!(get(text, "CVars", "gVsync").as_deref(), Some("1"));
        assert_eq!(get(text, "", "video.modo").as_deref(), Some("\"Janela\""), "o ponto pode ser parte da chave");
        assert_eq!(get(text, "CVars.gSettings", "FPS"), None);
        let text = set(text, "CVars.gSettings", "FPS", "60").unwrap();
        let expected = json!({ "CVars": { "gVsync": 1, "gSettings": { "FPS": 60 } }, "video.modo": "Janela" });
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), expected);
    }

    #[test]
    fn nao_estraga_o_que_nao_entende() {
        assert!(set("ilegível", "", "a", "1").is_err());
        assert!(set("[1]", "", "a", "1").is_err());
        assert!(set(r#"{ "a": 1 }"#, "a", "b", "1").is_err());
    }
}
