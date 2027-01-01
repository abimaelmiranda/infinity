//! Um emulador para cada console: baixa do projeto oficial, instala em uma pasta própria e abre os jogos.
//! BIOS, firmware e jogos são de cada um; nada disso é baixado aqui.
mod games;
mod install;
mod release;
pub mod tuning;

use crate::{
    catalog::{self, Waiting},
    language::translate,
    manual,
    package::{Installed, archive::inside},
    settings::Settings,
    storage::Storage,
    system, t,
};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Onde o projeto publica as versões.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Origin {
    /// Repositório, um pedaço do nome do arquivo e o final dele. O GitHub informa o SHA-256.
    GitHub { repository: String, package: String, end: String },
    /// O Dolphin publica no próprio site, por HTTPS e sem assinatura.
    Dolphin,
}

/// O que faz o emulador guardar tudo na própria pasta.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Portable {
    Already,
    File(String),
    Folder(String),
}

/// O que falta trazer do console de verdade.
#[derive(PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Firmware {
    None,
    /// Arquivo que vai para esta pasta do emulador.
    Bios(String),
    /// Atualização oficial do PS3, que o próprio emulador instala.
    Ps3,
}

/// Como os jogos aparecem no disco.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Shape {
    Files(Vec<String>),
    /// Pasta com este programa dentro e o título neste PARAM.SFO.
    Folder {
        program: String,
        info: String,
    },
}

/// A configuração inicial, para quem não vem com o controle mapeado.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    file: String,
    lines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    /// O nome do arquivo da ficha.
    pub id: String,
    pub name: String,
    pub emulator: String,
    pub firmware: Firmware,
    origin: Origin,
    /// Começo do nome do programa; o final muda conforme a versão.
    program: String,
    portable: Portable,
    setup: Option<Setup>,
    /// `{}` é o jogo.
    args: String,
    games: Shape,
    /// O que dá para ajustar por aqui.
    pub(crate) tuning: Option<tuning::List>,
}

impl catalog::Entry for System {
    fn name(&self) -> &str {
        &self.name
    }

    fn problem(&self) -> Option<String> {
        let mut paths = vec![&self.emulator];
        match &self.portable {
            Portable::Already => {}
            Portable::File(path) | Portable::Folder(path) => paths.push(path),
        }
        if let Firmware::Bios(path) = &self.firmware {
            paths.push(path);
        }
        paths.extend(self.setup.iter().map(|setup| &setup.file));
        let leaves = |path: &&String| path.is_empty() || inside(Path::new(""), path).is_none();
        match () {
            _ if paths.iter().any(leaves) => Some("um caminho sai da pasta do emulador".into()),
            _ if self.program.is_empty() || !self.args.contains("{}") => Some("falta como abrir o jogo".into()),
            _ => self.tuning.as_ref()?.problem(),
        }
    }

    fn texts(&self) -> Vec<&String> {
        self.tuning.iter().flat_map(tuning::List::texts).collect()
    }
}

/// Os emuladores, pela ordem do nome do console.
pub fn all() -> &'static [System] {
    &catalog::current().emulators
}

/// Os que só um Infinity mais novo sabe instalar.
pub fn waiting() -> impl Iterator<Item = &'static Waiting> {
    catalog::current().waiting.iter().filter(|one| one.console.is_none())
}

pub fn find(id: &str) -> Option<&'static System> {
    all().iter().find(|system| system.id == id)
}

/// Pasta escolhida ou "Emuladores" dentro da primeira pasta de jogos do PC.
pub fn root(settings: &Settings, storage: &Storage) -> PathBuf {
    settings.emulators.clone().unwrap_or_else(|| manual::shelf(storage, "Emuladores"))
}

