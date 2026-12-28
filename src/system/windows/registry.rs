//! Leitura e escrita de valores do registro.
use super::wide;
use crate::t;
use anyhow::{Result, bail};
use std::{ffi::c_void, ptr};
use windows_sys::Win32::{
    Foundation::ERROR_FILE_NOT_FOUND,
    System::Registry::{
        HKEY, REG_DWORD, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
        RegSetKeyValueW,
    },
};

pub use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

pub fn registry_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = vec![0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let length = buffer.iter().position(|c| *c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buffer[..length]))
}

pub fn registry_number(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut number = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut number).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(number)
}

pub fn registry_bytes(root: HKEY, key: &str, value: &str) -> Option<Vec<u8>> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = vec![0u8; 256];
    let mut size = buffer.len() as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    buffer.truncate(size as usize);
    (status == 0).then_some(buffer)
}

pub fn set_registry_number(root: HKEY, key: &str, value: &str, number: u32) -> Result<()> {
    write(root, key, value, REG_DWORD, (&raw const number).cast(), 4)
}

pub fn set_registry_string(root: HKEY, key: &str, value: &str, text: &str) -> Result<()> {
    let text = wide(text);
    write(root, key, value, REG_SZ, text.as_ptr().cast(), text.len() as u32 * 2)
}

fn write(root: HKEY, key: &str, value: &str, kind: u32, data: *const c_void, size: u32) -> Result<()> {
    let (key, value) = (wide(key), wide(value));
    checked(unsafe { RegSetKeyValueW(root, key.as_ptr(), value.as_ptr(), kind, data, size) })
}

/// Apagar o que não existe não é erro.
pub fn delete_registry_value(root: HKEY, key: &str, value: &str) -> Result<()> {
    let (key, value) = (wide(key), wide(value));
    match unsafe { RegDeleteKeyValueW(root, key.as_ptr(), value.as_ptr()) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        status => checked(status),
    }
}

fn checked(status: u32) -> Result<()> {
    if status != 0 {
        bail!(t!(
            "o Windows não gravou a preferência: {problem}",
            problem = std::io::Error::from_raw_os_error(status as i32)
        ));
    }
    Ok(())
}
