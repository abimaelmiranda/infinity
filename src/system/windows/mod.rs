//! O Windows cumprindo os contratos de `system`, um arquivo para cada. Os que não têm par lá são de uso interno:
//! `registry`, `library`, `home` e `permission`.
pub mod browser;
pub mod clock;
pub mod compat;
pub mod crash;
pub mod desktop;
pub mod disks;
pub mod fps;
pub mod heat;
pub mod home;
pub mod input;
pub mod installed;
pub mod language;
pub mod launchers;
pub mod library;
pub mod overlay;
pub mod pad;
pub mod permission;
mod playstation;
pub mod power;
pub mod process;
mod registry;
pub mod sensors;
pub mod startup;
pub mod vault;
pub mod volume;

use crate::t;
use anyhow::{Result, bail};
use registry::registry_string;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError},
    Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
    System::{
        Registry::HKEY_CLASSES_ROOT,
        SystemInformation::GetSystemDirectoryW,
        Threading::{CreateMutexW, GetExitCodeProcess, GetProcessId, INFINITE, WaitForSingleObject},
    },
    UI::{
        Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::{
            FindWindowW, IsIconic, MB_ICONERROR, MessageBoxW, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow,
            ShowCursor, ShowWindow,
        },
    },
};

pub const NAME: &str = "Windows";
pub const RUNNABLE: &[&str] = &["exe", "lnk", "bat", "cmd", "url"];

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn is_first(name: &str) -> bool {
    // A barra invertida separa espaços de nomes do Windows, que também ignora maiúsculas nos caminhos.
    let name = wide(name.replace('\\', "/").to_lowercase());
    unsafe {
        let mutex = CreateMutexW(ptr::null(), 0, name.as_ptr());
        // O handle fica aberto de propósito. Sem conseguir criá-lo, é melhor abrir do que recusar.
        mutex.is_null() || GetLastError() != ERROR_ALREADY_EXISTS
    }
}

pub fn bring_to_front(title: &str) {
    let title = wide(title);
    unsafe {
        let window = FindWindowW(ptr::null(), title.as_ptr());
        if !window.is_null() {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
}

pub fn alert(title: &str, text: &str) {
    let (title, text) = (wide(title), wide(text));
    unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
}

pub fn has_protocol(scheme: &str) -> bool {
    registry_string(HKEY_CLASSES_ROOT, scheme, "URL Protocol").is_some()
}

pub fn open(target: &OsStr, args: &str, directory: Option<&Path>) -> Result<Option<u32>> {
    let file = wide(target);
    let parameters = wide(args);
    let directory = directory.map(wide);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.lpDirectory = directory.as_ref().map_or(ptr::null(), |path| path.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = std::io::Error::last_os_error();
        bail!(t!("o Windows não conseguiu abrir: {error}", error));
    }
    if info.hProcess.is_null() {
        return Ok(None);
    }
    let pid = unsafe { GetProcessId(info.hProcess) };
    unsafe { CloseHandle(info.hProcess) };
    Ok((pid != 0).then_some(pid))
}

/// O caminho inteiro de um programa do Windows, para não abrir outro de mesmo nome.
fn system_tool(name: &str) -> Result<PathBuf> {
    let mut buffer = [0; 260];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if length == 0 || length >= buffer.len() {
        bail!(t!("a pasta do Windows não foi encontrada"));
    }
    Ok(PathBuf::from(OsString::from_wide(&buffer[..length])).join(name))
}

/// Roda com o pedido de administrador do Windows, espera e devolve o código de saída.
fn run_as_admin(program: &str, args: &str) -> Result<u32> {
    let (verb, file, parameters) = (wide("runas"), wide(program), wide(args));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_HIDE;
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            if GetLastError() == ERROR_CANCELLED {
                bail!(t!("o pedido de administrador foi recusado"));
            }
            bail!(t!(
                "o Windows não abriu o pedido de administrador: {problem}",
                problem = std::io::Error::last_os_error()
            ));
        }
        let mut code = 1;
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

pub fn show_cursor(show: bool) {
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    // O Windows conta as chamadas; por isso só avisa quando muda.
    if HIDDEN.swap(!show, Ordering::Relaxed) == show {
        unsafe { ShowCursor(show as i32) };
    }
}

/// O Windows lê a memória depois que a função volta; por isso ela precisa durar para sempre.
pub fn play_wave(wave: &'static [u8]) {
    unsafe { PlaySoundW(wave.as_ptr().cast(), ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}
