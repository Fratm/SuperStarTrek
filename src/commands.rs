//! The command loop, saving, and the built-in manual. From `sst.c`.

use crate::input::Token;
use crate::setup::farewell;
use crate::state::*;
use crate::text::*;

#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    SrScan,
    LrScan,
    Phasers,
    Photons,
    Move,
    Shields,
    Dock,
    Damages,
    Chart,
    Impulse,
    Rest,
    Warp,
    Status,
    Sensors,
    Orbit,
    Transport,
    Mine,
    Crystals,
    Shuttle,
    Planets,
    Request,
    Report,
    Computer,
    Commands,
    EmExit,
    Probe,
    Cloak,
    Capture,
    Score,
    Abandon,
    Destruct,
    Freeze,
    DeathRay,
    Call,
    Quit,
    Help,
}

/// Every command. The first `SHORT` can be abbreviated, and the first match
/// wins, so the order matters: S is SRSCAN and M is MOVE. The rest are too
/// drastic to do by accident.
const COMMANDS: [(&str, Cmd); 36] = [
    ("srscan", Cmd::SrScan),
    ("lrscan", Cmd::LrScan),
    ("phasers", Cmd::Phasers),
    ("photons", Cmd::Photons),
    ("move", Cmd::Move),
    ("shields", Cmd::Shields),
    ("dock", Cmd::Dock),
    ("damages", Cmd::Damages),
    ("chart", Cmd::Chart),
    ("impulse", Cmd::Impulse),
    ("rest", Cmd::Rest),
    ("warp", Cmd::Warp),
    ("status", Cmd::Status),
    ("sensors", Cmd::Sensors),
    ("orbit", Cmd::Orbit),
    ("transport", Cmd::Transport),
    ("mine", Cmd::Mine),
    ("crystals", Cmd::Crystals),
    ("shuttle", Cmd::Shuttle),
    ("planets", Cmd::Planets),
    ("request", Cmd::Request),
    ("report", Cmd::Report),
    ("computer", Cmd::Computer),
    ("commands", Cmd::Commands),
    ("emexit", Cmd::EmExit),
    ("probe", Cmd::Probe),
    ("cloak", Cmd::Cloak),
    ("capture", Cmd::Capture),
    ("score", Cmd::Score),
    ("abandon", Cmd::Abandon),
    ("destruct", Cmd::Destruct),
    ("freeze", Cmd::Freeze),
    ("deathray", Cmd::DeathRay),
    ("call", Cmd::Call),
    ("quit", Cmd::Quit),
    ("help", Cmd::Help),
];
const SHORT: usize = 29;

const MANUAL: &str = include_str!("../assets/sst.doc");

impl Game {
    fn list_commands(&mut self, help_too: bool) {
        let rows = [
            "SRSCAN    MOVE      PHASERS   CALL",
            "STATUS    IMPULSE   PHOTONS   ABANDON",
            "LRSCAN    WARP      SHIELDS   DESTRUCT",
            "CHART     REST      DOCK      QUIT",
            "DAMAGES   REPORT    SENSORS   ORBIT",
            "TRANSPORT MINE      CRYSTALS  SHUTTLE",
            "PLANETS   REQUEST   DEATHRAY  FREEZE",
            "COMPUTER  EMEXIT    PROBE     COMMANDS",
            if help_too { "SCORE     CLOAK     CAPTURE   HELP" } else { "SCORE     CLOAK     CAPTURE" },
        ];
        let margin = if self.io.narrow() { "" } else { "   " };
        for row in rows {
            sayln!(self, "{margin}{row}");
        }
    }

    /// Wait for a command and work out which it is.
    fn command(&mut self) -> Cmd {
        loop {
            self.chew();
            self.io.skip(1);
            if let Some(m) = self.io.time_warning() {
                sayln!(self, "{YEL}[{m} minute{} left on the BBS. Your game will be saved.]{WHT}", s(m as i32));
            }
            say!(self, "{GRN}COMMAND{WHT}> ");
            if self.scan() == Token::End {
                continue;
            }
            let found = COMMANDS
                .iter()
                .enumerate()
                .find(|(i, (name, _))| *name == self.input.word || (*i < SHORT && self.isit(name)));
            if let Some((_, (_, cmd))) = found {
                return *cmd;
            }
            if self.skill <= 2 {
                sayln!(self, "{YEL}UNRECOGNIZED COMMAND{WHT}. {GRN}LEGAL COMMANDS ARE{WHT}:");
                self.list_commands(true);
            } else {
                sayln!(self, "{YEL}UNRECOGNIZED COMMAND{WHT}.");
            }
        }
    }

