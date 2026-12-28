//! Exceções do Windows e o minidump, pela `dbghelp`.
use crate::system::crash;
use anyhow::Result;
use std::{fs::File, os::windows::io::AsRawHandle, path::Path, ptr, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::HMODULE,
    System::{
        Diagnostics::Debug::{
            EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION, MiniDumpFilterMemory, MiniDumpFilterModulePaths,
            MiniDumpWithThreadInfo, MiniDumpWithUnloadedModules, MiniDumpWriteDump, SetUnhandledExceptionFilter,
        },
        LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
            GetModuleHandleExW,
        },
        Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId},
    },
};

/// O tratamento normal do Windows segue depois do nosso.
const CONTINUE_SEARCH: i32 = 0;

static HANDLER: OnceLock<fn(crash::Fault)> = OnceLock::new();

pub struct Fault {
    details: *const EXCEPTION_POINTERS,
    thread: u32,
}

// SAFETY: a thread que falhou fica parada no filtro, com os dados na pilha dela, até a outra terminar de ler.
unsafe impl Send for Fault {}

impl Fault {
    pub fn describe(&self) -> String {
        // SAFETY: o Windows entrega os dois ponteiros válidos ao filtro, que ainda não voltou.
        let (code, address) = unsafe {
            let record = &*(*self.details).ExceptionRecord;
            (record.ExceptionCode as u32, record.ExceptionAddress as usize)
        };
        match module(address) {
            Some((name, base)) => format!("exceção 0x{code:08X} em {name}+0x{:X}", address - base),
            None => format!("exceção 0x{code:08X} em 0x{address:X}, fora de qualquer módulo"),
        }
    }
}

/// O nome, sem a pasta, e o começo do módulo que tem este endereço.
fn module(address: usize) -> Option<(String, usize)> {
    let mut module: HMODULE = ptr::null_mut();
    let mut path = [0u16; 1024];
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let length = unsafe {
        if GetModuleHandleExW(flags, address as *const u16, &mut module) == 0 {
            return None;
        }
        GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32)
    };
    let path = String::from_utf16_lossy(&path[..length as usize]);
    Some((Path::new(&path).file_name()?.to_string_lossy().into_owned(), module as usize))
}

pub fn on_fault(handler: fn(crash::Fault)) {
    if HANDLER.set(handler).is_ok() {
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }
}

/// Pode rodar com quase toda a pilha gasta: só repassa.
unsafe extern "system" fn filter(details: *const EXCEPTION_POINTERS) -> i32 {
    if let Some(handler) = HANDLER.get() {
        handler(crash::wrap(Fault { details, thread: unsafe { GetCurrentThreadId() } }));
    }
    CONTINUE_SEARCH
}

pub fn dump(file: &Path, fault: Option<&Fault>) -> Result<bool> {
    let file = File::create(file)?;
    let exception = fault.map(|fault| MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: fault.thread,
        ExceptionPointers: fault.details.cast_mut(),
        ClientPointers: 0,
    });
    // Os filtros tiram o conteúdo da memória e o caminho das pastas, que tem o nome da pessoa.
    let kind = MiniDumpFilterMemory | MiniDumpFilterModulePaths | MiniDumpWithThreadInfo | MiniDumpWithUnloadedModules;
    let written = unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            file.as_raw_handle(),
            kind,
            exception.as_ref().map_or(ptr::null(), ptr::from_ref),
            ptr::null(),
            ptr::null(),
        )
    };
    if written == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(true)
}
