//! Energia pelo systemd, que pergunta ao resto do sistema antes de desligar.
use super::answer;
use crate::{system::power::Power, t};
use anyhow::{Context, Result};

pub fn rest() -> Option<Power> {
    let can = |question: &str| {
        let object = ["org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager"];
        let args = [&["call"], &object[..], &[question]].concat();
        // A resposta é `s "yes"`.
        answer("busctl", &args).is_ok_and(|answer| answer.contains("\"yes\""))
    };
    match () {
        () if can("CanSuspend") => Some(Power::Suspend),
        () if can("CanHibernate") => Some(Power::Hibernate),
        () => None,
    }
}

pub fn apply(power: Power) -> Result<()> {
    let action = match power {
        Power::Suspend => "suspend",
        Power::Hibernate => "hibernate",
        Power::Restart => "reboot",
        Power::ShutDown => "poweroff",
    };
    answer("systemctl", &[action]).context(t!("o Linux recusou o pedido")).map(drop)
}
