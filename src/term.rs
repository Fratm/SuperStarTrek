//! Talking to the caller: wrapped, paged output and line input over
//! stdin/stdout.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

/// Longest line a caller can type.
const MAX_LINE: usize = 100;

pub struct Term {
    out: Box<dyn Write>,
    input: Option<Receiver<u8>>,
    /// A key read early to see whether the caller is typing.
    peeked: Option<u8>,
    skip_lf: bool,
    /// Echo typing and use CR LF. True on the BBS, false at a normal terminal.
    raw: bool,
    color: bool,
    /// Wrap column. 0 turns wrapping off.
    width: usize,
    /// Screen height. 0 turns paging off.
    rows: usize,
    col: usize,
    word: String,
    word_width: usize,
    pub lines: usize,
    /// Long prompts for beginners, short ones for experienced captains.
    pub wordy: bool,
    slow: Duration,
    is_slow: bool,
    time_up: Option<Instant>,
    idle: Option<Duration>,
    warned: u64,
}

pub struct TermSetup {
    pub raw: bool,
    pub color: bool,
    pub cols: usize,
    pub rows: usize,
    pub slow_ms: u64,
    pub minutes_left: Option<u64>,
    pub idle_minutes: u64,
}

impl Default for Term {
    /// A terminal that goes nowhere: a placeholder while a saved game loads.
    fn default() -> Term {
        Term::with_output(
            Box::new(std::io::sink()),
            &TermSetup { raw: false, color: false, cols: 0, rows: 0, slow_ms: 0, minutes_left: None, idle_minutes: 0 },
        )
    }
}

impl Term {
    pub fn stdio(setup: &TermSetup) -> Term {
        let mut t = Term::with_output(Box::new(std::io::BufWriter::new(std::io::stdout())), setup);
        let (tx, rx) = channel();
        // Reading on its own thread is what makes time limits possible: the
        // game can wait for a key and for the clock at once.
        std::thread::spawn(move || {
            let mut stdin = std::io::stdin().lock();
            let mut buf = [0u8; 256];
            while let Ok(n) = stdin.read(&mut buf) {
                if n == 0 || buf[..n].iter().any(|&b| tx.send(b).is_err()) {
                    break;
                }
            }
        });
        t.input = Some(rx);
        t
    }

    fn with_output(out: Box<dyn Write>, s: &TermSetup) -> Term {
        Term {
            out,
            input: None,
            peeked: None,
            skip_lf: false,
            raw: s.raw,
            color: s.color,
            // Stop one short of the edge: a C64 moves to the next line by
            // itself after column 40, and a CR then would leave a blank line.
            width: s.cols.saturating_sub(1),
            rows: s.rows,
            col: 0,
            word: String::new(),
            word_width: 0,
            lines: 0,
            wordy: true,
            slow: Duration::from_millis(s.slow_ms),
            is_slow: false,
            time_up: s.minutes_left.map(|m| {
                // Leave a little early so there's time to say goodbye.
                Instant::now() + Duration::from_secs((m * 60).saturating_sub(15))
            }),
            idle: (s.idle_minutes > 0).then(|| Duration::from_secs(s.idle_minutes * 60)),
            warned: u64::MAX,
        }
    }

    /// Too narrow for the scan and the status report side by side.
    pub fn narrow(&self) -> bool {
        self.width > 0 && self.width < 70
    }

    pub fn width(&self) -> usize {
        self.width
    }

    // ----- output -----

    /// Print text. `\n` ends a line; long lines wrap between words.
    pub fn put(&mut self, s: &str) {
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            match c {
                '\n' => self.newline(),
                '\x1b' => {
                    // A color code: takes no room on the line.
                    let mut seq = String::from(c);
                    for c in chars.by_ref() {
                        seq.push(c);
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                    if self.color {
                        self.word.push_str(&seq);
                    }
                }
                ' ' => {
                    self.end_word();
                    if self.width == 0 || self.col < self.width {
                        self.send(" ");
                        self.col += 1;
                    }
                }
                _ => {
                    // A hard space prints as a space but isn't a place to wrap
                    self.word.push(if c == '\u{a0}' { ' ' } else { c });
                    self.word_width += 1;
                }
            }
        }
    }

