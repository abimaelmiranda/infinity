//! Não há permissão a pedir, só o que falta fazer em `fps`.
use crate::t;
use anyhow::{Result, bail};

pub fn has_performance_access() -> bool {
    false
}

pub fn request_performance_access() -> Result<()> {
    bail!(t!("ainda não sei medir FPS no Linux"))
}
