//! Números e textos do jeito que aparecem na tela.
use infinity::{
    language::{Language, fill, translate},
    later, t,
};
use std::time::Duration;

/// Como "38,4 GB".
pub fn bytes(amount: u64) -> String {
    let gigabytes = amount as f64 / (1u64 << 30) as f64;
    let (value, unit) = match gigabytes {
        gb if gb >= 1024. => (gb / 1024., "TB"),
        gb if gb >= 1. => (gb, "GB"),
        gb if gb * 1024. >= 1. => (gb * 1024., "MB"),
        gb => ((gb * 1024. * 1024.).ceil(), "KB"),
    };
    let text = if value >= 100. || matches!(unit, "MB" | "KB") { format!("{value:.0}") } else { format!("{value:.1}") };
    format!("{} {unit}", Language::active().decimal(&text))
}

/// Corta em uma palavra inteira.
pub fn shorten(text: &str, limit: usize) -> String {
    let mut short = String::new();
    for word in text.split_whitespace() {
        if short.chars().count() + word.chars().count() > limit {
            return format!("{}…", short.trim_end().trim_end_matches([',', '.', ';', ':']));
        }
        short.push_str(word);
        short.push(' ');
    }
    short.trim_end().into()
}

/// Tira o meio de um texto longo, como "D:\Jogos…\Hades".
pub fn middle(text: &str, limit: usize) -> String {
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= limit {
        return text.into();
    }
    let start = limit / 3;
    let end = letters.len() - (limit - start - 1);
    letters[..start].iter().chain(&['…']).chain(&letters[end..]).collect()
}

/// Tempo restante arredondado, como "12 min".
pub fn about(left: Duration) -> String {
    match left.as_secs().div_ceil(60) {
        0 | 1 => "1 min".into(),
        minutes @ 2..60 => format!("{minutes} min"),
        minutes => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

/// Tempo de jogo sozinho, como "38 h".
pub fn played(seconds: u64) -> String {
    match seconds / 60 {
        0 if seconds == 0 => t!("nenhum").into(),
        0 => t!("menos de 1 min").into(),
        minutes @ 1..60 => format!("{minutes} min"),
        minutes => format!("{} h", minutes / 60),
    }
}

/// Há quanto tempo algo aconteceu, como "há 3 dias".
pub fn ago(seconds: u64) -> String {
    const DAY: u64 = 24 * 60 * 60;
    let plural = |count: u64, one: &'static str, many: &'static str| {
        fill(translate(if count == 1 { one } else { many }), &[("count", &count)])
    };
    match seconds / DAY {
        0 if seconds < 60 * 60 => t!("há menos de 1 hora").into(),
        0 => plural(seconds / 3600, later!("há {count} hora"), later!("há {count} horas")),
        days @ 1..30 => plural(days, later!("há {count} dia"), later!("há {count} dias")),
        days @ 30..365 => plural(days / 30, later!("há {count} mês"), later!("há {count} meses")),
        days => plural(days / 365, later!("há {count} ano"), later!("há {count} anos")),
    }
}

pub fn duration(seconds: u64) -> String {
    match seconds / 60 {
        0 if seconds == 0 => t!("nunca jogado").into(),
        0 => t!("menos de 1 min jogado").into(),
        minutes @ 1..60 => t!("{minutes} min jogados", minutes),
        minutes => t!("{hours} h jogadas", hours = minutes / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::{ago, bytes, middle};

    #[test]
    fn encurta_pelo_meio() {
        assert_eq!(middle("D:\\Jogos", 9), "D:\\Jogos");
        assert_eq!(middle("0123456789", 7), "01…6789");
    }

    #[test]
    fn diz_ha_quanto_tempo() {
        assert_eq!(ago(59), "há menos de 1 hora");
        assert_eq!(ago(3 * 3600), "há 3 horas");
        assert_eq!(ago(86_400), "há 1 dia");
        assert_eq!(ago(65 * 86_400), "há 2 meses");
        assert_eq!(ago(400 * 86_400), "há 1 ano");
    }

    #[test]
    fn escreve_tamanhos() {
        assert_eq!(bytes(100), "1 KB");
        assert_eq!(bytes(700 << 20), "700 MB");
        assert_eq!(bytes(3 << 29), "1,5 GB");
        assert_eq!(bytes(150 << 30), "150 GB");
        assert_eq!(bytes(3 << 39), "1,5 TB");
    }
}
