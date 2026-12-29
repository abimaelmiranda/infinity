//! A versão mais nova que cada projeto publicou.
use super::{Origin, System};
use crate::{
    http,
    package::{
        Package,
        release::{Wanted, github},
    },
    t,
};
use anyhow::{Context, Result};

const DOLPHIN: &str = "https://dolphin-emu.org/update/latest/beta";

impl System {
    pub(super) fn latest(&self) -> Result<Package> {
        let found = match &self.origin {
            Origin::GitHub { repository, package, end } => {
                github(repository, &Wanted { part: package, end, sha256: None, beta: false })?
            }
            Origin::Dolphin => dolphin(&http::get(DOLPHIN, &[], None)?.ok()?),
        };
        found.with_context(|| {
            t!("o projeto do {emulator} não tem uma versão para Windows agora", emulator = self.emulator)
        })
    }
}

fn dolphin(release: &serde_json::Value) -> Option<Package> {
    let artifact = release["artifacts"].as_array()?.iter().find(|item| item["system"] == "Windows x64")?;
    let url = artifact["url"].as_str().filter(|url| url.starts_with("https://dl.dolphin-emu.org/"))?;
    Some(Package {
        version: release["shortrev"].as_str()?.into(),
        file: url.rsplit('/').next()?.into(),
        url: url.into(),
        sha256: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulators::all;
    use serde_json::json;

    #[test]
    fn acha_o_dolphin_do_windows() {
        let body = json!({ "shortrev": "2612", "artifacts": [
            { "system": "Windows x64", "url": "https://dl.dolphin-emu.org/releases/2612/dolphin-2612-x64.7z" }] });
        assert_eq!(dolphin(&body).unwrap().file, "dolphin-2612-x64.7z");
    }

    /// Consulta os projetos de verdade, sem baixar os pacotes.
    #[test]
    #[ignore = "precisa de internet"]
    fn todos_os_projetos_publicam_para_windows() {
        for system in all() {
            let package = system.latest().unwrap();
            println!("{}: {} · {}", system.emulator, package.version, package.file);
        }
    }
}
