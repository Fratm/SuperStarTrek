//! How it ends: self-destruct, last words, and the score. From `finish.c`.

use crate::state::*;
use crate::text::*;

/// How the game ended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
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
}

impl Game {
    pub fn dstrct(&mut self) {
        self.chew();
        if self.damage[dev::COMPTR] != 0.0 {
            sayln!(self, "{YEL}Computer damaged; cannot execute destruct sequence{WHT}.");
            return;
        }
        self.io.skip(1);
        slowly!(self, "{BLU}---WORKING---");
        self.io.skip(1);
        sayln!(self, "{MAG}SELF-DESTRUCT-SEQUENCE-ACTIVATED{WHT}");
        self.count_down(10, 6, 3);
        sayln!(self, "ENTER-CORRECT-PASSWORD-TO-CONTINUE-");
        sayln!(self, "SELF-DESTRUCT-SEQUENCE-OTHERWISE-");
        sayln!(self, "SELF-DESTRUCT-SEQUENCE-WILL-BE-ABORTED");
        self.scan();
        self.chew();
        if self.input.word != self.passwd {
            slowly!(self, "PASSWORD-REJECTED;");
            self.io.skip(1);
            sayln!(self, "CONTINUITY-EFFECTED");
            self.io.skip(1);
            return;
        }
        slowly!(self, "PASSWORD-ACCEPTED");
        self.io.skip(1);
        self.count_down(5, 1, 19);
        if self.rand() < 0.15 {
            slowly!(self, "GOODBYE-CRUEL-WORLD");
            self.io.skip(1);
        }
        self.io.skip(2);
        self.kaboom();
    }

    /// Numbers marching across the screen.
    fn count_down(&mut self, from: usize, to: usize, indent: usize) {
        for (i, n) in (to..=from).rev().enumerate() {
            let column = indent + 3 * i + if from == 10 && n < 10 { 1 } else { 0 };
            slowly!(self, "{:column$}{n}", "");
            self.io.skip(1);
        }
    }

    pub fn kaboom(&mut self) {
        self.stars();
        if self.ship == Ship::Enterprise {
            slowly!(self, "***");
        }
        slowly!(self, "{YEL}********* Entropy of ");
        say!(self, "{}", self.ship_name());
        slowly!(self, " maximized *********{WHT}");
        self.io.skip(1);
        self.stars();
        self.io.skip(1);
        // Take as many with you as you can
        let whammo = 25.0 * self.energy;
        let mut l = 1;
        while l <= self.nenhere {
            let before = self.nenhere;
            if self.kpower[l] * self.kdist[l] <= whammo {
                let (x, y) = (self.kx[l], self.ky[l]);
                self.deadkl(x, y, self.quad[(x, y)], x, y);
            }
            if self.nenhere == before {
                l += 1;
            }
        }
        self.finish(End::SelfDestruct);
    }

