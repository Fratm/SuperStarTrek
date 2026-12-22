//! Reading commands a word at a time, so `move automatic 4 5` and answering
//! each prompt in turn both work.

use crate::state::Game;

#[derive(Default)]
pub struct Input {
    line: String,
    pos: usize,
    /// The last word typed, in lower case.
    pub word: String,
    /// The last number typed.
    pub num: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Token {
    /// Nothing left on the line.
    End,
    Word,
    Number,
}

impl Game {
    /// Throw away the rest of the line.
    pub fn chew(&mut self) {
        self.io.lines = 0;
        self.input.line.clear();
        self.input.pos = 0;
    }

    /// Like `chew`, but the next `scan` sees the end of a line rather than
    /// waiting for a new one.
    pub fn chew2(&mut self) {
        self.chew();
        self.input.pos = 1;
    }

    /// Next word or number, waiting for the caller to type a line if there
    /// isn't one.
    pub fn scan(&mut self) -> Token {
        self.io.lines = 0;
        self.input.num = 0.0;
        self.input.word.clear();
        if self.input.pos >= self.input.line.len() {
            if self.input.pos != 0 {
                self.chew();
                return Token::End;
            }
            self.input.line = self.io.line();
        }
        let rest = &self.input.line[self.input.pos..];
        let text = rest.trim_start_matches(' ');
        if text.is_empty() {
            self.chew();
            return Token::End;
        }
        let start = self.input.pos + rest.len() - text.len();
        if text.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) {
            let len = number_len(text);
            return match text[..len].parse() {
                Ok(n) => {
                    self.input.num = n;
                    self.input.pos = start + len;
                    Token::Number
                }
                Err(_) => {
                    self.chew(); // not a number after all
                    Token::End
                }
            };
        }
        let len = text.find(' ').unwrap_or(text.len());
        self.input.word = text[..len].chars().take(9).collect::<String>().to_ascii_lowercase();
        self.input.pos = start + len;
        Token::Word
    }

    /// The word typed is `s` or short for it.
    pub fn isit(&self, s: &str) -> bool {
        !self.input.word.is_empty() && s.starts_with(&self.input.word)
    }

    pub fn num(&self) -> f64 {
        self.input.num
    }

    /// The number typed, rounded.
    pub fn whole(&self) -> i32 {
        (self.input.num + 0.5) as i32
    }

    /// Yes or no.
    pub fn ja(&mut self) -> bool {
        self.chew();
        loop {
            self.scan();
            self.chew();
            match self.input.word.as_bytes().first() {
                Some(b'y') => return true,
                Some(b'n') => return false,
                _ => self.io.put("Please answer with \"Y\" or \"N\":"),
            }
        }
    }

    pub fn huh(&mut self) {
        self.chew();
        self.io.put("\n\x1b[33mBeg your pardon, Captain?\x1b[37m\n");
    }
}

/// How much of the start of `s` reads as a number: sign, digits, exponent.
fn number_len(s: &str) -> usize {
    let b = s.as_bytes();
    let digits = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let sign = |i: usize| i + b.get(i).is_some_and(|c| b"+-".contains(c)) as usize;
    let mut i = digits(sign(0));
    if b.get(i) == Some(&b'.') {
        i = digits(i + 1);
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let from = sign(i + 1);
        let end = digits(from);
        if end > from {
            i = end;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        for (s, n) in [("12", 2), ("-1 5", 2), ("4.5x", 3), ("+.5", 3), ("1e3 ", 3), ("5em", 1), ("-", 1), ("-inf", 1)]
        {
            assert_eq!(number_len(s), n, "{s}");
        }
        assert!("-".parse::<f64>().is_err());
    }
}
