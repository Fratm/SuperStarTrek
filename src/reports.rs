//! Scans, charts and the ship's computer. From `reports.c`.

use crate::input::Token;
use crate::state::*;
use crate::text::*;

/// What REQUEST can ask for, by the start of the word.
const REQUESTS: [&str; 10] = ["da", "co", "po", "ls", "wa", "en", "to", "sh", "kl", "ti"];

impl Game {
    pub fn attakreport(&mut self) {
        if self.future[event::CDBAS] < NEVER {
            sayln!(self, "{RED}Starbase in{GRN}{} {RED}is currently under attack.", quadrant(self.batx, self.baty));
            sayln!(self, "It can hold out until Stardate {GRN}{:.1}{WHT}.", self.future[event::CDBAS]);
        }
        if self.isatb == 1 {
            sayln!(
                self,
                "{RED}Starbase in{GRN}{} {RED}is under Super-commander attack.",
                quadrant(self.d.isx, self.d.isy)
            );
            sayln!(self, "It can hold out until Stardate {GRN}{:.1}{WHT}.", self.future[event::SCDBAS]);
        }
    }

    /// The REPORT command. `thawing` adds the password.
    pub fn report(&mut self, thawing: bool) {
        self.chew();
        let thawed = if self.thawed { "thawed " } else { "" };
        let length = match self.length {
            1 => "short",
            2 => "medium",
            _ => "long",
        };
        let skill = ["", "novice", "fair", "good", "expert", "emeritus"][self.skill as usize];
        let tense = if self.alldone { "were" } else { "are now" };
        sayln!(self, "\nYou {tense} playing a {thawed}{length} {skill} game.");
        if self.skill > 3 && self.thawed && !self.alldone {
            sayln!(self, "No plaque is allowed.");
        }
        if self.tourn != 0 {
            sayln!(self, "This is tournament game {GRN}{}{WHT}.", self.tourn);
        }
        if thawing {
            sayln!(self, "Your secret password is \"{RED}{}{WHT}\"", self.passwd);
        }
        let kills = self.d.killk + self.d.killc + self.d.nsckill;
        say!(self, "{GRN}{kills}{WHT} of {GRN}{}{WHT} Klingon ships have been destroyed", self.inkling);
        if self.d.killc > 0 {
            sayln!(self, ", including {GRN}{}{WHT} Commander{}.", self.d.killc, s(self.d.killc));
        } else if kills > 0 {
            sayln!(self, ", but no Commanders.");
        } else {
            sayln!(self, ".");
        }
        if self.skill > 2 {
            sayln!(self, "The Super Commander has {}been destroyed.", if self.d.nscrem > 0 { "not " } else { "" });
        }
        let lost = self.inbase - self.d.rembase;
        match lost {
            0 => sayln!(self, "There are {GRN}{}{WHT} bases.", self.inbase),
            1 => sayln!(self, "There has been 1 base destroyed, {} remaining.", self.d.rembase),
            _ => sayln!(self, "There have been {lost} bases destroyed, {} remaining.", self.d.rembase),
        }
        if self.reports() || self.iseenit {
            self.attakreport();
            self.iseenit = true;
        }
        if self.casual > 0 {
            sayln!(
                self,
                "{GRN}{}{WHT} casualt{} suffered so far.",
                self.casual,
                if self.casual == 1 { "y" } else { "ies" }
            );
        }
        let brig = self.brigcapacity - self.d.brigfree;
        if brig > 0 {
            sayln!(self, "{GRN}{brig}{WHT} Klingon{} in brig.", s(brig));
        }
        if self.d.kcaptured > 0 {
            sayln!(
                self,
                "{GRN}{}{WHT} captured Klingon{} turned in to Star Fleet.",
                self.d.kcaptured,
                s(self.d.kcaptured)
            );
        }
        if self.nhelp > 0 {
            sayln!(
                self,
                "There {} {GRN}{}{WHT} call{} for help.",
                if self.nhelp == 1 { "was" } else { "were" },
                self.nhelp,
                s(self.nhelp)
            );
        }
        if self.ship == Ship::Enterprise {
            let n = if self.nprobes > 0 { self.nprobes.to_string() } else { "no".into() };
            sayln!(self, "You have {GRN}{n}{WHT} deep space probe{}.", s(self.nprobes));
        }
        if self.reports() && self.future[event::PROBE] != NEVER {
            let a = if self.isarmed { "An armed" } else { "A" };
            sayln!(self, "{a} deep space probe is in{}.", quadrant(self.probecx, self.probecy));
        }
        if self.icrystl {
            if self.cryprob <= 0.05 {
                sayln!(self, "Dilithium crystals aboard ship...not yet used.");
            } else {
                let used = (self.cryprob / 0.05).log2().round() as i32;
                sayln!(self, "Dilithium crystals have been used {GRN}{used}{WHT} time{}.", s(used));
            }
        }
        self.io.skip(1);
    }

