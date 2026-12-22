//! The leaderboard. Every finished game is one line of JSON in
//! `data/scores.jsonl`. Lines are only ever added, so callers on different
//! nodes can finish at the same moment without losing each other's scores.

use crate::state::Game;
use crate::text::*;
use serde::{Deserialize, Serialize};

/// How many places the leaderboard shows.
const PLACES: usize = 10;
/// How every leaderboard starts.
const TITLE: &str = "STARFLEET LEADERBOARD";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub handle: String,
    pub score: i32,
    pub skill: i32,
    pub length: i32,
    pub won: bool,
    /// Tournament number, or 0 for a regular game.
    pub tourn: i32,
    pub date: String,
}

impl Entry {
    fn is_by(&self, handle: &str) -> bool {
        self.handle.eq_ignore_ascii_case(handle)
    }
}

/// Each caller's best game, best first. On a tie, whoever got there first.
/// Tournaments are kept apart because a galaxy you've seen before is easier.
fn standings(all: Vec<Entry>, tourn: i32) -> Vec<Entry> {
    let mut games: Vec<Entry> = all.into_iter().filter(|e| e.tourn == tourn).collect();
    games.sort_by_key(|e| std::cmp::Reverse(e.score));
    let mut best: Vec<Entry> = Vec::new();
    for e in games {
        if !best.iter().any(|b| b.is_by(&e.handle)) {
            best.push(e);
        }
    }
    best
}

impl Game {
    /// Put the game that just ended on the leaderboard, if it counts.
    pub fn record_score(&mut self, score: i32) {
        self.final_score = Some(score);
        if self.thawed || score <= 0 {
            return;
        }
        let entry = Entry {
            handle: self.store.handle().to_string(),
            score,
            skill: self.skill,
            length: self.length,
            won: self.gamewon,
            tourn: self.tourn,
            date: crate::store::today().split(',').next().unwrap_or_default().to_string(),
        };
        if let Err(e) = self.store.add_score(&entry) {
            self.store.log(&format!("can't record a score: {e}"));
        }
    }

    /// Show the leaderboard for regular games (0) or for one tournament.
    pub fn leaderboard(&mut self, tourn: i32) {
        let ranked = standings(self.store.scores(), tourn);
        let which = if tourn == 0 { String::new() } else { format!(" - TOURNAMENT {tourn}") };
        sayln!(self, "{MAG}{TITLE}{which}{WHT}");
        self.io.skip(1);
        if ranked.is_empty() {
            sayln!(self, "Nobody yet. It could be you, Captain.");
            self.io.skip(1);
            return;
        }
        let narrow = self.io.narrow();
        let heading = if narrow {
            format!("  {:>2} {:<16} {:>6} {}", "#", "Captain", "Score", "Level")
        } else {
            format!(
                "  {:>2}  {:<20} {:>6}  {:<9} {:<7} {:<5} {}",
                "#", "Captain", "Score", "Level", "Length", "", "Date"
            )
        };
        sayln!(self, "{BLD}{heading}{OFF}{WHT}");
        for (place, e) in (1..).zip(ranked.iter().take(PLACES)) {
            // Point out their own line; the arrow is for callers without color
            let (mark, color) = if e.is_by(self.store.handle()) { ('>', YEL) } else { (' ', WHT) };
            let level = match e.skill {
                1 => "Novice",
                2 => "Fair",
                3 => "Good",
                4 => "Expert",
                _ => "Emeritus",
            };
            let line = if narrow {
                format!("{mark} {place:>2} {:<16.16} {:>6} {level}", e.handle, e.score)
            } else {
                let length = match e.length {
                    1 => "Short",
                    2 => "Medium",
                    _ => "Long",
                };
                let result = if e.won { "Won" } else { "Lost" };
                format!(
                    "{mark} {place:>2}  {:<20.20} {:>6}  {level:<9} {length:<7} {result:<5} {}",
                    e.handle, e.score, e.date
                )
            };
            sayln!(self, "{color}{line}{WHT}");
        }
        self.io.skip(1);
    }

    /// After a game: the leaderboard, and how they did.
    pub fn how_you_did(&mut self) {
        let Some(score) = self.final_score.take() else { return }; // they quit
        self.leaderboard(self.tourn);
        let ranked = standings(self.store.scores(), self.tourn);
        let mine = ranked.iter().position(|e| e.is_by(self.store.handle())).map(|i| (i + 1, ranked[i].score));
        if self.thawed {
            sayln!(self, "Frozen games don't go on the leaderboard.");
        } else if score <= 0 {
            sayln!(self, "It takes a score above zero to get on the leaderboard.");
        } else if let Some((place, best)) = mine {
            if best > score {
                sayln!(self, "You scored {score}. Your best is still {best}, in place number {place}.");
            } else {
                sayln!(self, "{GRN}You're number {place} on the leaderboard!{WHT}");
            }
        } else {
            sayln!(self, "Your score couldn't be recorded. Let the sysop know.");
        }
        self.io.skip(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use crate::term::Term;

    fn entry(handle: &str, score: i32, tourn: i32) -> Entry {
        Entry { handle: handle.into(), score, skill: 2, length: 1, won: true, tourn, date: "Dec 22 2026".into() }
    }

    #[test]
    fn best_game_per_caller_and_ties_go_to_the_first() {
        let all = vec![
            entry("Ann", 100, 0),
            entry("Bob", 300, 0),
            entry("ANN", 300, 0),
            entry("Cy", 900, 42),
            entry("Bob", 50, 0),
        ];
        let who = |t| standings(all.clone(), t).iter().map(|e| (e.handle.clone(), e.score)).collect::<Vec<_>>();
        assert_eq!(who(0), [("Bob".to_string(), 300), ("ANN".to_string(), 300)]);
        assert_eq!(who(42), [("Cy".to_string(), 900)]);
    }

    #[test]
    fn what_counts() {
        let dir = std::env::temp_dir().join(format!("sst-scores-{}", std::process::id()));
        let game = || {
            let mut g = Game::new(Term::default(), false);
            g.store = Store::new(dir.clone(), "Fratm");
            g
        };
        game().record_score(-50);
        let mut g = game();
        g.thawed = true;
        g.record_score(5000);
        assert!(game().store.scores().is_empty());
        game().record_score(700);
        // A damaged line doesn't take the rest of the leaderboard with it
        std::fs::write(dir.join("scores.jsonl"), {
            let good = std::fs::read_to_string(dir.join("scores.jsonl")).unwrap();
            format!("{{oops\n{good}")
        })
        .unwrap();
        game().record_score(800);
        let scores: Vec<i32> = game().store.scores().iter().map(|e| e.score).collect();
        assert_eq!(scores, [700, 800]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
