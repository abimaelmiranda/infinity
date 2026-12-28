//! A lista de programas do Windows, na conta da pessoa.
use super::registry::{HKEY_CURRENT_USER, registry_string};
use std::path::PathBuf;

const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

pub fn folder(name: &str) -> Option<PathBuf> {
    registry_string(HKEY_CURRENT_USER, &format!(r"{LIST}\{name}"), "InstallLocation").map(PathBuf::from)
}
