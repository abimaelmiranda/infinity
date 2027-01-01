//! Processos pelo Win32.
use crate::{system::process::Process, t};
use anyhow::{Result, bail};
use std::{
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        },
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
            TerminateJobObject,
        },
        Threading::{
            CREATE_NO_WINDOW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SUSPEND_RESUME,
            PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
        },
    },
};

/// O Windows encerra o grupo quando o último handle dele fecha.
pub struct Job(HANDLE);

// O handle pode ser usado de qualquer thread.
unsafe impl Send for Job {}

impl Job {
    pub fn new() -> Result<Self> {
        unsafe {
            let job = CreateJobObjectW(ptr::null(), ptr::null());
            if job.is_null() {
                bail!(t!(
                    "o Windows não criou o grupo de processos: {problem}",
                    problem = std::io::Error::last_os_error()
                ));
            }
            let job = Self(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of_val(&limits) as u32;
            if SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) == 0
            {
                bail!(t!(
                    "o Windows não configurou o grupo de processos: {problem}",
                    problem = std::io::Error::last_os_error()
                ));
            }
            Ok(job)
        }
    }

    pub fn spawn(&self, command: &mut Command) -> Result<Child> {
        let mut child = hide_window(command).spawn()?;
        if unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) } == 0 {
            let error = std::io::Error::last_os_error();
            // Solto, ele continuaria depois do app.
            _ = child.kill();
            bail!(t!("o Windows não agrupou o processo: {error}", error));
        }
        Ok(child)
    }

    pub fn kill(&self) {
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn list() -> Vec<Process> {
    let mut list = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return list;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            list.push(Process { pid: entry.th32ProcessID, parent: entry.th32ParentProcessID });
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    list
}

pub fn path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let process: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buffer = vec![0u16; 32768];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
    }
}

/// O Windows não diferencia maiúsculas em caminhos e informa o lugar de verdade de um programa, mesmo aberto por uma
/// pasta ligada a outra.
pub fn comparable(path: &Path) -> PathBuf {
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = real.to_string_lossy().to_lowercase();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// O lugar de verdade de uma pasta, no formato que todo programa entende. `None` quando ele não existe nesse formato,
/// como em um disco de rede.
pub fn real(dir: &Path) -> Option<PathBuf> {
    let real = dir.canonicalize().ok()?.to_string_lossy().strip_prefix(r"\\?\")?.to_string();
    (real.as_bytes().get(1) == Some(&b':')).then(|| real.into())
}

/// O Windows só abre um `.ps1` pelo PowerShell e, de fábrica, recusa os que vêm da internet.
pub fn program_or_script(path: &Path) -> Command {
    if path.extension().is_none_or(|extension| extension != "ps1") {
        return Command::new(path);
    }
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(path);
    command
}

pub fn hide_window(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

fn open(pid: u32, access: u32) -> Result<HANDLE> {
    let process = unsafe { OpenProcess(access, 0, pid) };
    if process.is_null() {
        bail!(t!("o Windows não permitiu controlar o jogo: {problem}", problem = std::io::Error::last_os_error()));
    }
    Ok(process)
}

pub fn kill(pid: u32) -> Result<()> {
    let process = open(pid, PROCESS_TERMINATE)?;
    let ok = unsafe { TerminateProcess(process, 1) };
    let error = std::io::Error::last_os_error();
    unsafe { CloseHandle(process) };
    if ok == 0 {
        bail!(t!("o Windows não encerrou o jogo: {error}", error));
    }
    Ok(())
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSuspendProcess(process: HANDLE) -> i32;
    fn NtResumeProcess(process: HANDLE) -> i32;
}

pub struct Suspended(HANDLE);

impl Suspended {
    pub fn new(pid: u32) -> Result<Self> {
        let process = Self(open(pid, PROCESS_SUSPEND_RESUME)?);
        if unsafe { NtSuspendProcess(process.0) } < 0 {
            bail!(t!("o Windows não pausou o jogo"));
        }
        Ok(process)
    }

    pub fn resume(&self) {
        unsafe { NtResumeProcess(self.0) };
    }
}

impl Drop for Suspended {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
