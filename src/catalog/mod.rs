//! O catálogo de recompilações, emuladores e do tradutor, com os textos deles nas outras línguas.
//!
//! As fichas ficam no repositório infinity-deps, que as junta em um arquivo só. Uma cópia vai dentro do app, para ele
//! funcionar sem internet; ao abrir, ele procura uma mais nova. Assim, uma receita nova ou consertada chega sem
//! precisar de outra versão do Infinity.
mod check;
mod read;
mod remote;

pub use check::check;
pub(crate) use read::Entry;
pub use remote::find;

use crate::{emulators::System, recomps::Recomp, storage::Storage, translate::Pack};
use std::{
    collections::HashMap,
    fs,
    sync::{LazyLock, PoisonError, RwLock},
};

const FILE: &str = "catalog.json";

static EMBEDDED: LazyLock<&'static Catalog> = LazyLock::new(|| {
    let catalog = read::read(read::EMBEDDED, None).expect("vai dentro do app e um teste abre");
    Box::leak(Box::new(catalog))
});

/// O que está valendo, quando não é o que veio no app.
static ACTIVE: RwLock<Option<&'static Catalog>> = RwLock::new(None);

/// Um catálogo aberto fica na memória até o app fechar; são no máximo dois ou três.
pub struct Catalog {
    /// Cresce a cada publicação: o maior vale.
    pub(crate) number: u64,
    pub(crate) recomps: Vec<Recomp>,
    pub(crate) emulators: Vec<System>,
    pub(crate) translator: Pack,
    /// O que só uma versão mais nova do app sabe instalar.
    pub(crate) waiting: Vec<Waiting>,
    /// Por língua, `en` ou `es`, com o português de chave.
    texts: HashMap<String, HashMap<String, String>>,
}

/// Uma ficha que pede um Infinity mais novo.
#[derive(Debug, PartialEq)]
pub struct Waiting {
    pub name: String,
    /// `None` para um emulador.
    pub console: Option<String>,
}

impl Catalog {
    pub(crate) fn text(&'static self, language: &str, text: &str) -> Option<&'static str> {
        self.texts.get(language)?.get(text).map(String::as_str)
    }

    /// Passa a valer. Quem já mostrava algo do anterior continua com ele.
    pub fn activate(&'static self) {
        *ACTIVE.write().unwrap_or_else(PoisonError::into_inner) = Some(self);
    }
}

pub(crate) fn current() -> &'static Catalog {
    ACTIVE.read().unwrap_or_else(PoisonError::into_inner).unwrap_or(*EMBEDDED)
}

/// Usa o que foi baixado antes, se for mais novo que o do app.
pub fn load(storage: &Storage) {
    let saved = fs::read_to_string(storage.root.join(FILE)).ok();
    let saved = saved.and_then(|text| read::read(&text, Some(read::EMBEDDED)).ok());
    if let Some(catalog) = saved.filter(|catalog| catalog.number > EMBEDDED.number) {
        Box::leak(Box::new(catalog)).activate();
    }
}
