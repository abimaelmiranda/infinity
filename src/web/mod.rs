//! Páginas da web dentro do app: os endereços, os dados delas e o controle como mouse.
//!
//! O motor é o do sistema, em `system::browser`, e só existe enquanto há uma página aberta.
mod pointer;

pub use pointer::{Mode, Pointer};

use crate::{http::escape, storage::Storage, t};
use anyhow::{Context, Result};
use std::{fs, thread, time::Duration};

/// Endereços prontos no menu.
pub const SITES: [(&str, &str); 3] = [
    ("Spotify", "https://open.spotify.com/"),
    ("YouTube", "https://www.youtube.com/"),
    ("Twitch", "https://www.twitch.tv/"),
];

/// O que a pessoa escreveu vira um endereço ou, se não parece um, uma busca.
pub fn address(text: &str) -> String {
    let text = text.trim();
    if text.starts_with("https://") || text.starts_with("http://") {
        text.into()
    } else if text.contains('.') && !text.contains(char::is_whitespace) {
        format!("https://{text}")
    } else {
        format!("https://duckduckgo.com/?q={}", escape(text))
    }
}

/// O site de um endereço, para a pessoa saber onde está.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    // O que vem antes do `@` não é o site, mas pode imitar um.
    host.rsplit('@').next().unwrap_or(host)
}

/// Apaga logins, cookies e cache das páginas. Os arquivos demoram um pouco a soltar depois de fechar a página.
pub fn erase_data(storage: &Storage) -> Result<()> {
    let folder = storage.web_dir();
    for _ in 0..20 {
        if !folder.exists() || fs::remove_dir_all(&folder).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    fs::remove_dir_all(&folder).context(t!("os dados das páginas ainda estão em uso"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endereco_ou_busca() {
        assert_eq!(address(" youtube.com "), "https://youtube.com");
        assert_eq!(address("http://x.com/a"), "http://x.com/a");
        assert_eq!(address("zelda walkthrough"), "https://duckduckgo.com/?q=zelda%20walkthrough");
        assert_eq!(address("javascript:alert(1)"), "https://duckduckgo.com/?q=javascript%3Aalert%281%29");
    }

    #[test]
    fn site_do_endereco() {
        assert_eq!(host("https://open.spotify.com/intl-pt?x=1"), "open.spotify.com");
        assert_eq!(host("https://www.epicgames.com@golpe.com/id"), "golpe.com");
    }
}
