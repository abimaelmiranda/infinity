//! Bibliotecas do sistema abertas só quando precisa, porque podem não estar neste PC.
use super::wide;
use std::ffi::{CStr, c_void};
use windows_sys::Win32::{
    Foundation::HMODULE,
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
};

/// O nome que o driver da NVIDIA dá à biblioteca de medição.
pub const NVML: &str = "nvml.dll";

/// Fica carregada até o app fechar, então as funções dela valem para sempre.
pub struct Library(HMODULE);

impl Library {
    pub fn open(name: &str) -> Option<Self> {
        let library = unsafe { LoadLibraryW(wide(name).as_ptr()) };
        (!library.is_null()).then_some(Self(library))
    }

    pub fn function(&self, name: &CStr) -> Option<*const c_void> {
        unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }.map(|function| function as *const c_void)
    }

    /// Função sem nome, só com número.
    pub(super) fn numbered(&self, ordinal: u16) -> Option<*const c_void> {
        let name = usize::from(ordinal) as *const u8;
        unsafe { GetProcAddress(self.0, name) }.map(|function| function as *const c_void)
    }
}
