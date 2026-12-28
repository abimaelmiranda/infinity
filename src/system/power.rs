//! Suspender, hibernar, reiniciar e desligar o PC.
use super::os;
use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Suspend,
    Hibernate,
    Restart,
    ShutDown,
}

impl Power {
    /// O descanso que este PC permite: `Suspend`, `Hibernate` ou nenhum.
    pub fn rest() -> Option<Self> {
        os::power::rest()
    }

    /// Suspender e hibernar só voltam depois que o PC acorda: chame fora da thread da interface.
    /// Reiniciar e desligar não forçam nada: um programa com algo por salvar ainda pode avisar.
    pub fn apply(self) -> Result<()> {
        os::power::apply(self)
    }
}
