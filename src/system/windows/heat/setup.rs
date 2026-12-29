//! O ajudante se instalando e se removendo. Aqui ele já é administrador, então não confia em nada que venha de fora:
//! confere o driver baixado e só usa pastas que o próprio Windows informa.
use super::{DRIVER, EXE, Outcome, TASK};
use crate::{
    system::windows::{process::hide_window, registry::registry_string, system_tool},
    t,
};
use anyhow::{Context, Result, bail};
use ring::digest::{SHA256, digest};
use std::{
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::Command,
    ptr,
};
use windows_sys::Win32::{
    System::{Com::CoTaskMemFree, Registry::HKEY_LOCAL_MACHINE},
    UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath},
};

/// Só administrador escreve em `Program Files`; em outra pasta, qualquer programa trocaria o ajudante por outro.
pub fn folder() -> Result<PathBuf> {
    unsafe {
        let mut text = ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, ptr::null_mut(), &mut text) != 0 {
            bail!(t!("a pasta de programas não foi encontrada"));
        }
        let length = (0..).take_while(|index| *text.add(*index) != 0).count();
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(text, length)));
        CoTaskMemFree(text.cast());
        Ok(path.join("Infinity Sensores"))
    }
}

pub fn driver_folder() -> Option<PathBuf> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO";
    registry_string(HKEY_LOCAL_MACHINE, KEY, "InstallLocation").map(PathBuf::from)
}

pub fn install(user: &str, driver: Option<&Path>) -> Result<Outcome> {
    let task = task(user)?;
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    let outcome = match driver.filter(|_| driver_folder().is_none()) {
        Some(driver) => install_driver(driver, &folder)?,
        None => Outcome::Done,
    };
    if !matches!(outcome, Outcome::Done | Outcome::Restart) {
        _ = fs::remove_dir(&folder);
        return Ok(outcome);
    }
    let file = folder.join("tarefa.xml");
    fs::write(&file, utf16(&task))?;
    let created = tasks(&["/create", "/f", "/tn", TASK, "/xml", file.to_str().context(t!("pasta inválida"))?]);
    fs::remove_file(&file)?;
    created?;
    // Por último, porque é ele que diz que tudo está instalado.
    fs::copy(std::env::current_exe()?, folder.join(EXE))?;
    Ok(outcome)
}

fn install_driver(downloaded: &Path, folder: &Path) -> Result<Outcome> {
    let data = fs::read(downloaded)?;
    let found: String = digest(&SHA256, &data).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    if found != DRIVER.sha256 {
        return Ok(Outcome::BadDriver);
    }
    // Roda a cópia conferida: a baixada poderia ser trocada neste meio-tempo.
    let setup = folder.join("PawnIO_setup.exe");
    fs::write(&setup, data)?;
    let result = run_setup(&setup, "-install");
    _ = fs::remove_file(&setup);
    result
}

fn run_setup(program: &Path, order: &str) -> Result<Outcome> {
    let status = hide_window(Command::new(program).args([order, "-silent"])).status()?;
    Ok(match status.code() {
        Some(0) => Outcome::Done,
        Some(code) if code == Outcome::Restart as i32 => Outcome::Restart,
        _ => Outcome::DriverFailed,
    })
}

pub fn remove(driver: bool) -> Result<Outcome> {
    let folder = folder()?;
    _ = tasks(&["/end", "/tn", TASK]);
    // Pode já não existir, se uma remoção parou no meio.
    _ = tasks(&["/delete", "/f", "/tn", TASK]);
    delete(&folder.join(EXE))?;
    _ = fs::remove_dir(&folder);
    match driver_folder() {
        Some(place) if driver => run_setup(&place.join("uninstall.exe"), "-uninstall"),
        _ => Ok(Outcome::Done),
    }
}

/// O arquivo só fica livre um instante depois de o ajudante fechar.
fn delete(file: &Path) -> Result<()> {
    for _ in 0..20 {
        if !file.exists() || fs::remove_file(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    bail!(t!("o ajudante ainda está aberto"))
}

/// O agendador de tarefas do Windows.
pub fn tasks(args: &[&str]) -> Result<()> {
    let output = hide_window(Command::new(system_tool("schtasks.exe")?).args(args)).output()?;
    if !output.status.success() {
        bail!(t!("o agendador de tarefas recusou"));
    }
    Ok(())
}

/// Sem horário: só roda quando o app pede, na conta de quem instalou e com a permissão de administrador dela.
fn task(user: &str) -> Result<String> {
    // Vem de fora e entra em um XML.
    if !user.starts_with("S-1-") || !user.bytes().all(|byte| matches!(byte, b'S' | b'-' | b'0'..=b'9')) {
        bail!(t!("conta inválida"));
    }
    let exe = folder()?.join(EXE);
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Principals><Principal id="Author">
    <UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel>
  </Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command></Exec></Actions>
</Task>"#,
        exe.display()
    ))
}

fn utf16(text: &str) -> Vec<u8> {
    const MARK: u16 = 0xfeff;
    [MARK].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tarefa_so_aceita_uma_conta() {
        let task = task("S-1-5-21-1-2-3-1001").unwrap();
        assert!(task.contains("HighestAvailable") && task.contains(r"\Infinity Sensores\infinity-sensores.exe"));
        for wrong in ["", "Abc", "S-1-5</UserId>", "S-1-5 /x"] {
            assert!(super::task(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn driver_trocado_nao_instala() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("baixado.exe");
        fs::write(&file, "outro programa").unwrap();
        assert!(matches!(install_driver(&file, dir.path()).unwrap(), Outcome::BadDriver));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nada foi copiado nem aberto");
    }
}
