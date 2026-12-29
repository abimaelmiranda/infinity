//! Energia pelo Win32 e pelo `shutdown` do Windows.
use super::{process::hide_window, system_tool};
use crate::{system::power::Power, t};
use anyhow::{Result, bail};
use std::process::Command;
use windows_sys::Win32::System::Power::{IsPwrHibernateAllowed, IsPwrSuspendAllowed, SetSuspendState};

/// Nem todo firmware deixa suspender, e a hibernação pode estar desligada.
pub fn rest() -> Option<Power> {
    match unsafe { (IsPwrSuspendAllowed(), IsPwrHibernateAllowed()) } {
        (true, _) => Some(Power::Suspend),
        (_, true) => Some(Power::Hibernate),
        _ => None,
    }
}

/// Sem `/f`, que fecharia os programas à força.
pub fn apply(power: Power) -> Result<()> {
    match power {
        Power::Suspend => sleep(false),
        Power::Hibernate => sleep(true),
        Power::Restart => shutdown(&["/r", "/t", "0"]),
        // `/hybrid` é o desligar normal do Windows, com inicialização rápida.
        Power::ShutDown => shutdown(&["/s", "/hybrid", "/t", "0"]),
    }
}

fn sleep(hibernate: bool) -> Result<()> {
    if !unsafe { SetSuspendState(hibernate, false, false) } {
        bail!(t!("o Windows não conseguiu suspender o PC: {problem}", problem = std::io::Error::last_os_error()));
    }
    Ok(())
}

fn shutdown(args: &[&str]) -> Result<()> {
    if !hide_window(Command::new(system_tool("shutdown.exe")?).args(args)).status()?.success() {
        bail!(t!("o Windows recusou o pedido"));
    }
    Ok(())
}