    pub fn lrscan(&mut self) {
        self.chew();
        if self.damage[dev::LRSENS] == 0.0 {
            self.io.skip(1);
            say!(self, "Long-range scan for");
        } else if self.docked() {
            self.io.skip(1);
            say!(self, "Starbase's long-range scan for");
        } else {
            sayln!(self, "{RED}LONG-RANGE SENSORS DAMAGED{WHT}.");
            return;
        }
        sayln!(self, "{}", quadrant(self.quadx, self.quady));
        for row in -1..=1 {
            for col in -1..=1 {
                let (x, y) = if self.coordfixed {
                    (self.quadx + col, self.quady - row)
                } else {
                    (self.quadx + row, self.quady + col)
                };
                if (1..=8).contains(&x) && (1..=8).contains(&y) {
                    say!(self, "{:5}", self.d.galaxy[(x, y)]);
                    self.chart_quadrant(x, y);
                } else {
                    say!(self, "   -1");
                }
            }
            self.io.skip(1);
        }
    }

    /// The DAMAGES command.
    pub fn dreprt(&mut self) {
        self.chew();
        let mut any = false;
        for i in 1..=dev::COUNT {
            let hurt = self.damage[i];
            if hurt <= 0.0 {
                continue;
            }
            if !any {
                self.io.skip(1);
                sayln!(self, "DEVICE            -REPAIR TIMES-");
                sayln!(self, "                IN FLIGHT   DOCKED");
                any = true;
            }
            let name = dev::NAMES[i as usize];
            sayln!(self, "  {name:>16} {:8.2}  {:8.2}", hurt + 0.05, self.docfac * hurt + 0.005);
        }
        if !any {
            sayln!(self, "{GRN}All devices functional{WHT}.");
        }
    }

    /// The CHART command. `plain` is the short form that goes under a scan.
    pub fn chart(&mut self, plain: bool) {
        self.chew();
        self.io.skip(1);
        if self.stdamtim != NEVER && self.stdamtim != self.d.date && self.docked() {
            sayln!(self, "{BLU}Spock{WHT}-  \"I revised the Star Chart from the");
            sayln!(self, "  starbase's records.\"");
            self.io.skip(1);
        }
        if !plain {
            sayln!(self, "{MAG}STAR CHART FOR THE KNOWN GALAXY{WHT}");
        }
        if self.stdamtim != NEVER {
            if self.docked() {
                // Copy the base's chart. It won't keep updating without a radio.
                self.stdamtim = self.d.date;
                for i in 1..=8 {
                    for j in 1..=8 {
                        if self.starch[(i, j)] == 1 {
                            self.starch[(i, j)] = self.d.galaxy[(i, j)] + 1000;
                        }
                    }
                }
            } else {
                sayln!(self, "(Last surveillance update {GRN}{:.1}{WHT} stardates ago.)", self.d.date - self.stdamtim);
            }
        }
        let narrow = self.io.narrow();
        if narrow {
            sayln!(self, "      1   2   3   4   5   6   7   8");
            sayln!(self, "    --------------------------------");
        } else {
            if !plain {
                self.io.skip(1);
            }
            sayln!(self, "      1    2    3    4    5    6    7    8");
            sayln!(self, "    ----------------------------------------");
            if !plain {
                sayln!(self, "  -");
            }
        }
        for row in 1..=8 {
            let label = if self.coordfixed { 9 - row } else { row };
            say!(self, "{label} -");
            for col in 1..=8 {
                let at = if self.coordfixed { (col, label) } else { (label, col) };
                let count = match self.starch[at] {
                    ..=-1 => ".1.".to_string(), // a base, and that's all we know
                    0 => "...".into(),
                    1 => self.d.galaxy[at].to_string(),
                    seen => (seen - 1000).to_string(),
                };
                if narrow {
                    let count = if count == "1000" { "***" } else { &count }; // supernova
                    say!(self, "{count:>4}");
                } else {
                    say!(self, "{count:>5}");
                }
            }
            sayln!(self, "{}", if narrow { "" } else { "  -" });
        }
        if !plain {
            self.io.skip(1);
            sayln!(self, "{} is currently in{}", self.ship_name(), quadrant(self.quadx, self.quady));
        }
    }

