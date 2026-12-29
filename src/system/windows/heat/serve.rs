//! O ajudante medindo: um byte por segundo, com os graus, para quem estiver lendo o canal.
use super::{PIPE, pawnio::Driver, ryzen};
use crate::{system::windows::wide, t};
use anyhow::{Result, bail};
use std::{
    fs::File,
    io::Write,
    os::windows::io::FromRawHandle,
    ptr,
    sync::mpsc::{RecvTimeoutError, channel},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE},
};

const EVERY: Duration = Duration::from_secs(1);
/// Aberto sem ninguém para ler, fecha sozinho.
const PATIENCE: Duration = Duration::from_secs(30);

/// Atende um leitor e volta quando ele sai.
pub fn run() -> Result<()> {
    let driver = Driver::open()?;
    let offset = ryzen::offset();
    let mut pipe = listen(PIPE)?;
    let mut failures = 0;
    while failures < 10 {
        match driver.read(ryzen::SENSOR).ok().and_then(|register| ryzen::celsius(register, offset)) {
            Some(degrees) => {
                failures = 0;
                if pipe.write_all(&[degrees]).is_err() {
                    return Ok(());
                }
            }
            None => failures += 1,
        }
        std::thread::sleep(EVERY);
    }
    bail!(t!("o sensor parou de responder"))
}

/// Cria o canal e espera o leitor. A permissão padrão deixa os programas comuns só lerem.
fn listen(name: &str) -> Result<File> {
    let pipe = unsafe {
        CreateNamedPipeW(
            wide(name).as_ptr(),
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            16,
            0,
            0,
            ptr::null(),
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        bail!(t!("não foi possível iniciar a medição: {problem}", problem = std::io::Error::last_os_error()));
    }
    let file = unsafe { File::from_raw_handle(pipe) };
    // A espera do Windows não tem prazo; esta tem.
    let (connected, wait) = channel::<()>();
    std::thread::spawn(move || {
        if wait.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
            std::process::exit(0);
        }
    });
    let ok =
        unsafe { ConnectNamedPipe(pipe, ptr::null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
    _ = connected.send(());
    if !ok {
        bail!(t!("o leitor não conectou"));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs::OpenOptions, io::Read};

    #[test]
    fn leitor_recebe_e_nao_escreve() {
        let name = format!("{PIPE}-teste-{}", std::process::id());
        let server = std::thread::spawn({
            let name = name.clone();
            move || {
                let mut pipe = listen(&name).unwrap();
                pipe.write_all(&[47, 48]).unwrap();
                // Só termina quando o leitor vai embora.
                while pipe.write_all(&[49]).is_ok() {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let mut reader = loop {
            assert!(OpenOptions::new().write(true).open(&name).is_err());
            if let Ok(pipe) = OpenOptions::new().read(true).open(&name) {
                break pipe;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let mut degrees = [0; 2];
        reader.read_exact(&mut degrees).unwrap();
        assert_eq!(degrees, [47, 48]);
        drop(reader);
        server.join().unwrap();
    }
}
