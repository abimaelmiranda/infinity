//! Um emulador para cada console: baixa do projeto oficial, instala em uma pasta própria e abre os jogos.
//! BIOS, firmware e jogos são de cada um; nada disso é baixado aqui.
mod catalog;
mod games;
mod install;
mod release;
pub mod tuning;

use crate::{language::translate, manual, package::Installed, settings::Settings, storage::Storage, system, t};
use anyhow::{Context, Result, bail};
pub use catalog::SYSTEMS;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Onde o projeto publica as versões.
enum Origin {
    /// Repositório, um pedaço do nome do arquivo e o final dele. O GitHub informa o SHA-256.
    GitHub(&'static str, &'static str, &'static str),
    /// O Dolphin publica no próprio site, por HTTPS e sem assinatura.
    Dolphin,
}

/// O que faz o emulador guardar tudo na própria pasta.
enum Portable {
    Already,
    File(&'static str),
    Folder(&'static str),
}

/// O que falta trazer do console de verdade.
#[derive(Clone, Copy, PartialEq)]
pub enum Firmware {
    None,
    /// Arquivo que vai para esta pasta do emulador.
    Bios(&'static str),
    /// Atualização oficial do PS3, que o próprio emulador instala.
    Ps3,
}

/// Como os jogos aparecem no disco.
enum Shape {
    Files(&'static [&'static str]),
    /// Pasta com este programa dentro e o título neste PARAM.SFO.
    Folder {
        program: &'static str,
        info: &'static str,
    },
}

pub struct System {
    pub id: &'static str,
    pub name: &'static str,
    pub emulator: &'static str,
    pub firmware: Firmware,
    origin: Origin,
    /// Começo do nome do programa; o final muda conforme a versão.
    program: &'static str,
    portable: Portable,
    /// Configuração inicial, para quem não vem com o controle mapeado: arquivo e conteúdo.
    setup: Option<(&'static str, &'static str)>,
    /// `{}` é o jogo.
    args: &'static str,
    shape: Shape,
}

pub fn find(id: &str) -> Option<&'static System> {
    SYSTEMS.iter().find(|system| system.id == id)
}

/// Pasta escolhida ou "Emuladores" dentro da primeira pasta de jogos do PC.
pub fn root(settings: &Settings, storage: &Storage) -> PathBuf {
    settings.emulators.clone().unwrap_or_else(|| manual::shelf(storage, "Emuladores"))
}

impl System {
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(self.emulator)
    }

    /// Pasta de jogos usada enquanto outra não é escolhida.
    pub fn default_games(&self, root: &Path) -> PathBuf {
        root.join("Jogos").join(self.name)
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
        match self.firmware {
            Firmware::None => true,
            Firmware::Bios(folder) => fs::read_dir(dir.join(folder)).into_iter().flatten().flatten().any(|entry| {
                // Uma BIOS de PlayStation tem pelo menos 512 KB; os outros arquivos da pasta são menores.
                entry.metadata().is_ok_and(|data| data.is_file() && data.len() >= 512 * 1024)
            }),
            Firmware::Ps3 => dir.join("portable/dev_flash/vsh/etc/version.txt").is_file(),
        }
    }

    pub fn add_firmware(&self, root: &Path, file: &Path) -> Result<()> {
        match self.firmware {
            Firmware::None => {}
            Firmware::Bios(folder) => {
                let folder = self.dir(root).join(folder);
                fs::create_dir_all(&folder)?;
                fs::copy(file, folder.join(file.file_name().context(t!("arquivo sem nome"))?))?;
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
    pub fn launch(&self, root: &Path, game: &Path) -> Result<Option<u32>> {
        if !game.is_file() {
            bail!(t!("{path} não foi encontrado", path = game.display()));
        }
        let program = self.program(root)?;
        if !self.has_firmware(root) {
            bail!(t!("falta a BIOS do {console}: veja em Menu > Emuladores", console = translate(self.name)));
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
    }
}
