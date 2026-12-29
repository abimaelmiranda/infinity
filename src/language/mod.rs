//! O idioma dos textos. O português está no código e serve de chave; os outros ficam em `assets/languages`, um arquivo
//! por língua. Um texto que falte na tradução aparece em português.
mod fill;
#[cfg(test)]
mod keys;

pub use fill::fill;

use crate::{catalog, system};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Language {
    Portuguese,
    English,
    Spanish,
}

type Texts = HashMap<&'static str, &'static str>;

static ACTIVE: AtomicU8 = AtomicU8::new(Language::Portuguese as u8);
static ENGLISH: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../../assets/languages/en.json")));
static SPANISH: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../../assets/languages/es.json")));

/// Um arquivo com erro deixa o app em português; um teste não deixa que ele chegue a ninguém.
fn read(file: &'static str) -> Texts {
    let texts: HashMap<String, String> = serde_json::from_str(file).unwrap_or_default();
    // Lido uma vez e usado até o app fechar.
    texts.into_iter().map(|(key, text)| (&*key.leak(), &*text.leak())).collect()
}

impl Language {
    pub const ALL: [Language; 3] = [Language::Portuguese, Language::English, Language::Spanish];

    /// Cada língua com o próprio nome, para quem caiu na errada conseguir voltar.
    pub fn label(self) -> &'static str {
        match self {
            Language::Portuguese => "Português",
            Language::English => "English",
            Language::Spanish => "Español",
        }
    }

    /// A do sistema ou, se não a temos, inglês.
    pub fn of_system() -> Self {
        Self::from_code(&system::language::code())
    }

    fn from_code(code: &str) -> Self {
        match code.get(..2).map(str::to_lowercase).as_deref() {
            Some("pt") => Language::Portuguese,
            Some("es") => Language::Spanish,
            _ => Language::English,
        }
    }

    pub fn active() -> Self {
        let active = ACTIVE.load(Ordering::Relaxed);
        Self::ALL.into_iter().find(|language| *language as u8 == active).unwrap_or(Language::Portuguese)
    }

    /// Vale para tudo o que for escrito daqui em diante.
    pub fn activate(self) {
        ACTIVE.store(self as u8, Ordering::Relaxed);
    }

    /// Como as lojas chamam os textos nesta língua, no formato da web.
    pub(crate) fn locale(self) -> &'static str {
        match self {
            Language::Portuguese => "pt-BR",
            Language::English => "en-US",
            Language::Spanish => "es-MX",
        }
    }

    /// Um número já escrito com ponto, do jeito da língua. A América Latina se divide; fica o ponto do México.
    pub fn decimal(self, number: &str) -> String {
        match self {
            Language::Portuguese => number.replace('.', ","),
            Language::English | Language::Spanish => number.into(),
        }
    }

    /// O nome que a Steam dá à língua.
    pub(crate) fn steam(self) -> &'static str {
        match self {
            Language::Portuguese => "brazilian",
            Language::English => "english",
            Language::Spanish => "latam",
        }
    }

    /// No app ou, para o que veio do catálogo, junto com ele.
    fn find(self, text: &str) -> Option<&'static str> {
        let code = match self {
            Language::Portuguese => return None,
            Language::English => "en",
            Language::Spanish => "es",
        };
        self.texts()?.get(text).copied().or_else(|| catalog::current().text(code, text))
    }

    fn texts(self) -> Option<&'static Texts> {
        match self {
            Language::Portuguese => None,
            Language::English => Some(&ENGLISH),
            Language::Spanish => Some(&SPANISH),
        }
    }
}

/// O texto no idioma em uso.
pub fn translate(text: &'static str) -> &'static str {
    Language::active().find(text).unwrap_or(text)
}

/// Como `translate`, para um texto que não vive para sempre.
pub fn translated(text: &str) -> String {
    Language::active().find(text).unwrap_or(text).into()
}

/// Texto que a pessoa lê: `t!("Jogar")` ou, com valores, `t!("Baixando {percent}%", percent)`. Um valor que não é uma
/// variável ganha nome: `t!("Faltam {count}", count = list.len())`.
#[macro_export]
macro_rules! t {
    ($text:literal) => {
        $crate::language::translate($text)
    };
    ($text:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::language::fill(
            $crate::language::translate($text),
            &[$((stringify!($name), &$crate::t!(@value $name $($value)?) as &dyn std::fmt::Display)),+],
        )
    };
    (@value $name:ident) => { $name };
    (@value $name:ident $value:expr) => { $value };
}

/// Marca, em uma constante, um texto que só será traduzido por `translate` na hora de mostrar.
#[macro_export]
macro_rules! later {
    ($text:literal) => {
        $text
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconhece_a_lingua_do_sistema() {
        for (code, language) in [
            ("pt-BR", Language::Portuguese),
            ("PT-PT", Language::Portuguese),
            ("es-419", Language::Spanish),
            ("en-US", Language::English),
            ("ja-JP", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::from_code(code), language, "{code}");
        }
    }

    #[test]
    fn poe_os_valores_no_lugar() {
        let name = "Ico";
        assert_eq!(t!("{name} tem {count} saves", name, count = 1 + 1), "Ico tem 2 saves");
        assert_eq!(t!("texto que ninguém traduziu"), "texto que ninguém traduziu");
    }
}
