//! Acha os jogos de um console em uma pasta e descobre o nome de cada um.
use super::{Shape, System};
use crate::model::{Game, Launch, Source, now};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
};

const MAX_DEPTH: usize = 4;

impl System {
    /// Jogos deste console em uma pasta, prontos para entrar na biblioteca.
    pub fn games(&self, folder: &Path) -> Vec<Game> {
        let mut found = Vec::new();
        self.walk(folder, 0, &mut found);
        found.sort_by(|a, b| a.title.cmp(&b.title));
        found
    }

    fn walk(&self, dir: &Path, depth: usize, found: &mut Vec<Game>) {
        if let Shape::Folder { program, info } = &self.games
            && dir.join(program).is_file()
        {
            // Atualizações vêm em uma pasta ao lado, com o mesmo formato.
            let name = dir.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if !name.ends_with("-update") && !name.ends_with("-patch") {
                let title = fs::read(dir.join(info)).ok().and_then(|data| sfo_text(&data, "TITLE"));
                let title = title.unwrap_or_else(|| title_of(&name));
                found.push(self.game(dir.join(program), title, Some(dir.to_path_buf())));
            }
            return;
        }
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let (Ok(kind), path) = (entry.file_type(), entry.path()) else { continue };
            // `is_dir` é falso para junções e links, o que evita ciclos.
            if kind.is_dir() && depth < MAX_DEPTH {
                self.walk(&path, depth + 1, found);
            } else if let Shape::Files(extensions) = &self.games
                && kind.is_file()
                && path.extension().is_some_and(|own| extensions.iter().any(|known| own.eq_ignore_ascii_case(known)))
            {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if !is_extra_disc(&name) {
                    found.push(self.game(path, title_of(&name), None));
                }
            }
        }
    }

    fn game(&self, path: PathBuf, title: String, install_dir: Option<PathBuf>) -> Game {
        let mut hasher = DefaultHasher::new();
        path.to_string_lossy().to_lowercase().hash(&mut hasher);
        let id = format!("rom:{}:{:016x}", self.id, hasher.finish());
        let launch = Launch::Rom { system: self.id.clone(), path };
        Game { installed: true, install_dir, added: now(), ..Game::new(id, Source::Manual, title, launch) }
    }
}

/// "Legend of Zelda, The - Oracle_of_Ages (USA) [!]" vira "The Legend of Zelda - Oracle of Ages".
fn title_of(name: &str) -> String {
    let cut = name.split(['(', '[']).next().filter(|part| !part.trim().is_empty()).unwrap_or(name);
    let text = cut.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    for article in ["The", "A", "An"] {
        let mark = format!(", {article}");
        if let Some((before, after)) = text.split_once(&mark)
            && (after.is_empty() || after.starts_with(" -"))
        {
            return format!("{article} {before}{after}");
        }
    }
    text
}

/// O segundo disco em diante entra pelo emulador, não como outro jogo.
fn is_extra_disc(name: &str) -> bool {
    let name = name.to_lowercase();
    ["(disc ", "(disk ", "(cd "].iter().any(|mark| {
        let number = name.split_once(mark).and_then(|(_, rest)| rest.chars().next());
        number.is_some_and(|digit| ('2'..='9').contains(&digit))
    })
}

/// Lê um campo de texto do PARAM.SFO, a ficha dos jogos da Sony.
fn sfo_text(data: &[u8], wanted: &str) -> Option<String> {
    let int = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let short = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize);
    if !data.starts_with(b"\0PSF") {
        return None;
    }
    let (keys, values, count) = (int(8)?, int(12)?, int(16)?);
    for index in 0..count.min(256) {
        let entry = 20 + index * 16;
        let key = data.get(keys + short(entry)?..)?;
        if key.split(|byte| *byte == 0).next()? != wanted.as_bytes() {
            continue;
        }
        let start = values + int(entry + 12)?;
        let value = data.get(start..start + int(entry + 4)?)?;
        let text = String::from_utf8_lossy(value.split(|byte| *byte == 0).next()?);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        return (!text.is_empty()).then_some(text);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{emulators::find, package::archive::tests::write};

    fn sfo(title: &str) -> Vec<u8> {
        let (value, key) = ([title.as_bytes(), &[0]].concat(), b"TITLE\0");
        let mut data = b"\0PSF".to_vec();
        for number in [0x101u32, 36, 36 + key.len() as u32, 1] {
            data.extend(number.to_le_bytes());
        }
        data.extend([0, 0, 4, 2]);
        for number in [value.len() as u32, value.len() as u32, 0] {
            data.extend(number.to_le_bytes());
        }
        [data, key.to_vec(), value].concat()
    }

    #[test]
    fn acha_jogos_em_arquivo_e_em_pasta() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path().join("Final Fantasy VII (USA) (Disc 1).cue"), b"");
        write(dir.path().join("Final Fantasy VII (USA) (Disc 1).bin"), b"");
        write(dir.path().join("Final Fantasy VII (USA) (Disc 2).cue"), b"");
        let games = find("ps1").unwrap().games(dir.path());
        assert_eq!(games.iter().map(|game| game.title.as_str()).collect::<Vec<_>>(), ["Final Fantasy VII"]);
        assert!(games[0].id.starts_with("rom:ps1:"));

        write(dir.path().join("CUSA00076/eboot.bin"), b"");
        write(dir.path().join("CUSA00076/sce_sys/param.sfo"), &sfo("The Order: 1886"));
        write(dir.path().join("CUSA00076-patch/eboot.bin"), b"");
        let games = find("ps4").unwrap().games(dir.path());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "The Order: 1886");
    }

    #[test]
    fn limpa_titulos() {
        assert_eq!(title_of("Legend of Zelda, The - Oracle_of_Ages (USA) [!]"), "The Legend of Zelda - Oracle of Ages");
        assert_eq!(title_of("Simpsons, The"), "The Simpsons");
        assert_eq!(title_of("Shadow of the Colossus"), "Shadow of the Colossus");
        assert_eq!(title_of("(sem nome)"), "(sem nome)");
    }
}
