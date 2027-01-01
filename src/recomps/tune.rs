//! Os ajustes de uma recompilação instalada.
use super::{Recomp, all};
use crate::{
    system::process::unlinked,
    t,
    tuning::{Tuner, Tuning},
};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

impl Recomp {
    /// A lista do próprio projeto ou a do jogo com quem ele divide o programa.
    fn list(&self) -> Option<&Tuning> {
        let shared = || all().iter().find(|other| Some(&other.id) == self.shares.as_ref())?.tuning.as_ref();
        self.tuning.as_ref().or_else(shared)
    }

    pub fn is_tunable(&self) -> bool {
        self.list().is_some()
    }

    pub fn tuner(&'static self, root: &Path) -> Result<Tuner> {
        let list = self.list().context(t!("este projeto só se ajusta por dentro do jogo"))?;
        list.open(self.outside(root).unwrap_or_else(|| self.dir(root)))
    }

    /// O programa que, aberto sem argumentos, mostra as opções completas do projeto.
    pub fn launcher(&self, root: &Path) -> Option<PathBuf> {
        let name = self.install.as_ref()?.launcher.as_ref()?;
        Some(unlinked(&self.dir(root).join(self.installed(root)?.program).with_file_name(name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quem_divide_o_programa_divide_os_ajustes() {
        for recomp in all().iter().filter(|recomp| recomp.shares.is_some()) {
            assert!(recomp.tuning.is_none() && recomp.is_tunable(), "{}", recomp.game);
        }
    }

    #[test]
    fn ajusta_antes_da_primeira_vez() {
        let dir = tempfile::tempdir().unwrap();
        let recomp = all().iter().find(|recomp| recomp.id == "god-of-war-3").unwrap();
        let mut tuner = recomp.tuner(dir.path()).unwrap();
        let option = tuner.options().find(|option| option.key == "vsync").unwrap();
        tuner.step(option, true).unwrap();
        let file = recomp.dir(dir.path()).join("spartanport.ini");
        assert_eq!(std::fs::read_to_string(file).unwrap(), "vsync=0\n");
    }
}
