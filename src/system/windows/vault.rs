//! O Gerenciador de Credenciais do Windows, que guarda a chave das sessões.
use super::wide;
use crate::t;
use anyhow::{Result, bail};
use std::ptr;
use windows_sys::Win32::{
    Foundation::{ERROR_NOT_FOUND, GetLastError},
    Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    },
};

pub fn read(name: &str) -> Result<Option<Vec<u8>>> {
    let name = wide(name);
    let mut credential: *mut CREDENTIALW = ptr::null_mut();
    unsafe {
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) == 0 {
            if GetLastError() == ERROR_NOT_FOUND {
                return Ok(None);
            }
            bail!(t!("o cofre do Windows não abriu: {problem}", problem = std::io::Error::last_os_error()));
        }
        let (data, size) = ((*credential).CredentialBlob, (*credential).CredentialBlobSize as usize);
        let value = if size == 0 { Vec::new() } else { std::slice::from_raw_parts(data, size).to_vec() };
        CredFree(credential.cast());
        Ok(Some(value))
    }
}

pub fn write(name: &str, value: &[u8]) -> Result<()> {
    let mut name = wide(name);
    let mut user = wide("Infinity");
    let mut credential: CREDENTIALW = unsafe { std::mem::zeroed() };
    credential.Type = CRED_TYPE_GENERIC;
    credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
    credential.TargetName = name.as_mut_ptr();
    credential.UserName = user.as_mut_ptr();
    credential.CredentialBlob = value.as_ptr().cast_mut();
    credential.CredentialBlobSize = value.len() as u32;
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        bail!(t!("o cofre do Windows não gravou: {problem}", problem = std::io::Error::last_os_error()));
    }
    Ok(())
}

pub fn delete(name: &str) -> Result<()> {
    let name = wide(name);
    unsafe {
        if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 && GetLastError() != ERROR_NOT_FOUND {
            bail!(t!("o cofre do Windows não apagou: {problem}", problem = std::io::Error::last_os_error()));
        }
    }
    Ok(())
}
