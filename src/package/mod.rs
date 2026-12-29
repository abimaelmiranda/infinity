//! Um programa publicado por um projeto: baixa, confere e passa para uma pasta sem tocar no que já havia nela.
//! É o que emuladores e recompilações têm em comum.
pub(crate) mod archive;
pub(crate) mod release;

use crate::{
    download::{Download, Phase},
    http,
    storage::write_atomic,
    t,
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const RECORD: &str = "infinity.json";
/// Do tempo em que o app se chamava PlayRust.
const FORMER_RECORD: &str = "playrust.json";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Done,
    /// Já era a versão mais nova.
    Current,
    Cancelled,
}

/// O que foi instalado e onde está o programa, a partir da pasta dele.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    pub(crate) program: PathBuf,
}

impl Installed {
    pub(crate) fn read(dir: &Path) -> Option<Self> {
        let data = fs::read(dir.join(RECORD)).or_else(|_| fs::read(dir.join(FORMER_RECORD))).ok()?;
        let record: Self = serde_json::from_slice(&data).ok()?;
        dir.join(&record.program).is_file().then_some(record)
    }

    /// Fica por último: sem este arquivo, a instalação não conta como pronta.
    pub(crate) fn save(&self, dir: &Path) -> Result<()> {
        write_atomic(&dir.join(RECORD), &serde_json::to_vec(self)?)
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Package {
    pub version: String,
    pub file: String,
    pub url: String,
    pub sha256: Option<String>,
}

/// Para onde vai um pacote.
pub(crate) struct Place<'a> {
    /// Como o programa aparece nos avisos.
    pub name: &'a str,
    pub dir: &'a Path,
    /// Acha o programa no pacote aberto e diz o caminho dele a partir dali.
    pub locate: &'a dyn Fn(&Path) -> Option<PathBuf>,
    /// Arquivos com as escolhas da pessoa: uma atualização não os troca pelos do pacote.
    pub keep: &'a [String],
}

impl Package {
    /// Devolve o que foi instalado, ainda por registrar, ou `None` quando foi cancelado.
    pub(crate) fn unpack_into(
        &self,
        place: &Place,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Option<Installed>> {
        let root = place.dir.parent().context(t!("pasta de destino inválida"))?;
        fs::create_dir_all(root).with_context(|| t!("não foi possível criar {path}", path = root.display()))?;
        let name = place.dir.file_name().context(t!("pasta de destino inválida"))?;
        let work = root.join(format!(".baixando-{}", name.to_string_lossy()));
        // Sobra de uma tentativa interrompida.
        _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work)?;
        let result = self.unpack_from(&work, place, cancel, notify);
        _ = fs::remove_dir_all(&work);
        result
    }

    /// Baixa e confere. `false` quando foi cancelado.
    pub(crate) fn fetch(&self, file: &Path, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<bool> {
        let Some(digest) = http::download(&self.url, file, cancel, notify)? else { return Ok(false) };
        if self.sha256.as_ref().is_some_and(|expected| *expected != digest) {
            _ = fs::remove_file(file);
            bail!(t!("o arquivo baixado é diferente do publicado pelo projeto; nada foi instalado"));
        }
        Ok(true)
    }

    fn unpack_from(
        &self,
        work: &Path,
        place: &Place,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Option<Installed>> {
        let file = work.join("pacote");
        if !self.fetch(&file, cancel, notify)? {
            return Ok(None);
        }
        notify(Download { phase: Phase::Finishing, fraction: 1., ..Download::default() });
        let unpacked = work.join("aberto");
        archive::unpack(&file, &unpacked, self.file.ends_with(".7z"))?;
        let unpacked = archive::single_folder(unpacked);
        let program = (place.locate)(&unpacked)
            .with_context(|| t!("o pacote do {name} mudou e o programa não foi encontrado", name = place.name))?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        // Um programa aberto não pode ser trocado: descobre antes de mexer em qualquer arquivo.
        if let Some(old) = Installed::read(place.dir)
            && File::options().write(true).open(place.dir.join(old.program)).is_err()
        {
            bail!(t!("feche o {name} antes de atualizar", name = place.name));
        }
        for file in place.keep.iter().filter(|file| place.dir.join(file).is_file()) {
            match fs::remove_file(unpacked.join(file)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        archive::move_over(&unpacked, place.dir)?;
        Ok(Some(Installed { version: self.version.clone(), program }))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    /// Um pacote como os dos projetos, servido por um servidor local.
    pub fn serve(data: Vec<u8>) -> String {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                _ = stream.read(&mut [0; 2048]);
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len());
                _ = stream.write_all(&[head.as_bytes(), &data].concat());
            }
        });
        format!("http://{address}/pacote")
    }

    pub fn sha256(data: &[u8]) -> String {
        let digest = ring::digest::digest(&ring::digest::SHA256, data);
        digest.as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
