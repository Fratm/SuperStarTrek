//! Starting a game, and filling a quadrant when the ship enters it.
//! From `setup.c`.

use crate::input::Token;
use crate::rng::Rng;
use crate::state::*;
use crate::text::*;

impl Game {
    /// Ask what kind of game to play and get it ready. Returns true for a
    /// frozen game, which is ready already.
    fn choose(&mut self) -> bool {
        loop {
            say!(
                self,
                "Would you like a {BLD}regular{OFF}, {BLD}tournament{OFF}, or {BLD}frozen{OFF} game? (or {BLD}scores{OFF} or {BLD}quit{OFF}): "
            );
            self.scan();
            if self.input.word.is_empty() {
                continue;
            }
            if self.isit("tournament") {
                while self.scan() == Token::End {
                    say!(self, "Type in tournament number-");
                }
                self.tourn = self.num() as i32;
                if self.tourn == 0 {
                    self.chew();
                    continue;
                }
                self.rng = Rng::seeded(self.tourn as u32);
                break;
            }
            if self.isit("frozen") {
                if !self.thaw() {
                    continue;
                }
                self.rng = Rng::from_clock();
                if !self.alldone {
                    self.thawed = true; // no plaque
                }
                self.report(true);
                return true;
            }
            if self.isit("scores") {
                self.chew();
                self.io.skip(1);
                self.leaderboard(0);
                continue;
            }
            if self.isit("quit") {
                farewell(&mut self.io);
            }
            if self.isit("regular") {
                self.io.skip(2);
                break;
            }
            sayln!(self, "What is \"{}\"?", self.input.word);
            self.chew();
        }
        while self.length == 0 || self.skill == 0 {
            if self.scan() == Token::Word {
                let lengths = [("short", 1), ("medium", 2), ("long", 4)];
                let skills = [("novice", 1), ("fair", 2), ("good", 3), ("expert", 4), ("emeritus", 5)];
                if let Some((_, n)) = lengths.iter().find(|(w, _)| self.isit(w)) {
                    self.length = *n;
                } else if let Some((_, n)) = skills.iter().find(|(w, _)| self.isit(w)) {
                    self.skill = *n;
                } else {
                    sayln!(self, "What is \"{}\"?", self.input.word);
                }
            } else {
                self.chew();
                if self.length == 0 {
                    say!(self, "Would you like a {BLD}Short{OFF}, {BLD}Medium{OFF}, or {BLD}Long{OFF} game? ");
                } else {
                    say!(
                        self,
                        "Are you a {BLD}Novice{OFF}, {BLD}Fair{OFF}, {BLD}Good{OFF}, {BLD}Expert{OFF}, or {BLD}Emeritus{OFF} player?"
                    );
                }
            }
        }
        loop {
            self.scan();
            self.passwd = self.input.word.clone();
            self.chew();
            if !self.passwd.is_empty() {
                break;
            }
            say!(self, "Please type in a secret password (9 characters maximum)-");
        }

        // How many of everything
        let skill = self.skill as f64;
        self.damfac = 0.5 * skill;
        self.d.rembase = (3.0 * self.rand() + 2.0) as i32;
        self.inbase = self.d.rembase;
        self.inplan = ((PLNETMAX / 2) as f64 + (PLNETMAX / 2 + 1) as f64 * self.rand()) as i32;
        self.d.nromrem = ((2.0 + self.rand()) * skill) as i32;
        self.d.nscrem = (self.skill > 2) as i32;
        self.d.remtime = 7.0 * self.length as f64;
        self.intime = self.d.remtime;
        self.inkling = (2.0 * self.intime * ((skill + 1.0 - 2.0 * self.rand()) * skill * 0.1 + 0.15)) as i32;
        self.d.remkl = self.inkling;
        self.incom = ((skill + 0.0625 * self.inkling as f64 * self.rand()) as i32).min(10);
        self.d.remcom = self.incom;
        self.inresor = (self.inkling + 4 * self.incom) as f64 * self.intime;
        self.d.remres = self.inresor;
        if self.inkling > 50 {
            self.d.rembase += 1;
            self.inbase = self.d.rembase;
        }
        self.d.brigfree = self.brigcapacity;
        false
    }