    /// The game is over. Say why, and give the score.
    pub fn finish(&mut self, how: End) {
        self.alldone = true;
        self.unscored = true;
        self.store.clear_auto(); // no coming back from this
        self.io.skip(3);
        sayln!(self, "It is stardate {:.1} .\n", self.d.date);
        if how == End::Won {
            self.victory();
            return;
        }
        if how == End::OutOfTime {
            let guilty = self.d.remkl as f64 * 3.0 <= self.inkling as f64;
            let verdict = if guilty {
                "found guilty and\nsentenced to death by slow torture."
            } else {
                "acquitted.\n\nLIVE LONG AND PROSPER."
            };
            self.paragraph(&format!(
                "Your time has run out and the Federation has been\n\
                 conquered.  Your starship is now Klingon property,\n\
                 and you are put on trial as a war criminal.  On the\n\
                 basis of your record, you are {verdict}"
            ));
            self.alive &= !guilty;
            self.score(false);
            return;
        }
        let ship = self.ship_name();
        let last_words = match how {
            End::Won | End::OutOfTime => unreachable!("dealt with above"),
            End::NoLifeSupport => "Your life support reserves have run out, and\n\
                 you die of thirst, starvation, and asphyxiation.\n\
                 Your starship is a derelict in space."
                .into(),
            End::NoEnergy => "Your energy supply is exhausted.\n\n\
                 Your starship is a derelict in space."
                .into(),
            End::Battle => format!(
                "The {ship} has been destroyed in battle.\n\n\
                 Dulce et decorum est pro patria mori."
            ),
            End::Barrier => "You have made three attempts to cross the negative energy\n\
                 barrier which surrounds the galaxy.\n\n\
                 Your navigation is abominable."
                .into(),
            End::Nova => "Your starship has been destroyed by a nova.\n\
                 That was a great shot.\n"
                .into(),
            End::Supernova => format!(
                "The {ship} has been fried by a supernova.\n\
                 ...Not even cinders remain..."
            ),
            End::Abandoned => "You have been captured by the Klingons. If you still\n\
                 had a starbase to be returned to, you would have been\n\
                 repatriated and given another chance. Since you have\n\
                 no starbases, you will be mercilessly tortured to death."
                .into(),
            End::SelfDestruct => "Your starship is now an expanding cloud of subatomic particles".into(),
            End::Materialize => "Starbase was unable to re-materialize your starship.\n\
                 Sic transit gloria mundi"
                .into(),
            End::OwnPhasers => format!("The {ship} has been cremated by its own phasers."),
            End::LostInTransport => "You and your landing party have been\n\
                 converted to energy, dissipating through space."
                .into(),
            End::PlanetShot => "You and your mining party perish.\n\n\
                 That was a great shot.\n"
                .into(),
            End::PlanetNova | End::ShuttleSupernova => format!(
                "{}You and your mining party are atomized.\n\n\
                 Mr. Spock takes command of the {ship} and\n\
                 joins the Romulans, raining terror on the Federation.",
                if how == End::ShuttleSupernova {
                    "The Galileo is instantly annihilated by the supernova.\n"
                } else {
                    ""
                }
            ),
            End::ShuttleBeamed => format!(
                "The shuttle craft Galileo is also caught,\n\
                 and breaks up under the strain.\n\n\
                 Your debris is scattered for millions of miles.\n\
                 Without your leadership, the {ship} is destroyed."
            ),
            End::DeathRay => "The mutants attack and kill Spock.\n\
                 Your ship is captured by Klingons, and\n\
                 your crew is put on display in a Klingon zoo."
                .into(),
            End::Tribbles => "Tribbles consume all remaining water,\n\
                 food, and oxygen on your ship.\n\n\
                 You die of thirst, starvation, and asphyxiation.\n\
                 Your starship is a derelict in space."
                .into(),
            End::BlackHole => "Your ship is drawn to the center of the black hole.\n\
                 You are crushed into extremely dense matter."
                .into(),
        };
        self.paragraph(&last_words);
        if how == End::Barrier {
            self.score(false);
            return;
        }
        if self.iscloaked {
            sayln!(self, "Your ship was cloaked so your subspace radio did not receive anything.");
            sayln!(self, "You may have missed some warning messages.");
            self.io.skip(1);
        }
        self.ship = match self.ship {
            Ship::Enterprise => Ship::FaerieQueene,
            _ => Ship::Lost,
        };
        self.alive = false;
        if self.d.remkl == 0 {
            sayln!(self, "Since you took the last Klingon with you, you are a");
            sayln!(self, "martyr and a hero. Someday maybe they'll erect a");
            sayln!(self, "statue in your memory. Rest in peace, and try not");
            sayln!(self, "to think about pigeons.");
            self.gamewon = true;
        } else {
            let goodies = self.d.remres / self.inresor;
            let baddies =
                (self.d.remkl as f64 + 2.0 * self.d.remcom as f64) / (self.inkling as f64 + 2.0 * self.incom as f64);
            if goodies / baddies >= 1.0 + 0.5 * self.rand() {
                sayln!(self, "As a result of your actions, a treaty with the Klingon");
                sayln!(self, "Empire has been signed. The terms of the treaty are");
                if goodies / baddies >= 3.0 + self.rand() {
                    sayln!(self, "favorable to the Federation.");
                    self.io.skip(1);
                    sayln!(self, "Congratulations!");
                } else {
                    sayln!(self, "highly unfavorable to the Federation.");
                }
            } else {
                sayln!(self, "The Federation will be destroyed.");
            }
        }
        self.score(false);
    }

