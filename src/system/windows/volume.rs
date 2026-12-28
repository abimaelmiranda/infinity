//! Volume pelo Core Audio.
use anyhow::Result;
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

/// Saída de som em uso, que pode mudar quando se liga um fone.
fn output() -> Result<IAudioEndpointVolume> {
    unsafe {
        // Na thread da interface o COM já está aberto; o erro de abrir de novo não importa.
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        Ok(devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?)
    }
}

pub fn get() -> Option<u8> {
    let level = unsafe { output().ok()?.GetMasterVolumeLevelScalar().ok()? };
    Some((level * 100.).round() as u8)
}

pub fn set(level: u8) -> Result<()> {
    unsafe { output()?.SetMasterVolumeLevelScalar(f32::from(level) / 100., std::ptr::null())? };
    Ok(())
}
