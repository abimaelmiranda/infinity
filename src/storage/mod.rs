//! A pasta de dados: biblioteca, preferências e sessões cifradas.
mod former;

use crate::{install, model::Library, settings::Settings, system::vault, t};
use anyhow::{Context, Result, anyhow, bail};
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// Pasta de dados: ao lado do app instalado, ou na do usuário para um executável solto, que não tem pasta própria.
/// `INFINITY_HOME` troca o lugar.
#[derive(Clone, Debug)]
pub struct Storage {
    pub root: PathBuf,
}

impl Storage {
    pub fn open() -> Result<Self> {
        if let Some(path) = std::env::var_os("INFINITY_HOME") {
            return Self::at(path.into());
        }
        let data = dirs::data_dir().context(t!("sem pasta de dados do usuário"))?;
        let root = install::data().unwrap_or_else(|| data.join("Infinity"));
        former::bring(&data, &root)?;
        Self::at(root)
    }

    pub fn at(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("art"))?;
        Ok(Self { root })
    }

    pub fn load_library(&self) -> Result<Library> {
        let path = self.root.join("library.json");
        if !path.exists() {
            return Ok(Library::default());
        }
        let text = fs::read(&path)?;
        match serde_json::from_slice(&text) {
            Ok(library) => Ok(former::relocate(library, &self.root)),
            Err(error) => {
                // Não sobrescreve um arquivo que talvez dê para recuperar.
                let backup = self.root.join(format!("library-corrompida-{}.json", crate::model::now()));
                fs::rename(&path, &backup)?;
                Err(error).with_context(|| t!("biblioteca ilegível, guardada em {path}", path = backup.display()))
            }
        }
    }

    pub fn has_library(&self) -> bool {
        self.root.join("library.json").exists()
    }

    pub fn save_library(&self, library: &Library) -> Result<()> {
        write_atomic(&self.root.join("library.json"), &serde_json::to_vec_pretty(library)?)
    }

    pub fn load_settings(&self) -> Settings {
        fs::read(self.root.join("settings.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        write_atomic(&self.root.join("settings.json"), &serde_json::to_vec_pretty(settings)?)
    }

    /// Sessões seguem a lógica do Hatband: arquivo em AES-256-GCM, chave no cofre do sistema.
    /// `None` quando nada foi guardado; erro quando foi, mas não abre mais.
    pub fn load_secret<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        let sealed = match fs::read(self.secret_path(name)) {
            Ok(sealed) => sealed,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error).context(t!("a sessão salva não abriu")),
        };
        let key =
            vault::read(&self.vault_name(name))?.context(t!("a chave da sessão não está mais no cofre do sistema"))?;
        serde_json::from_slice(&unseal(&key, sealed)?).map(Some).context(t!("a sessão salva está ilegível"))
    }

    pub fn save_secret<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        let vault = self.vault_name(name);
        let key = match vault::read(&vault)? {
            Some(key) if key.len() == KEY_SIZE => key,
            _ => {
                let key = random::<KEY_SIZE>()?.to_vec();
                vault::write(&vault, &key)?;
                key
            }
        };
        let path = self.secret_path(name);
        fs::create_dir_all(path.parent().expect("sessions/"))?;
        write_atomic(&path, &seal(&key, serde_json::to_vec(value)?)?)
    }

    pub fn delete_secret(&self, name: &str) -> Result<()> {
        match fs::remove_file(self.secret_path(name)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        vault::delete(&self.vault_name(name))
    }

    /// Apaga todas as sessões e as chaves delas no cofre.
    pub fn forget_secrets(&self) {
        for name in former::secrets(&self.root) {
            _ = self.delete_secret(&name);
        }
    }

    /// Cada pasta de dados tem a própria chave: testes não mexem na sessão de verdade.
    fn vault_name(&self, name: &str) -> String {
        vault_name("infinity", name, &self.root)
    }

    pub fn has_secret(&self, name: &str) -> bool {
        self.secret_path(name).is_file()
    }

    fn secret_path(&self, name: &str) -> PathBuf {
        self.root.join("sessions").join(format!("{name}.enc"))
    }

    /// Miniaturas da escolha de arte; pode ser apagada a qualquer momento.
    pub fn thumbs_dir(&self) -> PathBuf {
        self.root.join("cache").join("thumbs")
    }

    /// O que as páginas da web guardam: logins, cookies e cache.
    pub fn web_dir(&self) -> PathBuf {
        self.root.join("web")
    }

    /// Imagens dos resultados da loja; também pode ser apagada a qualquer momento.
    pub fn shop_dir(&self) -> PathBuf {
        self.root.join("cache").join("shop")
    }

    pub fn art_dir(&self, id: &str) -> PathBuf {
        let safe: String =
            id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        self.root.join("art").join(safe)
    }
}

