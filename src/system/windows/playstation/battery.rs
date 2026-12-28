//! A carga dos controles da Sony por Bluetooth. No modo em que só escuta, a SDL não a informa, mas ela vem no relatório
//! completo, que o controle passa a enviar quando um jogo ou a Steam o pede. As posições são as do driver do Linux.
use sdl3_sys::everything::*;
use std::time::Duration;

pub const RECHECK: Duration = Duration::from_secs(30);

const SONY: u16 = 0x054c;
/// O controle envia centenas de relatórios por segundo; mais que isto é porque dormiu.
const WAIT_MS: i32 = 20;

/// De 0 a 10, do primeiro que informar.
pub fn read() -> Option<u8> {
    let list = unsafe { SDL_hid_enumerate(SONY, 0) };
    let mut next = list;
    let mut found = None;
    while let Some(device) = unsafe { next.as_ref() } {
        if found.is_none() && device.bus_type == SDL_HID_API_BUS_BLUETOOTH {
            found = report(device).and_then(|report| level(&report));
        }
        next = device.next;
    }
    unsafe { SDL_hid_free_enumeration(list) };
    found
}

fn report(device: &SDL_hid_device_info) -> Option<Vec<u8>> {
    let handle = unsafe { SDL_hid_open_path(device.path) };
    if handle.is_null() {
        return None;
    }
    // O maior relatório é o do DualShock 4.
    let mut report = vec![0; 547];
    let count = unsafe { SDL_hid_read_timeout(handle, report.as_mut_ptr(), report.len(), WAIT_MS) };
    unsafe { SDL_hid_close(handle) };
    report.truncate(usize::try_from(count).ok()?);
    Some(report)
}

/// O primeiro byte diz o formato: 0x31 é do DualSense, 0x11 do DualShock 4.
fn level(report: &[u8]) -> Option<u8> {
    let (position, has_state) = match *report.first()? {
        0x31 => (54, true),
        0x11 => (32, false),
        _ => return None,
    };
    let status = *report.get(position)?;
    let level = (status & 0xf).min(10);
    match status >> 4 {
        // No DualSense, a metade de cima diz se carrega ou se está cheia; o resto são erros.
        2 if has_state => Some(10),
        2.. if has_state => None,
        _ => Some(level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(id: u8, position: usize, status: u8) -> Option<u8> {
        let mut report = vec![0; 78];
        (report[0], report[position]) = (id, status);
        level(&report)
    }

    #[test]
    fn le_a_carga_de_cada_formato() {
        assert_eq!(read(0x31, 54, 0x05), Some(5));
        assert_eq!(read(0x31, 54, 0x13), Some(3), "carregando");
        assert_eq!(read(0x31, 54, 0x20), Some(10));
        assert_eq!(read(0x31, 54, 0xf0), None, "erro de carga");
        assert_eq!(read(0x11, 32, 0x07), Some(7));
        assert_eq!(read(0x11, 32, 0x1b), Some(10));
        assert_eq!(read(0x01, 54, 0x05), None, "o formato curto não diz");
        assert_eq!(level(&[0x31, 0]), None);
        assert_eq!(level(&[]), None);
    }
}