    /// One line of the status report.
    fn status(&mut self, item: usize) -> (&'static str, String) {
        match item {
            1 => ("Stardate", format!("{:.1}", self.d.date)),
            2 => {
                if !self.docked() {
                    self.newcnd();
                }
                let mut c = match self.condit {
                    Cond::Red => format!("{RED}RED{WHT}"),
                    Cond::Green => format!("{GRN}GREEN{WHT}"),
                    Cond::Yellow => format!("{YEL}YELLOW{WHT}"),
                    Cond::Docked => "DOCKED".into(),
                };
                if self.iscloaked {
                    c += &format!(", {BLU}CLOAKED{WHT}");
                }
                ("Condition", c)
            }
            3 => ("Position", format!("{} - {}, {} - {}", self.quadx, self.quady, self.sectx, self.secty)),
            4 => {
                let text = if self.damage[dev::LIFSUP] == 0.0 {
                    format!("{GRN}ACTIVE{WHT}")
                } else if self.docked() {
                    format!("{RED}DAMAGED{WHT}, supported by starbase")
                } else {
                    format!("{RED}DAMAGED{WHT}, reserves={:4.2}", self.lsupres)
                };
                ("Life Support", text)
            }
            5 => ("Warp Factor", format!("{:.1}", self.warpfac)),
            6 => ("Energy", format!("{:.2}", self.energy)),
            7 => ("Torpedoes", self.torps.to_string()),
            8 => {
                let how = if self.damage[dev::SHIELD] != 0.0 {
                    format!("{RED}DAMAGED{WHT}")
                } else if self.shldup {
                    format!("{GRN}UP{WHT}")
                } else {
                    format!("{BLU}DOWN{WHT}")
                };
                let percent = (100.0 * self.shield / self.inshld + 0.5) as i32;
                ("Shields", format!("{how}, {percent}% {:.1} units", self.shield))
            }
            9 => ("Klingons Left", self.d.remkl.to_string()),
            _ => ("Time Left", format!("{:.2}", self.d.remtime)),
        }
    }

    fn say_status(&mut self, item: usize) {
        let (name, value) = self.status(item);
        let pad = 14usize.saturating_sub(name.len());
        say!(self, " {BLD}{name}{OFF}{:pad$}{value}", "");
    }

    /// The STATUS command.
    pub fn status_report(&mut self) {
        self.chew();
        self.io.skip(1);
        for item in 1..=10 {
            self.say_status(item);
            self.io.skip(1);
        }
    }

    /// The REQUEST command: one line of the status report.
    pub fn request(&mut self) {
        while self.scan() == Token::End {
            say!(self, "Information desired? ");
        }
        self.chew();
        let word: String = self.input.word.chars().take(2).collect();
        let Some(i) = REQUESTS.iter().position(|r| r.starts_with(&word)) else {
            sayln!(
                self,
                "{YEL}UNRECOGNIZED REQUEST{WHT}. {GRN}Legal requests are{WHT}:\n  \
                 date, condition, position, lsupport, warpfactor,\n  \
                 energy, torpedoes, shields, klingons, time."
            );
            return;
        };
        self.io.skip(1);
        self.say_status(i + 1);
        self.io.skip(1);
    }

    /// The SRSCAN command.
    pub fn srscan(&mut self) {
        let mut good = true;
        if self.damage[dev::SRSENS] != 0.0 {
            good = self.docked();
            if good {
                sayln!(self, "[Using starbase's sensors]");
            } else {
                sayln!(self, "{RED}SHORT-RANGE SENSORS DAMAGED{WHT}");
            }
        }
        if good {
            self.chart_quadrant(self.quadx, self.quady);
        }
        self.scan();
        let with_chart = self.isit("chart");
        let with_status = !self.isit("no");
        self.chew();
        // On a C64 the status goes underneath
        let beside = with_status && !self.io.narrow();
        sayln!(self, "\n    1 2 3 4 5 6 7 8 9 10");
        for row in 1..=10 {
            let label = if self.coordfixed { 11 - row } else { row };
            say!(self, "{label:2}  ");
            for col in 1..=10 {
                let (x, y) = if self.coordfixed { (col, label) } else { (label, col) };
                let near = (x - self.sectx).abs() <= 1 && (y - self.secty).abs() <= 1;
                say!(self, "{} ", if good || near { self.quad[(x, y)] as char } else { '-' });
            }
            if beside {
                self.say_status(row as usize);
            }
            self.io.skip(1);
        }
        if with_status && !beside {
            for item in 1..=10 {
                self.say_status(item);
                self.io.skip(1);
            }
        }
        if with_chart {
            self.chart(true);
        }
    }

    /// A warp factor the computer will work with.
    fn scan_warp(&mut self) -> Option<f64> {
        let w = self.num();
        if (1.0..=10.0).contains(&w) {
            return Some(w);
        }
        self.huh();
        None
    }

