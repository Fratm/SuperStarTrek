//! Who is calling, and what their terminal can do.
//!
//! EchoBBS writes DOOR32.SYS and DOOR.SYS and also sets `ECHOBBS_*`
//! environment variables. The drop file says who the caller is; the
//! environment adds the terminal type and the screen size, which drop files
//! have no room for.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Caller {
    pub handle: String,
    pub minutes_left: Option<u64>,
    pub color: bool,
    pub cols: usize,
    pub rows: usize,
}

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

impl Caller {
    /// Someone at a plain terminal, not on the BBS.
    pub fn local(env: Env) -> Caller {
        let mut c = Caller {
            handle: env("USER").unwrap_or_else(|| "captain".into()),
            minutes_left: None,
            color: true,
            cols: 80,
            rows: 24,
        };
        c.apply_screen_size(env);
        c
    }

    /// Someone on the BBS. `arg` is the drop file or its folder. Without it,
    /// EchoBBS's own environment variables are enough.
    pub fn from_bbs(arg: Option<&Path>, env: Env) -> Result<Caller, String> {
        let dir = env("ECHOBBS_DROPDIR").map(PathBuf::from);
        let mut caller = match arg.or(dir.as_deref()) {
            Some(p) => match (load(p), env("ECHOBBS_USER")) {
                (Ok(c), _) => c,
                (Err(_), Some(user)) => Caller::from_user(user),
                (Err(e), None) => return Err(e),
            },
            None => match env("ECHOBBS_USER") {
                Some(user) => Caller::from_user(user),
                None => return Err("no drop file given".into()),
            },
        };
        match env("ECHOBBS_TERM").as_deref() {
            // EchoBBS turns ANSI color into C64 color, so PETSCII callers get it too.
            Some("ansi") | Some("petscii") => caller.color = true,
            Some("ascii") => caller.color = false,
            _ => {}
        }
        if let Some(m) = env("ECHOBBS_TIMELEFT").and_then(|v| v.trim().parse().ok()) {
            caller.minutes_left = Some(m);
        }
        // 999 is how EchoBBS writes "no limit".
        caller.minutes_left = caller.minutes_left.filter(|&m| m < 999);
        caller.apply_screen_size(env);
        Ok(caller)
    }

    fn from_user(handle: String) -> Caller {
        Caller { handle, minutes_left: None, color: false, cols: 80, rows: 24 }
    }

    fn apply_screen_size(&mut self, env: Env) {
        let num = |k: &str| env(k).and_then(|v| v.trim().parse::<usize>().ok());
        if let Some(n) = num("COLUMNS").filter(|n| (20..=500).contains(n)) {
            self.cols = n;
        }
        if let Some(n) = num("LINES").filter(|n| (10..=500).contains(n)) {
            self.rows = n;
        }
    }
}

fn load(path: &Path) -> Result<Caller, String> {
    let file = if path.is_dir() {
        find(path, "door32.sys")
            .or_else(|| find(path, "door.sys"))
            .ok_or_else(|| format!("no DOOR32.SYS or DOOR.SYS in {}", path.display()))?
    } else {
        path.to_path_buf()
    };
    let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let is_door_sys = file.file_name().is_some_and(|n| n.eq_ignore_ascii_case("door.sys"));
    let caller = if is_door_sys { door_sys(&lines) } else { door32(&lines) };
    caller.ok_or_else(|| format!("{}: not a usable drop file", file.display()))
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case(name)).map(|e| e.path())
}

/// Line `n`, counting from 1 the way drop file documentation does.
fn line<'a>(lines: &[&'a str], n: usize) -> &'a str {
    lines.get(n - 1).copied().unwrap_or("")
}

fn first_filled(names: [&str; 2]) -> Option<String> {
    names.into_iter().find(|n| !n.is_empty()).map(String::from)
}

fn door32(l: &[&str]) -> Option<Caller> {
    // 6 real name, 7 handle, 9 minutes left, 10 emulation (0 = ASCII)
    Some(Caller {
        handle: first_filled([line(l, 7), line(l, 6)])?,
        minutes_left: line(l, 9).parse().ok(),
        color: line(l, 10).parse::<u32>().is_ok_and(|e| e > 0),
        cols: 80,
        rows: 24,
    })
}

fn door_sys(l: &[&str]) -> Option<Caller> {
    // 10 name, 19 minutes left, 20 graphics (GR = ANSI), 21 page length, 36 alias
    Some(Caller {
        handle: first_filled([line(l, 36), line(l, 10)])?,
        minutes_left: line(l, 19).parse().ok(),
        color: line(l, 20).eq_ignore_ascii_case("GR"),
        cols: 80,
        rows: line(l, 21).parse().ok().filter(|r| (10..=500).contains(r)).unwrap_or(24),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const D32: &str = "2\r\n0\r\n38400\r\nEchoBBS 2.0\r\n7\r\nReal Name\r\nFratm\r\n100\r\n42\r\n1\r\n3\r\n";

    #[test]
    fn reads_door32() {
        let l: Vec<&str> = D32.lines().map(str::trim).collect();
        let c = door32(&l).unwrap();
        assert_eq!((c.handle.as_str(), c.minutes_left, c.color), ("Fratm", Some(42), true));
        assert!(door32(&["2", "0"]).is_none());
    }

    #[test]
    fn echobbs_environment_is_enough() {
        let env = |k: &str| match k {
            "ECHOBBS_USER" => Some("C64Guy".to_string()),
            "ECHOBBS_TERM" => Some("petscii".into()),
            "ECHOBBS_TIMELEFT" => Some("999".into()),
            "COLUMNS" => Some("40".into()),
            "LINES" => Some("25".into()),
            _ => None,
        };
        let c = Caller::from_bbs(None, &env).unwrap();
        assert_eq!(c, Caller { handle: "C64Guy".into(), minutes_left: None, color: true, cols: 40, rows: 25 });
    }

    #[test]
    fn nothing_to_go_on_is_an_error() {
        assert!(Caller::from_bbs(None, &|_| None).is_err());
    }
}
