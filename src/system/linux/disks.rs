//! Pastas da pessoa e discos montados.
use super::text;
use crate::{system::disks::Disk, t};
use std::{
    ffi::CString,
    fs::{self, Metadata},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

pub fn list() -> Vec<Disk> {
    let home = dirs::home_dir().map(|root| (t!("Pasta pessoal").to_string(), root));
    let info = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let mounted = text::mounts(&info).into_iter().map(PathBuf::from).map(|root| {
        let name = root.file_name().unwrap_or(root.as_os_str()).to_string_lossy().into_owned();
        (t!("Disco {name}", name), root)
    });
    let disk = |(name, root): (String, PathBuf)| Some(Disk { free: free_space(&root)?, name, root, fixed: true });
    home.into_iter().chain(mounted).filter_map(disk).collect()
}

pub fn free_space(folder: &Path) -> Option<u64> {
    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut disk: libc::statvfs = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::statvfs(folder.as_ptr(), &mut disk) } == 0;
    ok.then(|| disk.f_bavail * disk.f_frsize)
}

pub fn is_hidden(path: &Path, _data: &Metadata) -> bool {
    path.file_name().is_some_and(|name| name.as_bytes().starts_with(b"."))
}
