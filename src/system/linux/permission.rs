//! Não há permissão a pedir, só o que falta fazer em `fps`.
use crate::t;
use anyhow::{Result, bail};

pub fn has_performance_access() -> bool {
    false
}

pub fn request_performance_access() -> Result<()> {
    bail!(t!("a medição de FPS ainda não está disponível no Linux"))
}
