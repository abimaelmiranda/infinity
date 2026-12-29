//! Falhas que o Rust não vê, como um acesso inválido à memória dentro do driver de vídeo, e o retrato do app na hora.
//!
//! O retrato (minidump) leva o caminho das chamadas de cada thread, para um depurador abrir depois. O resto da memória,
//! que pode ter uma senha ou uma sessão, fica de fora.
use super::os;
use anyhow::Result;
use std::path::Path;

/// Uma falha do sistema. Só vale enquanto a thread que falhou está parada, esperando.
pub struct Fault(os::crash::Fault);

impl Fault {
    /// O código do erro e em que módulo ele aconteceu.
    pub fn describe(&self) -> String {
        self.0.describe()
    }
}

/// Chama `handler` na thread que falhou, logo antes de o sistema encerrar o app.
///
/// O Windows encerra direto, sem avisar, quando a memória do programa já está corrompida; dessas não há registro. No
/// Linux ainda não há.
pub fn on_fault(handler: fn(Fault)) {
    os::crash::on_fault(handler);
}

/// Grava o retrato do app em `file`. `false` onde o sistema ainda não tem como.
pub fn dump(file: &Path, fault: Option<&Fault>) -> Result<bool> {
    os::crash::dump(file, fault.map(|fault| &fault.0))
}

/// Embrulha a falha para o contrato; é daqui porque o campo é privado. No Linux ainda não há falha para embrulhar.
#[cfg(windows)]
pub(super) fn wrap(fault: os::crash::Fault) -> Fault {
    Fault(fault)
}