    /// Print slowly, for the dramatic bits. Typing anything hurries it along.
    pub fn put_slow(&mut self, s: &str) {
        self.end_word();
        self.is_slow = true;
        self.put(s);
        self.end_word();
        self.is_slow = false;
    }

    /// End the current line, then leave `n - 1` blank ones.
    pub fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.newline();
        }
    }

    fn end_word(&mut self) {
        if self.word.is_empty() {
            return;
        }
        let word = std::mem::take(&mut self.word);
        let w = std::mem::take(&mut self.word_width);
        if self.width > 0 && self.col > 0 && w > 0 && self.col + w > self.width {
            self.break_line();
        }
        let mut in_code = false;
        let mut buf = [0u8; 4];
        for c in word.chars() {
            if c == '\x1b' {
                in_code = true;
            }
            if !in_code {
                if self.width > 0 && self.col >= self.width {
                    self.break_line();
                }
                self.col += 1;
            }
            self.send(c.encode_utf8(&mut buf));
            if in_code {
                in_code = !c.is_ascii_alphabetic();
            } else if self.is_slow {
                self.dawdle();
            }
        }
    }

    fn dawdle(&mut self) {
        if self.slow.is_zero() || self.typing() {
            return;
        }
        self.flush();
        std::thread::sleep(self.slow);
    }

    fn newline(&mut self) {
        self.end_word();
        self.break_line();
    }

    fn break_line(&mut self) {
        self.lines += 1;
        if self.rows > 0 && self.lines + 1 >= self.rows {
            self.more();
        } else {
            self.eol();
        }
    }

    fn eol(&mut self) {
        self.send(if self.raw { "\r\n" } else { "\n" });
        self.col = 0;
    }

    /// Wait for a key at the bottom of a full screen.
    pub fn more(&mut self) {
        let held = (std::mem::take(&mut self.word), std::mem::take(&mut self.word_width));
        self.eol();
        let prompt = if self.wordy { "[HIT SPACE BAR TO CONTINUE]" } else { "[CONTINUE?]" };
        self.send(prompt);
        self.key();
        // Backspaces rather than a bare CR, which a C64 takes as a new line.
        self.send(&"\x08 \x08".repeat(prompt.len()));
        self.lines = 0;
        (self.word, self.word_width) = held;
    }

    pub fn clear(&mut self) {
        self.end_word();
        if self.color {
            self.send("\x1b[2J\x1b[H");
        } else {
            self.eol();
        }
        self.col = 0;
        self.lines = 0;
    }

    fn send(&mut self, s: &str) {
        if self.out.write_all(s.as_bytes()).is_err() {
            std::process::exit(0); // caller hung up
        }
    }

    pub fn flush(&mut self) {
        if self.out.flush().is_err() {
            std::process::exit(0);
        }
    }

    // ----- input -----

    fn typing(&mut self) -> bool {
        if self.peeked.is_none() {
            match self.input.as_ref().map(|rx| rx.try_recv()) {
                Some(Ok(b)) => self.peeked = Some(b),
                Some(Err(TryRecvError::Empty)) => {}
                _ => return true, // hung up: no point in waiting around
            }
        }
        self.peeked.is_some()
    }

    fn byte(&mut self) -> u8 {
        self.flush();
        if let Some(b) = self.peeked.take() {
            return b;
        }
        let Some(rx) = &self.input else { return b'\n' }; // nobody there
        let now = Instant::now();
        let to_time_up = self.time_up.map(|t| t.saturating_duration_since(now));
        let wait = [to_time_up, self.idle].into_iter().flatten().min();
        let got = match wait {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(w) => rx.recv_timeout(w),
        };
        match got {
            Ok(b) => b,
            Err(RecvTimeoutError::Disconnected) => std::process::exit(0),
            Err(RecvTimeoutError::Timeout) => {
                let why =
                    if self.idle == wait { "Are you still there, Captain?" } else { "Your time on the BBS is up." };
                self.goodbye(&format!("{why} Your game is saved for next time."))
            }
        }
    }

    /// Say something and leave. Any game in progress is already on disk.
    pub fn goodbye(&mut self, msg: &str) -> ! {
        self.rows = 0;
        self.put("\n\n");
        self.put(msg);
        self.put("\x1b[0m\n");
        self.flush();
        std::process::exit(0);
    }

    /// One keypress. Enter comes back as `\n` whether it was sent as CR, LF or both.
    pub fn key(&mut self) -> u8 {
        loop {
            let b = self.byte();
            let after_cr = std::mem::replace(&mut self.skip_lf, b == b'\r');
            match b {
                b'\n' if after_cr => continue,
                b'\r' => return b'\n',
                0 => continue,
                _ => return b,
            }
        }
    }

    /// One line of typing, with backspace.
    pub fn line(&mut self) -> String {
        self.end_word();
        self.lines = 0;
        let mut s = String::new();
        loop {
            match self.key() {
                b'\n' => break,
                0x08 | 0x7f => {
                    if s.pop().is_some() {
                        self.echo("\x08 \x08");
                    }
                }
                0x1b => self.skip_escape(),
                b if (0x20..0x7f).contains(&b) && s.len() < MAX_LINE => {
                    s.push(b as char);
                    self.echo((b as char).encode_utf8(&mut [0; 4]));
                }
                _ => {}
            }
        }
        self.echo("\r\n");
        self.col = 0;
        s
    }

    fn echo(&mut self, s: &str) {
        if self.raw {
            self.send(s);
        }
    }

    /// Swallow the rest of an arrow or function key.
    fn skip_escape(&mut self) {
        let grace = Duration::from_millis(60);
        let next = || self.input.as_ref().and_then(|rx| rx.recv_timeout(grace).ok());
        match next() {
            Some(b'[' | b'O') => while next().is_some_and(|b| !(0x40..0x7f).contains(&b)) {},
            other => self.peeked = other,
        }
    }

    /// If the caller is nearly out of time and hasn't been told, the minutes left.
    pub fn time_warning(&mut self) -> Option<u64> {
        let left = self.time_up?.saturating_duration_since(Instant::now()).as_secs() / 60 + 1;
        let mark = [1, 5].into_iter().find(|&m| left <= m)?;
        (mark < self.warned).then(|| {
            self.warned = mark;
            left
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Tape(Arc<Mutex<Vec<u8>>>);
    impl Write for Tape {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn term(cols: usize, rows: usize, color: bool, typed: &[u8]) -> (Term, Tape) {
        let tape = Tape::default();
        let setup = TermSetup { raw: true, color, cols, rows, slow_ms: 0, minutes_left: None, idle_minutes: 0 };
        let mut t = Term::with_output(Box::new(tape.clone()), &setup);
        let (tx, rx) = channel();
        typed.iter().for_each(|&b| tx.send(b).unwrap());
        std::mem::forget(tx);
        t.input = Some(rx);
        (t, tape)
    }

    fn text(t: &Tape) -> String {
        String::from_utf8(t.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn wraps_between_words_and_ignores_color_codes() {
        let (mut t, tape) = term(11, 0, true, b"");
        t.put("\x1b[31mhello\x1b[37m big");
        t.put("ger world\n");
        assert_eq!(text(&tape), "\x1b[31mhello\x1b[37m \r\nbigger \r\nworld\r\n");
    }

    #[test]
    fn plain_callers_get_no_escape_codes() {
        let (mut t, tape) = term(80, 0, false, b"");
        t.put("\x1b[31mred\x1b[37m\n");
        t.clear();
        assert_eq!(text(&tape), "red\r\n\r\n");
    }

    #[test]
    fn line_editing() {
        let (mut t, tape) = term(80, 0, true, b"mowe\x08\x08ve\x1b[A 1\r\nnext\n");
        assert_eq!(t.line(), "move 1");
        assert_eq!(t.line(), "next");
        assert!(text(&tape).starts_with("mowe\x08 \x08\x08 \x08ve 1\r\n"));
    }

    #[test]
    fn pages_at_the_bottom_of_the_screen() {
        let (mut t, tape) = term(80, 10, true, b" ");
        t.put("x\n".repeat(12).as_str());
        assert_eq!(text(&tape).matches("CONTINUE").count(), 1);
    }
}