    fn victory(&mut self) {
        if self.d.nromrem != 0 {
            sayln!(self, "The remaining {GRN}{}{WHT} Romulans surrender to Starfleet Command.", self.d.nromrem);
        }
        sayln!(self, "You have smashed the Klingon invasion fleet and saved");
        sayln!(self, "the Federation.");
        let brig = self.brigcapacity - self.d.brigfree;
        if self.alive && brig > 0 {
            self.d.kcaptured += brig;
            sayln!(self, "The {GRN}{brig}{WHT} captured Klingons are transferred to Star Fleet Command.");
        }
        self.gamewon = true;
        if !self.alive {
            self.score(false);
            return;
        }
        let mut badpt = 5.0 * self.d.starkl as f64
            + self.casual as f64
            + 10.0 * self.d.nplankl as f64
            + 45.0 * self.nhelp as f64
            + 100.0 * self.d.basekl as f64;
        badpt += match self.ship {
            Ship::Enterprise => 0.0,
            Ship::FaerieQueene => 100.0,
            Ship::Lost => 200.0,
        };
        if badpt < 100.0 {
            badpt = 0.0; // close enough!
        }
        let took = self.d.date - self.indate;
        let kills = (self.d.killk + self.d.killc + self.d.nsckill) as f64;
        let skill = self.skill as f64;
        let promoted = took < 5.0 || kills / took >= 0.1 * skill * (skill + 1.0) + 0.1 + 0.008 * badpt;
        if promoted {
            self.promotion();
        }
        self.io.skip(1);
        sayln!(self, "{BLU}LIVE LONG AND PROSPER.{WHT}");
        let citation = promoted && self.skill > 3 && !self.thawed;
        self.score(false);
        if citation {
            self.citation = true;
        }
    }

    fn promotion(&mut self) {
        self.io.skip(1);
        sayln!(self, "In fact, you have done so well that Starfleet Command");
        match self.skill {
            1 => sayln!(self, "promotes you one step in rank from \"Novice\" to \"Fair\"."),
            2 => sayln!(self, "promotes you one step in rank from \"Fair\" to \"Good\"."),
            3 => sayln!(self, "promotes you one step in rank from \"Good\" to \"Expert\"."),
            4 => {
                sayln!(self, "promotes you to Commodore Emeritus.");
                self.io.skip(1);
                sayln!(self, "Now that you think you're really good, try playing");
                sayln!(self, "the \"Emeritus\" game. It will splatter your ego.");
            }
            _ => {
                sayln!(self, "\nComputer-  ERROR-ERROR-ERROR-ERROR\n");
                sayln!(self, "  YOUR-SKILL-HAS-EXCEEDED-THE-CAPACITY-OF-THIS-PROGRAM");
                sayln!(self, "  THIS-PROGRAM-MUST-SURVIVE");
                sayln!(self, "  THIS-PROGRAM-MUST-SURVIVE");
                sayln!(self, "  THIS-PROGRAM-MUST-SURVIVE");
                sayln!(self, "  THIS-PROGRAM-MUST?- MUST ? - SUR? ? -?  VI\n");
                sayln!(self, "Now you can retire and write your own Star Trek game!\n");
            }
        }
        if self.skill > 3 && self.thawed {
            sayln!(self, "You cannot get a citation, since this was a frozen game.");
        }
    }

    fn kill_rate(&self) -> f64 {
        let mut took = self.d.date - self.indate;
        if (took == 0.0 || self.d.remkl != 0) && took < 5.0 {
            took = 5.0;
        }
        (self.d.killc + self.d.killk + self.d.nsckill) as f64 / took
    }

    /// Everything that counts, as (how many, singular, plural, points).
    fn tally(&self, in_game: bool) -> Vec<(i32, &'static str, &'static str, i32)> {
        let ships_lost = match self.ship {
            Ship::Enterprise => 0,
            Ship::FaerieQueene => 1,
            Ship::Lost => 2,
        };
        // They only surrender if you win
        let captured = if self.gamewon && !in_game { self.d.nromrem } else { 0 };
        let d = &self.d;
        vec![
            (d.nromkl, "Romulan ship destroyed", "Romulan ships destroyed", 20),
            (captured, "Romulan ship captured", "Romulan ships captured", 1),
            (d.killk, "ordinary Klingon ship destroyed", "ordinary Klingon ships destroyed", 10),
            (d.killc, "Klingon Commander ship destroyed", "Klingon Commander ships destroyed", 50),
            (d.nsckill, "Super-Commander ship destroyed", "Super-Commander ships destroyed", 200),
            (d.kcaptured, "Klingon captured", "Klingons captured", 3),
            (d.starkl, "star destroyed by your action", "stars destroyed by your action", -5),
            (d.nplankl, "planet destroyed by your action", "planets destroyed by your action", -10),
            (d.basekl, "base destroyed by your action", "bases destroyed by your action", -100),
            (self.nhelp, "call for help from starbase", "calls for help from starbase", -45),
            (self.casual, "casualty incurred", "casualties incurred", -1),
            (ships_lost, "ship lost or destroyed", "ships lost or destroyed", -100),
            (self.ncviol, "Treaty of Algeron violation", "Treaty of Algeron violations", -100),
        ]
    }

