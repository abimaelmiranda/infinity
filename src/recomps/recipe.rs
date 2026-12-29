//! A receita de instalação de um projeto: passos escritos no arquivo dele, que o app só executa.
use crate::{
    package::{Installed, archive},
    t,
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

/// No lugar disto, um argumento ou ajuste recebe o arquivo ou a pasta que a pessoa escolheu.
pub(super) const CHOSEN: &str = "{jogo}";

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub(super) steps: Vec<Step>,
    /// Extensões do arquivo do jogo, quando algum passo precisa dele. Os outros projetos o pedem ao abrir.
    #[serde(default)]
    pub file: Vec<String>,
    /// Aceita também uma pasta, que precisa ter estes arquivos dentro. A lista pode ser vazia.
    pub folder: Option<Vec<String>>,
    /// O que abre o jogo, a partir da pasta dele.
    pub(super) program: String,
    #[serde(default)]
    pub(super) args: String,
    /// O programa que mostra a janela de opções do projeto quando é aberto sem argumentos.
    pub(super) launcher: Option<String>,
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
        /// Arquivos de ajustes que vêm no pacote e uma atualização não pode trocar.
        #[serde(default)]
        keep: Vec<String>,
    },
    /// Baixa o instalador do projeto, que é um .exe, abre e espera a pessoa terminar.
    Setup {
        package: String,
        /// A pasta que ele sugere, a partir da pasta pessoal. É lá que o jogo é procurado.
        into: String,
    },
    /// Copia o arquivo escolhido para este lugar.
    Copy { to: String },
    /// Escreve estes valores no arquivo de ajustes do projeto, um .json, sem tocar nos outros.
    Settings { file: String, set: Map<String, Value> },
    /// Roda um programa que veio no pacote e espera terminar.
    Run {
        program: String,
        args: Vec<String>,
        /// Os argumentos de uma atualização, quando o projeto guarda a cópia do jogo e não precisa dela outra vez.
        again: Option<Vec<String>>,
        /// O programa conta o andamento em linhas de JSON. Aqui fica o texto de cada `error` que ele devolve.
        problems: Option<BTreeMap<String, String>>,
    },
}

/// O trabalho que a instalação dá, conforme os passos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effort {
    /// Só baixar.
    Simple,
    /// Também leva o arquivo do jogo para o lugar ou diz ao projeto onde ele está.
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
            Effort::Copies => t!("pede a sua cópia do jogo"),
            Effort::Guided => t!("abre o instalador do projeto"),
            Effort::Builds => t!("pede a sua cópia do jogo e demora"),
        }
    }
}

impl Recipe {
    pub fn effort(&self) -> Effort {
        let any = |wanted: fn(&Step) -> bool| self.steps.iter().any(wanted);
        match () {
            _ if any(|step| matches!(step, Step::Setup { .. })) => Effort::Guided,
            _ if any(|step| matches!(step, Step::Run { .. })) => Effort::Builds,
            _ if any(|step| matches!(step, Step::Copy { .. } | Step::Settings { .. })) => Effort::Copies,
            _ => Effort::Simple,
        }
    }

    /// Algum passo usa a cópia do jogo. Os outros projetos a pedem ao abrir.
    pub fn needs_copy(&self) -> bool {
        !self.file.is_empty() || self.folder.is_some()
    }

    /// Se esta instalação precisa que a pessoa escolha a cópia: ao atualizar, muitas já a guardaram.
    pub fn asks_copy(&self, installed: Option<&Installed>) -> bool {
        self.needs_copy() && installed.is_none_or(|installed| !self.is_kept(installed))
    }

    /// Instalado por uma receita antiga, que não montava o jogo.
    pub(super) fn is_stale(&self, installed: &Installed) -> bool {
        let builds = self.steps.iter().any(|step| matches!(step, Step::Run { again: Some(_), .. }));
        builds && installed.program != Path::new(&self.program)
    }

    /// O que está instalado se atualiza sozinho: nenhum passo volta a precisar da cópia.
    fn is_kept(&self, installed: &Installed) -> bool {
        self.steps.iter().all(|step| match step {
            Step::Run { again: Some(_), .. } => !self.is_stale(installed),
            Step::Run { args, .. } => !args.iter().any(|arg| arg.contains(CHOSEN)),
            _ => true,
        })
    }

