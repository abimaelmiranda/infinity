//! Sem módulo próprio: o MangoHud já faz isto no Linux, e é por ele que virá.
use crate::{
    system::overlay::{Line, Status},
    t,
};
use anyhow::{Result, bail};

pub fn is_available() -> bool {
    false
}

pub struct Overlay;

impl Overlay {
    pub fn enter(_pid: u32) -> Result<Self> {
        bail!(t!("o contador dentro do jogo ainda não existe no Linux"));
    }

    pub fn status(&mut self) -> Status {
        Status::Failed
    }

    pub fn frames(&mut self) -> Vec<i64> {
        Vec::new()
    }

    pub fn show(&self, _lines: &[Line], _width: f32, _right: bool, _bottom: bool) {}

    pub fn hide(&self) {}
}
