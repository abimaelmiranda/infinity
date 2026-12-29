//! Pede ao próprio jogo que carregue o módulo, do jeito documentado do Windows.
use super::{Owned, wide};
use crate::t;
use anyhow::{Context, Result, bail};
use std::{
    ffi::{CStr, c_void},
    fs,
    io::Error,
    path::PathBuf,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{HANDLE, HMODULE, WAIT_OBJECT_0},
    System::{
        Diagnostics::Debug::WriteProcessMemory,
        LibraryLoader::{GetModuleHandleW, GetProcAddress},
        Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx},
        ProcessStatus::{K32EnumProcessModulesEx, K32GetModuleBaseNameW, LIST_MODULES_32BIT},
        SystemInformation::{GetSystemWow64DirectoryW, IMAGE_FILE_MACHINE_I386, IMAGE_FILE_MACHINE_UNKNOWN},
        Threading::{
            CreateRemoteThread, GetExitCodeThread, IsWow64Process2, OpenProcess, PROCESS_CREATE_THREAD,
            PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, WaitForSingleObject,
        },
    },
};

/// Milissegundos para o jogo carregar o módulo.
const LOADING: u32 = 10_000;
/// Quem carrega um módulo pelo caminho dele.
const LOAD: &CStr = c"LoadLibraryW";
const HOME: &str = "kernel32.dll";

#[derive(Clone, Copy, PartialEq)]
pub enum Bits {
    Old32,
    New64,
}

/// O processo do jogo, aberto para receber o módulo.
pub struct Target {
    process: Owned,
    pub bits: Bits,
}

impl Target {
    pub fn open(pid: u32) -> Result<Self> {
        const ACCESS: u32 = PROCESS_CREATE_THREAD
            | PROCESS_QUERY_INFORMATION
            | PROCESS_VM_OPERATION
            | PROCESS_VM_READ
            | PROCESS_VM_WRITE;
        let process = unsafe { OpenProcess(ACCESS, 0, pid) };
        if process.is_null() {
            bail!(t!("o Windows não permitiu o acesso ao jogo, que pode estar protegido ou aberto como administrador"));
        }
        let process = Owned(process);
        let (mut kind, mut native) = (IMAGE_FILE_MACHINE_UNKNOWN, IMAGE_FILE_MACHINE_UNKNOWN);
        if unsafe { IsWow64Process2(process.0, &mut kind, &mut native) } == 0 {
            bail!(t!("o Windows não informou os dados do jogo: {problem}", problem = Error::last_os_error()));
        }
        let bits = match kind {
            IMAGE_FILE_MACHINE_UNKNOWN => Bits::New64,
            IMAGE_FILE_MACHINE_I386 => Bits::Old32,
            _ => bail!(t!("o jogo é de um tipo de processador que o contador não conhece")),
        };
        Ok(Self { process, bits })
    }

    pub fn load(&self, module: PathBuf) -> Result<()> {
        let path = wide(module);
        let game = self.process.0;
        let load = match self.bits {
            Bits::New64 => own_loader(),
            Bits::Old32 => old_loader(game),
        }
        .context(t!("não foi possível carregar o contador neste jogo"))?;
        unsafe {
            let size = size_of_val(path.as_slice());
            let place = VirtualAllocEx(game, ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if place.is_null() || WriteProcessMemory(game, place, path.as_ptr().cast(), size, ptr::null_mut()) == 0 {
                bail!(t!("o Windows não permitiu preparar o jogo: {problem}", problem = Error::last_os_error()));
            }
            let load = std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void) -> u32>(load);
            let thread = CreateRemoteThread(game, ptr::null(), 0, Some(load), place, 0, ptr::null_mut());
            if thread.is_null() {
                let error = Error::last_os_error();
                VirtualFreeEx(game, place, 0, MEM_RELEASE);
                bail!(t!("o Windows não permitiu carregar o contador no jogo: {error}", error));
            }
            let thread = Owned(thread);
            // Sem resposta, a memória do caminho fica lá: o jogo ainda pode lê-la.
            if WaitForSingleObject(thread.0, LOADING) != WAIT_OBJECT_0 {
                bail!(t!("o jogo não respondeu"));
            }
            VirtualFreeEx(game, place, 0, MEM_RELEASE);
            let mut loaded = 0;
            GetExitCodeThread(thread.0, &mut loaded);
            if loaded == 0 {
                bail!(t!("o jogo recusou o contador"));
            }
        }
        Ok(())
    }
}

