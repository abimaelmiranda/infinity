//! Início automático pelo registro, na conta da pessoa: não precisa de administrador.
use super::registry::{
    HKEY_CURRENT_USER as USER, delete_registry_value, registry_bytes, registry_string, set_registry_string,
};
use anyhow::Result;
use std::path::Path;

const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Onde o Gerenciador de Tarefas anota o que foi desativado nele.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Infinity Game Hub";

pub fn enabled(exe: &Path, flag: &str) -> bool {
    Entry::REAL.enabled(&command(exe, flag))
}

pub fn set(exe: &Path, flag: &str, on: bool) -> Result<()> {
    let command = command(exe, flag);
    Entry::REAL.set(on.then_some(command.as_str()))
}

fn command(exe: &Path, flag: &str) -> String {
    format!("\"{}\" {flag}", exe.display())
}

/// Chaves do registro; os testes usam outras, para não mexer no início do Windows.
struct Entry {
    list: &'static str,
    approved: &'static str,
}

impl Entry {
    const REAL: Self = Self { list: LIST, approved: APPROVED };

    fn enabled(&self, command: &str) -> bool {
        let same = registry_string(USER, self.list, NAME).is_some_and(|saved| saved.eq_ignore_ascii_case(command));
        // Ímpar no primeiro byte quer dizer desativado.
        let blocked = registry_bytes(USER, self.approved, NAME)
            .is_some_and(|state| state.first().is_some_and(|first| first % 2 == 1));
        same && !blocked
    }

    fn set(&self, command: Option<&str>) -> Result<()> {
        delete_registry_value(USER, self.approved, NAME)?;
        match command {
            Some(command) => set_registry_string(USER, self.list, NAME, command),
            None => delete_registry_value(USER, self.list, NAME),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::wide, *};
    use windows_sys::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW, RegSetKeyValueW};

    #[test]
    fn liga_desliga_e_respeita_o_gerenciador_de_tarefas() {
        const ROOT: &str = r"Software\InfinityTeste";
        let entry = Entry { list: r"Software\InfinityTeste\Run", approved: r"Software\InfinityTeste\Approved" };
        let command = &command(Path::new(r"C:\Jogos\infinity.exe"), "--inicio");
        assert_eq!(command, r#""C:\Jogos\infinity.exe" --inicio"#);
        assert!(!entry.enabled(command));
        entry.set(Some(command)).unwrap();
        assert!(entry.enabled(command));
        assert!(!entry.enabled(r#""D:\Outra\infinity.exe" --inicio"#), "o app mudou de pasta");
        let (key, name) = (wide(entry.approved), wide(NAME));
        let disabled = [3u8, 0, 0, 0];
        unsafe { RegSetKeyValueW(USER, key.as_ptr(), name.as_ptr(), REG_BINARY, disabled.as_ptr().cast(), 4) };
        assert!(!entry.enabled(command), "desativado no Gerenciador de Tarefas");
        entry.set(Some(command)).unwrap();
        assert!(entry.enabled(command));
        entry.set(None).unwrap();
        entry.set(None).unwrap();
        assert!(!entry.enabled(command));
        unsafe { RegDeleteTreeW(USER, wide(ROOT).as_ptr()) };
    }
}
