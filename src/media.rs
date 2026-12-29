//! Junta as fontes de arte e de informações: a loja do jogo, o SteamGridDB e a IGN.
use crate::{
    http, ign,
    model::{ArtKind, Game, now},
    settings::Settings,
    sgdb, steam,
    storage::{Storage, write_atomic},
    t,
};
use anyhow::{Context, Result};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

const WORKERS: usize = 6;
const PER_SOURCE: usize = 12;
/// Lado das capas quadradas guardadas; as originais têm até 1024 e pesam dez vezes mais.
const SQUARE: u32 = 512;
const MAX_NAMES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub source: &'static str,
    pub name: String,
    pub description: String,
    pub developer: String,
    pub publisher: String,
    pub genres: String,
    pub released: String,
    pub appid: Option<u32>,
}

impl Details {
    /// Sem `replace`, só preenche o que está vazio.
    pub fn apply(&self, game: &mut Game, replace: bool) {
        if !self.description.is_empty() && (replace || game.description.is_empty()) {
            game.original = None;
        }
        let fields = [
            (&mut game.description, &self.description),
            (&mut game.developer, &self.developer),
            (&mut game.publisher, &self.publisher),
            (&mut game.genres, &self.genres),
            (&mut game.released, &self.released),
        ];
        for (old, new) in fields {
            if !new.is_empty() && (replace || old.is_empty()) {
                old.clone_from(new);
            }
        }
        if replace {
            game.custom_details = true;
            game.steam_appid = self.appid.or(game.steam_appid);
        }
        game.details_at = now();
    }
}

/// Informações sem perguntar nada ao usuário. Fora da Steam, só aceita nome idêntico.
pub fn automatic(game: &Game, settings: &Settings) -> Result<Option<Details>> {
    if let Some(appid) = game.appid() {
        return steam::store::details(appid);
    }
    if !settings.ign {
        return Ok(None);
    }
    let wanted = sgdb::normalize(&game.title);
    let entry = ign::search(&game.title)?.into_iter().find(|entry| sgdb::normalize(&entry.name) == wanted);
    entry.map(|entry| ign::details(&entry)).transpose()
}

/// Opções para o usuário escolher. Uma fonte fora do ar não esconde a outra.
pub fn search(game: &Game, settings: &Settings) -> (Vec<Details>, Option<String>) {
    let from_steam = || -> Result<Vec<Details>> {
        let mut ids: Vec<u32> = game.appid().into_iter().collect();
        if game.appid().is_none() {
            ids.extend(steam::store::search(&game.title)?.iter().map(|found| found.appid).take(MAX_NAMES));
        }
        let found: Result<Vec<_>> = ids.into_iter().map(steam::store::details).collect();
        Ok(found?.into_iter().flatten().collect())
    };
    let from_ign = || -> Result<Vec<Details>> {
        if !settings.ign {
            return Ok(Vec::new());
        }
        ign_entries(&game.title)?.iter().take(MAX_NAMES).map(ign::details).collect()
    };
    let results = std::thread::scope(|scope| {
        let (steam, ign) = (scope.spawn(from_steam), scope.spawn(from_ign));
        [("Steam", steam.join()), ("IGN", ign.join())]
    });
    let (mut found, mut problems) = (Vec::new(), Vec::new());
    for (name, result) in results {
        match result.expect("busca de informações") {
            Ok(list) => found.extend(list),
            Err(error) => problems.push(format!("{name}: {error:#}")),
        }
    }
    (found, (!problems.is_empty()).then(|| problems.join(" · ")))
}

/// A IGN põe os mais populares na frente: procurando o VI, o V vem primeiro.
fn ign_entries(title: &str) -> Result<Vec<ign::Entry>> {
    let wanted = sgdb::normalize(title);
    let mut list = ign::search(title)?;
    list.sort_by_key(|entry| sgdb::normalize(&entry.name) != wanted);
    Ok(list)
}

/// Um jogo que alguma fonte conhece, oferecido ao adicionar um executável.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub source: &'static str,
    pub name: String,
    /// Página na Steam. Sem ela, a arte e as informações são achadas pelo nome.
    pub appid: Option<u32>,
}

/// Pergunta a todas as fontes, porque nem todo jogo está na Steam. Só é erro se nenhuma respondeu.
pub fn suggest(storage: &Storage, settings: &Settings, title: &str) -> Result<Vec<Suggestion>> {
    let named = |source, names: Vec<String>| -> Vec<Suggestion> {
        names.into_iter().map(|name| Suggestion { source, name, appid: None }).collect()
    };
    let steam = || -> Result<Vec<Suggestion>> {
        let found = steam::store::search(title)?.into_iter();
        Ok(found.map(|found| Suggestion { source: "Steam", name: found.name, appid: Some(found.appid) }).collect())
    };
    let grid = || -> Result<Vec<Suggestion>> {
        let names = if settings.steamgriddb { sgdb::names(storage, title)? } else { Vec::new() };
        Ok(named("SteamGridDB", names))
    };
    let ign = || -> Result<Vec<Suggestion>> {
        let entries = if settings.ign { ign::search(title)? } else { Vec::new() };
        Ok(named("IGN", entries.into_iter().map(|entry| entry.name).collect()))
    };
    let results = std::thread::scope(|scope| {
        let searches = [scope.spawn(steam), scope.spawn(grid), scope.spawn(ign)];
        searches.map(|search| search.join().expect("busca de nomes"))
    });
    if results.iter().all(Result::is_err) {
        return results.into_iter().next().expect("há três fontes");
    }
    Ok(rank(title, results.into_iter().flatten().flatten().collect()))
}

