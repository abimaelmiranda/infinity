//! Instala o emulador e deixa pronto para jogar, sem tocar nos saves.
use super::{Portable, System};
use crate::{
    download::Download,
    package::{Outcome, Package, Place, archive::find_program},
    t,
};
use anyhow::{Result, bail};
use std::{fs, path::Path, sync::atomic::AtomicBool};

impl System {
    /// Baixa e instala a versão mais nova. Saves e configurações de uma versão anterior ficam.
    pub fn install(&self, root: &Path, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<Outcome> {
        if !cfg!(windows) {
            bail!(t!("por enquanto, a instalação de emuladores só está disponível no Windows"));
        }
        notify(Download::default());
        let package = self.latest()?;
        if self.installed(root).is_some_and(|installed| installed.version == package.version) {
            return Ok(Outcome::Current);
        }
        self.install_package(root, &package, cancel, notify)
    }

    fn install_package(
        &self,
        root: &Path,
        package: &Package,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Outcome> {
        let dir = self.dir(root);
        let locate = |unpacked: &Path| find_program(unpacked, &self.program);
        let place = Place { name: &self.emulator, dir: &dir, locate: &locate, keep: &[] };
        let Some(installed) = package.unpack_into(&place, cancel, notify)? else { return Ok(Outcome::Cancelled) };
        self.prepare(&dir)?;
        fs::create_dir_all(self.default_games(root))?;
        installed.save(&dir)?;
        Ok(Outcome::Done)
    }

    /// Faz o emulador guardar tudo na própria pasta e põe a configuração inicial, se ainda não houver uma.
    fn prepare(&self, dir: &Path) -> Result<()> {
        match &self.portable {
            Portable::Already => {}
            Portable::File(name) if dir.join(name).exists() => {}
            Portable::File(name) => fs::write(dir.join(name), "")?,
            Portable::Folder(name) => fs::create_dir_all(dir.join(name))?,
        }
        if let Some(setup) = &self.setup
            && let file = dir.join(&setup.file)
            && !file.exists()
        {
            fs::create_dir_all(file.parent().expect("dentro do emulador"))?;
            fs::write(file, setup.lines.join("\n") + "\n")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        download::Phase,
        emulators::find,
        package::{
            archive::tests::{write, zip_with},
            tests::{serve, sha256},
        },
    };

    #[test]
    fn instala_e_atualiza_sem_apagar_os_saves() {
        let dir = tempfile::tempdir().unwrap();
        let (root, system) = (dir.path(), find("ps2").unwrap());
        let install = |version: &str, text: &str, digest: Option<String>| {
            let data = zip_with(&[("pcsx2-v1/pcsx2-qt.exe", text), ("pcsx2-v1/resources/a.txt", "a")]);
            let sha256 = Some(digest.unwrap_or_else(|| sha256(&data)));
            let package = Package { version: version.into(), file: "x.zip".into(), url: serve(data), sha256 };
            let mut last = Download::default();
            let result = system.install_package(root, &package, &AtomicBool::new(false), &mut |step| last = step);
            result.inspect(|_| assert_eq!(last.phase, Phase::Finishing))
        };
        assert_eq!(install("1", "um", None).unwrap(), Outcome::Done);
        let home = root.join("PCSX2");
        assert_eq!(system.installed(root).unwrap().version, "1");
        assert!(home.join("portable.txt").is_file() && home.join("resources/a.txt").is_file());
        assert!(system.default_games(root).is_dir());
        assert!(fs::read_to_string(home.join("inis/PCSX2.ini")).unwrap().contains("Cross = SDL-0/FaceSouth"));
        write(home.join("inis/PCSX2.ini"), b"do jogador");
        write(home.join("memcards/save.ps2"), b"save");

        assert!(install("2", "dois", Some("00".into())).is_err(), "assinatura errada não instala");
        assert_eq!(fs::read_to_string(home.join("pcsx2-qt.exe")).unwrap(), "um");
        assert_eq!(install("2", "dois", None).unwrap(), Outcome::Done);
        assert_eq!(fs::read_to_string(home.join("pcsx2-qt.exe")).unwrap(), "dois");
        assert_eq!(fs::read(home.join("memcards/save.ps2")).unwrap(), b"save");
        assert_eq!(fs::read(home.join("inis/PCSX2.ini")).unwrap(), b"do jogador");
        assert!(!root.join(".baixando-PCSX2").exists());
    }

    #[test]
    fn cancelar_nao_deixa_nada() {
        let dir = tempfile::tempdir().unwrap();
        let package = Package { version: "1".into(), file: "x.zip".into(), url: serve(vec![0; 9]), sha256: None };
        let result = find("ps1").unwrap().install_package(dir.path(), &package, &AtomicBool::new(true), &mut |_| {});
        assert_eq!(result.unwrap(), Outcome::Cancelled);
        assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
    }
}
