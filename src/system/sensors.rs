//! Uso e temperatura do PC, sem precisar de administrador.
//! A temperatura do processador fica em `heat`, porque no Windows exige um driver.
use super::{nvidia::Nvidia, os};

/// Usado e total, em bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

impl Memory {
    pub fn fraction(self) -> f32 {
        if self.total == 0 { 0. } else { self.used as f32 / self.total as f32 }
    }
}

/// O que a placa informa; cada modelo deixa algo de fora.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gpu {
    /// Graus Celsius.
    pub temperature: Option<u32>,
    /// De 0 a 100.
    pub usage: Option<u32>,
    pub memory: Option<Memory>,
    pub watts: Option<u32>,
    /// De 0 a 100.
    pub fan: Option<u32>,
}

pub struct Sensors {
    nvidia: Option<Nvidia>,
    cpu: Cpu,
}

impl Sensors {
    pub fn open() -> Self {
        Self { nvidia: Nvidia::open(), cpu: Cpu::default() }
    }

    pub fn gpu(&self) -> Option<Gpu> {
        self.nvidia.as_ref().map(Nvidia::read)
    }

    /// Uso desde a leitura anterior, de 0 a 100. A primeira não tem com o que comparar.
    pub fn cpu(&mut self) -> Option<u32> {
        let (idle, total) = os::sensors::cpu_times()?;
        self.cpu.usage(idle, total)
    }
}

pub fn memory() -> Option<Memory> {
    os::sensors::memory()
}

#[derive(Default)]
struct Cpu {
    before: Option<(u64, u64)>,
}

impl Cpu {
    fn usage(&mut self, idle: u64, total: u64) -> Option<u32> {
        let (old_idle, old_total) = self.before.replace((idle, total))?;
        let passed = total.checked_sub(old_total).filter(|passed| *passed > 0)?;
        let rested = idle.saturating_sub(old_idle).min(passed);
        Some(((passed - rested) * 100 / passed) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uso_do_processador_compara_duas_leituras() {
        let mut cpu = Cpu::default();
        assert_eq!(cpu.usage(100, 1000), None);
        assert_eq!(cpu.usage(175, 1100), Some(25));
        assert_eq!(cpu.usage(175, 1100), None, "sem tempo passado não há uso");
        assert_eq!(cpu.usage(175, 1200), Some(100));
    }

    #[test]
    fn le_este_pc() {
        let memory = memory().unwrap();
        assert!(memory.used > 0 && memory.used < memory.total);
        let sensors = Sensors::open();
        if let Some(gpu) = sensors.gpu() {
            assert!(gpu.temperature.is_none_or(|t| (10..120).contains(&t)), "{gpu:?}");
            assert!(gpu.memory.is_none_or(|memory| memory.used <= memory.total), "{gpu:?}");
        }
    }
}
