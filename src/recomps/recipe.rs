//! A receita de instalação de um projeto: passos escritos no arquivo dele, que o app só executa.
use crate::{package::archive, t};
use serde::Deserialize;
use std::path::Path;

/// No lugar disto, um argumento recebe o arquivo que a pessoa escolheu.
pub(super) const CHOSEN: &str = "{jogo}";

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub(super) steps: Vec<Step>,
    /// Extensões do arquivo do jogo, quando algum passo precisa dele. Os outros projetos o pedem ao abrir.
    #[serde(default)]
    pub file: Vec<String>,
    /// O que abre o jogo, a partir da pasta dele.
    pub(super) program: String,
    #[serde(default)]
    pub(super) args: String,
}

/// Todo caminho parte da pasta do projeto e não sai dela.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Step {
    /// Baixa o .zip da última versão do projeto que tenha este pedaço no nome, confere e abre na pasta.
    Download {
        package: String,
        /// O SHA-256 que conferimos, quando o GitHub não informa o da versão.
        sha256: Option<String>,
        /// Aceita versões de teste, quando só elas trazem o .zip.
        #[serde(default)]
        beta: bool,
    },
    /// Baixa o instalador do projeto, que é um .exe, abre e espera a pessoa terminar.
    Setup {
        package: String,
        /// A pasta que ele sugere, a partir da pasta pessoal. É lá que o jogo é procurado.
        into: String,
    },
    /// Copia o arquivo escolhido para este lugar.
    Copy { to: String },
    /// Roda um programa que veio no pacote e espera terminar.
    Run { program: String, args: Vec<String> },
}

/// O trabalho que a instalação dá, conforme os passos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effort {
    /// Só baixar.
    Simple,
    /// Também leva o arquivo do jogo para o lugar.
    Copies,
    /// Quem instala é o programa do projeto, com perguntas próprias.
    Guided,
    /// Monta o programa a partir do arquivo do jogo, o que demora.
    Builds,
}

impl Effort {
    pub fn label(self) -> &'static str {
        match self {
            Effort::Simple => t!("um toque"),
            Effort::Copies => t!("pede o arquivo do jogo"),
            Effort::Guided => t!("abre o instalador do projeto"),
            Effort::Builds => t!("pede o arquivo do jogo e demora"),
        }
    }
}

impl Recipe {
    pub fn effort(&self) -> Effort {
        let any = |wanted: fn(&Step) -> bool| self.steps.iter().any(wanted);
        match () {
            _ if any(|step| matches!(step, Step::Setup { .. })) => Effort::Guided,
            _ if any(|step| matches!(step, Step::Run { .. })) => Effort::Builds,
            _ if any(|step| matches!(step, Step::Copy { .. })) => Effort::Copies,
            _ => Effort::Simple,
        }
    }

    pub fn needs_file(&self) -> bool {
        !self.file.is_empty()
    }

    /// O que há de errado na receita. Um teste passa por todas, e a instalação confere de novo.
    pub(super) fn problem(&self) -> Option<&'static str> {
        let stays = |path: &str| !path.is_empty() && archive::inside(Path::new(""), path).is_some();
        let uses_file = self.steps.iter().any(|step| match step {
            Step::Download { .. } | Step::Setup { .. } => false,
            Step::Copy { .. } => true,
            Step::Run { args, .. } => args.iter().any(|arg| arg.contains(CHOSEN)),
        });
        let inside = self.steps.iter().all(|step| match step {
            Step::Download { package, sha256, .. } => {
                !package.is_empty() && sha256.as_ref().is_none_or(|digest| digest.len() == 64)
            }
            Step::Setup { package, into } => !package.is_empty() && stays(into),
            Step::Copy { to } => stays(to),
            Step::Run { program, .. } => stays(program),
        });
        match () {
            _ if !matches!(self.steps[..], [Step::Download { .. }, ..] | [Step::Setup { .. }]) => {
                Some("começa por um download ou é só o instalador do projeto")
            }
            _ if !inside || !stays(&self.program) => {
                Some("um caminho sai da pasta do projeto ou o download está incompleto")
            }
            _ if uses_file != self.needs_file() => Some("`file` existe só quando um passo usa o arquivo"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(steps: &str, file: &str) -> Recipe {
        serde_json::from_str(&format!(r#"{{ "steps": [{steps}], "file": [{file}], "program": "a.exe" }}"#)).unwrap()
    }

    const DOWNLOAD: &str = r#"{ "do": "download", "package": "Win64" }"#;

    #[test]
    fn os_passos_dizem_o_trabalho() {
        assert_eq!(recipe(DOWNLOAD, "").effort(), Effort::Simple);
        let copies = recipe(&format!(r#"{DOWNLOAD}, {{ "do": "copy", "to": "data/a.z64" }}"#), r#""z64""#);
        assert_eq!((copies.effort(), copies.problem()), (Effort::Copies, None));
        let run = format!(r#"{DOWNLOAD}, {{ "do": "run", "program": "b.exe", "args": ["{CHOSEN}"] }}"#);
        assert_eq!((recipe(&run, r#""iso""#).effort(), recipe(&run, r#""iso""#).problem()), (Effort::Builds, None));
        assert!(recipe(&run, "").problem().is_some(), "o passo pede um arquivo que ninguém escolhe");
    }

    #[test]
    fn receita_nao_sai_da_pasta() {
        for path in ["../fora.exe", "C:/Windows/System32/cmd.exe", "/bin/sh", ""] {
            let run = format!(r#"{DOWNLOAD}, {{ "do": "run", "program": "{path}", "args": [] }}"#);
            assert!(recipe(&run, "").problem().is_some(), "{path}");
        }
        assert!(recipe(r#"{ "do": "copy", "to": "a" }"#, r#""iso""#).problem().is_some(), "sem download");
        let setup = |into: &str| recipe(&format!(r#"{{ "do": "setup", "package": "Setup", "into": "{into}" }}"#), "");
        assert_eq!((setup("Games/A").effort(), setup("Games/A").problem()), (Effort::Guided, None));
        assert!(setup("../A").problem().is_some());
        assert!(serde_json::from_str::<Step>(r#"{ "do": "apagar", "to": "a" }"#).is_err());
    }
}
