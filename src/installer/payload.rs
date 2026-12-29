//! O pacote que o instalador leva no fim do próprio executável. `tools/instalador.ps1` o põe lá.
//!
//! Vem logo depois do que o Windows carrega do programa: a marca, o tamanho em 8 bytes e o conteúdo. Contar a partir dali,
//! e não do fim do arquivo, deixa assinar o instalador depois de pronto, porque a assinatura vai por último.
use crate::t;
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const MARK: &[u8; 16] = b"INFINITY-PACOTE\0";

#[derive(Clone)]
pub struct Payload {
    exe: PathBuf,
    start: u64,
    size: u64,
}

impl Payload {
    /// `None` no app comum, que não leva nada.
    pub fn find() -> Option<Self> {
        Self::inside(&std::env::current_exe().ok()?)
    }

    fn inside(exe: &Path) -> Option<Self> {
        let mut file = File::open(exe).ok()?;
        let end = end_of_program(&mut file)?;
        file.seek(SeekFrom::Start(end)).ok()?;
        let mark: [u8; 16] = read(&mut file)?;
        let size = u64::from_le_bytes(read(&mut file)?);
        (&mark == MARK).then(|| Self { exe: exe.into(), start: end + 24, size })
    }

    pub(super) fn extract(&self, to: &Path) -> Result<()> {
        let mut source = File::open(&self.exe)?;
        source.seek(SeekFrom::Start(self.start))?;
        let mut target = File::create(to).with_context(|| t!("não foi possível criar {path}", path = to.display()))?;
        let copied = io::copy(&mut source.take(self.size), &mut target)?;
        // Um download interrompido corta justamente o fim.
        ensure!(copied == self.size, t!("o instalador está incompleto; baixe de novo"));
        Ok(())
    }
}

fn read<const N: usize>(file: &mut File) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// Onde acaba a última seção de um executável do Windows.
fn end_of_program(file: &mut File) -> Option<u64> {
    const ENTRY: u64 = 40;
    let mut at = |place: u64| -> Option<[u8; 24]> {
        file.seek(SeekFrom::Start(place)).ok()?;
        read(file)
    };
    let number = |bytes: &[u8]| bytes.iter().rev().fold(0u64, |total, byte| total << 8 | u64::from(*byte));
    let header = number(&at(0x3c)?[..4]);
    let coff = at(header)?;
    if &coff[..4] != b"PE\0\0" {
        return None;
    }
    let (sections, optional) = (number(&coff[6..8]), number(&coff[20..22]));
    let table = header + 24 + optional;
    // Em cada seção, o tamanho está no byte 16 e o começo no 20.
    let ends = (0..sections).map(|index| {
        let entry = at(table + index * ENTRY)?;
        Some(number(&entry[16..20]) + number(&entry[20..24]))
    });
    ends.collect::<Option<Vec<_>>>()?.into_iter().max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Um executável só com o cabeçalho e uma seção de 100 bytes, que acaba no byte 500.
    fn program() -> Vec<u8> {
        let mut exe = vec![0; 500];
        exe[0x3c] = 0x40;
        exe[0x40..0x44].copy_from_slice(b"PE\0\0");
        exe[0x46] = 1;
        exe[0x54] = 16;
        let section = 0x40 + 24 + 16;
        exe[section + 16..section + 20].copy_from_slice(&100u32.to_le_bytes());
        exe[section + 20..section + 24].copy_from_slice(&400u32.to_le_bytes());
        exe
    }

    #[test]
    fn acha_o_pacote_mesmo_com_uma_assinatura_depois() {
        let dir = tempfile::tempdir().unwrap();
        let (exe, out) = (dir.path().join("a.exe"), dir.path().join("pacote"));
        fs::write(&exe, program()).unwrap();
        assert!(Payload::inside(&exe).is_none(), "o app comum");
        let full = [&program()[..], MARK, &6u64.to_le_bytes(), b"pacote", b"assinatura"].concat();
        fs::write(&exe, &full).unwrap();
        Payload::inside(&exe).unwrap().extract(&out).unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"pacote");
        fs::write(&exe, &full[..full.len() - 12]).unwrap();
        assert!(Payload::inside(&exe).unwrap().extract(&out).is_err(), "cortado no meio");
        fs::write(&exe, "não é um programa, mas é um texto comprido o bastante para ler o cabeçalho dele").unwrap();
        assert!(Payload::inside(&exe).is_none());
    }
}
