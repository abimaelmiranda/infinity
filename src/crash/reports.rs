//! Os arquivos das falhas: guardar, manter só os últimos e juntar para mandar.
use crate::system::{self, clock};
use anyhow::Result;
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Quantas falhas ficam guardadas.
const KEPT: usize = 3;
const PREFIX: &str = "falha-";
const TEXT: &str = "txt";
const DUMP: &str = "dmp";
/// Existe enquanto a pessoa não soube da última falha.
const UNSEEN: &str = "nova";
const PACKED: &str = "Infinity-falhas.zip";

pub struct Reports {
    folder: PathBuf,
}

impl Reports {
    /// `root` é a pasta de dados.
    pub fn at(root: &Path) -> Self {
        Self { folder: root.join("falhas") }
    }

    pub fn count(&self) -> usize {
        self.names().len()
    }

    /// Houve uma falha desde a última vez que perguntaram.
    pub fn take_unseen(&self) -> bool {
        fs::remove_file(self.folder.join(UNSEEN)).is_ok()
    }

    /// Junta tudo em um arquivo só e devolve a pasta onde ele ficou.
    pub fn pack(&self) -> Result<&Path> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut zip = ZipWriter::new(File::create(self.folder.join(PACKED))?);
        for name in self.names() {
            for kind in [TEXT, DUMP] {
                let file = format!("{name}.{kind}");
                // Nem toda falha tem os dois.
                let Ok(mut source) = File::open(self.folder.join(&file)) else { continue };
                zip.start_file(file, options)?;
                io::copy(&mut source, &mut zip)?;
            }
        }
        zip.finish()?;
        Ok(&self.folder)
    }

    /// Guarda uma falha. `dump` recebe o caminho do retrato e pode não conseguir gravá-lo: o texto já está salvo.
    pub(super) fn save(&self, what: &str, dump: impl FnOnce(&Path) -> Result<bool>) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let base = self.folder.join(format!("{PREFIX}{now}"));
        let text = format!(
            "Infinity {} ({} {})\n{}\n\n{what}\n",
            env!("CARGO_PKG_VERSION"),
            system::NAME,
            std::env::consts::ARCH,
            clock::describe(now),
        );
        fs::write(base.with_extension(TEXT), without_home(&text, dirs::home_dir().as_deref()))?;
        _ = fs::write(self.folder.join(UNSEEN), "");
        let picture = base.with_extension(DUMP);
        if !dump(&picture).unwrap_or(false) {
            _ = fs::remove_file(picture);
        }
        self.trim();
        Ok(())
    }

    /// Os nomes sem o final, do mais novo para o mais antigo.
    fn names(&self) -> Vec<String> {
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|entry| entry.path());
        let texts = files.filter(|path| path.extension().is_some_and(|kind| kind == TEXT));
        let mut names: Vec<String> = texts
            .filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()))
            .filter(|name| name.starts_with(PREFIX))
            .collect();
        names.sort_unstable_by(|a, b| b.cmp(a));
        names
    }

    fn trim(&self) {
        for old in self.names().into_iter().skip(KEPT) {
            for kind in [DUMP, TEXT] {
                _ = fs::remove_file(self.folder.join(format!("{old}.{kind}")));
            }
        }
    }
}

/// O caminho da pasta pessoal costuma ter o nome da pessoa.
fn without_home(text: &str, home: Option<&Path>) -> String {
    let Some(home) = home.and_then(Path::to_str).filter(|home| home.len() > 3) else { return text.into() };
    text.replace(home, "~").replace(&home.replace('\\', "/"), "~").replace(&home.replace('\\', "\\\\"), "~")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ficam_so_as_tres_ultimas() {
        let dir = tempfile::tempdir().unwrap();
        let reports = Reports::at(dir.path());
        assert_eq!(reports.count(), 0);
        fs::create_dir_all(&reports.folder).unwrap();
        for at in 1_000_000_001..=1_000_000_004_u64 {
            for kind in [TEXT, DUMP] {
                fs::write(reports.folder.join(format!("{PREFIX}{at}.{kind}")), "x").unwrap();
            }
        }
        fs::write(reports.folder.join("anotacao.txt"), "da pessoa").unwrap();
        reports.save("quebrou", |_| Ok(false)).unwrap();
        assert_eq!(reports.count(), KEPT);
        assert!(!reports.folder.join("falha-1000000002.dmp").exists());
        assert!(reports.folder.join("falha-1000000003.dmp").exists());
        assert!(reports.folder.join("anotacao.txt").exists(), "só apaga o que é nosso");
        assert!(reports.take_unseen() && !reports.take_unseen());

        reports.pack().unwrap();
        let zip = zip::ZipArchive::new(File::open(reports.folder.join(PACKED)).unwrap()).unwrap();
        assert_eq!(zip.len(), 5, "três textos e os dois retratos que existem");
        assert!(zip.file_names().all(|name| name.unwrap().starts_with(PREFIX)));
    }

    #[test]
    fn o_nome_da_pessoa_nao_vai_no_texto() {
        let text = r#"C:\Users\Ana\x, C:/Users/Ana/y, "C:\\Users\\Ana\\z""#;
        assert_eq!(without_home(text, Some(Path::new(r"C:\Users\Ana"))), r#"~\x, ~/y, "~\\z""#);
    }
}
