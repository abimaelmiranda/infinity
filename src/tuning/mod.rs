//! Ajustes de outro programa sem abrir a janela dele: lê e troca valores no arquivo de configuração que ele usa.
//!
//! Não há como perguntar a um programa quais opções ele tem, então as listas são nossas e vêm do catálogo.
mod ini;
mod json;

use crate::{language::translate, package::archive::inside, storage::write_atomic, system::process, t};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// A lista de um programa e onde ele guarda os valores.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Tuning {
    file: PathBuf,
    /// De onde o caminho do arquivo parte.
    #[serde(default)]
    base: Base,
    #[serde(default)]
    format: Format,
    /// O programa grava todas as opções; a que não estiver no arquivo não existe na versão instalada.
    #[serde(default)]
    writes_everything: bool,
    /// Só mexe em um arquivo que o programa já criou: um pela metade poderia confundi-lo.
    #[serde(default)]
    needs_file: bool,
    pub options: Vec<Choice>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Base {
    /// A pasta do próprio programa.
    #[default]
    Program,
    /// Dados do usuário: `%APPDATA%` no Windows.
    Roaming,
    /// Dados deste computador: `%LOCALAPPDATA%` no Windows.
    Local,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    /// `chave = valor`, com ou sem seções. Serve também para o TOML, com as aspas escritas na lista.
    #[default]
    Ini,
    /// `chave=valor`: alguns programas não aceitam os espaços.
    Compact,
    /// `chave valor`
    Words,
    /// A seção é o caminho até o objeto, separado por pontos, e os valores da lista são JSON.
    Json,
}

/// Uma opção e o que ela aceita.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    /// Vazia quando o arquivo não tem seções.
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub label: String,
    pub about: String,
    pub default: String,
    /// O valor no arquivo e como ele aparece na tela.
    pub choices: Vec<(String, String)>,
}

/// Os ajustes de um programa instalado, com os valores atuais.
pub struct Tuner {
    tuning: &'static Tuning,
    folder: PathBuf,
    path: PathBuf,
    text: String,
}

impl Tuning {
    /// Os ajustes do programa instalado em `folder`.
    pub fn open(&'static self, folder: PathBuf) -> Result<Tuner> {
        let path = self.path(&folder)?;
        if self.needs_file && !path.is_file() {
            bail!(t!("abra o jogo uma vez e feche antes de mudar os ajustes"));
        }
        Ok(Tuner { tuning: self, folder, text: read(&path)?, path })
    }

    fn path(&self, folder: &Path) -> Result<PathBuf> {
        let base = match self.base {
            Base::Program => return Ok(folder.join(&self.file)),
            // Com este arquivo ao lado, o programa guarda tudo na própria pasta, sem a que leva o nome dele.
            _ if folder.join("portable.txt").exists() => {
                return Ok(folder.join(self.file.iter().skip(1).collect::<PathBuf>()));
            }
            Base::Roaming => dirs::data_dir(),
            Base::Local => dirs::data_local_dir(),
        };
        Ok(base.context(t!("a sua pasta pessoal não foi encontrada"))?.join(&self.file))
    }
}

/// Antes de o programa abrir pela primeira vez, o arquivo não existe.
fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result.with_context(|| t!("não foi possível ler {path}", path = path.display())),
    }
}

