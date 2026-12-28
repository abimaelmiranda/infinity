//! Reconhece uma descrição em inglês.
//!
//! O tradutor embaralha o que já está em português; na dúvida, a descrição fica como está.

/// Palavras curtas que quase toda frase tem, sem as que existem nos dois lados, como "a", "as" e "no".
const ENGLISH: &[&str] = &[
    "the", "of", "and", "to", "in", "is", "are", "with", "your", "you", "for", "from", "this", "that", "an", "by",
    "on", "it", "its", "into", "their", "where", "will", "his", "her",
];
/// Português, espanhol, francês, italiano e alemão.
const OTHERS: &[&str] = &[
    "de", "do", "da", "dos", "das", "e", "o", "os", "um", "uma", "que", "para", "com", "em", "não", "seu", "sua",
    "por", "se", "el", "la", "los", "las", "y", "una", "con", "del", "en", "le", "les", "et", "un", "une", "des", "du",
    "il", "di", "che", "per", "der", "die", "das", "und", "ein", "eine", "mit", "von",
];

pub fn is_english(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    let count = |list: &[&str]| words.iter().filter(|word| list.contains(&word.as_str())).count();
    let (english, others) = (count(ENGLISH), count(OTHERS));
    english >= 2 && english * 10 >= words.len() && english > others * 4
}

#[cfg(test)]
mod tests {
    use super::is_english;

    #[test]
    fn so_o_ingles_vai_para_o_tradutor() {
        for text in [
            "A Dark Presence stalks the small town of Bright Falls, pushing Alan Wake to the brink of sanity.",
            "Grab your loadout, level up your skills and take cover in this third-person shooter.",
            "Join Los Santos crew in Grand Theft Auto V and rule the streets of the city.",
        ] {
            assert!(is_english(text), "{text}");
        }
        for text in [
            "",
            "Hades II",
            "Em Hades, desafie o deus dos mortos e batalhe para sair do Submundo.",
            // Nomes em inglês no meio do português.
            "Dos criadores de Heavenly Sword, Enslaved: Odyssey to the West e DmC: Devil May Cry, chega a jornada de um guerreiro.",
            "Do estúdio de The Last of Us e The Order of the West, uma aventura para quem gosta de explorar.",
            "Explora el mundo de The Witcher y vive una aventura en la que cada decisión importa.",
        ] {
            assert!(!is_english(text), "{text}");
        }
    }
}
