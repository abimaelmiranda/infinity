//! Conversa com o driver PawnIO: carrega o módulo do Ryzen e lê um registro. Os códigos vêm do `pawnio_um.h`.
use super::super::wide;
use crate::t;
use anyhow::{Context, Result, bail};
use std::{
    fs::{File, OpenOptions},
    os::windows::io::AsRawHandle,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    System::{
        IO::DeviceIoControl,
        Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
    },
};

const DEVICE: &str = r"\\?\GLOBALROOT\Device\PawnIO";
const LOAD: u32 = control(0x821);
const EXECUTE: u32 = control(0x841);
/// Assinado pelo autor do driver, que não aceita outro.
const MODULE: &[u8] = include_bytes!("../../../../assets/pawnio/AMDFamily17.bin");
/// Os programas de medição combinam este nome para não ler ao mesmo tempo.
const TURN: &str = r"Global\Access_PCI";

/// O `CTL_CODE` do Windows, com o tipo do PawnIO.
const fn control(function: u32) -> u32 {
    const DEVICE_TYPE: u32 = 41394;
    (DEVICE_TYPE << 16) | (function << 2)
}

pub struct Driver {
    device: File,
    turn: Turn,
}

impl Driver {
    pub fn open() -> Result<Self> {
        let device = OpenOptions::new().read(true).write(true).open(DEVICE).context(t!("o PawnIO não respondeu"))?;
        call(&device, LOAD, MODULE, &mut [])?;
        Ok(Self { device, turn: Turn::new()? })
    }

    /// Lê um endereço da rede interna do processador.
    pub fn read(&self, address: u64) -> Result<u32> {
        let mut input = [0; 40];
        let name = b"ioctl_read_smn";
        input[..name.len()].copy_from_slice(name);
        input[32..].copy_from_slice(&address.to_le_bytes());
        let mut value = [0; 8];
        let read = self.turn.take(|| call(&self.device, EXECUTE, &input, &mut value))??;
        if read != value.len() {
            bail!(t!("o PawnIO respondeu pela metade"));
        }
        Ok(u64::from_le_bytes(value) as u32)
    }
}

fn call(device: &File, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    let mut written = 0;
    let ok = unsafe {
        DeviceIoControl(
            device.as_raw_handle(),
            code,
            input.as_ptr().cast(),
            input.len() as u32,
            output.as_mut_ptr().cast(),
            output.len() as u32,
            &mut written,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        bail!(t!("o PawnIO recusou: {problem}", problem = std::io::Error::last_os_error()));
    }
    Ok(written as usize)
}

struct Turn(HANDLE);

impl Turn {
    fn new() -> Result<Self> {
        let mutex = unsafe { CreateMutexW(ptr::null(), 0, wide(TURN).as_ptr()) };
        if mutex.is_null() {
            bail!(t!(
                "não consegui combinar a vez com os outros programas: {problem}",
                problem = std::io::Error::last_os_error()
            ));
        }
        Ok(Self(mutex))
    }

    fn take<T>(&self, work: impl FnOnce() -> T) -> Result<T> {
        const PATIENCE: u32 = 500;
        // Abandonado é de um programa que fechou no meio; a vez é nossa do mesmo jeito.
        if !matches!(unsafe { WaitForSingleObject(self.0, PATIENCE) }, WAIT_OBJECT_0 | WAIT_ABANDONED) {
            bail!(t!("outro programa está usando o sensor"));
        }
        let result = work();
        unsafe { ReleaseMutex(self.0) };
        Ok(result)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codigos_do_driver() {
        assert_eq!((LOAD, EXECUTE), (0xa1b2_2084, 0xa1b2_2104));
    }
}