    /// The COMPUTER command: how long, how fast, and will we get there.
    pub fn eta(&mut self) {
        if self.damage[dev::COMPTR] != 0.0 {
            sayln!(self, "{RED}COMPUTER DAMAGED, USE A POCKET CALCULATOR{WHT}.");
            self.io.skip(1);
            return;
        }
        let mut prompted = false;
        let mut key = self.scan();
        if key != Token::Number {
            prompted = true;
            self.chew();
            say!(self, "Destination quadrant and/or sector? ");
            key = self.scan();
        }
        let mut n = Vec::new();
        while key == Token::Number && n.len() < 4 {
            n.push(self.whole());
            if n.len() < 4 {
                key = self.scan();
            }
        }
        let (qx, qy, sx, sy) = match n[..] {
            [qx, qy, sx, sy] => (qx, qy, sx, sy),
            [sx, sy] => (self.quadx, self.quady, sx, sy),
            _ => {
                self.huh();
                return;
            }
        };
        if !(1..=8).contains(&qx) || !(1..=8).contains(&qy) || !(1..=10).contains(&sx) || !(1..=10).contains(&sy) {
            self.huh();
            return;
        }
        let dx = (qx - self.quadx) as f64 + 0.1 * (sx - self.sectx) as f64;
        let dy = (qy - self.quady) as f64 + 0.1 * (sy - self.secty) as f64;
        let dist = (square(dx) + square(dy)).sqrt();
        if prompted {
            sayln!(self, "Answer \"no\" if you don't know the value:");
        }
        let mut chosen = false; // they picked the warp factor, not the time
        let mut warp = loop {
            self.chew();
            say!(self, "Time or arrival date? ");
            if self.scan() == Token::Number {
                let mut time = self.num();
                if time > self.d.date {
                    time -= self.d.date; // it was a stardate
                }
                let warp =
                    if time <= 1e-10 { 99.0 } else { (((10.0 * dist / time).sqrt() * 10.0).floor() + 1.0) / 10.0 };
                if warp > 10.0 {
                    sayln!(self, "{YEL}We'll never make it, sir{WHT}.");
                    self.chew();
                    return;
                }
                break warp.max(1.0);
            }
            self.chew();
            say!(self, "Warp factor? ");
            if self.scan() == Token::Number {
                chosen = true;
                let Some(w) = self.scan_warp() else { return };
                break w;
            }
            sayln!(self, "{MAG}Captain, certainly you can give me one of these{WHT}.");
        };
        loop {
            self.chew();
            let time = 10.0 * dist / square(warp);
            let arrive = self.d.date + time;
            let mut power = dist * warp * warp * warp * if self.shldup { 2.0 } else { 1.0 };
            let mut possible = true;
            if power >= self.energy {
                sayln!(self, "{RED}Insufficient energy, sir: we would need {GRN}{power:.1} {RED}units{WHT}.");
                if !self.shldup || power > self.energy * 2.0 {
                    if !chosen {
                        return;
                    }
                    possible = false;
                } else {
                    sayln!(self, "But if you lower your shields,");
                    say!(self, "remaining");
                    power /= 2.0;
                }
            } else {
                say!(self, "Remaining");
            }
            if possible {
                sayln!(self, " energy will be {:.1}.", self.energy - power);
                if chosen {
                    sayln!(self, "{YEL}And we will arrive at stardate {GRN}{arrive:.1}{WHT}.");
                } else if warp == 1.0 {
                    sayln!(self, "{GRN}Any warp speed is adequate{WHT}.");
                } else {
                    sayln!(self, "{YEL}Minimum warp needed is {GRN}{warp:.2}");
                    sayln!(self, "{YEL}and we will arrive at stardate {GRN}{arrive:.2}{WHT}.");
                }
                if self.d.remtime < time {
                    sayln!(self, "{RED}Unfortunately, the Federation will be destroyed by then{WHT}.");
                }
                if warp > 6.0 {
                    sayln!(self, "{YEL}You'll be taking risks at that speed, Captain{WHT}");
                }
                let sc = self.isatb == 1 && (self.d.isx, self.d.isy) == (qx, qy) && self.future[event::SCDBAS] < arrive;
                let com = (self.batx, self.baty) == (qx, qy) && self.future[event::CDBAS] < arrive;
                if sc || com {
                    sayln!(self, "{RED}The starbase there will be destroyed by then{WHT}.");
                }
            }
            say!(self, "New warp factor to try? ");
            if self.scan() != Token::Number {
                self.chew();
                self.io.skip(1);
                return;
            }
            chosen = true;
            let Some(w) = self.scan_warp() else { return };
            warp = w;
        }
    }
}
