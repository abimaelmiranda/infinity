//! Versões novas do app. O Velopack acha, baixa e troca; vale só para o app instalado e para o portátil.
use crate::t;
use anyhow::{Result, anyhow};
use std::sync::mpsc;
use velopack::{
    UpdateCheck, UpdateInfo, UpdateManager,
    sources::{AutoSource, GithubSource},
};

/// De onde vêm: o repositório, dito ao montar o instalador, ou uma pasta ou endereço em `INFINITY_UPDATES`, para testes.
fn source() -> Option<String> {
    std::env::var("INFINITY_UPDATES").ok().or_else(|| option_env!("INFINITY_REPOSITORY").map(String::from))
}

/// Uma versão mais nova que esta.
#[derive(Clone)]
pub struct Update {
    manager: UpdateManager,
    info: Box<UpdateInfo>,
}

/// Uma versão de teste, como 1.0.0-teste.1, também recebe as de teste; as outras, só as definitivas.
const TESTING: bool = !env!("CARGO_PKG_VERSION_PRE").is_empty();

fn manager() -> Option<UpdateManager> {
    let source = source()?;
    match source.starts_with("https://github.com/") {
        true => UpdateManager::new(GithubSource::new(&source, None, TESTING), None, None).ok(),
        false => UpdateManager::new(AutoSource::new(&source), None, None).ok(),
    }
}

/// Falso para um executável solto ou montado sem dizer de onde vêm as versões.
pub fn supported() -> bool {
    manager().is_some()
}

/// Procura uma versão nova; `None` quando esta é a última.
pub fn find() -> Result<Option<Update>> {
    let manager = manager().ok_or_else(|| anyhow!(t!("esta cópia não se atualiza sozinha")))?;
    let found = manager.check_for_updates().map_err(|error| anyhow!("{error}"))?;
    Ok(match found {
        UpdateCheck::UpdateAvailable(info) => Some(Update { manager, info }),
        _ => None,
    })
}

impl Update {
    pub fn version(&self) -> &str {
        &self.info.TargetFullRelease.Version
    }

    /// Tamanho do pacote inteiro; o que é baixado costuma ser menos, só a diferença.
    pub fn size(&self) -> u64 {
        self.info.TargetFullRelease.Size
    }

    /// Baixa e confere o pacote, avisando a porcentagem.
    pub fn download(&self, mut notify: impl FnMut(i16)) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            let work = scope.spawn(move || self.manager.download_updates(&self.info, Some(tx)));
            // Acaba quando o download solta o canal.
            rx.iter().for_each(&mut notify);
            work.join().map_err(|_| anyhow!(t!("o download parou no meio")))?.map_err(|error| anyhow!("{error}"))
        })
    }

    /// Deixa a troca marcada para quando o app fechar, e ele abre de novo já na versão nova.
    pub fn apply_on_exit(&self) -> Result<()> {
        let none: [&str; 0] = [];
        self.manager.wait_exit_then_apply_updates(&*self.info, false, true, none).map_err(|error| anyhow!("{error}"))
    }
}