fn vault_name(app: &str, name: &str, root: &Path) -> String {
    format!("{app}.session-key.{name}@{}", root.display())
}

const FILE_VERSION: u8 = 1;
const KEY_SIZE: usize = 32;

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).map_err(|_| anyhow!(t!("o sistema não gerou números aleatórios")))?;
    Ok(bytes)
}

fn cipher(key: &[u8]) -> Result<aead::LessSafeKey> {
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, key).map_err(|_| anyhow!(t!("chave inválida no cofre")))?;
    Ok(aead::LessSafeKey::new(key))
}

/// versão (1) | nonce (12) | texto cifrado | tag (16)
fn seal(key: &[u8], mut data: Vec<u8>) -> Result<Vec<u8>> {
    let nonce = random::<{ aead::NONCE_LEN }>()?;
    cipher(key)?
        .seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::empty(), &mut data)
        .map_err(|_| anyhow!(t!("não foi possível proteger a sessão")))?;
    Ok([&[FILE_VERSION][..], &nonce, &data].concat())
}

fn unseal(key: &[u8], mut sealed: Vec<u8>) -> Result<Vec<u8>> {
    if sealed.len() < 1 + aead::NONCE_LEN || sealed[0] != FILE_VERSION {
        bail!(t!("formato de sessão desconhecido"));
    }
    let mut data = sealed.split_off(1 + aead::NONCE_LEN);
    let nonce = aead::Nonce::try_assume_unique_for_key(&sealed[1..]).map_err(|_| anyhow!(t!("nonce inválido")))?;
    let plain = cipher(key)?
        .open_in_place(nonce, aead::Aad::empty(), &mut data)
        .map_err(|_| anyhow!(t!("a sessão salva foi alterada")))?;
    Ok(plain.to_vec())
}

/// Troca o arquivo de uma vez: uma queda de energia deixa o antigo ou o novo, nunca um pela metade.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biblioteca_corrompida_vira_backup() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        fs::write(dir.path().join("library.json"), "{ quebrado").unwrap();
        assert!(storage.load_library().is_err());
        assert!(storage.load_library().unwrap().games.is_empty());
        assert!(
            fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .any(|entry| { entry.file_name().to_string_lossy().starts_with("library-corrompida") })
        );
    }

    #[test]
    fn segredo_nao_fica_em_texto_puro() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        storage.save_secret("steam", &"segredo-abc").unwrap();
        let raw = fs::read(dir.path().join("sessions/steam.enc")).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("segredo-abc"));
        assert_eq!(storage.load_secret::<String>("steam").unwrap().unwrap(), "segredo-abc");
        assert_eq!(vault::read(&storage.vault_name("steam")).unwrap().unwrap().len(), KEY_SIZE);
        let mut tampered = raw.clone();
        *tampered.last_mut().unwrap() ^= 1;
        fs::write(dir.path().join("sessions/steam.enc"), tampered).unwrap();
        assert!(storage.load_secret::<String>("steam").is_err(), "arquivo adulterado não abre");
        storage.delete_secret("steam").unwrap();
        assert!(storage.load_secret::<String>("steam").unwrap().is_none());
        assert!(vault::read(&storage.vault_name("steam")).unwrap().is_none());
        assert!(!storage.has_secret("steam"));
    }
}
