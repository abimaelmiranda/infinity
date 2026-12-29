//! Ajustes de um emulador sem abrir a janela dele. O que dá para mudar está em `assets/emulators/ajustes`.
//!
//! Não há como perguntar a um emulador quais opções ele tem, então a lista é nossa e diz em que versão foi conferida.
//! O teste `lista_bate_com_a_versao_nova` compara com o código que o projeto publicou por último.
mod ini;

use super::System;
use crate::{language::translate, storage::write_atomic, system::process, t};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// A lista de um emulador.
#[derive(Deserialize)]
pub struct Tuning {
    /// Arquivo de configuração, a partir da pasta do emulador.
    file: PathBuf,
    /// Última versão em que a lista foi conferida.
    pub checked: String,
    /// O emulador grava todas as opções; a que não estiver no arquivo não existe na versão instalada.
    writes_everything: bool,
    /// Código em que os nomes aparecem; `{}` é a versão. Só o teste usa.
    #[cfg_attr(not(test), expect(dead_code, reason = "só o teste de manutenção lê"))]
    source: String,
    options: Vec<Choice>,
}

/// Uma opção do emulador e o que ela aceita.
#[derive(Deserialize)]
pub struct Choice {
    section: String,
    key: String,
    pub label: String,
    pub about: String,
    default: String,
    /// O valor no arquivo e como ele aparece na tela.
    choices: Vec<(String, String)>,
}

/// Os ajustes de um emulador instalado, com os valores atuais.
pub struct Tuner {
    tuning: &'static Tuning,
    program: PathBuf,
    path: PathBuf,
    text: String,
}

fn lists() -> &'static [(&'static str, Tuning)] {
    static LISTS: OnceLock<Vec<(&'static str, Tuning)>> = OnceLock::new();
    LISTS.get_or_init(|| {
        [
            ("ps2", include_str!("../../../assets/emulators/ajustes/ps2.json")),
            ("psp", include_str!("../../../assets/emulators/ajustes/psp.json")),
        ]
        .map(|(id, text)| (id, serde_json::from_str(text).expect("a lista vai dentro do programa e os testes a leem")))
        .into()
    })
}

impl System {
    pub fn tuning(&self) -> Option<&'static Tuning> {
        lists().iter().find(|(id, _)| *id == self.id).map(|(_, tuning)| tuning)
    }

    pub fn tuner(&self, root: &Path) -> Result<Tuner> {
        let tuning = self.tuning().with_context(|| {
            t!("os ajustes do {emulator} ainda não estão disponíveis no Infinity", emulator = self.emulator)
        })?;
        let path = self.dir(root).join(&tuning.file);
        Ok(Tuner { tuning, program: self.program(root)?, text: read(&path)?, path })
    }
}

/// Antes de o emulador abrir pela primeira vez, o arquivo não existe.
fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result.with_context(|| t!("não foi possível ler {path}", path = path.display())),
    }
}

impl Tuner {
    /// O que esta versão do emulador tem.
    pub fn options(&self) -> impl Iterator<Item = &'static Choice> {
        let saved = self.tuning.options.iter().filter(|option| option.saved(&self.text).is_some()).count();
        // Com poucas no arquivo, o emulador ainda não gravou as dele: são só as que mudamos por aqui.
        let complete = self.tuning.writes_everything && saved * 2 > self.tuning.options.len();
        self.tuning.options.iter().filter(move |option| !complete || option.saved(&self.text).is_some())
    }

    pub fn value(&self, option: &'static Choice) -> String {
        let value = option.saved(&self.text).unwrap_or(&option.default);
        option.position(value).map_or_else(|| value.into(), |index| translate(&option.choices[index].1).into())
    }

    /// Passa para a escolha vizinha.
    pub fn step(&mut self, option: &Choice, forward: bool) -> Result<()> {
        self.change(|text| {
            let count = option.choices.len();
            let next = match option.position(option.saved(text).unwrap_or(&option.default)) {
                Some(index) => (index + if forward { 1 } else { count - 1 }) % count,
                None => 0,
            };
            option.write(text, &option.choices[next].0)
        })
    }

    /// Volta as opções da lista ao padrão do emulador. O resto do arquivo fica como está.
    pub fn reset(&mut self) -> Result<()> {
        let options: Vec<_> = self.options().collect();
        self.change(|text| options.iter().fold(text.into(), |text, option| option.write(&text, &option.default)))
    }

    fn change(&mut self, edit: impl FnOnce(&str) -> String) -> Result<()> {
        // Aberto, ele grava o arquivo ao sair e apagaria a mudança.
        if process::is_running(&self.program) {
            bail!(t!("feche o emulador antes de mudar os ajustes"));
        }
        let text = edit(&read(&self.path)?);
        fs::create_dir_all(self.path.parent().context(t!("arquivo sem pasta"))?)?;
        write_atomic(&self.path, text.as_bytes())?;
        self.text = text;
        Ok(())
    }
}

