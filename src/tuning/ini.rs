//! Lê e troca um valor em um arquivo INI sem mexer no resto: comentários, ordem e o que não conhecemos ficam.
//! `mark` é o que separa a chave do valor; a seção vazia é o que vem antes da primeira.

/// O nome, se a linha abre uma seção.
fn section(line: &str) -> Option<&str> {
    line.trim_start_matches('\u{feff}').trim().strip_prefix('[')?.strip_suffix(']')
}

fn entry<'a>(line: &'a str, mark: &str) -> Option<(&'a str, &'a str)> {
    // Só o espaço separa; nos outros, ele é enfeite.
    let (key, value) = line.split_once(if mark == " " { " " } else { mark.trim() })?;
    let key = key.trim();
    (!key.starts_with([';', '#'])).then_some((key, value.trim()))
}

/// Posição e valor da primeira linha com essa chave.
fn find<'a>(text: &'a str, wanted: &str, key: &str, mark: &str) -> Option<(usize, &'a str)> {
    let mut inside = wanted.is_empty();
    for (index, line) in text.lines().enumerate() {
        if let Some(name) = section(line) {
            inside = name.eq_ignore_ascii_case(wanted);
        } else if inside
            && let Some((name, value)) = entry(line, mark)
            && name.eq_ignore_ascii_case(key)
        {
            return Some((index, value));
        }
    }
    None
}

pub fn get<'a>(text: &'a str, section: &str, key: &str, mark: &str) -> Option<&'a str> {
    find(text, section, key, mark).map(|(_, value)| value)
}

pub fn set(text: &str, wanted: &str, key: &str, mark: &str, value: &str) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(Into::into).collect();
    let line = format!("{key}{mark}{value}");
    if let Some((index, _)) = find(text, wanted, key, mark) {
        lines[index] = line;
    } else if wanted.is_empty() {
        let end = lines.iter().position(|line| section(line).is_some()).unwrap_or(lines.len());
        lines.insert(end, line);
    } else if let Some(start) =
        lines.iter().position(|line| section(line).is_some_and(|s| s.eq_ignore_ascii_case(wanted)))
    {
        // Depois da última linha preenchida da seção.
        let size =
            lines[start + 1..].iter().position(|line| section(line).is_some()).unwrap_or(lines.len() - start - 1);
        let filled = lines[start..=start + size].iter().rposition(|line| !line.trim().is_empty()).unwrap_or(0);
        lines.insert(start + filled + 1, line);
    } else {
        if lines.last().is_some_and(|line| !line.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.extend([format!("[{wanted}]"), line]);
    }
    lines.join(end) + end
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "\u{feff}[UI]\r\nTheme = x\r\n; Theme = y\r\n\r\n[Pad1]\r\nUp = A\r\nUp = B\r\n\r\n[GS]\r\nfxaa=true\r\n";

    #[test]
    fn le_so_da_secao_pedida() {
        assert_eq!(get(FILE, "UI", "theme", " = "), Some("x"));
        assert_eq!(get(FILE, "GS", "fxaa", " = "), Some("true"));
        assert_eq!(get(FILE, "UI", "fxaa", " = "), None);
        assert_eq!(get(FILE, "", "fxaa", " = "), None);
    }

    #[test]
    fn troca_so_a_linha_pedida() {
        assert_eq!(set(FILE, "GS", "fxaa", " = ", "false"), FILE.replace("fxaa=true", "fxaa = false"));
        assert_eq!(set(FILE, "UI", "Font", " = ", "1"), FILE.replace("; Theme = y\r\n", "; Theme = y\r\nFont = 1\r\n"));
        assert_eq!(set(FILE, "Novo", "a", " = ", "1"), format!("{FILE}\r\n[Novo]\r\na = 1\r\n"));
        assert_eq!(set("", "Novo", "a", " = ", "1"), "[Novo]\na = 1\n");
        assert_eq!(set("[A]\n[B]\nx = 1\n", "A", "y", " = ", "2"), "[A]\ny = 2\n[B]\nx = 1\n");
    }

    #[test]
    fn arquivo_sem_secoes() {
        let text = "# ajustes\nfps=60\nvsync=1\n";
        assert_eq!(get(text, "", "fps", "="), Some("60"));
        assert_eq!(set(text, "", "fps", "=", "120"), text.replace("60", "120"));
        assert_eq!(set(text, "", "aa", "=", "fxaa"), format!("{text}aa=fxaa\n"));
        assert_eq!(set("", "", "aa", "=", "fxaa"), "aa=fxaa\n");
        assert_eq!(set("[A]\nx = 1\n", "", "y", " = ", "2"), "y = 2\n[A]\nx = 1\n");
        assert_eq!(get("fps 60\nlod 100\n", "", "lod", " "), Some("100"));
        assert_eq!(set("fps 60\nlod 100\n", "", "fps", " ", "0"), "fps 0\nlod 100\n");
    }
}