impl Tuner {
    /// O que esta versão do programa tem.
    pub fn options(&self) -> impl Iterator<Item = &'static Choice> {
        let saved = self.tuning.options.iter().filter(|option| self.saved(option).is_some()).count();
        // Com poucas no arquivo, o programa ainda não gravou as dele: são só as que mudamos por aqui.
        let complete = self.tuning.writes_everything && saved * 2 > self.tuning.options.len();
        self.tuning.options.iter().filter(move |option| !complete || self.saved(option).is_some())
    }

    pub fn value(&self, option: &'static Choice) -> String {
        let value = self.saved(option).unwrap_or_else(|| option.default.clone());
        match option.position(&value) {
            Some(index) => translate(&option.choices[index].1).into(),
            None => value.trim_matches('"').into(),
        }
    }

    fn saved(&self, option: &Choice) -> Option<String> {
        self.tuning.format.get(&self.text, option)
    }

    /// Passa para a escolha vizinha.
    pub fn step(&mut self, option: &Choice, forward: bool) -> Result<()> {
        let format = self.tuning.format;
        self.change(|text| {
            let count = option.choices.len();
            let next = match option.position(format.get(text, option).as_ref().unwrap_or(&option.default)) {
                Some(index) => (index + if forward { 1 } else { count - 1 }) % count,
                None => 0,
            };
            format.set(text, option, &option.choices[next].0)
        })
    }

    /// Volta as opções da lista ao padrão do programa. O resto do arquivo fica como está.
    pub fn reset(&mut self) -> Result<()> {
        let options: Vec<_> = self.options().collect();
        let format = self.tuning.format;
        self.change(|text| {
            options.iter().try_fold(text.to_string(), |text, option| format.set(&text, option, &option.default))
        })
    }

    fn change(&mut self, edit: impl FnOnce(&str) -> Result<String>) -> Result<()> {
        // Aberto, ele grava o arquivo ao sair e apagaria a mudança.
        if process::list().iter().any(|process| process::runs_from(process.pid, &self.folder)) {
            bail!(t!("feche o programa antes de mudar os ajustes"));
        }
        let text = edit(&read(&self.path)?)?;
        fs::create_dir_all(self.path.parent().context(t!("arquivo sem pasta"))?)?;
        write_atomic(&self.path, text.as_bytes())?;
        self.text = text;
        Ok(())
    }
}

impl Format {
    /// O que vai entre a chave e o valor.
    fn mark(self) -> &'static str {
        match self {
            Format::Ini | Format::Json => " = ",
            Format::Compact => "=",
            Format::Words => " ",
        }
    }

    /// Uma chave sem valor é o mesmo que não ter a chave.
    fn get(self, text: &str, option: &Choice) -> Option<String> {
        match self {
            Format::Json => json::get(text, &option.section, &option.key),
            _ => ini::get(text, &option.section, &option.key, self.mark()).map(Into::into),
        }
        .filter(|value| !value.is_empty())
    }

    fn set(self, text: &str, option: &Choice, value: &str) -> Result<String> {
        // Sem a linha, o padrão já vale.
        if self.get(text, option).is_none() && value == option.default {
            return Ok(text.into());
        }
        match self {
            Format::Json => json::set(text, &option.section, &option.key, value),
            _ => Ok(ini::set(text, &option.section, &option.key, self.mark(), value)),
        }
    }
}

impl Choice {
    fn position(&self, value: &str) -> Option<usize> {
        // "1" e "1.000000" são o mesmo valor.
        let number = |text: &str| text.parse::<f64>().ok();
        self.choices.iter().position(|(choice, _)| {
            choice.eq_ignore_ascii_case(value) || number(choice).is_some_and(|n| number(value) == Some(n))
        })
    }
}

impl Tuning {
    /// Os textos que a pessoa lê.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &String> {
        self.options.iter().flat_map(Choice::texts)
    }

    /// O que está errado na lista.
    pub(crate) fn problem(&self) -> Option<String> {
        if inside(Path::new(""), &self.file.to_string_lossy()).is_none() {
            return Some("o arquivo de ajustes sai da pasta".into());
        }
        self.options.iter().find_map(|option| {
            let key = &option.key;
            let is_json = |value: &str| serde_json::from_str::<serde_json::Value>(value).is_ok();
            match () {
                _ if option.position(&option.default).is_none() => Some(format!("{key} sem o padrão na lista")),
                _ if option.about.chars().count() > 72 => Some(format!("{key} não cabe em uma linha")),
                _ if self.format == Format::Json && !option.choices.iter().all(|(value, _)| is_json(value)) => {
                    Some(format!("{key} tem um valor que não é JSON"))
                }
                () => None,
            }
        })
    }
}

