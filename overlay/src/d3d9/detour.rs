//! Um desvio no começo de uma função do Windows de 32 bits.
//!
//! A Microsoft deixa essas funções prontas para isso: elas começam com uma instrução de dois bytes que não faz nada, e
//! antes dela sobram cinco bytes. Nos cinco vai o salto até nós, e os dois viram um salto curto até ele, trocados de uma
//! vez só. O resto da função fica intacto, e chamá-la é entrar logo depois dos dois.
use std::{
    ffi::c_void,
    sync::atomic::{AtomicU16, AtomicU32, Ordering::SeqCst},
};
use windows::{
    Win32::System::{
        Diagnostics::Debug::FlushInstructionCache,
        Memory::{PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS, VirtualProtect},
        Threading::GetCurrentProcess,
    },
    core::Result,
};

/// `mov edi, edi`, a instrução que não faz nada.
const NOTHING: [u8; 2] = [0x8b, 0xff];
/// `jmp` para cinco bytes antes do começo da função.
const BACK: u16 = u16::from_le_bytes([0xeb, 0xf9]);
const JUMP: u8 = 0xe9;
/// Tamanho de um `jmp` longo.
const LONG: usize = 5;

#[derive(Clone, Copy)]
enum Kind {
    /// Como saiu da Microsoft.
    Clean,
    /// Outro programa, como o painel da Steam, já desviou com um salto longo. Entramos antes dele.
    Taken,
}

pub struct Detour {
    target: usize,
    original: usize,
    kind: Kind,
}

impl Detour {
    /// `None` se a função começa de um jeito que não conhecemos: melhor ficar sem o contador do que arriscar.
    ///
    /// # Safety
    /// `target` é o começo de uma função carregada.
    pub unsafe fn prepare(target: *mut u8) -> Option<Self> {
        let start = unsafe { std::slice::from_raw_parts(target.sub(LONG), LONG * 2) };
        let (room, code) = start.split_at(LONG);
        let (original, kind) = if code[0] == JUMP {
            let distance = i32::from_le_bytes([code[1], code[2], code[3], code[4]]);
            // Um salto partido entre duas linhas de memória não é trocado de uma vez só.
            if (target as usize + 1) % 64 > 60 {
                return None;
            }
            (target.wrapping_add(LONG).wrapping_offset(distance as isize), Kind::Taken)
        } else if code[..2] == NOTHING && room.iter().all(|byte| [0xcc, 0x90].contains(byte)) {
            (target.wrapping_add(NOTHING.len()), Kind::Clean)
        } else {
            return None;
        };
        Some(Self { target: target as usize, original: original as usize, kind })
    }

    /// Por onde a função original continua.
    pub fn original(&self) -> usize {
        self.original
    }

    /// Passa a chamar `ours`. Vale até o programa fechar.
    ///
    /// # Safety
    /// `ours` tem a mesma assinatura da função, e nunca sai da memória.
    pub unsafe fn place(&self, ours: *const u8) -> Result<()> {
        let target = self.target as *mut u8;
        unsafe {
            let begin = target.sub(LONG).cast::<c_void>();
            let mut before = PAGE_PROTECTION_FLAGS::default();
            VirtualProtect(begin, LONG * 2, PAGE_EXECUTE_READWRITE, &mut before)?;
            match self.kind {
                Kind::Clean => {
                    target.sub(LONG).write(JUMP);
                    target.sub(LONG - 1).cast::<u32>().write_unaligned(distance(self.target, ours));
                    AtomicU16::from_ptr(target.cast()).store(BACK, SeqCst);
                }
                Kind::Taken => {
                    let place = target.add(1).cast::<u32>();
                    let value = distance(self.target + LONG, ours);
                    if place.is_aligned() {
                        AtomicU32::from_ptr(place).store(value, SeqCst);
                    } else {
                        place.write_unaligned(value);
                    }
                }
            }
            VirtualProtect(begin, LONG * 2, before, &mut before)?;
            FlushInstructionCache(GetCurrentProcess(), Some(begin), LONG * 2)
        }
    }
}

/// O número que um salto longo que termina em `from` leva para chegar a `to`.
fn distance(from: usize, to: *const u8) -> u32 {
    (to as usize).wrapping_sub(from) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, VirtualAlloc};

    type Call = extern "system" fn() -> u32;

    extern "system" fn hundred() -> u32 {
        100
    }

    /// Uma função que devolve `value`, com o começo dado.
    fn function(start: &[u8], value: u8) -> *mut u8 {
        let code = [&[0xcc; 16], start, &[0xb8, value, 0, 0, 0, 0xc3]].concat();
        unsafe {
            let place = VirtualAlloc(None, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE).cast::<u8>();
            place.copy_from_nonoverlapping(code.as_ptr(), code.len());
            place.add(16)
        }
    }

    fn call(address: usize) -> u32 {
        let function = unsafe { std::mem::transmute::<usize, Call>(address) };
        function()
    }

    #[test]
    fn desvia_e_ainda_chega_na_original() {
        let target = function(&NOTHING, 7);
        let detour = unsafe { Detour::prepare(target) }.unwrap();
        unsafe { detour.place(hundred as *const u8) }.unwrap();
        assert_eq!((call(target as usize), call(detour.original())), (100, 7));
    }

    #[test]
    fn entra_antes_de_quem_ja_tinha_desviado() {
        let other = function(&NOTHING, 42);
        let target = function(&[], 0);
        unsafe {
            target.write(JUMP);
            target.add(1).cast::<u32>().write_unaligned(distance(target as usize + LONG, other));
            let detour = Detour::prepare(target).unwrap();
            detour.place(hundred as *const u8).unwrap();
            assert_eq!((call(target as usize), call(detour.original())), (100, 42));
        }
    }

    #[test]
    fn nao_mexe_no_que_nao_conhece() {
        assert!(unsafe { Detour::prepare(function(&[0x55], 7)) }.is_none());
    }
}
