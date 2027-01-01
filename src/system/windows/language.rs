use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;

/// `LOCALE_NAME_MAX_LENGTH`.
const SIZE: usize = 85;

pub fn region_code() -> String {
    code()
}

pub fn code() -> String {
    let mut name = [0; SIZE];
    // O tamanho devolvido conta o zero do fim; zero é falha.
    let size = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), SIZE as i32) };
    String::from_utf16_lossy(&name[..usize::try_from(size).unwrap_or(0).saturating_sub(1)])
}
