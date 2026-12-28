//! O cofre do sistema, que guarda a chave de cada sessão.
//!
//! No Linux é o Secret Service (GNOME Keyring ou KWallet), que só guarda texto: o Hatband usa o `secret-tool`
//! com o valor em base64.
use super::os;
use anyhow::Result;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Um pedido por vez: com dois ao mesmo tempo, o do Windows às vezes diz que uma chave guardada não existe.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `None` quando nada foi guardado com esse nome; erro quando o cofre não abriu.
pub fn read(name: &str) -> Result<Option<Vec<u8>>> {
    let _turn = turn();
    os::vault::read(name)
}

pub fn write(name: &str, value: &[u8]) -> Result<()> {
    let _turn = turn();
    os::vault::write(name, value)
}

/// Apagar o que não existe não é erro.
pub fn delete(name: &str) -> Result<()> {
    let _turn = turn();
    os::vault::delete(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedidos_ao_mesmo_tempo_nao_se_atrapalham() {
        std::thread::scope(|scope| {
            for thread in 0..4 {
                scope.spawn(move || {
                    let name = format!("infinity.teste.{}.{thread}", std::process::id());
                    for _ in 0..20 {
                        write(&name, b"chave").unwrap();
                        assert_eq!(read(&name).unwrap().as_deref(), Some(&b"chave"[..]));
                        delete(&name).unwrap();
                        assert_eq!(read(&name).unwrap(), None);
                    }
                });
            }
        });
    }
}
