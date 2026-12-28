//! Bibliotecas do sistema abertas só quando precisa, porque podem não estar neste PC.
use std::ffi::{CStr, CString, c_void};

/// O nome que o driver da NVIDIA dá à biblioteca de medição.
pub const NVML: &str = "libnvidia-ml.so.1";

/// Fica carregada até o app fechar, então as funções dela valem para sempre.
pub struct Library(*mut c_void);

impl Library {
    pub fn open(name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW) };
        (!library.is_null()).then_some(Self(library))
    }

    pub fn function(&self, name: &CStr) -> Option<*const c_void> {
        let function = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        (!function.is_null()).then_some(function.cast_const())
    }
}