impl Choice {
    fn saved<'a>(&self, text: &'a str) -> Option<&'a str> {
        ini::get(text, &self.section, &self.key)
    }

    fn write(&self, text: &str, value: &str) -> String {
        // Sem a linha, o padrão já vale.
        if self.saved(text).is_none() && value == self.default {
            return text.into();
        }
        ini::set(text, &self.section, &self.key, value)
    }

    fn position(&self, value: &str) -> Option<usize> {
        // "1" e "1.000000" são o mesmo valor.
        let number = |text: &str| text.parse::<f64>().ok();
        self.choices.iter().position(|(choice, _)| {
            choice.eq_ignore_ascii_case(value) || number(choice).is_some_and(|n| number(value) == Some(n))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{emulators::find, http};

    fn tuner(id: &str, dir: &Path, text: &str) -> Tuner {
        let path = dir.join("pasta/x.ini");
        if !text.is_empty() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        let tuning = find(id).unwrap().tuning().unwrap();
        Tuner { tuning, program: dir.join("x.exe"), text: text.into(), path }
    }

    fn option(tuner: &Tuner, key: &str) -> &'static Choice {
        tuner.options().find(|option| option.key == key).unwrap()
    }

    #[test]
    fn listas_bem_formadas() {
        for (id, tuning) in lists() {
            assert!(find(id).is_some());
            for option in &tuning.options {
                assert!(option.position(&option.default).is_some(), "{} sem o padrão na lista", option.key);
                assert!(option.about.chars().count() <= 72, "{} não cabe em uma linha", option.key);
            }
        }
    }

    #[test]
    fn muda_e_volta_ao_padrao() {
        let dir = tempfile::tempdir().unwrap();
        let mut tuner = tuner("ps2", dir.path(), "[EmuCore/GS]\nupscale_multiplier = 2.000000\nOutra = 7\n");
        let (resolution, fxaa) = (option(&tuner, "upscale_multiplier"), option(&tuner, "fxaa"));
        assert_eq!(tuner.value(resolution), "720p");
        tuner.step(resolution, true).unwrap();
        tuner.step(fxaa, false).unwrap();
        let saved = fs::read_to_string(&tuner.path).unwrap();
        assert_eq!(saved, "[EmuCore/GS]\nupscale_multiplier = 3\nOutra = 7\nfxaa = true\n");
        tuner.reset().unwrap();
        assert_eq!(tuner.text, "[EmuCore/GS]\nupscale_multiplier = 1\nOutra = 7\nfxaa = false\n");
    }

    #[test]
    fn valor_desconhecido_so_muda_a_pedido() {
        let dir = tempfile::tempdir().unwrap();
        let mut tuner = tuner("ps2", dir.path(), "[EmuCore/GS]\nupscale_multiplier = 12\n");
        let resolution = option(&tuner, "upscale_multiplier");
        assert_eq!(tuner.value(resolution), "12");
        tuner.step(option(&tuner, "fxaa"), true).unwrap();
        assert_eq!(tuner.value(resolution), "12");
        tuner.step(resolution, true).unwrap();
        assert_eq!(tuner.value(resolution), "original");
    }

    #[test]
    fn opcao_que_saiu_do_emulador_some() {
        let dir = tempfile::tempdir().unwrap();
        let list = &find("psp").unwrap().tuning().unwrap().options;
        let shown = |keep: usize| {
            let text =
                list[..keep].iter().fold(String::new(), |text, o| ini::set(&text, &o.section, &o.key, &o.default));
            tuner("psp", dir.path(), &text).options().count()
        };
        assert_eq!(shown(list.len() - 1), list.len() - 1);
        assert_eq!(shown(1), list.len(), "o emulador ainda não abriu");
        assert_eq!(shown(0), list.len());
    }

    /// Falhou? O projeto renomeou ou tirou uma opção: acerte o JSON e a versão conferida.
    #[test]
    #[ignore = "precisa de internet"]
    fn lista_bate_com_a_versao_nova() {
        for (id, tuning) in lists() {
            let version = find(id).unwrap().latest().unwrap().version;
            let version = version.split(' ').next().unwrap();
            println!("{id}: conferida na {}, a mais nova é {version}", tuning.checked);
            let url = tuning.source.replace("{}", version);
            let source = http::agent().get(url).call().unwrap().body_mut().read_to_string().unwrap();
            let words: Vec<_> = source.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
            let gone: Vec<_> =
                tuning.options.iter().map(|option| &option.key).filter(|key| !words.contains(&key.as_str())).collect();
            assert!(gone.is_empty(), "{id}: não achei {gone:?} na {version}");
        }
    }
}