/// Primeiro quem tem o mesmo nome; um jogo conhecido por várias fontes aparece uma vez, pela primeira delas.
fn rank(title: &str, list: Vec<Suggestion>) -> Vec<Suggestion> {
    let wanted = sgdb::normalize(title);
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<_> = list.into_iter().filter(|found| seen.insert(sgdb::normalize(&found.name))).collect();
    list.sort_by_key(|found| sgdb::normalize(&found.name) != wanted);
    list
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub source: &'static str,
    pub url: String,
    /// Miniatura já baixada.
    pub thumb: PathBuf,
}

/// Procura arte em todas as fontes e entrega cada imagem assim que a miniatura chega.
pub fn artwork(
    storage: &Storage,
    settings: &Settings,
    game: &Game,
    kind: ArtKind,
    found: impl Fn(Image) + Sync,
) -> Option<String> {
    type Links = Vec<(String, String)>;
    let same = |urls: Vec<String>| -> Links { urls.into_iter().map(|url| (url.clone(), url)).collect() };
    let store = || -> Result<Links> {
        let mut urls = game.art.urls(kind).to_vec();
        if let Some(appid) = game.appid().filter(|_| kind != ArtKind::Square) {
            urls.extend(steam::store::artwork(appid, kind)?);
        }
        let mut unique: Vec<String> = Vec::new();
        for url in urls {
            if !unique.contains(&url) {
                unique.push(url);
            }
        }
        Ok(same(unique))
    };
    let grid = || -> Result<Links> {
        if !settings.steamgriddb {
            return Ok(Vec::new());
        }
        let list = sgdb::assets(storage, game.appid(), &game.title, kind, PER_SOURCE)?;
        Ok(list.into_iter().map(|asset| (asset.url, asset.thumb)).collect())
    };
    let ign = || -> Result<Links> {
        // A IGN não tem logos transparentes nem capas quadradas.
        if !settings.ign || matches!(kind, ArtKind::Logo | ArtKind::Square) {
            return Ok(Vec::new());
        }
        let Some(entry) = ign_entries(&game.title)?.into_iter().next() else { return Ok(Vec::new()) };
        Ok(same(if kind == ArtKind::Cover { entry.image.into_iter().collect() } else { ign::gallery(&entry)? }))
    };
    let results = std::thread::scope(|scope| {
        let (store, grid, ign) = (scope.spawn(store), scope.spawn(grid), scope.spawn(ign));
        [(t!("Loja"), store.join()), ("SteamGridDB", grid.join()), ("IGN", ign.join())]
    });
    let (mut jobs, mut problems) = (Vec::new(), Vec::new());
    for (source, result) in results {
        match result.expect("busca de arte") {
            Ok(links) => jobs.extend(links.into_iter().map(|(url, thumb)| (source, url, thumb))),
            Err(error) => problems.push(format!("{source}: {error:#}")),
        }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(jobs.len()) {
            scope.spawn(|| {
                while let Some((source, url, thumb)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Endereços antigos da loja muitas vezes não existem; a imagem só não aparece.
                    if let Ok(thumb) = save(&storage.thumbs_dir(), &name_for(thumb), thumb) {
                        found(Image { source, url: url.clone(), thumb });
                    }
                }
            });
        }
    });
    (!problems.is_empty()).then(|| problems.join(" · "))
}

/// Baixa a imagem inteira para a pasta do jogo.
pub fn keep(storage: &Storage, game: &str, kind: ArtKind, url: &str) -> Result<PathBuf> {
    save_art(&storage.art_dir(game), &version(kind), kind, url)
}

/// Copia para a pasta do jogo uma imagem deste PC.
pub fn keep_file(storage: &Storage, game: &str, kind: ArtKind, source: &Path) -> Result<PathBuf> {
    let data = std::fs::read(source).context(t!("não foi possível ler o arquivo"))?;
    store(&storage.art_dir(game), &version(kind), &data)
}

/// Nome novo a cada troca, porque as imagens ficam em cache pelo caminho.
fn version(kind: ArtKind) -> String {
    format!("{}-{}", kind.name(), now())
}

