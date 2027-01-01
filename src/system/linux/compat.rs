//! Programas de Windows pelo Proton. Os do próprio Linux abrem direto.
use super::{open, proton, start, text};
use crate::{
    model::{ExecutionProfile, Runner},
    t,
};
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub fn run_profile(
    id: &str,
    program: &Path,
    args: &str,
    data: &Path,
    profile: &ExecutionProfile,
) -> Result<Option<u32>> {
    let folder = profile.working_dir.as_deref().or_else(|| program.parent());
    let windows = program
        .extension()
        .is_some_and(|kind| ["exe", "bat", "cmd"].iter().any(|known| kind.eq_ignore_ascii_case(known)));
    let use_proton = profile.runner == Runner::Proton || (profile.runner == Runner::Automatic && windows);
    let script = program.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("sh"));
    if !use_proton && !script && profile.runner == Runner::Automatic && profile.environment.is_empty() {
        return open(program.as_os_str(), args, folder);
    }
    let args = text::split_args(args).context(t!("falta fechar uma aspa nos parâmetros"))?;
    let mut command = if use_proton {
        let mut command = Command::new(proton::launcher(data)?);
        command.arg(program);
        proton::prepare(&mut command, id, data)?;
        if let Some(tool) = &profile.proton {
            if !tool.join("proton").is_file() {
                anyhow::bail!(t!("A pasta não contém o Proton: {path}", path = tool.display()));
            }
            command.env("PROTONPATH", tool);
        }
        if let Some(install) = program.parent() {
            command.env("STEAM_COMPAT_INSTALL_PATH", install);
        }
        command
    } else {
        super::process::program_or_script(program)
    };
    command.args(args).envs(&profile.environment);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    start(&mut command).map(Some)
}

pub fn wrap_legendary(command: &mut Command, id: &str, data: &Path) -> Result<()> {
    let launcher = proton::launcher(data)?;
    // O Legendary separa este texto como um terminal faria.
    let quoted = format!("'{}'", launcher.display().to_string().replace('\'', r#"'"'"'"#));
    command.args(["--no-wine", "--wrapper", &quoted]).env("STORE", "egs");
    proton::prepare(command, id, data)
}

/// Dentro do Windows de mentira do jogo.
pub fn folders(id: &str, data: &Path) -> Vec<(&'static str, PathBuf)> {
    let drive = proton::prefix(id, data).join("drive_c");
    let home = drive.join("users/steamuser");
    vec![
        ("winAppData", home.join("AppData/Roaming")),
        ("winLocalAppData", home.join("AppData/Local")),
        ("winLocalAppDataLow", home.join("AppData/LocalLow")),
        ("winDocuments", home.join("Documents")),
        ("winPublic", drive.join("users/Public")),
        ("winProgramData", drive.join("ProgramData")),
        ("home", home),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    #[test]
    fn executa_sh_sem_permissao_com_argumentos_e_pasta() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("pasta com espaços");
        fs::create_dir(&dir).unwrap();
        let script = temp.path().join("iniciar jogo.sh");
        let output = dir.join("resultado.txt");
        fs::write(&script, "#!/bin/bash\nprintf '%s %s' \"$VALUE\" \"$1\" > resultado.txt\n").unwrap();
        let profile = ExecutionProfile {
            working_dir: Some(dir),
            environment: ExecutionProfile::parse_environment("VALUE=carregado").unwrap(),
            ..ExecutionProfile::default()
        };
        assert!(run_profile("test", &script, r#""dois termos""#, temp.path(), &profile).unwrap().is_some());
        let started = Instant::now();
        loop {
            if fs::read_to_string(&output).is_ok_and(|text| text == "carregado dois termos") {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "o script não produziu o resultado esperado");
            thread::sleep(Duration::from_millis(25));
        }
    }
}
