//! Uso do processador e da memória.
use crate::system::sensors::Memory;
use std::mem;
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

/// Tempo ocioso e total desde que o PC ligou, na mesma unidade.
pub fn cpu_times() -> Option<(u64, u64)> {
    let time = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let (mut idle, mut kernel, mut user): (FILETIME, FILETIME, FILETIME) = unsafe { mem::zeroed() };
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    // O tempo do kernel já inclui o ocioso.
    Some((time(idle), time(kernel) + time(user)))
}

pub fn memory() -> Option<Memory> {
    let mut status: MEMORYSTATUSEX = unsafe { mem::zeroed() };
    status.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    ok.then(|| Memory { used: status.ullTotalPhys - status.ullAvailPhys, total: status.ullTotalPhys })
}
