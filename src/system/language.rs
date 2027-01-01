//! O idioma do sistema.
use super::os;

/// Como `pt-BR`; vazio quando o sistema não diz.
pub fn code() -> String {
    os::language::code()
}

/// Região de preços do sistema, independente do idioma escolhido no Infinity.
pub fn country() -> String {
    country_from_locale(&os::language::region_code())
}

fn country_from_locale(locale: &str) -> String {
    locale
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .split(['-', '_'])
        .skip(1)
        .find(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .map_or_else(|| "US".into(), str::to_ascii_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconhece_regiao_independente_do_idioma() {
        assert_eq!(country_from_locale("pt_BR.UTF-8"), "BR");
        assert_eq!(country_from_locale("en-GB"), "GB");
        assert_eq!(country_from_locale("zh-Hant-TW"), "TW");
        assert_eq!(country_from_locale("C"), "US");
    }
}
