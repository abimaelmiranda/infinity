//! Os valores no meio de um texto traduzido, em que a ordem deles pode mudar.
use std::fmt::{Display, Write};

/// Troca cada `{nome}` pelo valor. Só o texto é lido: um valor com chaves entra como está.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let Some(size) = rest[start..].find('}') else { break };
        let name = &rest[start + 1..start + size];
        out.push_str(&rest[..start]);
        match values.iter().find(|(known, _)| *known == name) {
            Some((_, value)) => write!(out, "{value}").expect("escrever em um texto não falha"),
            None => out.push_str(&rest[start..=start + size]),
        }
        rest = &rest[start + size + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valor_com_chaves_entra_como_esta() {
        assert_eq!(fill("{b} e {a}", &[("a", &"{b}"), ("b", &7)]), "7 e {b}");
        assert_eq!(fill("{x} fica {", &[]), "{x} fica {");
    }
}
