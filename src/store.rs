//! Files: the game in progress, frozen games, plaques and the log. Each
//! caller has their own folder, so nobody can open or overwrite anyone
//! else's games.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Most games one caller can keep frozen.
const MAX_FROZEN: usize = 20;
const AUTOSAVE: &str = "in-progress.auto";
const FROZEN: &str = "trk";

#[derive(Default)]
pub struct Store {
    data: PathBuf,
    handle: String,
}

impl Store {
    pub fn new(data: PathBuf, handle: &str) -> Store {
        // Handles can hold anything, and end up in file names and on plaques
        let handle: String = handle.chars().filter(|c| (' '..='~').contains(c)).collect();
        Store { data, handle }
    }

    pub fn handle(&self) -> &str {
        &self.handle
    }

    /// Make sure there's somewhere to save.
    pub fn prepare(&self) -> io::Result<()> {
        std::fs::create_dir_all(self.folder())
    }

    fn folder(&self) -> PathBuf {
        let mut key = String::new();
        for b in self.handle.to_ascii_lowercase().bytes() {
            if b.is_ascii_alphanumeric() {
                key.push(b as char);
            } else {
                key.push_str(&format!("%{b:02x}"));
            }
        }
        self.data.join("saves").join(if key.is_empty() { "%" } else { &key })
    }

    fn write(&self, name: &str, text: &str) -> io::Result<()> {
        write_whole(&self.folder().join(name), text)
    }

    pub fn save_auto(&self, game: &str) -> io::Result<()> {
        self.write(AUTOSAVE, game)
    }

    pub fn load_auto(&self) -> Option<String> {
        std::fs::read_to_string(self.folder().join(AUTOSAVE)).ok()
    }

    pub fn clear_auto(&self) {
        let _ = std::fs::remove_file(self.folder().join(AUTOSAVE));
    }

    /// Freeze a game under a name the caller chose. Returns the name used.
    pub fn freeze(&self, name: &str, game: &str) -> Result<String, String> {
        let name = tidy(name);
        let saved = self.frozen();
        if saved.len() >= MAX_FROZEN && !saved.contains(&name) {
            return Err(format!("you already have {MAX_FROZEN} frozen games"));
        }
        self.write(&format!("{name}.{FROZEN}"), game).map_err(|e| {
            self.log(&format!("can't save: {e}"));
            "the ship's log is full. Let the sysop know".to_string()
        })?;
        Ok(name)
    }

    pub fn thaw(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.folder().join(format!("{}.{FROZEN}", tidy(name)))).ok()
    }

    /// Names of this caller's frozen games.
    pub fn frozen(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == FROZEN))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            .collect();
        names.sort();
        names
    }

    pub fn save_plaque(&self, text: &str) -> io::Result<String> {
        let dir = self.data.join("plaques");
        std::fs::create_dir_all(&dir)?;
        let who: String = self.handle.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let file = format!("{who}-{}.txt", seconds());
        write_whole(&dir.join(&file), text)?;
        Ok(file)
    }

    /// EchoBBS throws away a door's stderr, so problems go in a file.
    pub fn log(&self, msg: &str) {
        log_to(&self.data, &format!("{}: {msg}", self.handle));
    }
}

pub fn log_to(data: &Path, msg: &str) {
    let _ = std::fs::create_dir_all(data);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data.join("superstartrek.log")) {
        let _ = writeln!(f, "{} UTC {msg}", today());
    }
}

/// Write a file so that it's either all there or not touched.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// Turn whatever they typed into a safe file name.
fn tidy(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(".trk").unwrap_or(&name);
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// "Dec 22 2026, 18:15:00"
pub fn today() -> String {
    date_text(seconds())
}

fn date_text(secs: u64) -> String {
    let (days, t) = ((secs / 86400) as i64, secs % 86400);
    // Days to year, month, day, counting years from March so that leap days
    // fall at the end
    let z = days + 719468;
    let era = z / 146097;
    let doe = z % 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {day} {year}, {:02}:{:02}:{:02}", names[month as usize - 1], t / 3600, t / 60 % 60, t % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_leave_the_folder() {
        assert_eq!(tidy("../x"), "___x");
        assert_eq!(tidy("Game1.TRK"), "game1");
        let s = Store::new("/d".into(), "../Bob\x1b[2J");
        assert_eq!(s.folder(), PathBuf::from("/d/saves/%2e%2e%2fbob%5b2j"));
    }

    #[test]
    fn dates() {
        assert_eq!(date_text(0), "Jan 1 1970, 00:00:00");
        assert_eq!(date_text(1_709_210_096), "Feb 29 2024, 12:34:56");
    }
}
