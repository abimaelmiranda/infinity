//! Baixa o Legendary da página oficial, quando a pessoa aceita.
//!
//! A versão é fixa, a que testamos: uma nova que mude os comandos dele quebraria a instalação dos jogos.
use super::EXE;
use crate::{
    download::Download,
    package::{Outcome, Package},
    storage::Storage,
    store::Tool,
};
use anyhow::Result;
use std::{fs, sync::atomic::AtomicBool};

pub const TOOL: Tool = Tool { name: "Legendary", size: 17_654_404, ready: false };

const VERSION: &str = "0.21.1";
const FILE: &str = "legendary_windows_x64.exe";
const SHA256: &str = "6be77857dc0a6dd33ea7442ce8b5291944ec6da53757f81ca95b57ce794baf5b";

/// No Linux ele vem das lojas de programas.
pub const OFFERED: bool = cfg!(all(windows, target_arch = "x86_64"));

pub fn fetch(storage: &Storage, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<Outcome> {
    let package = Package {
        version: VERSION.into(),
        file: FILE.into(),
        url: format!("https://github.com/legendary-gl/legendary/releases/download/{VERSION}/{FILE}"),
        sha256: Some(SHA256.into()),
    };
    save(&package, storage, cancel, notify)
}

/// O programa só ganha o nome final depois de inteiro e conferido.
fn save(
    package: &Package,
    storage: &Storage,
    cancel: &AtomicBool,
    notify: &mut dyn FnMut(Download),
) -> Result<Outcome> {
    let partial = storage.root.join(format!("{EXE}.part"));
    let result = package.fetch(&partial, cancel, notify).and_then(|complete| {
        if !complete {
            return Ok(Outcome::Cancelled);
        }
        fs::rename(&partial, storage.root.join(EXE))?;
        Ok(Outcome::Done)
    });
    _ = fs::remove_file(&partial);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::{serve, sha256};

    #[test]
    fn so_fica_no_disco_se_for_o_esperado() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let package = |sha256| Package {
            version: VERSION.into(),
            file: FILE.into(),
            url: serve(b"programa".to_vec()),
            sha256: Some(sha256),
        };
        let left = || fs::read_dir(dir.path()).unwrap().flatten().any(|entry| entry.path().is_file());
        let run = |package: &Package, cancel| save(package, &storage, &AtomicBool::new(cancel), &mut |_| ());
        assert!(run(&package("outro".into()), false).is_err());
        assert!(!left());
        assert_eq!(run(&package(sha256(b"programa")), true).unwrap(), Outcome::Cancelled);
        assert!(!left());
        assert_eq!(run(&package(sha256(b"programa")), false).unwrap(), Outcome::Done);
        assert_eq!(fs::read(dir.path().join(EXE)).unwrap(), b"programa");
    }

    #[test]
    #[ignore = "precisa de internet"]
    fn baixa_o_de_verdade() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        assert_eq!(fetch(&storage, &AtomicBool::new(false), &mut |_| ()).unwrap(), Outcome::Done);
        let program = dir.path().join(EXE);
        assert_eq!(program.metadata().unwrap().len(), TOOL.size);
        let answer = std::process::Command::new(program).arg("--version").output().unwrap();
        assert!(String::from_utf8_lossy(&answer.stdout).contains(VERSION));
    }
}