    pub fn setup(&mut self) {
        if self.choose() {
            return;
        }
        self.io.wordy = self.skill <= 2;
        (self.quadx, self.quady) = self.iran8();
        (self.sectx, self.secty) = self.iran10();
        self.nprobes = (3.0 * self.rand() + 2.0) as i32;
        self.d.date = 100.0 * (31.0 * self.rand() + 20.0).floor();
        self.indate = self.d.date;

        let date = self.d.date;
        self.future[event::SUPERNOVA] = date + self.expran(0.5 * self.intime);
        self.future[event::TBEAM] = date + self.expran(1.5 * (self.intime / self.d.remcom as f64));
        self.future[event::SNAPSHOT] = date + 1.0 + self.rand(); // early, so time warps work
        self.future[event::BATTAK] = date + self.expran(0.3 * self.intime);
        if self.d.nscrem > 0 {
            self.future[event::SCMOVE] = date + 0.2777;
        }

        // Stars
        for i in 1..=8 {
            for j in 1..=8 {
                self.d.galaxy[(i, j)] = (self.rand() * 9.0 + 1.0) as i32;
            }
        }
        // Bases, spread out somewhat
        for i in 1..=self.inbase {
            let (x, y) = 'place: loop {
                let (x, y) = self.iran8();
                if self.d.galaxy[(x, y)] >= 10 {
                    continue;
                }
                for j in (1..i).rev() {
                    let distq = square((x - self.d.baseqx[j]) as f64) + square((y - self.d.baseqy[j]) as f64);
                    if distq < 6.0 * (6 - self.inbase) as f64 && self.rand() < 0.75 {
                        continue 'place;
                    }
                }
                break (x, y);
            };
            self.d.baseqx[i] = x;
            self.d.baseqy[i] = y;
            self.starch[(x, y)] = -1;
            self.d.galaxy[(x, y)] += 10;
        }
        // Ordinary Klingons, in clumps of up to 9
        let mut left = self.inkling - self.incom - self.d.nscrem;
        let clumper = ((0.25 * self.skill as f64 * (9.0 - self.length as f64) + 1.0) as i32).min(9);
        loop {
            let r = self.rand();
            let clump = (((1.0 - r * r) * clumper as f64) as i32).min(left);
            left -= clump;
            let at = loop {
                let at = self.iran8();
                if self.d.galaxy[at] + clump * 100 < 1000 {
                    break at;
                }
            };
            self.d.galaxy[at] += clump * 100;
            if left <= 0 {
                break;
            }
        }
        // Commanders, by preference where there are Klingons already
        for i in 1..=self.incom {
            let (x, y) = loop {
                let (x, y) = self.iran8();
                if (self.d.galaxy[(x, y)] < 99 && self.rand() < 0.75) || self.d.galaxy[(x, y)] > 899 {
                    continue;
                }
                if (1..i).all(|j| self.d.cx[j] != x || self.d.cy[j] != y) {
                    break (x, y);
                }
            };
            self.d.galaxy[(x, y)] += 100;
            self.d.cx[i] = x;
            self.d.cy[i] = y;
        }
        // Planets
        for i in 1..=self.inplan {
            let (x, y) = loop {
                let at = self.iran8();
                if self.d.newstuf[at] == 0 {
                    break at;
                }
            };
            self.d.newstuf[(x, y)] = 1;
            let pclass = (self.rand() * 3.0 + 1.0) as i32;
            let crystals = 1.5 * self.rand() >= 1.0;
            self.d.plnets[i] = Planet { x, y, pclass, crystals, known: Known::No };
        }
        // Romulans
        for _ in 1..=self.d.nromrem {
            let at = self.iran8();
            self.d.newstuf[at] += 10;
        }
        // The super-commander
        if self.d.nscrem > 0 {
            let (x, y) = loop {
                let at = self.iran8();
                if self.d.galaxy[at] < 900 {
                    break at;
                }
            };
            self.d.isx = x;
            self.d.isy = y;
            self.d.galaxy[(x, y)] += 100;
        }
        // The Thing, though not in tournaments
        if self.rand() < 0.1 && self.tourn == 0 {
            (self.thingx, self.thingy) = self.iran8();
        }

