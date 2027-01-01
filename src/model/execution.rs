//! Opções pessoais para abrir um jogo diretamente, inspiradas no GameLaunchCommand do Hatband.
use crate::t;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Runner {
    #[default]
    Automatic,
    Native,
    Proton,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExecutionProfile {
    pub working_dir: Option<PathBuf>,
    pub environment: BTreeMap<String, String>,
    pub runner: Runner,
    pub proton: Option<PathBuf>,
    pub before: Option<PathBuf>,
    pub after: Option<PathBuf>,
    /// Scripts iniciam sem janela; a pessoa pode exibir o console quando precisar interagir.
    pub show_console: bool,
}

impl ExecutionProfile {
    pub fn parse_environment(text: &str) -> Result<BTreeMap<String, String>> {
        let mut environment = BTreeMap::new();
        for entry in text.lines().flat_map(|line| line.split(" | ")).filter(|entry| !entry.trim().is_empty()) {
            let Some((name, value)) = entry.split_once('=') else {
                bail!(t!("Use NOME=valor para as variáveis de ambiente"));
            };
            let name = name.trim();
            if name.is_empty()
                || !name
                    .bytes()
                    .enumerate()
                    .all(|(i, ch)| ch == b'_' || ch.is_ascii_alphabetic() || (i > 0 && ch.is_ascii_digit()))
                || value.contains('\0')
            {
                bail!(t!("Nome ou valor de variável de ambiente inválido"));
            }
            environment.insert(name.to_string(), value.to_string());
        }
        Ok(environment)
    }

    pub fn environment_text(&self) -> String {
        self.environment.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join(" | ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiente_preserva_espacos_e_sinais_de_igual() {
        let vars = ExecutionProfile::parse_environment("PATH=C:/A;C:/B | DEBUG=1 | TEXT=a = b").unwrap();
        assert_eq!(vars["PATH"], "C:/A;C:/B");
        assert_eq!(vars["TEXT"], "a = b");
        assert!(ExecutionProfile::parse_environment("a").is_err());
        assert!(ExecutionProfile::parse_environment("1x=2").is_err());
    }
}