fn name_for(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Como `save`, mas a capa quadrada fica no tamanho em que é usada.
pub fn save_art(dir: &Path, name: &str, kind: ArtKind, url: &str) -> Result<PathBuf> {
    let data = http::bytes(url)?;
    store(dir, name, &if kind == ArtKind::Square { shrink(data)? } else { data })
}

fn shrink(data: Vec<u8>) -> Result<Vec<u8>> {
    let image = image::load_from_memory(&data).context(t!("o arquivo não é uma imagem"))?;
    if image.width().max(image.height()) <= SQUARE {
        return Ok(data);
    }
    let image = image.resize(SQUARE, SQUARE, image::imageops::FilterType::Lanczos3);
    let mut small = std::io::Cursor::new(Vec::new());
    if image.to_rgba8().pixels().all(|pixel| pixel.0[3] == 255) {
        image.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut small, 92))?;
    } else {
        image.write_to(&mut small, image::ImageFormat::Png)?;
    }
    Ok(small.into_inner())
}

pub fn save(dir: &Path, name: &str, url: &str) -> Result<PathBuf> {
    store(dir, name, &http::bytes(url)?)
}

/// Grava com a extensão certa e recusa o que não for imagem.
fn store(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf> {
    let extension = match image::guess_format(data).context(t!("o arquivo não é uma imagem"))? {
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Png => "png",
        image::ImageFormat::WebP => "webp",
        _ => anyhow::bail!(t!("formato de imagem não suportado")),
    };
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{name}.{extension}"));
    write_atomic(&path, data)?;
    Ok(path)
}

/// Tira as tags e traduz as entidades mais comuns do HTML.
pub fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                text.push(' ');
            }
            _ if !tag => text.push(c),
            _ => {}
        }
    }
    let entities = [("&quot;", "\""), ("&#39;", "'"), ("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];
    for (entity, plain) in entities {
        text = text.replace(entity, plain);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preenche_ou_substitui() {
        let mut game = steam::game(1, "Jogo".into());
        game.description = "minha".into();
        let details = Details { description: "da loja".into(), genres: "RPG".into(), ..Details::default() };
        details.apply(&mut game, false);
        assert_eq!((game.description.as_str(), game.genres.as_str()), ("minha", "RPG"));
        assert!(!game.custom_details && game.details_at > 0);
        details.apply(&mut game, true);
        assert!(game.description == "da loja" && game.custom_details);
    }

    #[test]
    fn nome_igual_vem_primeiro_e_sem_repetir() {
        let found = |source, name: &str, appid| Suggestion { source, name: name.into(), appid };
        let vice = found("Steam", "GTA: Vice City", Some(1));
        let six = found("SteamGridDB", "Grand Theft Auto VI", None);
        let list = vec![vice.clone(), six.clone(), found("IGN", "Grand Theft Auto: VI", None)];
        assert_eq!(rank("grand theft auto Vi", list), [six, vice]);
    }

    /// Consulta as fontes de verdade com um jogo que não está na Steam.
    #[test]
    #[ignore = "precisa de internet"]
    fn acha_jogo_de_fora_da_steam() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let found = suggest(&storage, &Settings::default(), "Grand Theft Auto Vi").unwrap();
        println!("{found:#?}");
        assert_eq!(found[0].name, "Grand Theft Auto VI");
        let game = crate::manual::game("jogo.exe".into(), found[0].name.clone());
        for kind in [ArtKind::Cover, ArtKind::Hero, ArtKind::Logo] {
            assert!(!sgdb::assets(&storage, None, &game.title, kind, 12).unwrap().is_empty());
        }
        let details = automatic(&game, &Settings::default()).unwrap().unwrap();
        println!("{details:#?}");
        assert_eq!(details.name, game.title);
    }

    #[test]
    fn capa_quadrada_grande_encolhe() {
        let encode = |side, a| {
            let mut data = std::io::Cursor::new(Vec::new());
            let image = image::RgbaImage::from_pixel(side, side, image::Rgba([200, 90, 30, a]));
            image.write_to(&mut data, image::ImageFormat::Png).unwrap();
            data.into_inner()
        };
        let small = encode(256, 255);
        assert_eq!(shrink(small.clone()).unwrap(), small, "a pequena fica como veio");
        for (a, format) in [(255, image::ImageFormat::Jpeg), (120, image::ImageFormat::Png)] {
            let data = shrink(encode(1024, a)).unwrap();
            assert_eq!(image::guess_format(&data).unwrap(), format);
            assert_eq!(image::load_from_memory(&data).unwrap().width(), SQUARE);
        }
    }

    #[test]
    fn so_guarda_imagem_de_verdade() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let source = dir.path().join("foto.png");
        std::fs::write(&source, "isto é um texto").unwrap();
        assert!(keep_file(&storage, "manual:1", ArtKind::Cover, &source).is_err());
        // A extensão certa vem do conteúdo.
        std::fs::write(&source, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let kept = keep_file(&storage, "manual:1", ArtKind::Cover, &source).unwrap();
        assert!(kept.is_file() && kept.extension().is_some_and(|extension| extension == "jpg"));
    }

    #[test]
    fn texto_limpo() {
        assert_eq!(plain_text("A &amp; B<br>\n<b>C</b> &quot;d&quot;"), "A & B C \"d\"");
    }
}
