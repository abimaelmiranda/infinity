//! O arquivo de uma cópia: um `.zip` comum, com um resumo dentro. Dá para abrir em qualquer programa.
use super::locate::Found;
use crate::t;
use anyhow::{Context, Result, bail};
use ring::digest;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const RECORD: &str = "infinity.json";

#[derive(Serialize, Deserialize)]
struct Record {
    /// Muda se qualquer arquivo mudar.
    print: String,
    files: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    name: String,
    /// Segundos Unix: a data do `.zip` não guarda o fuso.
    modified: u64,
}

pub struct Extracted {
    pub name: String,
    /// Onde ficou, fora do lugar dele.
    pub path: PathBuf,
    pub modified: SystemTime,
}

pub fn fingerprint(files: &[Found]) -> Result<String> {
    let mut all = digest::Context::new(&digest::SHA256);
    let mut buffer = vec![0; 128 * 1024];
    for found in files {
        let mut file = open(&found.path)?;
        all.update(&(found.name.len() as u64).to_le_bytes());
        all.update(found.name.as_bytes());
        all.update(&file.metadata()?.len().to_le_bytes());
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            all.update(&buffer[..count]);
        }
    }
    Ok(all.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn open(path: &Path) -> Result<File> {
    File::open(path).with_context(|| t!("não foi possível ler {path}", path = path.display()))
}

/// O arquivo só ganha o nome final depois de inteiro.
pub fn write(target: &Path, files: &[Found], print: String) -> Result<()> {
    let partial = target.with_extension("part");
    let result = write_all(&partial, files, print).and_then(|()| Ok(fs::rename(&partial, target)?));
    if result.is_err() {
        _ = fs::remove_file(partial);
    }
    result
}

fn write_all(target: &Path, files: &[Found], print: String) -> Result<()> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(File::create(target)?);
    let mut entries = Vec::new();
    for found in files {
        let mut file = open(&found.path)?;
        let modified = file.metadata()?.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        zip.start_file(&found.name, options)?;
        io::copy(&mut file, &mut zip)?;
        entries.push(Entry { name: found.name.clone(), modified });
    }
    zip.start_file(RECORD, options)?;
    serde_json::to_writer(&mut zip, &Record { print, files: entries })?;
    zip.finish()?.sync_all()?;
    Ok(())
}

fn record(zip: &mut ZipArchive<File>) -> Result<Record> {
    Ok(serde_json::from_reader(zip.by_name(RECORD)?)?)
}

pub fn print_of(path: &Path) -> Result<String> {
    Ok(record(&mut ZipArchive::new(open(path)?)?)?.print)
}

/// Abre tudo em `folder`. Os arquivos ganham números em vez de nomes: o destino é decidido e conferido depois.
pub fn extract(path: &Path, folder: &Path) -> Result<Vec<Extracted>> {
    let problem = t!("esta cópia do save está danificada");
    let mut zip = ZipArchive::new(open(path)?).context(problem)?;
    let entries = record(&mut zip).context(problem)?.files;
    if entries.is_empty() {
        bail!(problem);
    }
    let mut list = Vec::new();
    for (index, Entry { name, modified }) in entries.into_iter().enumerate() {
        let path = folder.join(index.to_string());
        let mut source = zip.by_name(&name).context(problem)?;
        // No fim da leitura o `zip` confere a soma de verificação.
        io::copy(&mut source, &mut File::create(&path)?).context(problem)?;
        list.push(Extracted { name, path, modified: UNIX_EPOCH + Duration::from_secs(modified) });
    }
    Ok(list)
}
