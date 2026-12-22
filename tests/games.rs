//! Whole games, checked against the C version.
//!
//! Each `.in` is what was typed and each `.out` is what the C game (with the
//! fixes listed in the README) printed. Same tournament number, same galaxy,
//! same dice, so the Rust version has to match it line for line.

use std::io::Write;
use std::process::{Command, Stdio};

/// The game itself, up to the last score.
fn body(text: &str) -> Vec<&str> {
    // The first question and what follows the last score are this version's own
    let first = text.find("Would you like a").expect("the game never started");
    let from = first + text[first..].find("): ").expect("the first question") + 3;
    let text = &text[from..];
    let ends = ["Do you want your score recorded?", "\x1b[35mSTARFLEET LEADERBOARD", "Do you want to play again?"];
    let to = ends.iter().filter_map(|e| text.find(e)).min().unwrap_or(text.len());
    text[..to].lines().map(str::trim_end).collect()
}

#[test]
fn games_match_the_c_version() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/games");
    let data = std::env::temp_dir().join(format!("sst-test-{}", std::process::id()));
    let mut played = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|x| x == "in") {
            continue;
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_superstartrek"))
            .args(["--local", "--rows", "0", "--cols", "0", "--slow", "0", "-d"])
            .arg(data.join(path.file_stem().unwrap()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let typed = std::fs::read(&path).unwrap();
        let mut stdin = child.stdin.take().unwrap();
        // The game may end and hang up before reading everything
        let typing = std::thread::spawn(move || drop(stdin.write_all(&typed)));
        let out = child.wait_with_output().unwrap();
        typing.join().unwrap();
        let got = String::from_utf8(out.stdout).unwrap();
        let want = std::fs::read_to_string(path.with_extension("out")).unwrap();
        for (n, (got, want)) in body(&got).iter().zip(body(&want)).enumerate() {
            assert_eq!(*got, want, "{} line {}", path.display(), n + 1);
        }
        assert_eq!(body(&got).len(), body(&want).len(), "{}", path.display());
        played += 1;
    }
    let _ = std::fs::remove_dir_all(&data);
    assert!(played > 0, "no games to play in {dir}");
}
