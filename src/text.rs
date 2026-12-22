//! Names, places and the small phrases every report is built from.

use crate::state::*;

pub const RED: &str = "\x1b[31m";
pub const GRN: &str = "\x1b[32m";
pub const YEL: &str = "\x1b[33m";
pub const BLU: &str = "\x1b[34m";
pub const MAG: &str = "\x1b[35m";
pub const WHT: &str = "\x1b[37m";
pub const BLD: &str = "\x1b[1m";
pub const OFF: &str = "\x1b[0m";
/// A space that lines don't wrap at, to keep coordinates in one piece.
pub const GAP: char = '\u{a0}';

/// Print, staying on the line.
macro_rules! say {
    ($g:expr, $($arg:tt)*) => {{
        let text = format!($($arg)*);
        $g.io.put(&text);
    }};
}

/// Print and end the line.
macro_rules! sayln {
    ($g:expr, $($arg:tt)*) => {{
        let text = format!($($arg)*);
        $g.io.put(&text);
        $g.io.skip(1);
    }};
}

/// Print a character at a time, staying on the line.
macro_rules! slowly {
    ($g:expr, $($arg:tt)*) => {{
        let text = format!($($arg)*);
        $g.io.put_slow(&text);
    }};
}
pub(crate) use {say, sayln, slowly};

pub fn enemy_name(t: u8) -> &'static str {
    match t {
        tile::ROMULAN => "Romulan",
        tile::KLINGON => "Klingon",
        tile::COMMANDER => "Commander",
        tile::SUPER => "Super-commander",
        tile::STAR => "Star",
        tile::PLANET => "Planet",
        tile::BASE => "Starbase",
        tile::BLACK_HOLE => "Black hole",
        tile::THOLIAN => "Tholian",
        tile::WEB => "Tholian web",
        _ => "Unknown??",
    }
}

/// " Quadrant 3 - 4"
pub fn quadrant(x: i32, y: i32) -> String {
    format!(" Quadrant {x}{GAP}-{GAP}{y}")
}

/// " Sector 3 - 4"
pub fn sector(x: i32, y: i32) -> String {
    format!(" Sector {x}{GAP}-{GAP}{y}")
}

/// "Klingon at Sector 3 - 4"
pub fn thing_at(t: u8, x: i32, y: i32) -> String {
    format!("{} at{}", enemy_name(t), sector(x, y))
}

/// "s" unless there's just one.
pub fn s(n: i32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

impl Game {
    /// Print a paragraph that was laid out for 80 columns. On a narrow screen
    /// its line breaks would leave ragged halves, so let it flow instead.
    pub fn paragraph(&mut self, text: &str) {
        if self.io.narrow() {
            let flowing: Vec<String> = text.split("\n\n").map(|p| p.replace('\n', " ")).collect();
            self.io.put(&flowing.join("\n\n"));
        } else {
            self.io.put(text);
        }
        self.io.skip(1);
    }

    pub fn ship_name(&self) -> &'static str {
        match self.ship {
            Ship::Enterprise => "Enterprise",
            Ship::FaerieQueene => "Faerie Queene",
            Ship::Lost => "Ship???",
        }
    }

    pub fn stars(&mut self) {
        let n = if self.io.narrow() { self.io.width() } else { 54 };
        slowly!(self, "{}", "*".repeat(n));
        self.io.skip(1);
    }

    /// Get the caller's attention, then start a fresh screen. `shown` keeps a
    /// run of messages to one announcement.
    pub fn announce(&mut self, shown: &mut bool) {
        if std::mem::replace(shown, true) || self.iscloaked {
            return;
        }
        self.io.skip(1);
        if self.skill > 2 {
            sayln!(self, "[ANNOUNCEMENT ARRIVING...]");
        } else {
            sayln!(self, "[IMPORTANT ANNOUNCEMENT ARRIVING -- HIT SPACE BAR TO CONTINUE]");
        }
        self.io.key();
        self.io.clear();
    }
}
