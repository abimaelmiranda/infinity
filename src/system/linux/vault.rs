//! O Secret Service (GNOME Keyring ou KWallet) pelo `secret-tool`, como no Hatband.
//! Ele só guarda texto, então a chave vai em base64, e pela entrada do programa: um parâmetro apareceria na lista de
//! processos.
use crate::t;
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn tool(action: &str, name: &str, value: Option<&str>) -> Result<Output> {
    let mut command = Command::new("secret-tool");
    command.arg(action);
    if value.is_some() {
        command.arg("--label=Infinity");
    }
    let input = if value.is_some() { Stdio::piped() } else { Stdio::null() };
    let command = command.args(["application", "Infinity", "identifier", name]);
    let mut child = command
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(t!("para guardar as contas, instale o libsecret-tools (libsecret, em alguns Linux)"))?;
    if let (Some(mut input), Some(value)) = (child.stdin.take(), value) {
        input.write_all(value.as_bytes())?;
    }
    Ok(child.wait_with_output()?)
}

/// O programa sai com 1 e sem dizer nada quando não achou.
fn is_missing(output: &Output) -> bool {
    output.status.code() == Some(1) && output.stderr.trim_ascii().is_empty()
}

fn check(output: &Output) -> Result<()> {
    if !output.status.success() {
        bail!(t!("o cofre do Linux não abriu: confira se o GNOME Keyring ou o KWallet está instalado e desbloqueado"));
    }
    Ok(())
}

pub fn read(name: &str) -> Result<Option<Vec<u8>>> {
    let output = tool("lookup", name, None)?;
    if is_missing(&output) {
        return Ok(None);
    }
    check(&output)?;
    STANDARD.decode(output.stdout.trim_ascii()).map(Some).context(t!("a chave guardada no cofre está danificada"))
}

pub fn write(name: &str, value: &[u8]) -> Result<()> {
    check(&tool("store", name, Some(&STANDARD.encode(value)))?)
}

pub fn delete(name: &str) -> Result<()> {
    let output = tool("clear", name, None)?;
    if is_missing(&output) { Ok(()) } else { check(&output) }
}
