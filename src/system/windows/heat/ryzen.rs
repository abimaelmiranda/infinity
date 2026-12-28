//! O sensor dos processadores Ryzen. As contas são as do `k10temp`, o driver do Linux.
use std::arch::x86_64::__cpuid;

/// Endereço do sensor na rede interna do processador.
pub const SENSOR: u64 = 0x0005_9800;

/// Da primeira geração (17h) à atual (1Ah).
const FAMILIES: std::ops::RangeInclusive<u32> = 0x17..=0x1a;

/// Modelos antigos que informam uma temperatura maior que a real, para a ventoinha girar mais.
const OFFSETS: [(&str, f32); 6] = [
    ("Ryzen 5 1600X", 20.),
    ("Ryzen 7 1700X", 20.),
    ("Ryzen 7 1800X", 20.),
    ("Ryzen 7 2700X", 10.),
    ("Ryzen Threadripper 19", 27.),
    ("Ryzen Threadripper 29", 27.),
];

pub fn is_supported() -> bool {
    let vendor = __cpuid(0);
    let name = [vendor.ebx, vendor.edx, vendor.ecx].map(u32::to_le_bytes).concat();
    let version = __cpuid(1).eax;
    let family = ((version >> 8) & 0xf) + ((version >> 20) & 0xff);
    name == b"AuthenticAMD" && FAMILIES.contains(&family)
}

pub fn offset() -> f32 {
    let text: Vec<u8> = (0x8000_0002..=0x8000_0004)
        .map(__cpuid)
        .flat_map(|part| [part.eax, part.ebx, part.ecx, part.edx])
        .flat_map(u32::to_le_bytes)
        .collect();
    offset_of(&String::from_utf8_lossy(&text))
}

fn offset_of(model: &str) -> f32 {
    OFFSETS.iter().find(|(name, _)| model.contains(name)).map_or(0., |(_, degrees)| *degrees)
}

/// Do valor do registro para graus. `None` se não parece uma temperatura.
pub fn celsius(register: u32, offset: f32) -> Option<u8> {
    const WIDE_RANGE: u32 = 1 << 19;
    const TJ_SELECT: u32 = 0b11 << 16;
    let degrees = (register >> 21) as f32 / 8.;
    // Nestes modos a escala começa em -49.
    let shifted = register & WIDE_RANGE != 0 || register & TJ_SELECT == TJ_SELECT;
    let degrees = degrees - if shifted { 49. } else { 0. } - offset;
    (1. ..=125.).contains(&degrees).then(|| degrees.round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converte_o_registro() {
        let raw = |degrees: u32| (degrees * 8) << 21;
        assert_eq!(celsius(raw(45), 0.), Some(45));
        assert_eq!(celsius(raw(94) | 1 << 19, 0.), Some(45));
        assert_eq!(celsius(raw(94) | 0b11 << 16, 0.), Some(45));
        assert_eq!(celsius(raw(94) | 0b01 << 16, 0.), Some(94), "só os dois bits juntos mudam a escala");
        assert_eq!(celsius(raw(65), 20.), Some(45));
        assert_eq!(celsius(0, 0.), None);
        assert_eq!(celsius(u32::MAX, 0.), None);
    }

    #[test]
    fn so_alguns_modelos_antigos_tem_ajuste() {
        assert_eq!(offset_of("AMD Ryzen 7 2700X Eight-Core Processor"), 10.);
        assert_eq!(offset_of("AMD Ryzen 7 5700X 8-Core Processor"), 0.);
    }
}