impl System {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(&self.emulator)
    }

    /// Pasta de jogos usada enquanto outra não é escolhida.
    pub fn default_games(&self, root: &Path) -> PathBuf {
        root.join("Jogos").join(&self.name)
    }

    pub fn installed(&self, root: &Path) -> Option<Installed> {
        Installed::read(&self.dir(root))
    }

    fn program(&self, root: &Path) -> Result<PathBuf> {
        let installed =
            self.installed(root).with_context(|| t!("instale o {emulator} em Emuladores", emulator = self.emulator))?;
        Ok(self.dir(root).join(installed.program))
    }

    pub fn has_firmware(&self, root: &Path) -> bool {
        let dir = self.dir(root);
        match &self.firmware {
            Firmware::None => true,
            Firmware::Bios(folder) => fs::read_dir(dir.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| self.valid_bios(&entry.path())),
            Firmware::Ps3 => dir.join("portable/dev_flash/vsh/etc/version.txt").is_file(),
        }
    }

    fn valid_bios(&self, file: &Path) -> bool {
        // As ROMs de BIOS são imagens brutas. Um ZIP grande não significa que a BIOS está disponível.
        let size = match self.id.as_str() {
            "ps1" => 512 * 1024,
            "ps2" => 4 * 1024 * 1024,
            _ => return false,
        };
        file.metadata().is_ok_and(|data| data.is_file() && data.len() == size)
            && !file
                .extension()
                .is_some_and(|ext| ["zip", "7z", "rar", "gz"].iter().any(|known| ext.eq_ignore_ascii_case(known)))
    }

    pub fn add_firmware(&self, root: &Path, file: &Path) -> Result<()> {
        match &self.firmware {
            Firmware::None => {}
            Firmware::Bios(folder) => {
                if !self.valid_bios(file) {
                    bail!(t!(
                        "Escolha a BIOS extraída do console, em vez de um arquivo compactado ou de outro console"
                    ));
                }
                let folder = self.dir(root).join(folder);
                fs::create_dir_all(&folder)?;
                let target = folder.join(file.file_name().context(t!("arquivo sem nome"))?);
                if fs::canonicalize(&target).ok().as_ref() != Some(&fs::canonicalize(file)?) {
                    fs::copy(file, target)?;
                }
            }
            Firmware::Ps3 => {
                let program = self.program(root)?;
                system::open(&program, &format!("--installfw {}", quoted(file)), program.parent())?;
            }
        }
        Ok(())
    }

    /// Abre só o emulador, para configurar.
    pub fn open(&self, root: &Path) -> Result<()> {
        let program = self.program(root)?;
        system::open(&program, "", program.parent()).map(|_| ())
    }

    /// Abre um jogo em tela cheia e devolve o processo.
    pub fn launch(&'static self, root: &Path, game: &Path) -> Result<Option<u32>> {
        if !game.is_file() {
            bail!(t!("{path} não foi encontrado", path = game.display()));
        }
        let program = self.program(root)?;
        if !self.has_firmware(root) {
            bail!(t!("falta a BIOS do {console}: veja em Menu > Emuladores", console = translate(&self.name)));
        }
        system::open(&program, &self.args.replace("{}", &quoted(game)), program.parent())
    }
}

/// Um caminho do Windows nunca tem aspas, então basta cercar.
fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bios_precisa_existir_para_jogar() {
        let dir = tempfile::tempdir().unwrap();
        let system = find("ps1").unwrap();
        assert!(!system.has_firmware(dir.path()));
        let bios = dir.path().join("scph.bin");
        fs::write(&bios, vec![0; 512 * 1024]).unwrap();
        system.add_firmware(dir.path(), &bios).unwrap();
        assert!(system.has_firmware(dir.path()));
        assert!(find("psp").unwrap().has_firmware(dir.path()));
        let ps2 = find("ps2").unwrap();
        assert!(ps2.add_firmware(dir.path(), &bios).is_err());
        let archive = dir.path().join("bios.zip");
        fs::write(&archive, vec![0; 4 * 1024 * 1024]).unwrap();
        assert!(ps2.add_firmware(dir.path(), &archive).is_err());
        let ps2_bios = dir.path().join("ps2.bin");
        fs::write(&ps2_bios, vec![0; 4 * 1024 * 1024]).unwrap();
        ps2.add_firmware(dir.path(), &ps2_bios).unwrap();
        assert!(ps2.has_firmware(dir.path()));
        ps2.add_firmware(dir.path(), &ps2.dir(dir.path()).join("bios/ps2.bin")).unwrap();
    }
}