    /// Play until the game ends.
    pub fn makemoves(&mut self) {
        while !self.alldone {
            self.autosave();
            self.justin = false;
            self.time = 0.0;
            let mut hitme = false; // the enemy gets a turn
            match self.command() {
                Cmd::SrScan => self.srscan(),
                Cmd::LrScan => self.lrscan(),
                cmd @ (Cmd::Phasers | Cmd::Photons) => {
                    if cmd == Cmd::Phasers {
                        self.phasers();
                    } else {
                        self.photon();
                    }
                    if self.ididit {
                        // Romulans take firing from under a cloak as a breach
                        if self.iscloaked {
                            self.check_treaty();
                        }
                        hitme = true;
                    }
                }
                Cmd::Move => self.warp(),
                Cmd::Shields => {
                    self.shields();
                    if self.ididit {
                        self.attack(true);
                        self.shldchg = false;
                    }
                }
                Cmd::Dock => self.dock(),
                Cmd::Damages => self.dreprt(),
                Cmd::Chart => self.chart(false),
                Cmd::Impulse => self.impuls(),
                Cmd::Rest => {
                    self.waiting();
                    hitme = self.ididit;
                }
                Cmd::Warp => self.setwrp(),
                Cmd::Status => self.status_report(),
                Cmd::Sensors => self.sensor(),
                Cmd::Orbit => {
                    self.orbit();
                    hitme = self.ididit;
                }
                Cmd::Transport => self.beam(),
                Cmd::Mine => {
                    self.mine();
                    hitme = self.ididit;
                }
                Cmd::Crystals => self.usecrystals(),
                Cmd::Shuttle => {
                    self.shuttle();
                    hitme = self.ididit;
                }
                Cmd::Planets => self.preport(),
                Cmd::Request => self.request(),
                Cmd::Report => self.report(false),
                Cmd::Computer => self.eta(),
                Cmd::Commands => self.list_commands(true),
                Cmd::EmExit => self.emexit(),
                Cmd::Probe => self.probe(),
                Cmd::Cloak => {
                    self.cloak();
                    if self.iscloaking {
                        self.attack(true); // they can see us until it's done
                        self.iscloaking = false;
                        self.iscloaked = !self.alldone && self.damage[dev::CLOAK] == 0.0;
                    }
                }
                Cmd::Capture => {
                    self.capture();
                    hitme = self.ididit;
                }
                Cmd::Score => self.score(true),
                Cmd::Abandon => self.abandn(),
                Cmd::Destruct => self.dstrct(),
                Cmd::Freeze => {
                    self.freeze();
                    if self.skill > 3 {
                        sayln!(self, "WARNING--Frozen games produce no plaques!");
                    }
                }
                Cmd::DeathRay => {
                    self.deathray();
                    hitme = self.ididit;
                }
                Cmd::Call => self.help(),
                Cmd::Quit => self.alldone = true,
                Cmd::Help => self.manual(),
            }
            self.aftermath(hitme);
        }
    }

    /// Let time pass and the enemy take their turn.
    fn aftermath(&mut self, hitme: bool) {
        while !self.alldone {
            if self.time != 0.0 {
                self.events();
                if self.alldone {
                    return;
                }
            }
            if self.supernova_here() {
                self.atover(false);
                continue;
            }
            if self.nenhere == 0 {
                self.movetho();
            }
            if hitme && !self.justin {
                self.attack(true);
                if self.alldone {
                    return;
                }
                if self.supernova_here() {
                    self.atover(false);
                    continue;
                }
            }
            return;
        }
    }

    fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a game always serializes")
    }

    /// Become a saved game, keeping our connection to the caller.
    fn become_saved(&mut self, json: &str) -> bool {
        match serde_json::from_str::<Game>(json) {
            Ok(mut g) if g.rng.is_valid() => {
                g.io = std::mem::take(&mut self.io);
                g.store = std::mem::take(&mut self.store);
                g.coordfixed = self.coordfixed;
                g.io.wordy = g.skill <= 2;
                *self = g;
                true
            }
            Ok(_) => false,
            Err(e) => {
                self.store.log(&format!("can't read a saved game: {e}"));
                false
            }
        }
    }

    /// Keep the game on disk between commands, so a dropped carrier costs
    /// nothing.
    fn autosave(&mut self) {
        if let Err(e) = self.store.save_auto(&self.to_json()) {
            self.store.log(&format!("can't save: {e}"));
        }
    }

    /// If the last call ended partway through a game, offer it back.
    pub fn offer_unfinished(&mut self) -> bool {
        let Some(json) = self.store.load_auto() else { return false };
        sayln!(self, "Your last call ended in the middle of a game.");
        say!(self, "Do you want to pick up where you left off? ");
        if !self.ja() {
            return false;
        }
        if !self.become_saved(&json) {
            sayln!(self, "Sorry, that game can't be read.");
            return false;
        }
        self.report(false);
        true
    }

    pub fn freeze(&mut self) {
        let mut key = self.scan();
        if key == Token::End {
            say!(self, "File name (9 characters maximum): ");
            key = self.scan();
        }
        if key != Token::Word {
            self.huh();
            return;
        }
        self.chew();
        let name = self.input.word.clone();
        match self.store.freeze(&name, &self.to_json()) {
            Ok(name) => sayln!(self, "Game frozen as \"{name}\"."),
            Err(why) => sayln!(self, "Can't freeze the game: {why}."),
        }
    }

    pub fn thaw(&mut self) -> bool {
        let mut key = self.scan();
        if key == Token::End {
            let names = self.store.frozen();
            if names.is_empty() {
                sayln!(self, "You have no frozen games.");
                return false;
            }
            sayln!(self, "Your frozen games: {}", names.join(", "));
            say!(self, "File name: ");
            key = self.scan();
        }
        if key != Token::Word {
            self.huh();
            return false;
        }
        self.chew();
        let name = self.input.word.clone();
        let Some(json) = self.store.thaw(&name) else {
            sayln!(self, "Can't find game file {name}");
            return false;
        };
        if !self.become_saved(&json) {
            sayln!(self, "Game file {name} can't be read");
            return false;
        }
        true
    }

    /// Quick! A Klingon is approaching your terminal!
    fn emexit(&mut self) {
        self.io.clear();
        match self.store.freeze("emsave", &self.to_json()) {
            Ok(_) => {
                self.store.clear_auto();
                self.io.flush();
                std::process::exit(0);
            }
            Err(why) => sayln!(self, "Can't save the game: {why}."),
        }
    }

    /// The HELP command: look something up in the manual.
    fn manual(&mut self) {
        let mut key = self.scan();
        let topic = loop {
            if key == Token::End {
                say!(self, "Help on what command?");
                key = self.scan();
            }
            if key == Token::End {
                return;
            }
            if let Some((name, _)) = COMMANDS.iter().find(|(name, _)| *name == self.input.word) {
                break *name;
            }
            self.io.skip(1);
            sayln!(self, "Valid commands:");
            self.list_commands(false);
            self.chew();
            self.io.skip(1);
            key = Token::End;
        };
        let Some(lines) = manual_section(topic) else {
            sayln!(self, "{BLU}Spock{WHT}- \"Captain, there is no information on that command.\"");
            return;
        };
        self.io.skip(1);
        sayln!(self, "{BLU}Spock{WHT}- \"Captain, I've found the following information:\"");
        self.io.skip(1);
        if self.io.narrow() {
            for line in rejoin(&lines) {
                sayln!(self, "{line}");
            }
        } else {
            for line in lines {
                sayln!(self, "{line}");
            }
        }
    }
}

/// The manual's section on a command, from its "Mnemonic" line to the next
/// section's banner.
fn manual_section(command: &str) -> Option<Vec<&'static str>> {
    let start = if command == "commands" {
        " ABBREV".to_string()
    } else {
        format!("  Mnemonic:  {}", command.to_ascii_uppercase())
    };
    let is_page_number = |l: &str| l.len() > 60 && l.trim().parse::<u32>().is_ok();
    let mut lines: Vec<&str> = MANUAL
        .lines()
        .skip_while(|l| !l.starts_with(&start))
        .take_while(|l| !l.contains("******"))
        .filter(|l| !l.starts_with('\x0c') && !is_page_number(l))
        .collect();
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    (!lines.is_empty()).then_some(lines)
}