    fn rate_points(&self) -> i32 {
        (500.0 * self.kill_rate() + 0.5) as i32
    }

    fn win_bonus(&self) -> i32 {
        if self.gamewon {
            100 * self.skill
        } else {
            0
        }
    }

    fn total_score(&self, in_game: bool) -> i32 {
        self.tally(in_game).iter().map(|(n, _, _, pts)| n * pts).sum::<i32>() + self.rate_points() + self.win_bonus()
            - if self.alive { 0 } else { 200 }
    }

    fn score_line(&mut self, count: &str, what: &str, points: i32) {
        // 48 columns, or squeezed onto a C64 screen
        let label = if self.io.narrow() { self.io.width().saturating_sub(11) } else { 36 };
        if what.len() < label {
            sayln!(self, "{GRN}{count:>6}{WHT} {what:<w$}{GRN}{points:5}{WHT}", w = label - 1);
        } else {
            sayln!(self, "{GRN}{count:>6}{WHT} {what}");
            sayln!(self, "{:w$}{GRN}{points:5}{WHT}", "", w = label + 6);
        }
    }

    /// The SCORE command, and the reckoning at the end.
    pub fn score(&mut self, in_game: bool) {
        if !in_game && std::mem::take(&mut self.unscored) {
            // Before the first pause, in case they hang up on it
            self.record_score(self.total_score(false));
        }
        if !in_game && !self.iscloaked {
            self.io.more();
        }
        self.io.skip(2);
        sayln!(self, "{}", if in_game { "Your score so far --" } else { "Your score --" });
        for (i, (n, one, many, pts)) in self.tally(in_game).into_iter().enumerate() {
            if i == 5 && self.rate_points() != 0 {
                let rate = format!("{:.2}", self.kill_rate());
                self.score_line(&rate, "Klingons per stardate", self.rate_points());
            }
            if n != 0 {
                self.score_line(&n.to_string(), if n > 1 { many } else { one }, n * pts);
            }
        }
        let narrow = self.io.narrow();
        let total_at = if narrow { self.io.width().saturating_sub(5) } else { 42 };
        if !self.alive {
            sayln!(
                self,
                "{:<total_at$}{:5}",
                if narrow { "Penalty for getting killed" } else { "Penalty for getting yourself killed" },
                -200
            );
        }
        if self.gamewon {
            self.io.skip(1);
            let game = ["", "Novice", "Fair", "Good", "Expert", "Emeritus"][self.skill as usize];
            sayln!(self, "{:<total_at$}{GRN}{:5}{WHT}", format!("Bonus for winning {game} game"), self.win_bonus());
        }
        self.io.skip(2);
        sayln!(self, "{:<total_at$}{GRN}{:5}{WHT}", "TOTAL SCORE", self.total_score(in_game));
        if in_game && self.skill < 3 {
            sayln!(self, "{MAG}REMEMBER--The score doesn't really matter until the mission is accomplished!{WHT}");
        }
    }

    /// Offer the plaque for winning at the top levels. The C version asked for
    /// a file name to write it to, which on a BBS would let any caller
    /// overwrite the sysop's files, so here the sysop's folder gets it.
    pub fn plaque(&mut self) {
        if !std::mem::take(&mut self.citation) {
            return;
        }
        self.io.skip(2);
        sayln!(self, "Do you want your Commodore Emeritus Citation printed?");
        say!(self, "(It needs a 132 column printer.)");
        if !self.ja() {
            return;
        }
        let name = self.store.handle().chars().take(30).collect::<String>();
        let level = if self.skill == 4 { " Expert level" } else { "Emeritus level" };
        let text = include_str!("../assets/plaque.txt")
            .replace("{NAME}", &format!("{:w$}{name}", "", w = 64 - name.len() / 2))
            .replace("{LEVEL}", level)
            .replace("{DATE}", &crate::store::today())
            .replace("{SCORE}", &self.total_score(false).to_string())
            .replace("{RATE}", &format!("{:.2}", self.kill_rate()));
        match self.store.save_plaque(&text) {
            Ok(file) => sayln!(self, "Your citation is ready. The sysop has it as {file}."),
            Err(_) => sayln!(self, "Starfleet's printer is jammed. Ask the sysop about your citation."),
        }
    }
}
