//! Tradução das descrições para o português, no próprio PC e sem conta.
//!
//! O modelo é o que o Firefox usa para traduzir páginas. Ele não vem com o app: é baixado uma vez, se a pessoa quiser.
mod language;

use crate::{download::Download, http, model::Game, storage::Storage, t};
use anyhow::{Context, Result, anyhow, bail};
use fxtranslate::engine::Engine;
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// O servidor é o do Firefox, e não foi feito para outros apps: antes de divulgar o Infinity, troque por uma cópia nossa.
const SERVER: &str = "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models-v2";

struct Part {
    name: &'static str,
    remote: &'static str,
    /// Do arquivo compactado, como ele vem do servidor.
    sha256: &'static str,
}

/// Do inglês para o português, versão 3.0.
const VOCABULARY: Part = Part {
    name: "vocab.enpt.spm",
    remote: "1ae15c1a-90b6-4c32-8dfa-50dbb710904c.zst",
    sha256: "5b2ef32ade5c06aa3503186dc8c73e0ff21374e097a071f04d73f8bb1ab0e052",
};
const MODEL: Part = Part {
    name: "model.enpt.intgemm.alphas.bin",
    remote: "90cb3b8f-d3bd-4584-9b49-f3072a952582.zst",
    sha256: "b6ae4dfe27a5fd5bfaaeb4d84c4297e69c83a329e7eb26ae6ceefafe5ab541c9",
};

fn folder(storage: &Storage) -> PathBuf {
    storage.root.join("translator")
}

pub fn is_installed(storage: &Storage) -> bool {
    [VOCABULARY, MODEL].iter().all(|part| folder(storage).join(part.name).is_file())
}

/// Baixa o que falta. `false` quando foi cancelado.
pub fn install(storage: &Storage, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<bool> {
    let folder = folder(storage);
    fs::create_dir_all(&folder)?;
    // O modelo é quase tudo: o andamento é o dele.
    for part in [VOCABULARY, MODEL] {
        if !folder.join(part.name).is_file() && !fetch(&part, &folder, cancel, notify)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn fetch(part: &Part, folder: &Path, cancel: &AtomicBool, notify: &mut dyn FnMut(Download)) -> Result<bool> {
    let packed = folder.join(format!("{}.zst", part.name));
    let result = http::download(&format!("{SERVER}/{}", part.remote), &packed, cancel, notify).and_then(|digest| {
        let Some(digest) = digest else { return Ok(false) };
        if digest != part.sha256 {
            bail!(t!("o tradutor baixado não é o esperado"));
        }
        unpack(&packed, &folder.join(part.name)).map(|()| true)
    });
    _ = fs::remove_file(&packed);
    result
}

/// O arquivo só ganha o nome final depois de inteiro.
fn unpack(packed: &Path, target: &Path) -> Result<()> {
    let mut source = File::open(packed)?;
    let mut reader =
        ruzstd::StreamingDecoder::new(&mut source).map_err(|_| anyhow!(t!("o tradutor baixado não abriu")))?;
    let partial = target.with_extension("part");
    std::io::copy(&mut reader, &mut File::create(&partial)?).context(t!("não consegui abrir o tradutor"))?;
    Ok(fs::rename(partial, target)?)
}

pub fn remove(storage: &Storage) -> Result<()> {
    match fs::remove_dir_all(folder(storage)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// O modelo na memória, uns 40 MB. Vale abrir, traduzir o que houver e soltar.
pub struct Translator(Engine);

impl Translator {
    pub fn open(storage: &Storage) -> Result<Self> {
        let folder = folder(storage);
        let vocabulary = folder.join(VOCABULARY.name);
        let engine = Engine::load(folder.join(MODEL.name), &vocabulary, &vocabulary);
        engine.map(Self).map_err(|_| anyhow!(t!("o tradutor não abriu")))
    }

    /// `None` quando o resultado não presta e é melhor deixar o original.
    pub fn translate(&self, text: &str) -> Option<String> {
        // Esses símbolos não estão no vocabulário e sairiam como código.
        let clean: String = text.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
        let translated = self.0.translate_long(&clean);
        (!translated.trim().is_empty() && !translated.contains("<0x")).then_some(translated)
    }
}

/// A descrição está em inglês e ainda não passou por aqui.
pub fn is_pending(game: &Game) -> bool {
    game.original.is_none() && language::is_english(&game.description)
}

/// Guarda a tradução, se a descrição ainda for a mesma. Sem ela, só marca que não há o que fazer.
pub fn apply(game: &mut Game, original: &str, translated: Option<String>) {
    if game.description != original {
        return;
    }
    game.original = Some(original.into());
    if let Some(text) = translated {
        game.description = text;
    }
}

/// Devolve a descrição como veio da fonte.
pub fn undo(game: &mut Game) {
    if let Some(original) = game.original.take() {
        game.description = original;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Launch, Library, Source};

    const ENGLISH: &str = "An epic story of family, vengeance and conspiracy set in the brutal backdrop of Italy.";

    fn game(description: &str) -> Game {
        let launch = Launch::Store { run: String::new(), install: String::new() };
        let mut game = Game::new("epic:a".into(), Source::Epic, "Jogo".into(), launch);
        game.description = description.into();
        game
    }

    #[test]
    fn sincronizar_nao_desfaz_a_traducao() {
        let mut library = Library { games: vec![game(ENGLISH)] };
        assert!(is_pending(&library.games[0]));
        apply(&mut library.games[0], ENGLISH, Some("Uma história épica.".into()));
        library.merge(Source::Epic, vec![game(ENGLISH)]);
        assert_eq!(library.games[0].description, "Uma história épica.");
        assert!(!is_pending(&library.games[0]));

        // A loja mudou o texto: ele volta para a fila.
        library.merge(Source::Epic, vec![game("The story of a man and the city that is hunting him.")]);
        assert!(is_pending(&library.games[0]));
    }

    #[test]
    fn traducao_atrasada_nao_apaga_o_texto_novo_e_desligar_devolve_o_original() {
        let mut changed = game("Escrita à mão");
        apply(&mut changed, ENGLISH, Some("Outra".into()));
        assert_eq!(changed.description, "Escrita à mão");

        let mut kept = game(ENGLISH);
        apply(&mut kept, ENGLISH, None);
        assert!(!is_pending(&kept) && kept.description == ENGLISH);
        kept.description = "Uma história épica.".into();
        undo(&mut kept);
        assert!(kept.description == ENGLISH && kept.original.is_none());
    }

    #[test]
    #[ignore = "baixa 23 MB"]
    fn baixa_abre_e_traduz() {
        let root = std::env::temp_dir().join(format!("infinity-tradutor-{}", std::process::id()));
        let storage = Storage::at(root.clone()).unwrap();
        assert!(!is_installed(&storage));
        assert!(!install(&storage, &AtomicBool::new(true), &mut |_| {}).unwrap(), "cancelado");
        assert!(!is_installed(&storage));
        assert!(install(&storage, &AtomicBool::new(false), &mut |_| {}).unwrap() && is_installed(&storage));
        let translator = Translator::open(&storage).unwrap();
        let text = translator.translate("Resident Evil® Revelations returns.\n\nSurvive in this forest.").unwrap();
        assert!(text.starts_with("Resident Evil Revelations ret") && text.contains("\n\n"), "{text}");
        remove(&storage).unwrap();
        assert!(!is_installed(&storage));
        fs::remove_dir_all(root).unwrap();
    }
}