/// Put paragraphs back together so they can be wrapped for a narrow screen.
fn rejoin(lines: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false; // the last line runs on into this one
    for line in lines {
        let plain = !line.is_empty() && !line.starts_with("  ");
        match out.last_mut() {
            Some(last) if open && plain => {
                last.push(' ');
                last.push_str(line);
            }
            _ => out.push(line.to_string()),
        }
        open = plain && line.len() > 45;
    }
    out
}

/// Play games until the caller has had enough.
pub fn play(io: crate::term::Term, store: crate::store::Store, coordfixed: bool) -> ! {
    let mut g = Game::new(io, coordfixed);
    g.store = store;
    let mut resumed = g.offer_unfinished();
    loop {
        if !std::mem::take(&mut resumed) {
            g.setup();
        }
        let was_over = g.alldone; // a frozen game that had already finished
        if was_over {
            g.score(false);
        } else {
            g.makemoves();
        }
        g.store.clear_auto();
        g.io.skip(2);
        g.stars();
        g.io.skip(1);
        g.plaque();
        if g.tourn != 0 && !was_over {
            say!(g, "Do you want your score recorded?");
            if g.ja() {
                g.chew2();
                g.freeze();
            }
        }
        say!(g, "Do you want to play again?");
        if !g.ja() {
            farewell(&mut g.io);
        }
        let Game { io, store, .. } = g;
        g = Game::new(io, coordfixed);
        g.store = store;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::term::Term;

    fn game() -> Game {
        let mut g = Game::new(Term::default(), false);
        g.rng = Rng::seeded(7);
        g.skill = 2;
        g.length = 1;
        g.d.date = 2500.0;
        g.indate = 2500.0;
        g.d.remres = 1000.0;
        g.inresor = 1000.0;
        g.d.remkl = 1;
        g.inkling = 5;
        g.intime = 7.0;
        g
    }

    #[test]
    fn every_command_is_in_the_manual() {
        for (name, _) in COMMANDS {
            assert!(manual_section(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_saved_game_comes_back_the_same() {
        let mut g = game();
        g.energy = 1234.5678901234;
        g.quad[(3, 4)] = tile::KLINGON;
        let json = g.to_json();
        let mut h = game();
        assert!(h.become_saved(&json));
        assert_eq!(h.to_json(), json);
        assert_eq!(h.rand(), g.rand());
    }

    #[test]
    fn death_ray_can_win_the_game() {
        // Seeds vary the dice; whenever the ray works, that's the last Klingon.
        for seed in 1..40 {
            let mut g = game();
            g.rng = Rng::seeded(seed);
            (g.kx[1], g.ky[1], g.kpower[1]) = (2, 2, 400.0);
            (g.kx[2], g.ky[2], g.kpower[2]) = (5, 5, 400.0);
            g.quad[(2, 2)] = tile::KLINGON;
            g.quad[(5, 5)] = tile::ROMULAN;
            g.d.galaxy[(1, 1)] = 100;
            g.d.newstuf[(1, 1)] = 10;
            (g.klhere, g.irhere, g.nenhere) = (1, 1, 2);
            g.d.nromrem = 1;
            g.fire_death_ray(true);
            assert!(g.d.remkl >= 0);
            if g.d.remkl == 0 {
                assert!(g.gamewon, "seed {seed}");
            }
        }
    }

    #[test]
    fn a_full_quadrant_does_not_hang() {
        let mut g = game();
        for x in 1..=10 {
            for y in 1..=10 {
                g.quad[(x, y)] = tile::THING;
            }
        }
        assert_eq!(g.dropin(tile::BLACK_HOLE), None);
    }

    #[test]
    fn every_ending_can_be_told() {
        use crate::finish::End::*;
        let endings = [
            Won,
            OutOfTime,
            NoLifeSupport,
            NoEnergy,
            Battle,
            Barrier,
            Nova,
            Supernova,
            Abandoned,
            SelfDestruct,
            Materialize,
            OwnPhasers,
            LostInTransport,
            PlanetShot,
            PlanetNova,
            ShuttleSupernova,
            ShuttleBeamed,
            DeathRay,
            Tribbles,
            BlackHole,
        ];
        for end in endings {
            let mut g = game();
            g.finish(end);
            assert!(g.alldone);
        }
    }
}
