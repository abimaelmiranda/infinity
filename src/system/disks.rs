//! Discos do PC.
//!
//! No Linux são os pontos de montagem com jogos; o Hatband os lê de `/proc/self/mountinfo`.
use super::os;
use std::{
    fs::Metadata,
    path::{Path, PathBuf},
};

pub struct Disk {
    /// Como a pessoa o conhece: "Disco C:".
    pub name: String,
    /// Onde ficam as pastas de jogos dele. No disco do sistema de um Linux, é a pasta da pessoa, não o `/`.
    pub root: PathBuf,
    /// Bytes livres.
    pub free: u64,
    /// Fica no PC; não é pendrive, CD nem rede.
    pub fixed: bool,
}

pub fn list() -> Vec<Disk> {
    os::disks::list()
}

/// Bytes que o usuário atual ainda pode gravar no disco dessa pasta.
pub fn free_space(folder: &Path) -> Option<u64> {
    os::disks::free_space(folder)
}

/// Escondido ou do próprio sistema: não aparece no navegador de arquivos.
pub fn is_hidden(path: &Path, data: &Metadata) -> bool {
    os::disks::is_hidden(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mede_espaco_livre() {
        assert!(free_space(&std::env::temp_dir()).unwrap() > 0);
        assert!(free_space(&std::env::temp_dir().join("infinity-nao-existe")).is_none());
        assert!(list().iter().any(|disk| disk.free > 0 && disk.root.is_dir()));
    }
}