        self.briefing();
        self.newqad(false);
        if self.nenhere > 0 {
            self.shldup = true;
        }
        if self.neutz {
            self.attack(false); // bad luck to start in the Neutral Zone
        }
    }

    fn briefing(&mut self) {
        self.io.skip(3);
        let (date, days) = (self.d.date as i32, self.intime as i32);
        if self.skill == 1 {
            let text = format!(
                "It is stardate {date}. The Federation is being attacked by\n\
                 a deadly Klingon invasion force. As captain of the United\n\
                 Starship U.S.S. Enterprise, it is your mission to seek out\n\
                 and destroy this invasion force of {} battle cruisers.\n\
                 You have an initial allotment of {days} stardates to complete\n\
                 your mission.  As you proceed you may be given more time.\n\n\
                 You will have {} supporting starbases.",
                self.inkling, self.inbase
            );
            self.paragraph(&text);
            say!(self, "Starbase locations-  ");
        } else {
            sayln!(self, "Stardate {date}.\n\n{} Klingons,\nan unknown number of Romulans", self.inkling);
            if self.d.nscrem > 0 {
                sayln!(self, "and one (GULP) Super-Commander.");
            }
            say!(self, "{days} stardates\n{} starbases in  ", self.inbase);
        }
        for i in 1..=self.inbase {
            say!(self, " {} - {}", self.d.baseqx[i], self.d.baseqy[i]);
            if i < self.inbase {
                say!(self, "  ");
            }
        }
        self.io.skip(2);
        say!(
            self,
            "{GRN}The Enterprise is currently in{WHT}{} {}",
            quadrant(self.quadx, self.quady),
            sector(self.sectx, self.secty)
        );
        self.io.skip(2);
        sayln!(self, "{BLD}Good Luck!{OFF}");
        if self.d.nscrem > 0 {
            say!(self, "  YOU'LL NEED IT.");
        }
        self.io.skip(1);
    }

    /// Put something in a random empty sector. If the quadrant is packed (a
    /// Death Ray accident can do that), it goes nowhere.
    pub fn dropin(&mut self, what: u8) -> Option<(i32, i32)> {
        if !(1..=10).any(|x| (1..=10).any(|y| self.quad[(x, y)] == tile::EMPTY)) {
            return None;
        }
        loop {
            let at = self.iran10();
            if self.quad[at] == tile::EMPTY {
                self.quad[at] = what;
                return Some(at);
            }
        }
    }

    pub fn newcnd(&mut self) {
        let here = (self.quadx, self.quady);
        self.condit = if self.d.galaxy[here] > 99 || self.d.newstuf[here] > 9 {
            Cond::Red
        } else if self.energy < 1000.0 {
            Cond::Yellow
        } else {
            Cond::Green
        };
    }

    /// Enter a quadrant: scatter what's in it around the ship.
    pub fn newqad(&mut self, quiet: bool) {
        let here = (self.quadx, self.quady);
        let mut left = self.d.galaxy[here];
        let extra = self.d.newstuf[here];

        self.iattak = 1;
        self.justin = true;
        (self.basex, self.basey) = (0, 0);
        (self.plnetx, self.plnety, self.iplnet) = (0, 0, 0);
        (self.klhere, self.irhere, self.nenhere) = (0, 0, 0);
        self.comhere = false;
        self.ishere = false;
        self.neutz = false;
        self.inorbit = false;
        self.landed = false;
        self.ithere = false;
        self.iseenit = false;
        self.isviolreported = false;
        // Running from the super-commander? He'll want us back.
        self.ientesc = std::mem::take(&mut self.iscate);
        for x in 1..=10 {
            for y in 1..=10 {
                self.quad[(x, y)] = tile::EMPTY;
            }
        }
        if left > 999 {
            return; // supernova
        }
        self.klhere = left / 100;
        self.irhere = extra / 10;
        self.nenhere = self.klhere + self.irhere;
        self.quad[(self.sectx, self.secty)] = self.ship_tile();

        // A Tholian?
        let odds = match self.skill {
            ..=2 => 0.02,
            3 => 0.05,
            _ => 0.08,
        };
        let corners = [(1, 1), (1, 10), (10, 1), (10, 10)];
        if self.rand() <= odds {
            loop {
                self.ithx = if self.rand() > 0.5 { 10 } else { 1 };
                self.ithy = if self.rand() > 0.5 { 10 } else { 1 };
                if self.quad[(self.ithx, self.ithy)] == tile::EMPTY {
                    break;
                }
            }
            self.quad[(self.ithx, self.ithy)] = tile::THOLIAN;
            self.ithere = true;
            for c in corners {
                if self.quad[c] == tile::EMPTY {
                    self.quad[c] = tile::RESERVED;
                }
            }
        }

        let skill = self.skill as f64;
        for i in 1..=self.klhere {
            self.place_enemy(i, tile::KLINGON);
            self.kpower[i] = self.rand() * 150.0 + 300.0 + 25.0 * skill;
        }
        if self.klhere > 0 {
            left %= 100;
            // Promote the last Klingon to commander, the first to super-commander
            if (1..=self.d.remcom).any(|i| (self.d.cx[i], self.d.cy[i]) == here) {
                let k = self.klhere;
                self.quad[(self.kx[k], self.ky[k])] = tile::COMMANDER;
                self.kpower[k] = 950.0 + 400.0 * self.rand() + 50.0 * skill;
                self.comhere = true;
            }
            if here == (self.d.isx, self.d.isy) {
                self.quad[(self.kx[1], self.ky[1])] = tile::SUPER;
                self.kpower[1] = 1175.0 + 400.0 * self.rand() + 125.0 * skill;
                self.iscate = true;
                self.ishere = true;
            }
        }
        for i in self.klhere + 1..=self.nenhere {
            self.place_enemy(i, tile::ROMULAN);
            self.kpower[i] = self.rand() * 400.0 + 450.0 + 50.0 * skill;
        }
        self.sortkl();
        if left >= 10 {
            left -= 10;
            (self.basex, self.basey) = self.dropin(tile::BASE).unwrap_or((0, 0));
        }
        if extra % 10 > 0 {
            if let Some(i) = (1..=self.inplan).find(|&i| (self.d.plnets[i].x, self.d.plnets[i].y) == here) {
                self.iplnet = i;
                (self.plnetx, self.plnety) = self.dropin(tile::PLANET).unwrap_or((0, 0));
            }
        }
        self.newcnd();
        for _ in 0..left {
            self.dropin(tile::STAR);
        }

        if self.irhere > 0 && self.klhere == 0 && self.basex == 0 {
            self.neutz = true;
            if self.reports() {
                self.io.skip(1);
                sayln!(self, "{RED}LT. UHURA{WHT}- \"Captain, an urgent message.");
                sayln!(self, "  I'll put it on audio.\"  CLICK");
                self.io.skip(1);
                sayln!(self, "INTRUDER! YOU HAVE VIOLATED THE ROMULAN NEUTRAL ZONE.");
                sayln!(self, "LEAVE AT ONCE, OR YOU WILL BE DESTROYED!");
            }
        }
        if !quiet && (self.thingx, self.thingy) == here {
            self.dropin(tile::THING);
            (self.thingx, self.thingy) = (0, 0);
            if self.damage[dev::SRSENS] == 0.0 {
                self.io.skip(1);
                sayln!(self, "MR. SPOCK- \"Captain, this is most unusual.");
                sayln!(self, "    Please examine your short-range scan.\"");
            }
        }
        for _ in 0..3 {
            if self.rand() > 0.5 {
                self.dropin(tile::BLACK_HOLE);
            }
        }
        for c in corners {
            if self.quad[c] == tile::RESERVED {
                self.quad[c] = tile::EMPTY;
            }
        }
    }

    fn place_enemy(&mut self, i: i32, what: u8) {
        let (x, y) = self.dropin(what).unwrap_or((1, 1));
        self.kx[i] = x;
        self.ky[i] = y;
        self.kdist[i] = self.sector_dist(x, y);
        self.kavgd[i] = self.kdist[i];
    }

    /// Keep the enemy lists in order, nearest first.
    pub fn sortkl(&mut self) {
        let n = self.nenhere;
        let mut order: Vec<i32> = (1..=n).collect();
        order.sort_by(|&a, &b| self.kdist[a].total_cmp(&self.kdist[b]));
        let sorted: Vec<_> =
            order.iter().map(|&i| (self.kx[i], self.ky[i], self.kpower[i], self.kdist[i], self.kavgd[i])).collect();
        for (i, (x, y, power, dist, avg)) in (1..).zip(sorted) {
            self.kx[i] = x;
            self.ky[i] = y;
            self.kpower[i] = power;
            self.kdist[i] = dist;
            self.kavgd[i] = avg;
        }
    }

    /// Give up the Enterprise. With a base left, Starfleet finds you another ship.
    pub fn abandn(&mut self) {
        self.chew();
        if self.docked() {
            if self.ship != Ship::Enterprise {
                sayln!(self, "You cannot abandon Ye Faerie Queene.");
                return;
            }
        } else {
            let shuttle = self.damage[dev::SHUTTL];
            let refusal = if shuttle == -1.0 {
                "Ye Faerie Queene has no shuttle craft."
            } else if shuttle < 0.0 {
                "Shuttle craft now serving Big Mac's."
            } else if shuttle > 0.0 {
                "Shuttle craft damaged."
            } else if self.landed {
                "You must be aboard the Enterprise."
            } else if self.iscraft != 1 {
                "Shuttle craft not currently available."
            } else {
                ""
            };
            if !refusal.is_empty() {
                sayln!(self, "{refusal}");
                return;
            }
            self.io.skip(1);
            slowly!(self, "***ABANDON SHIP!  ABANDON SHIP!");
            self.io.skip(1);
            slowly!(self, "***ALL HANDS ABANDON SHIP!");
            self.io.skip(2);
            sayln!(self, "Captain and crew escape in shuttle craft.");
            sayln!(self, "Remainder of ship's complement beam down");
            sayln!(self, "to nearest habitable planet.");
            if self.d.rembase == 0 {
                self.finish(crate::finish::End::Abandoned);
                return;
            }
            self.io.skip(1);
            self.icrystl = false;
            self.nprobes = 0;
            sayln!(self, "You are captured by Klingons and released to");
            sayln!(self, "the Federation in a prisoner-of-war exchange.");
            let nb = (self.rand() * self.d.rembase as f64 + 1.0) as i32;
            let base = (self.d.baseqx[nb], self.d.baseqy[nb]);
            if (self.quadx, self.quady) != base {
                (self.quadx, self.quady) = base;
                (self.sectx, self.secty) = (5, 5);
                self.newqad(true);
            }
            'seek: loop {
                // Find a spot beside the base by trial and error
                self.quad[(self.sectx, self.secty)] = tile::EMPTY;
                for _ in 0..10 {
                    self.sectx = (3.0 * self.rand() - 1.0 + self.basex as f64) as i32;
                    self.secty = (3.0 * self.rand() - 1.0 + self.basey as f64) as i32;
                    if in_quadrant(self.sectx, self.secty) && self.quad[(self.sectx, self.secty)] == tile::EMPTY {
                        break 'seek;
                    }
                }
                (self.sectx, self.secty) = (5, 5);
                self.newqad(true);
            }
        }
        self.ship = Ship::FaerieQueene;
        self.quad[(self.sectx, self.secty)] = tile::FAERIE_QUEENE;
        sayln!(self, "Starfleet puts you in command of another ship,");
        sayln!(self, "the Faerie Queene, which is antiquated but,");
        sayln!(self, "still useable.");
        if self.icrystl {
            sayln!(self, "The dilithium crystals have been moved.");
        }
        self.imine = false;
        self.iscraft = 0;
        self.brigcapacity = 300;
        self.d.brigfree = self.brigcapacity;
        self.iscloaked = false;
        self.iscloaking = false;
        self.condit = Cond::Docked;
        for l in 1..=dev::COUNT {
            self.damage[l] = 0.0;
        }
        self.damage[dev::SHUTTL] = -1.0;
        (self.energy, self.inenrg) = (3000.0, 3000.0);
        (self.shield, self.inshld) = (1250.0, 1250.0);
        (self.torps, self.intorps) = (6, 6);
        (self.lsupres, self.inlsr) = (3.0, 3.0);
        self.shldup = false;
        self.warpfac = 5.0;
    }
}

pub fn in_quadrant(x: i32, y: i32) -> bool {
    (1..=10).contains(&x) && (1..=10).contains(&y)
}

pub fn farewell(io: &mut crate::term::Term) -> ! {
    io.goodbye("May the Great Bird of the Galaxy roost upon your home planet.")
}