impl Choice {
    /// Os textos que a pessoa lê.
    fn texts(&self) -> impl Iterator<Item = &String> {
        [&self.label, &self.about].into_iter().chain(self.choices.iter().map(|(_, text)| text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Um programa inventado, com o arquivo de ajustes já preenchido.
    fn tuner(dir: &Path, tuning: serde_json::Value, text: &str) -> Tuner {
        let tuning: &'static Tuning = Box::leak(Box::new(serde_json::from_value(tuning).unwrap()));
        assert_eq!(tuning.problem(), None);
        let path = tuning.path(dir).unwrap();
        if !text.is_empty() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        tuning.open(dir.into()).unwrap()
    }

    fn list(extra: serde_json::Value) -> serde_json::Value {
        let mut tuning = json!({ "file": "pasta/x.ini", "options": [
            { "section": "GS", "key": "size", "label": "Tamanho", "about": "", "default": "1",
              "choices": [["1", "original"], ["2", "720p"], ["3", "1080p"]] },
            { "section": "GS", "key": "smooth", "label": "Suavizar", "about": "", "default": "false",
              "choices": [["false", "desligado"], ["true", "ligado"]] },
        ]});
        tuning.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        tuning
    }

    fn option(tuner: &Tuner, key: &str) -> &'static Choice {
        tuner.options().find(|option| option.key == key).unwrap()
    }

    #[test]
    fn muda_e_volta_ao_padrao() {
        let dir = tempfile::tempdir().unwrap();
        let mut tuner = tuner(dir.path(), list(json!({})), "[GS]\nsize = 2.000000\nOutra = 7\n");
        let (size, smooth) = (option(&tuner, "size"), option(&tuner, "smooth"));
        assert_eq!(tuner.value(size), "720p");
        tuner.step(size, true).unwrap();
        tuner.step(smooth, false).unwrap();
        assert_eq!(fs::read_to_string(&tuner.path).unwrap(), "[GS]\nsize = 3\nOutra = 7\nsmooth = true\n");
        tuner.reset().unwrap();
        assert_eq!(tuner.text, "[GS]\nsize = 1\nOutra = 7\nsmooth = false\n");
    }

    #[test]
    fn valor_desconhecido_so_muda_a_pedido() {
        let dir = tempfile::tempdir().unwrap();
        let mut tuner = tuner(dir.path(), list(json!({})), "[GS]\nsize = 12\n");
        let size = option(&tuner, "size");
        assert_eq!(tuner.value(size), "12");
        tuner.step(option(&tuner, "smooth"), true).unwrap();
        assert_eq!(tuner.value(size), "12");
        tuner.step(size, true).unwrap();
        assert_eq!(tuner.value(size), "original");
    }

    #[test]
    fn opcao_que_saiu_do_programa_some() {
        let shown = |text: &str| {
            let dir = tempfile::tempdir().unwrap();
            let mut tuning = list(json!({ "writes_everything": true }));
            let mut third = tuning["options"][1].clone();
            third["key"] = "nova".into();
            tuning["options"].as_array_mut().unwrap().push(third);
            tuner(dir.path(), tuning, text).options().count()
        };
        assert_eq!(shown("[GS]\nsize = 1\nsmooth = true\n"), 2);
        assert_eq!(shown("[GS]\nsize = 1\n"), 3, "o programa ainda não abriu");
        assert_eq!(shown(""), 3);
    }

    #[test]
    fn json_so_muda_depois_de_o_programa_criar_o_arquivo() {
        let dir = tempfile::tempdir().unwrap();
        let extra = json!({ "file": "x.json", "format": "json", "needs_file": true });
        let tuning: &'static Tuning = Box::leak(Box::new(serde_json::from_value(list(extra.clone())).unwrap()));
        assert!(tuning.open(dir.path().into()).is_err());
        let mut tuner = tuner(dir.path(), list(extra), r#"{ "GS": { "size": 2 }, "outra": [1] }"#);
        tuner.step(option(&tuner, "size"), true).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&tuner.text).unwrap();
        assert_eq!(saved, json!({ "GS": { "size": 3 }, "outra": [1] }));
    }

    #[test]
    fn acha_o_arquivo_fora_da_pasta_do_programa() {
        let dir = tempfile::tempdir().unwrap();
        let extra = json!({ "file": "Projeto/x.ini", "base": "roaming" });
        let tuning: Tuning = serde_json::from_value(list(extra)).unwrap();
        assert_eq!(tuning.path(dir.path()).unwrap(), dirs::data_dir().unwrap().join("Projeto/x.ini"));
        fs::write(dir.path().join("portable.txt"), "").unwrap();
        assert_eq!(tuning.path(dir.path()).unwrap(), dir.path().join("x.ini"));
    }
}
