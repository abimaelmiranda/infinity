//! Letras de disco e arquivos escondidos.
use super::wide;
use crate::{system::disks::Disk, t};
use std::{
    fs::Metadata,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};

const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
/// O `DRIVE_FIXED` do Windows.
const FIXED: u32 = 3;

pub fn list() -> Vec<Disk> {
    let disk = |letter| {
        let root = PathBuf::from(format!(r"{letter}:\"));
        Some(Disk { name: t!("Disco {letter}:", letter), free: free_space(&root)?, fixed: is_fixed(&root), root })
    };
    ('A'..='Z').filter_map(disk).collect()
}

fn is_fixed(root: &Path) -> bool {
    unsafe { GetDriveTypeW(wide(root).as_ptr()) == FIXED }
}

pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = wide(folder);
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(folder.as_ptr(), &mut free, ptr::null_mut(), ptr::null_mut()) };
    (ok != 0).then_some(free)
}

pub fn is_hidden(_path: &Path, data: &Metadata) -> bool {
    data.file_attributes() & HIDDEN_OR_SYSTEM != 0
}
