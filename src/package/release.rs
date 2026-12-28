//! A versão mais nova que um projeto publicou no GitHub.
use super::Package;
use crate::{http, t};
use anyhow::{Result, bail};
use serde_json::Value;

/// O arquivo procurado em uma versão.
pub(crate) struct Wanted<'a> {
    /// Um pedaço do nome.
    pub part: &'a str,
    /// O final do nome.
    pub end: &'a str,
    /// O SHA-256 que conferimos, para as versões antigas, em que o GitHub não informa um.
    pub sha256: Option<&'a str>,
    /// Aceita também as versões de teste.
    pub beta: bool,
}

/// `None` quando nenhum arquivo serve.
pub(crate) fn github(repository: &str, wanted: &Wanted) -> Result<Option<Package>> {
    let page = if wanted.beta { "?per_page=10" } else { "/latest" };
    let url = format!("https://api.github.com/repos/{repository}/releases{page}");
    let reply = http::get(&url, &[], None)?;
    if matches!(reply.status, 403 | 429) {
        bail!(t!("o GitHub atingiu o limite de consultas por hora; tente de novo mais tarde"));
    }
    let body = reply.ok()?;
    Ok(match body.as_array() {
        // Da mais nova para a mais antiga.
        Some(releases) => releases.iter().find_map(|release| choose(release, wanted)),
        None => choose(&body, wanted),
    })
}

fn choose(release: &Value, wanted: &Wanted) -> Option<Package> {
    let asset = release["assets"].as_array()?.iter().find(|asset| {
        let name = asset["name"].as_str().unwrap_or_default();
        name.contains(wanted.part) && name.ends_with(wanted.end) && !name.contains("symbols")
    })?;
    Some(Package {
        // Há projetos com uma etiqueta fixa, como "latest": a data distingue as versões.
        version: format!("{} de {}", release["tag_name"].as_str()?, asset["updated_at"].as_str()?.get(..10)?),
        file: asset["name"].as_str()?.into(),
        url: asset["browser_download_url"].as_str().filter(|url| url.starts_with("https://github.com/"))?.into(),
        // Sem a assinatura não dá para conferir, então não serve.
        sha256: Some(match asset["digest"].as_str() {
            Some(digest) => digest.strip_prefix("sha256:")?.to_lowercase(),
            None => wanted.sha256?.into(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wanted(sha256: Option<&str>) -> Wanted<'_> {
        Wanted { part: "win64_msvc", end: ".7z", sha256, beta: false }
    }

    #[test]
    fn escolhe_o_pacote_certo() {
        let asset = |name: &str| {
            let url = format!("https://github.com/x/{name}");
            json!({ "name": name, "updated_at": "2026-12-26T01:00:00Z", "digest": "sha256:AB", "browser_download_url": url })
        };
        let body = json!({ "tag_name": "v1", "assets": [
            asset("rpcs3_win64_msvc.7z.sha256"), asset("rpcs3_win64_msvc.7z")] });
        let package = choose(&body, &wanted(Some("cd"))).unwrap();
        assert_eq!((package.file.as_str(), package.version.as_str()), ("rpcs3_win64_msvc.7z", "v1 de 2026-12-26"));
        assert_eq!(package.sha256.unwrap(), "ab");
        let mut unsigned = body.clone();
        unsigned["assets"][1]["digest"] = json!(null);
        assert!(choose(&unsigned, &wanted(None)).is_none());
        assert_eq!(choose(&unsigned, &wanted(Some("cd"))).unwrap().sha256.unwrap(), "cd");
    }
}
