//! O que a instalação de um programa deixa no sistema.
use super::os;
use std::path::PathBuf;

/// A pasta em que ele diz estar instalado, para esta pessoa.
pub fn folder(name: &str) -> Option<PathBuf> {
    os::installed::folder(name)
}
