//! Ainda não há: só as falhas que o Rust vê são registradas, sem o retrato do app.
use crate::system::crash;
use anyhow::Result;
use std::path::Path;

pub enum Fault {}

impl Fault {
    pub fn describe(&self) -> String {
        match *self {}
    }
}

pub fn on_fault(_handler: fn(crash::Fault)) {}

pub fn dump(_file: &Path, _fault: Option<&Fault>) -> Result<bool> {
    Ok(false)
}
