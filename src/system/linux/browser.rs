//! Falta o motor das páginas, que aqui será o WebKitGTK. Até lá os links abrem no navegador da pessoa.
use crate::system::{
    browser::{Event, Visit},
    desktop::Handle,
};
use crate::t;
use anyhow::{Result, bail};
use std::{convert::Infallible, path::Path};

pub const SUPPORTED: bool = false;

pub struct Browser(Infallible);

impl Browser {
    pub fn open(_window: Handle, _folder: &Path, _visit: Visit, _send: impl Fn(Event) + 'static) -> Result<Self> {
        bail!(t!("as páginas da web ainda não abrem dentro do app no Linux"))
    }

    pub fn place(&self, _edges: [i32; 4]) -> bool {
        match self.0 {}
    }

    pub fn show(&self, _visible: bool) {
        match self.0 {}
    }

    pub fn focus(&self) {
        match self.0 {}
    }

    pub fn reveal_field(&self) {
        match self.0 {}
    }

    pub fn back(&self) -> bool {
        match self.0 {}
    }

    pub fn close_popup(&self) -> bool {
        match self.0 {}
    }

    pub fn forward(&self) {
        match self.0 {}
    }

    pub fn is_playing(&self) -> bool {
        match self.0 {}
    }
}
