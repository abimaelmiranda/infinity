//! Nada a adaptar: os jogos já são daqui.
use super::{open, system_tool};
use crate::{model::ExecutionProfile, t};
use anyhow::Result;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn run_profile(
    _id: &str,
    program: &Path,
    args: &str,
    _data: &Path,
    profile: &ExecutionProfile,
) -> Result<Option<u32>> {
    let folder = profile.working_dir.as_deref().or_else(|| program.parent());
    let batch =
        program.extension().is_some_and(|kind| ["bat", "cmd"].iter().any(|known| kind.eq_ignore_ascii_case(known)));
    let powershell = program.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("ps1"));
    if profile.environment.is_empty() && !powershell && (!batch || profile.show_console) {
        if batch {
            let shell = system_tool("cmd.exe")?;
            let parameters = format!(r#"/d /s /c ""{}" {}""#, program.display(), args);
            return open(shell.as_os_str(), &parameters, folder);
        }
        return open(program.as_os_str(), args, folder);
    }
    if program.extension().is_some_and(|kind| ["lnk", "url"].iter().any(|known| kind.eq_ignore_ascii_case(known))) {
        anyhow::bail!(t!("Variáveis de ambiente exigem um executável ou script"));
    }
    let mut command = if batch {
        let mut shell = Command::new(system_tool("cmd.exe")?);
        shell.raw_arg(format!(r#"/d /s /c ""{}" {}""#, program.display(), args));
        shell
    } else {
        let mut command = super::process::program_or_script(program);
        command.raw_arg(args);
        command
    };
    if batch && !profile.show_console {
        super::process::hide_window(&mut command);
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    }
    command.envs(&profile.environment);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut child = command.spawn()?;
    let pid = child.id();
    std::thread::spawn(move || child.wait());
    Ok(Some(pid))
}

pub fn wrap_legendary(_command: &mut Command, _id: &str, _data: &Path) -> Result<()> {
    Ok(())
}

pub fn folders(_id: &str, _data: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = dirs::home_dir();
    let low = home.as_ref().map(|home| home.join("AppData").join("LocalLow"));
    let folders = [
        ("home", home),
        ("winAppData", dirs::data_dir()),
        ("winLocalAppData", dirs::data_local_dir()),
        ("winLocalAppDataLow", low),
        // Pode estar no OneDrive ou em outro disco.
        ("winDocuments", dirs::document_dir()),
        ("winPublic", dirs::public_dir()),
        ("winProgramData", std::env::var_os("ProgramData").map(PathBuf::from)),
    ];
    folders.into_iter().filter_map(|(name, folder)| Some((name, folder?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    #[test]
    fn executa_cmd_e_bat_com_argumentos_e_pasta() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("pasta com espaços");
        fs::create_dir(&dir).unwrap();
        for extension in ["cmd", "bat"] {
            let script = dir.join(format!("iniciar jogo.{extension}"));
            let output = dir.join("resultado.txt");
            fs::write(&script, "@echo off\r\nset VALUE=carregado\r\n>resultado.txt echo %VALUE% %~1\r\n").unwrap();
            assert!(crate::system::compat::run("test", &script, r#""dois termos""#, temp.path()).unwrap().is_some());
            let started = Instant::now();
            loop {
                if fs::read_to_string(&output).is_ok_and(|text| text.trim() == "carregado dois termos") {
                    break;
                }
                assert!(started.elapsed() < Duration::from_secs(10), "o script não produziu o resultado esperado");
                thread::sleep(Duration::from_millis(25));
            }
            fs::remove_file(output).unwrap();
        }
    }

    #[test]
    fn cmd_oculto_mantem_argumentos_e_ambiente() {
        let temp = tempfile::tempdir().unwrap();
        let script = temp.path().join("iniciar oculto.cmd");
        let output = temp.path().join("resultado.txt");
        fs::write(&script, "@echo off\r\n>resultado.txt echo %INFINITY_TEST_VALUE% %~1\r\n").unwrap();
        let profile = ExecutionProfile {
            environment: ExecutionProfile::parse_environment("INFINITY_TEST_VALUE=oculto").unwrap(),
            ..ExecutionProfile::default()
        };
        assert!(!profile.show_console);
        assert!(
            crate::system::compat::run_profile("test", &script, r#""dois termos""#, temp.path(), &profile)
                .unwrap()
                .is_some()
        );
        let started = Instant::now();
        loop {
            if fs::read_to_string(&output).is_ok_and(|text| text.trim() == "oculto dois termos") {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn respeita_ambiente_e_diretorio_do_perfil() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("outra pasta");
        fs::create_dir(&dir).unwrap();
        let script = temp.path().join("iniciar jogo.cmd");
        let output = dir.join("resultado.txt");
        fs::write(&script, "@echo off\r\n>resultado.txt echo %INFINITY_TEST_VALUE% %~1\r\n").unwrap();
        let profile = ExecutionProfile {
            working_dir: Some(dir),
            environment: ExecutionProfile::parse_environment("INFINITY_TEST_VALUE=perfil carregado").unwrap(),
            ..ExecutionProfile::default()
        };
        assert!(
            crate::system::compat::run_profile("test", &script, r#""dois termos""#, temp.path(), &profile)
                .unwrap()
                .is_some()
        );
        let started = Instant::now();
        loop {
            if fs::read_to_string(&output).is_ok_and(|text| text.trim() == "perfil carregado dois termos") {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "o script não usou o perfil");
            thread::sleep(Duration::from_millis(25));
        }
        assert!(!temp.path().join("resultado.txt").is_file());
    }
}
