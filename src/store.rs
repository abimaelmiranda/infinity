//! O contrato que cada loja cumpre. A interface só conhece este `trait`: para somar uma loja,
//! basta implementá-lo e incluí-la em [`Stores::open`].
use crate::{
    download::Download,
    epic::client::Epic,
    language::translate,
    model::{Game, Source},
    package::Outcome,
    steam::client::Steam,
    storage::Storage,
    system, t,
};
use anyhow::{Result, bail};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

/// Pasta onde dá para instalar.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Número da biblioteca, nas lojas que numeram as delas.
    pub index: u32,
    pub path: PathBuf,
    pub free: u64,
}

/// Jogos que a loja conhece.
#[derive(Default)]
pub struct Catalog {
    pub games: Vec<Game>,
    /// Falha que não impediu o resto, como sessão expirada ou internet fora.
    pub warning: Option<String>,
}

/// Como terminou uma instalação que não deu erro.
#[derive(Debug, PartialEq)]
pub enum Installation {
    Done,
    Cancelled,
    /// O cliente da loja aceitou o pedido e segue baixando por conta própria.
    Requested,
}

/// Como terminou uma remoção que não deu erro.
#[derive(Debug, PartialEq)]
pub enum Removal {
    Gone,
    /// Falta a pessoa concluir na janela da loja; o texto diz o que fazer.
    Handed(&'static str),
}

/// O que a loja explica antes de fazer.
#[derive(Clone, Copy, PartialEq)]
pub enum Notice {
    Install,
    Cancel,
    Uninstall,
}

/// Programa à parte com que a loja instala os jogos sem o cliente dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub name: &'static str,
    /// Bytes a baixar.
    pub size: u64,
    /// Já está neste PC.
    pub ready: bool,
}

/// Janela ou página da loja que a interface oferece abrir.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub label: &'static str,
    pub url: String,
    /// O que dizer quando o programa que abre o link não existe neste PC.
    pub missing: &'static str,
}

impl Window {
    pub fn open(&self) -> Result<()> {
        open_link(&self.url, self.missing)
    }
}

pub(crate) fn open_link(url: &str, missing: &'static str) -> Result<()> {
    let protocol = url.split(':').next().unwrap_or_default();
    if protocol != "https" && !system::has_protocol(protocol) {
        bail!(translate(missing));
    }
    system::open(url, "", None).map(drop)
}

/// Os métodos que falam com a internet ou esperam a loja bloqueiam: rode em uma thread própria.
pub trait Store: Send + Sync {
    fn source(&self) -> Source;

    /// Junta o que a conta tem com o que está no disco. `known` evita perguntar de novo o que já se sabe.
    fn sync(&self, known: &[Game]) -> Catalog;

    /// Ids que o cliente da loja tem instalados. Quando a lista muda, a biblioteca sincroniza.
    fn installed(&self) -> Vec<String>;

    /// O que o cliente da loja está baixando por conta própria, por id do jogo.
    fn downloads(&self) -> HashMap<String, Download> {
        HashMap::new()
    }

    fn launch(&self, game: &Game) -> Result<()>;

    /// Onde dá para instalar sem sair do Infinity, do disco com mais espaço para o com menos.
    fn places(&self) -> Vec<Place>;

    /// Bytes que o jogo pede, se a loja informar.
    fn required_space(&self, game: &Game) -> Option<u64>;

    fn install(
        &self,
        game: &Game,
        place: &Place,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Installation>;

    /// Instalação pela janela da própria loja, quando ela existe.
    fn install_window(&self, game: &Game) -> Option<Window>;

    /// O programa que `add_tool` sabe baixar, já baixado ou não.
    fn tool(&self) -> Option<Tool> {
        None
    }

    /// Só com a pessoa aceitando.
    fn add_tool(&self, _cancel: &AtomicBool, _notify: &mut dyn FnMut(Download)) -> Result<Outcome> {
        Ok(Outcome::Current)
    }

    fn downloads_window(&self) -> Option<Window> {
        None
    }

    /// A atualização deste jogo é pedida por aqui, e não feita sozinha pelo cliente da loja.
    fn can_update(&self, _game: &Game) -> bool {
        false
    }

    fn update(&self, _game: &Game, _cancel: &AtomicBool, _notify: &mut dyn FnMut(Download)) -> Result<Installation> {
        bail!(t!("esta loja atualiza os jogos sozinha"))
    }

    /// Apaga o jogo do disco, inclusive um download pela metade.
    fn uninstall(&self, game: &Game) -> Result<Removal>;

    fn notice(&self, notice: Notice, game: &Game) -> &'static str;
}

/// Todas as lojas. Copiar é barato: as cópias dividem as mesmas lojas.
#[derive(Clone)]
pub struct Stores(Arc<[Box<dyn Store>]>);

impl Stores {
    pub fn open(storage: &Storage) -> Self {
        Self::new(vec![Box::new(Steam::new(storage)), Box::new(Epic::new(storage))])
    }

    pub fn new(stores: Vec<Box<dyn Store>>) -> Self {
        Self(stores.into())
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Store> {
        self.0.iter().map(Box::as_ref)
    }

    /// `None` para jogos adicionados à mão.
    pub fn of(&self, source: Source) -> Option<&dyn Store> {
        self.iter().find(|store| store.source() == source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_a_loja_de_cada_jogo() {
        let dir = tempfile::tempdir().unwrap();
        let stores = Stores::open(&Storage::at(dir.path().into()).unwrap());
        for source in [Source::Steam, Source::Epic] {
            assert!(stores.of(source).is_some_and(|store| store.source() == source));
        }
        assert!(stores.of(Source::Manual).is_none());
    }

    #[test]
    fn avisa_quando_falta_o_programa_do_link() {
        let error = open_link("infinity-inexistente://abrir", "não está instalado").unwrap_err();
        assert_eq!(error.to_string(), "não está instalado");
    }
}