/// O `kernel32` fica no mesmo endereço em todos os processos de 64 bits até o PC reiniciar.
fn own_loader() -> Option<usize> {
    let load = unsafe { GetProcAddress(GetModuleHandleW(wide(HOME).as_ptr()), LOAD.as_ptr().cast()) }?;
    Some(load as usize)
}

/// O de 32 bits é outro, que este processo não tem: o endereço vem de onde ele está no jogo e do arquivo dele.
fn old_loader(game: HANDLE) -> Option<usize> {
    let mut modules: [HMODULE; 512] = [ptr::null_mut(); 512];
    let mut used = 0;
    let size = size_of_val(&modules) as u32;
    let listed =
        unsafe { K32EnumProcessModulesEx(game, modules.as_mut_ptr(), size, &mut used, LIST_MODULES_32BIT) } != 0;
    let count = (used as usize / size_of::<HMODULE>()).min(modules.len());
    let home = modules[..count].iter().filter(|_| listed).find(|module| {
        let mut name = [0; 64];
        let length = unsafe { K32GetModuleBaseNameW(game, **module, name.as_mut_ptr(), name.len() as u32) };
        String::from_utf16_lossy(&name[..length as usize]).eq_ignore_ascii_case(HOME)
    })?;
    let mut folder = [0; 260];
    let length = unsafe { GetSystemWow64DirectoryW(folder.as_mut_ptr(), folder.len() as u32) } as usize;
    let file = PathBuf::from(String::from_utf16_lossy(folder.get(..length)?)).join(HOME);
    Some(*home as usize + export(&fs::read(file).ok()?, LOAD.to_bytes())?)
}

/// Onde uma função fica em um módulo de 32 bits, contando do começo dele. Segue o formato PE, da Microsoft.
fn export(file: &[u8], wanted: &[u8]) -> Option<usize> {
    let half = |at: usize| Some(u16::from_le_bytes(file.get(at..at + 2)?.try_into().ok()?) as usize);
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
    const HEADER: usize = 24;
    const EXPORTS: usize = 96;
    const SECTION: usize = 40;
    let start = word(0x3c)?;
    let sections = start + HEADER + half(start + 20)?;
    let count = half(start + 6)?;
    // Do endereço na memória para o lugar no arquivo.
    let place = |address: usize| {
        (0..count).find_map(|index| {
            let section = sections + index * SECTION;
            let (size, begin, stored) = (word(section + 8)?, word(section + 12)?, word(section + 20)?);
            (begin..begin + size).contains(&address).then(|| address - begin + stored)
        })
    };
    let table = place(word(start + HEADER + EXPORTS)?)?;
    let (functions, names, orders) = (place(word(table + 28)?)?, place(word(table + 32)?)?, place(word(table + 36)?)?);
    let index = (0..word(table + 24)?).find(|index| {
        let name = word(names + index * 4).and_then(place).and_then(|at| file.get(at..));
        name.is_some_and(|name| name.strip_prefix(wanted).is_some_and(|rest| rest.first() == Some(&0)))
    })?;
    word(functions + half(orders + index * 2)? * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_a_funcao_no_windows_de_32_bits() {
        let file = fs::read(r"C:\Windows\SysWOW64\kernel32.dll").unwrap();
        let address = export(&file, LOAD.to_bytes()).unwrap();
        assert!(address > 0x1000 && address < file.len() * 2, "{address:x}");
        assert_eq!(export(&file, b"NaoExiste"), None);
        assert_eq!(export(&file[..200], LOAD.to_bytes()), None);
    }
}
