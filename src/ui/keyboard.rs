//! Teclado virtual: que teclas existem e como a seleção anda. Não sabe em que campo escreve.
use infinity::gamepad::Action;

/// Teclas por linha; as da última ocupam o lugar de duas.
pub const WIDTH: usize = 10;

const LETTERS: [&str; 5] = ["1234567890", "qwertyuiop", "asdfghjklç", "zxcvbnm-'.", "áâãéêíóôõú"];
const SYMBOLS: [&str; 5] = ["1234567890", "@#$%&*()_+", "-=/\\|:;\"'~", "?!.,<>[]{}", "áâãéêíóôõú"];
const COMMANDS: [Key; WIDTH / 2] = [Key::Shift, Key::Symbols, Key::Space, Key::Erase, Key::Done];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Shift,
    Symbols,
    Space,
    Erase,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyboard {
    pub row: usize,
    column: usize,
    pub upper: bool,
    pub symbols: bool,
}

impl Default for Keyboard {
    /// Começa no "g", no meio das letras.
    fn default() -> Self {
        Self { row: 2, column: 4, upper: false, symbols: false }
    }
}

impl Keyboard {
    pub fn rows(&self) -> Vec<Vec<Key>> {
        let page = if self.symbols { SYMBOLS } else { LETTERS };
        let letter = |c: char| Key::Char(if self.upper { c.to_uppercase().next().unwrap_or(c) } else { c });
        page.iter().map(|line| line.chars().map(letter).collect()).chain([COMMANDS.to_vec()]).collect()
    }

    /// Posição da tecla selecionada dentro da linha.
    pub fn place(&self) -> usize {
        if self.row == LETTERS.len() { self.column / 2 } else { self.column }
    }

    pub fn current(&self) -> Key {
        self.rows()[self.row][self.place()]
    }

    /// Dá a volta nas bordas, como nos consoles.
    pub fn step(&mut self, action: Action) {
        let (rows, across) = (LETTERS.len() + 1, if self.row == LETTERS.len() { 2 } else { 1 });
        match action {
            Action::Up => self.row = (self.row + rows - 1) % rows,
            Action::Down => self.row = (self.row + 1) % rows,
            Action::Left => self.column = (self.column + WIDTH - across) % WIDTH,
            Action::Right => self.column = (self.column + across) % WIDTH,
            _ => {}
        }
    }

    /// Vai para uma tecla clicada.
    pub fn point(&mut self, row: usize, place: usize) {
        self.row = row;
        self.column = if row == LETTERS.len() { place * 2 } else { place };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_linha_tem_a_mesma_largura() {
        for symbols in [false, true] {
            let rows = Keyboard { symbols, ..Keyboard::default() }.rows();
            assert!(rows[..5].iter().all(|row| row.len() == WIDTH));
            assert_eq!(rows[5].len() * 2, WIDTH);
        }
    }

    #[test]
    fn anda_e_da_a_volta() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.current(), Key::Char('g'));
        keyboard.step(Action::Down);
        keyboard.step(Action::Down);
        keyboard.step(Action::Down);
        assert_eq!(keyboard.current(), Key::Space);
        keyboard.step(Action::Right);
        assert_eq!(keyboard.current(), Key::Erase);
        keyboard.step(Action::Down);
        assert_eq!(keyboard.current(), Key::Char('7'), "volta para cima da tecla larga");
        keyboard.point(1, 0);
        keyboard.step(Action::Left);
        assert_eq!(keyboard.current(), Key::Char('p'));
    }

    #[test]
    fn maiusculas() {
        let keyboard = Keyboard { upper: true, ..Keyboard::default() };
        assert_eq!(keyboard.current(), Key::Char('G'));
    }
}
