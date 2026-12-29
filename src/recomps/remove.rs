//! Tira do PC um projeto instalado pelo app.
use super::Recomp;
use crate::t;
use anyhow::{Context, Result, bail};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// O antivírus, ou o jogo que acabou de fechar, ainda pode segurar um arquivo por um instante.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 8 });

impl Recomp {
    /// Onde o jogo está, quando foi o instalador do projeto que escolheu a pasta. Essa o app não apaga.
    pub fn outside(&self, root: &Path) -> Option<PathBuf> {
        let dir = self.dir(root);
        let program = dir.join(self.installed(root)?.program);
        if program.starts_with(&dir) { None } else { program.parent().map(Path::to_path_buf) }
    }

    /// Apaga a pasta do projeto. Só mexe no que o app instalou: sem o registro dele, nada acontece.
    pub fn uninstall(&self, root: &Path) -> Result<()> {
        let dir = self.dir(root);
        if self.installed(root).is_none() {
            bail!(t!("este jogo não está instalado"));
        }
        // Mudar o nome falha com o jogo aberto, e assim ele nunca fica apagado pela metade.
        let doomed = root.join(format!(".apagando-{}", self.folder()));
        if doomed.exists() {
            insist(|| fs::remove_dir_all(&doomed))
                .with_context(|| t!("não foi possível apagar {path}", path = doomed.display()))?;
        }
        insist(|| fs::rename(&dir, &doomed))
            .context(t!("a pasta do jogo está em uso; feche o jogo e tente de novo"))?;
        insist(|| fs::remove_dir_all(&doomed))
            .with_context(|| t!("não foi possível apagar {path}", path = doomed.display()))
    }
}

/// Repete até dar certo ou acabar a paciência.
fn insist(action: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match action() {
            Err(error) if error.kind() != io::ErrorKind::NotFound && start.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(250));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{package::Installed, recomps::all};

    fn installed(root: &Path, program: PathBuf) -> &'static Recomp {
        let recomp = all().iter().find(|recomp| recomp.id == "mario-64").unwrap();
        let dir = recomp.dir(root);
        fs::create_dir_all(dir.join("saves")).unwrap();
        fs::write(dir.join(&program), "programa").unwrap();
        Installed { version: "1".into(), program }.save(&dir).unwrap();
        recomp
    }

    #[test]
    fn apaga_so_a_pasta_do_projeto() {
        let root = tempfile::tempdir().unwrap();
        let recomp = installed(root.path(), "jogo.exe".into());
        fs::create_dir(root.path().join("outro")).unwrap();
        assert_eq!(recomp.outside(root.path()), None);
        recomp.uninstall(root.path()).unwrap();
        let left: Vec<_> = fs::read_dir(root.path()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left, ["outro"]);
        assert!(recomp.uninstall(root.path()).is_err(), "não está mais lá");
    }

    #[cfg(windows)]
    #[test]
    fn espera_quem_ainda_segura_um_arquivo() {
        let root = tempfile::tempdir().unwrap();
        let recomp = installed(root.path(), "jogo.exe".into());
        let held = fs::File::open(recomp.dir(root.path()).join("jogo.exe")).unwrap();
        let aside = root.path().join("teste");
        assert!(fs::rename(recomp.dir(root.path()), aside).is_err(), "o arquivo aberto prende a pasta");
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            drop(held);
        });
        recomp.uninstall(root.path()).unwrap();
        closing.join().unwrap();
        assert!(fs::read_dir(root.path()).unwrap().next().is_none());
    }

    #[test]
    fn pasta_sem_registro_fica_intacta() {
        let root = tempfile::tempdir().unwrap();
        let recomp = all().iter().find(|recomp| recomp.id == "mario-64").unwrap();
        fs::create_dir_all(recomp.dir(root.path())).unwrap();
        fs::write(recomp.dir(root.path()).join("meu.txt"), "meu").unwrap();
        assert!(recomp.uninstall(root.path()).is_err());
        assert!(recomp.dir(root.path()).join("meu.txt").is_file());
    }

    #[test]
    fn o_que_o_instalador_do_projeto_criou_continua() {
        let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let program = home.path().join("jogo.exe");
        let recomp = installed(root.path(), program.clone());
        assert_eq!(recomp.outside(root.path()).as_deref(), Some(home.path()));
        recomp.uninstall(root.path()).unwrap();
        assert!(program.is_file() && !recomp.dir(root.path()).exists());
    }

    /// O inFAMOUS 2 pode guardar um atalho para a cópia da pessoa, em vez de copiá-la.
    #[cfg(windows)]
    #[test]
    fn a_copia_do_jogo_ligada_por_atalho_nao_e_apagada() {
        let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(home.path().join("disco.bin"), "meu").unwrap();
        let recomp = installed(root.path(), "jogo.exe".into());
        let link = recomp.dir(root.path()).join("disco");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(home.path()).output();
        assert!(made.unwrap().status.success() && link.join("disco.bin").is_file());
        recomp.uninstall(root.path()).unwrap();
        assert!(!recomp.dir(root.path()).exists() && home.path().join("disco.bin").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn jogo_aberto_nao_e_apagado_pela_metade() {
        let root = tempfile::tempdir().unwrap();
        let recomp = installed(root.path(), "jogo.exe".into());
        let open = fs::File::open(recomp.dir(root.path()).join("jogo.exe")).unwrap();
        assert!(recomp.uninstall(root.path()).is_err());
        assert!(recomp.installed(root.path()).is_some());
        drop(open);
        recomp.uninstall(root.path()).unwrap();
    }
}