    /// Diz o que falta na cópia escolhida, antes de baixar qualquer coisa.
    pub(super) fn refuses(&self, chosen: &Path) -> Option<String> {
        if !chosen.is_dir() {
            return None;
        }
        let Some(needed) = &self.folder else { return Some(t!("escolha o arquivo do jogo, e não uma pasta").into()) };
        let file = needed.iter().find(|file| !chosen.join(file).is_file())?;
        Some(t!("esta pasta não tem o arquivo {file}; escolha a pasta principal do jogo", file))
    }

    /// O que há de errado na receita. Um teste passa por todas, e a instalação confere de novo.
    pub(super) fn problem(&self) -> Option<&'static str> {
        let stays = |path: &str| !path.is_empty() && archive::inside(Path::new(""), path).is_some();
        let uses_file = self.steps.iter().any(|step| match step {
            Step::Download { .. } | Step::Setup { .. } => false,
            Step::Copy { .. } => true,
            Step::Settings { set, .. } => {
                set.values().any(|value| value.as_str().is_some_and(|text| text.contains(CHOSEN)))
            }
            Step::Run { args, .. } => args.iter().any(|arg| arg.contains(CHOSEN)),
        });
        let inside = self.steps.iter().all(|step| match step {
            Step::Download { package, sha256, keep, .. } => {
                !package.is_empty()
                    && keep.iter().all(|file| stays(file))
                    && sha256.as_ref().is_none_or(|digest| digest.len() == 64)
            }
            Step::Setup { package, into } => !package.is_empty() && stays(into),
            Step::Copy { to } => stays(to),
            Step::Settings { file, set } => stays(file) && !set.is_empty(),
            Step::Run { program, .. } => stays(program),
        });
        match () {
            _ if !matches!(self.steps[..], [Step::Download { .. }, ..] | [Step::Setup { .. }]) => {
                Some("começa por um download ou é só o instalador do projeto")
            }
            _ if !inside || !stays(&self.program) => {
                Some("um caminho sai da pasta do projeto ou o download está incompleto")
            }
            _ if uses_file != self.needs_copy() => {
                Some("`file` e `folder` existem só quando um passo usa a cópia do jogo")
            }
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
    fn atualizar_so_pede_a_copia_quando_precisa() {
        let installed = |program: &str| Installed { version: "1".into(), program: program.into() };
        let run = |more: &str| {
            let step = format!(r#"{{ "do": "run", "program": "b.exe", "args": ["{CHOSEN}"]{more} }}"#);
            recipe(&format!("{DOWNLOAD}, {step}"), r#""iso""#)
        };
        assert!(run("").asks_copy(None) && run("").asks_copy(Some(&installed("a.exe"))));
        let keeps = run(r#", "again": []"#);
        assert!(keeps.asks_copy(None) && !keeps.asks_copy(Some(&installed("a.exe"))));
        assert!(keeps.asks_copy(Some(&installed("antigo.exe"))), "a receita antiga não montava o jogo");
        let set = format!(r#"{DOWNLOAD}, {{ "do": "settings", "file": "s.json", "set": {{ "pasta": "{CHOSEN}" }} }}"#);
        let set = recipe(&set, r#""iso""#);
        assert_eq!((set.effort(), set.problem()), (Effort::Copies, None));
        assert!(set.asks_copy(None) && !set.asks_copy(Some(&installed("a.exe"))));
        assert!(!recipe(DOWNLOAD, "").asks_copy(None));
    }

    #[test]
    fn pasta_incompleta_e_recusada() {
        let dir = tempfile::tempdir().unwrap();
        let mut recipe = recipe(DOWNLOAD, "");
        assert!(recipe.refuses(dir.path()).is_some(), "só aceita arquivo");
        recipe.folder = Some(vec!["eboot.bin".into()]);
        assert!(recipe.refuses(dir.path()).unwrap().contains("eboot.bin"));
        std::fs::write(dir.path().join("eboot.bin"), "a").unwrap();
        assert_eq!(recipe.refuses(dir.path()), None);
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
