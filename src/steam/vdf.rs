//! Leitor do formato de texto da Valve (`.vdf`, `.acf`).

#[derive(Clone, Debug, PartialEq)]
pub enum Vdf {
    Text(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(entries) => {
                entries.iter().find(|(name, _)| name.eq_ignore_ascii_case(key)).map(|(_, value)| value)
            }
            Vdf::Text(_) => None,
        }
    }

    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |node, key| node.get(key))
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Vdf::Text(text) => Some(text),
            Vdf::Map(_) => None,
        }
    }

    pub fn number(&self, key: &str) -> u64 {
        self.text(key).and_then(|text| text.parse().ok()).unwrap_or(0)
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(entries) => entries,
            Vdf::Text(_) => &[],
        }
    }
}

enum Token {
    Text(String),
    Open,
    Close,
}

/// Devolve `None` se o arquivo estiver truncado ou malformado.
pub fn parse(text: &str) -> Option<Vdf> {
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut stack: Vec<(String, Vec<(String, Vdf)>)> = vec![(String::new(), Vec::new())];
    let mut key: Option<String> = None;
    while let Some(token) = next(&mut chars)? {
        match token {
            Token::Text(text) => match key.take() {
                None => key = Some(text),
                Some(name) => stack.last_mut()?.1.push((name, Vdf::Text(text))),
            },
            Token::Open => stack.push((key.take()?, Vec::new())),
            Token::Close => {
                if key.is_some() || stack.len() < 2 {
                    return None;
                }
                let (name, entries) = stack.pop()?;
                stack.last_mut()?.1.push((name, Vdf::Map(entries)));
            }
        }
    }
    (stack.len() == 1 && key.is_none()).then(|| Vdf::Map(stack.pop().expect("há um nível").1))
}

/// `None` é erro; `Some(None)` é fim do arquivo.
fn next(chars: &mut std::iter::Peekable<std::str::Chars>) -> Option<Option<Token>> {
    loop {
        let Some(c) = chars.next() else { return Some(None) };
        match c {
            c if c.is_whitespace() => {}
            '{' => return Some(Some(Token::Open)),
            '}' => return Some(Some(Token::Close)),
            '/' if chars.peek() == Some(&'/') => {
                chars.by_ref().find(|c| *c == '\n');
            }
            '"' => {
                let mut text = String::new();
                loop {
                    match chars.next()? {
                        '"' => return Some(Some(Token::Text(text))),
                        '\\' => text.push(match chars.next()? {
                            'n' => '\n',
                            't' => '\t',
                            other => other,
                        }),
                        other => text.push(other),
                    }
                }
            }
            other => {
                let mut text = String::from(other);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !"{}\"".contains(*c)) {
                    text.push(c);
                }
                return Some(Some(Token::Text(text)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_aninhado_com_escape() {
        let vdf = parse("\"a\" { \"Path\" \"D:\\\\Jogos \\\"x\\\"\" // nota\n \"b\" { \"n\" \"42\" } }").unwrap();
        let a = vdf.get("A").unwrap();
        assert_eq!(a.text("path"), Some("D:\\Jogos \"x\""));
        assert_eq!(a.get("b").unwrap().number("n"), 42);
    }

    #[test]
    fn recusa_truncado() {
        assert!(parse("\"a\" { \"b\" \"c\"").is_none());
        assert!(parse("\"a\" { \"b").is_none());
        assert!(parse("}").is_none());
    }
}
