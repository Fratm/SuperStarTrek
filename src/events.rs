//! Time passing: scheduled events, resting, novas and supernovas.
//! From `events.c`.

use crate::finish::End;
use crate::input::Token;
use crate::setup::in_quadrant;
use crate::state::*;
use crate::text::*;

/// What set off a supernova.
#[derive(Clone, Copy, PartialEq)]
pub enum Trigger {
    Nature,
    Probe,
    /// One of ours, at this sector.
    Star(i32, i32),
}

impl Game {
    /// Let `self.time` stardates pass, and everything due in them happen.
    pub fn events(&mut self) {
        let mut until = self.d.date + self.time;
        let mut shown = false;
        let mut beamed = false; // by anyone
        let mut sc_beamed = false; // by the super-commander

        if self.stdamtim == NEVER && !self.reports() {
            // No radio, no more updates: the chart keeps what it has
            self.stdamtim = self.d.date;
            for i in 1..=8 {
                for j in 1..=8 {
                    if self.starch[(i, j)] == 1 {
                        self.starch[(i, j)] = self.d.galaxy[(i, j)] + 1000;
                    }
                }
            }
        }

        loop {
            if self.alldone {
                return;
            }
            // Earliest thing due
            let mut what = event::SPY;
            let mut when = until;
            for l in 1..=event::COUNT {
                if self.future[l] <= when {
                    what = l;
                    when = self.future[l];
                }
            }
            let passed = when - self.d.date;
            self.d.date = when;
            let war = (self.d.remkl + 4 * self.d.remcom) as f64;
            self.d.remres -= war * passed;
            self.d.remtime = self.d.remres / war;
            if self.d.remtime <= 0.0 {
                self.finish(End::OutOfTime);
                return;
            }
            let lifsup = self.damage[dev::LIFSUP];
            if lifsup != 0.0 && !self.docked() {
                if self.lsupres < passed && lifsup > self.lsupres {
                    self.finish(End::NoLifeSupport);
                    return;
                }
                self.lsupres -= passed;
                if lifsup <= passed {
                    self.lsupres = self.inlsr;
                }
            }
            self.repair(passed);
            if self.stdamtim != NEVER && self.reports() {
                self.radio_back();
            }
            self.time -= passed;

            match what {
                event::SUPERNOVA => {
                    self.announce(&mut shown);
                    self.snova(Trigger::Nature);
                    self.future[event::SUPERNOVA] = self.d.date + self.expran(0.5 * self.intime);
                    if self.supernova_here() {
                        return;
                    }
                }
                event::SPY | event::TBEAM => {
                    let from = if what == event::SPY {
                        // Does the spy think now's a good time?
                        if self.d.nscrem == 0
                            || self.iscloaked
                            || beamed
                            || sc_beamed
                            || self.docked()
                            || self.isatb == 1
                            || self.iscate
                            || !self.vulnerable()
                        {
                            return;
                        }
                        sc_beamed = true;
                        (self.d.isx, self.d.isy)
                    } else {
                        if self.d.remcom == 0 {
                            self.future[event::TBEAM] = NEVER;
                            continue;
                        }
                        let i = (self.rand() * self.d.remcom as f64 + 1.0) as i32;
                        let from = (self.d.cx[i], self.d.cy[i]);
                        if sc_beamed || self.docked() || self.iscloaked || from == (self.quadx, self.quady) {
                            // Drats! Have to reschedule
                            self.future[event::TBEAM] =
                                self.d.date + self.time + self.expran(1.5 * self.intime / self.d.remcom as f64);
                            continue;
                        }
                        from
                    };
                    beamed = true;
                    if !self.tractor_beam(from, &mut shown) {
                        return;
                    }
                    until = self.d.date + self.time;
                    self.future[event::TBEAM] = if self.d.remcom <= 0 {
                        NEVER
                    } else {
                        self.d.date + self.time + self.expran(1.5 * self.intime / self.d.remcom as f64)
                    };
                }
                event::SNAPSHOT => {
                    self.snapshot = self.d.clone();
                    self.d.snap = true;
                    self.future[event::SNAPSHOT] = self.d.date + self.expran(0.5 * self.intime);
                }
                event::BATTAK => {
                    if self.base_attack(&mut shown) {
                        return;
                    }
                }
                event::SCDBAS => {
                    self.future[event::SCDBAS] = NEVER;
                    let at = (self.d.isx, self.d.isy);
                    // Forget the attack either way. The C version didn't if the
                    // base was already gone, and blamed him for the next one.
                    self.isatb = 0;
                    if self.d.galaxy[at] % 100 >= 10 {
                        self.base_destroyed(at, "the Klingon Super-Commander", &mut shown);
                    }
                }
                event::CDBAS => {
                    self.future[event::CDBAS] = NEVER;
                    let at = (self.batx, self.baty);
                    let still_there = (1..=self.d.remcom).any(|i| (self.d.cx[i], self.d.cy[i]) == at);
                    if still_there && self.d.rembase > 0 && self.d.galaxy[at] % 100 >= 10 {
                        self.base_destroyed(at, "a Klingon Commander", &mut shown);
                    }
                    (self.batx, self.baty) = (0, 0);
                }
                event::SCMOVE => {
                    self.future[event::SCMOVE] = self.d.date + 0.2777;
                    if !self.ientesc && !sc_beamed && self.isatb != 1 && (!self.iscate || self.justin) {
                        self.scom(&mut shown);
                    }
                }
                _ => {
                    if self.move_probe(&mut shown) {
                        return;
                    }
                }
            }
        }
    }

    /// Bad enough shape for the super-commander to come and get us.
    fn vulnerable(&self) -> bool {
        let phasers = self.damage[dev::PHASER] > 0.0;
        let tubes = self.damage[dev::PHOTON] > 0.0;
        let shields = self.damage[dev::SHIELD] > 0.0;
        self.ientesc
            || (self.energy < 2000.0 && self.torps < 4 && self.shield < 1250.0)
            || (phasers && (tubes || self.torps < 4))
            || (shields && (self.energy < 2500.0 || phasers) && (self.torps < 5 || tubes))
    }

    fn repair(&mut self, passed: f64) {
        let rate = if self.docked() { passed / self.docfac } else { passed };
        for l in 1..=dev::COUNT {
            // The Death Ray only gets fixed at a base, and slowly
            let done = match (l == dev::DRAY, self.docked()) {
                (false, _) => rate,
                (true, true) => passed,
                (true, false) => 0.0,
            };
            if self.damage[l] > 0.0 {
                self.damage[l] = (self.damage[l] - done).max(0.0);
            }
        }
    }

    fn radio_back(&mut self) {
        self.stdamtim = NEVER;
        sayln!(self, "{RED}Lt. Uhura{WHT}- \"Captain, the sub-space radio is working and");
        sayln!(self, "   surveillance reports are coming in.");
        self.io.skip(1);
        for i in 1..=8 {
            for j in 1..=8 {
                if self.starch[(i, j)] > 999 {
                    self.starch[(i, j)] = 1;
                }
            }
        }
        if !self.iseenit {
            self.attakreport();
            self.iseenit = true;
        }
        self.io.skip(1);
        sayln!(self, "   {MAG}The star chart is now up to date.{WHT}\"");
        self.io.skip(1);
    }

    /// Drag the ship to another quadrant. False if that's the end of us.
    fn tractor_beam(&mut self, from: (i32, i32), shown: &mut bool) -> bool {
        let yank = hypot(from.0 - self.quadx, from.1 - self.quady);
        self.announce(shown);
        self.time = (10.0 / (7.5 * 7.5)) * yank; // 7.5 is the yank rate (warp 7.5)
        self.io.skip(1);
        sayln!(self, "{YEL}***{WHT}{} caught in long range tractor beam--", self.ship_name());
        self.atover(true);
        if self.alldone {
            return false;
        }
        if self.icraft {
            self.finish(End::ShuttleBeamed);
            return false;
        }
        if self.iscraft == 0 && self.ship == Ship::Enterprise {
            self.io.skip(1);
            if self.rand() > 0.5 {
                sayln!(self, "Galileo, left on the planet surface, is captured");
                sayln!(self, "by aliens and made into a flying McDonald's.");
                self.damage[dev::SHUTTL] = -10.0;
                self.iscraft = -1;
            } else {
                sayln!(self, "Galileo, left on the planet surface, is well hidden.");
            }
        }
        (self.quadx, self.quady) = from;
        (self.sectx, self.secty) = self.iran10();
        sayln!(
            self,
            "{} is pulled to{},{}",
            self.ship_name(),
            quadrant(self.quadx, self.quady),
            sector(self.sectx, self.secty)
        );
        if self.resting {
            sayln!(self, "(Remainder of rest/repair period cancelled.)");
            self.resting = false;
        }
        if !self.shldup {
            if self.damage[dev::SHIELD] == 0.0 && self.shield > 0.0 {
                self.raise_shields();
                self.shldchg = false;
                if self.alldone {
                    return false;
                }
            } else {
                sayln!(self, "(Shields not currently useable.)");
            }
        }
        self.newqad(false);
        true
    }

    /// A commander sharing a quadrant with a base goes after it. True if the
    /// player stops resting because of it.
    fn base_attack(&mut self, shown: &mut bool) -> bool {
        if self.d.remcom == 0 || self.d.rembase == 0 {
            self.future[event::BATTAK] = NEVER;
            self.future[event::CDBAS] = NEVER;
            return false;
        }
        let target = (1..=self.d.rembase).map(|j| (self.d.baseqx[j], self.d.baseqy[j])).find(|&b| {
            b != (self.quadx, self.quady)
                && b != (self.d.isx, self.d.isy)
                && (1..=self.d.remcom).any(|k| (self.d.cx[k], self.d.cy[k]) == b)
        });
        let Some(base) = target else {
            self.future[event::BATTAK] = self.d.date + self.expran(0.3 * self.intime);
            self.future[event::CDBAS] = NEVER;
            return false;
        };
        (self.batx, self.baty) = base;
        self.future[event::CDBAS] = self.d.date + 1.0 + 3.0 * self.rand();
        if self.isatb != 0 {
            self.future[event::CDBAS] += self.future[event::SCDBAS] - self.d.date;
        }
        self.future[event::BATTAK] = self.future[event::CDBAS] + self.expran(0.3 * self.intime);
        self.iseenit = false;
        if !self.reports() {
            return false;
        }
        self.iseenit = true;
        self.announce(shown);
        self.io.skip(1);
        sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, the starbase in{}", quadrant(base.0, base.1));
        sayln!(self, "   reports that it is under attack and that it can");
        sayln!(self, "   hold out only until stardate {:.1}.\"", self.future[event::CDBAS]);
        if self.resting {
            self.io.skip(1);
            say!(self, "Mr. Spock-  \"Captain, shall we cancel the rest period?\"");
            if self.ja() {
                self.resting = false;
                self.time = 0.0;
                return true;
            }
        }
        false
    }

    fn base_destroyed(&mut self, at: (i32, i32), by: &str, shown: &mut bool) {
        if self.starch[at] == -1 {
            self.starch[at] = 0;
        }
        if at == (self.quadx, self.quady) {
            if self.starch[at] > 999 {
                self.starch[at] -= 10;
            }
            self.quad[(self.basex, self.basey)] = tile::EMPTY;
            (self.basex, self.basey) = (0, 0);
            self.newcnd();
            self.io.skip(1);
            sayln!(self, "{BLU}Spock{WHT}-  \"Captain, I believe the starbase has been destroyed.\"");
        } else if self.d.rembase != 1 && self.reports() {
            self.announce(shown);
            self.io.skip(1);
            sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, Starfleet Command reports that");
            sayln!(self, "   the starbase in{} has been destroyed by", quadrant(at.0, at.1));
            sayln!(self, "   {by}.\"");
        }
        self.d.galaxy[at] -= 10;
        self.lose_base(at);
    }

    /// Move the deep space probe one sector. True if it blew us up.
    fn move_probe(&mut self, shown: &mut bool) -> bool {
        self.future[event::PROBE] = self.d.date + 0.01;
        self.probex += self.probeinx;
        self.probey += self.probeiny;
        let at = ((self.probex / 10.0 + 0.05) as i32, (self.probey / 10.0 + 0.05) as i32);
        if at != (self.probecx, self.probecy) {
            (self.probecx, self.probecy) = at;
            let outside = !(1..=8).contains(&at.0) || !(1..=8).contains(&at.1);
            let lost = outside || self.d.galaxy[at] == 1000;
            if self.reports() {
                self.announce(shown);
                self.io.skip(1);
                let news = match (outside, lost) {
                    (true, _) => "has left the galaxy".to_string(),
                    (_, true) => "is no longer transmitting".to_string(),
                    _ => format!("is now in{}", quadrant(at.0, at.1)),
                };
                sayln!(self, "{RED}Lt. Uhura{WHT}-  \"The deep space probe {news}.\"");
            }
            if lost {
                self.future[event::PROBE] = NEVER;
                return false;
            }
        }
        if self.reports() {
            self.chart_quadrant(at.0, at.1);
        }
        self.proben -= 1;
        if self.proben == 0 && self.isarmed && self.d.galaxy[at] % 10 > 0 {
            self.snova(Trigger::Probe);
            self.future[event::PROBE] = NEVER;
            return self.supernova_here();
        }
        false
    }

    /// The REST command.
    pub fn waiting(&mut self) {
        self.ididit = false;
        let key = loop {
            let key = self.scan();
            if key != Token::End {
                break key;
            }
            say!(self, "How long? ");
        };
        let mut delay = self.num();
        self.chew();
        if key != Token::Number {
            self.huh();
            return;
        }
        if delay <= 0.0 {
            return;
        }
        if delay >= self.d.remtime || self.nenhere != 0 {
            sayln!(self, "Are you sure? ");
            if !self.ja() {
                return;
            }
        }
        // Take turns with the enemy
        self.resting = true;
        loop {
            if delay <= 0.0 {
                self.resting = false;
            }
            if !self.resting {
                sayln!(self, "{:.2} stardates left.", self.d.remtime);
                return;
            }
            let mut step = delay;
            if self.nenhere > 0 {
                step = (1.0 + self.rand()).min(step);
            }
            self.time = step;
            if step < delay {
                self.attack(false);
            }
            if self.nenhere == 0 {
                self.movetho();
            }
            if self.alldone {
                return;
            }
            self.events();
            self.ididit = true;
            if self.alldone {
                return;
            }
            delay -= step;
            if self.supernova_here() {
                break;
            }
        }
        self.resting = false;
        self.time = 0.0;
    }

    /// A star explodes, taking its neighbors with it.
    pub fn nova(&mut self, x: i32, y: i32) {
        if self.rand() < 0.05 {
            self.snova(Trigger::Star(x, y));
            return;
        }
        let here = (self.quadx, self.quady);
        self.quad[(x, y)] = tile::EMPTY;
        sayln!(self, "***{} novas.", thing_at(tile::STAR, x, y));
        self.d.galaxy[here] -= 1;
        self.d.starkl += 1;

        let (mut push_x, mut push_y, mut pushes) = (0, 0, 0);
        let mut burning = vec![(x, y)]; // grows as stars catch
        let mut next = 0;
        while next < burning.len() {
            let (sx, sy) = burning[next];
            next += 1;
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (x, y) = (sx + dx, sy + dy);
                if (dx, dy) == (0, 0) || !in_quadrant(x, y) {
                    continue;
                }
                let what = self.quad[(x, y)];
                match what {
                    tile::STAR => {
                        if self.rand() < 0.05 {
                            self.snova(Trigger::Star(x, y));
                            return;
                        }
                        burning.push((x, y));
                        self.d.galaxy[here] -= 1;
                        self.d.starkl += 1;
                        sayln!(self, "***{} {RED}novas{WHT}.", thing_at(what, x, y));
                        self.quad[(x, y)] = tile::EMPTY;
                    }
                    tile::PLANET => {
                        sayln!(self, "***{} {RED}destroyed{WHT}.", thing_at(what, x, y));
                        self.lose_planet(x, y);
                        if self.landed {
                            self.finish(End::PlanetNova);
                            return;
                        }
                    }
                    tile::BASE => {
                        self.d.galaxy[here] -= 10;
                        self.lose_base(here);
                        (self.basex, self.basey) = (0, 0);
                        self.d.basekl += 1;
                        self.newcnd();
                        sayln!(self, "***{} {RED}destroyed{WHT}.", thing_at(what, x, y));
                        self.quad[(x, y)] = tile::EMPTY;
                    }
                    tile::ENTERPRISE | tile::FAERIE_QUEENE => {
                        sayln!(self, "{YEL}***Starship buffeted by nova{WHT}.");
                        if !self.shldup {
                            self.energy -= 2000.0;
                        } else if self.shield >= 2000.0 {
                            self.shield -= 2000.0;
                        } else {
                            let through = 2000.0 - self.shield;
                            self.energy -= through;
                            self.shield = 0.0;
                            self.shldup = false;
                            sayln!(self, "***Shields knocked out.");
                            self.damage[dev::SHIELD] += 0.005 * self.damfac * self.rand() * through;
                        }
                        if self.energy <= 0.0 {
                            self.finish(End::Nova);
                            return;
                        }
                        push_x += self.sectx - sx;
                        push_y += self.secty - sy;
                        pushes += 1;
                    }
                    tile::KLINGON => self.deadkl(x, y, what, x, y),
                    tile::COMMANDER | tile::SUPER | tile::ROMULAN => {
                        let Some(k) = self.enemy_at(x, y) else { continue };
                        self.kpower[k] -= 800.0;
                        if self.kpower[k] <= 0.0 {
                            self.deadkl(x, y, what, x, y);
                            continue;
                        }
                        say!(self, "***{} {RED}damaged{WHT}", thing_at(what, x, y));
                        let to = (x + dx, y + dy);
                        if in_quadrant(to.0, to.1) && self.quad[to] == tile::BLACK_HOLE {
                            sayln!(self, ", blasted into {}", thing_at(tile::BLACK_HOLE, to.0, to.1));
                            self.deadkl(x, y, what, to.0, to.1);
                            continue;
                        }
                        if !self.is_empty(to) {
                            self.io.skip(1);
                            continue;
                        }
                        sayln!(self, ", buffeted to{}", sector(to.0, to.1));
                        self.quad[(x, y)] = tile::EMPTY;
                        self.quad[to] = what;
                        (self.kx[k], self.ky[k]) = to;
                        self.kdist[k] = self.sector_dist(to.0, to.1);
                        self.kavgd[k] = self.kdist[k];
                    }
                    _ => {}
                }
            }
        }
        if pushes == 0 {
            return;
        }
        // Kick the ship away
        let courses = [[10.5, 12.0, 1.5], [9.0, 0.0, 3.0], [7.5, 6.0, 4.5]];
        let (dx, dy) = (push_x.signum(), push_y.signum());
        if (dx, dy) == (0, 0) {
            return;
        }
        self.direc = courses[(dx + 1) as usize][(dy + 1) as usize];
        self.dist = pushes as f64 * 0.1;
        self.time = 10.0 * self.dist / 16.0;
        self.io.skip(1);
        sayln!(self, "Force of nova displaces starship.");
        self.iattak = 2;
        self.lmove();
        self.time = 10.0 * self.dist / 16.0;
    }

    /// A star goes supernova and takes the whole quadrant with it.
    pub fn snova(&mut self, trigger: Trigger) {
        let here = (self.quadx, self.quady);
        let quadrants = || (1..=8).flat_map(|x| (1..=8).map(move |y| (x, y)));
        let mut epicenter = None; // sector, if it's this quadrant
        let at = match trigger {
            Trigger::Star(x, y) => {
                epicenter = Some((x, y));
                here
            }
            Trigger::Probe => (self.probecx, self.probecy),
            Trigger::Nature => {
                let stars: i32 = quadrants().map(|q| self.d.galaxy[q] % 10).sum();
                if stars == 0 {
                    return;
                }
                let mut n = (self.rand() * stars as f64 + 1.0) as i32;
                quadrants()
                    .find(|&q| {
                        n -= self.d.galaxy[q] % 10;
                        n <= 0
                    })
                    .unwrap_or(here)
            }
        };
        if epicenter.is_none() && at == here && !self.justin {
            // It's one of the stars around us. Pick which.
            let n = (self.rand() * (self.d.galaxy[at] % 10) as f64) as usize;
            let local: Vec<_> =
                (1..=10).flat_map(|x| (1..=10).map(move |y| (x, y))).filter(|&s| self.quad[s] == tile::STAR).collect();
            epicenter = local.get(n).or(local.last()).copied();
        }
        match epicenter {
            Some((x, y)) => {
                self.io.skip(1);
                slowly!(self, "{RED}***RED ALERT!  RED ALERT!");
                self.io.skip(1);
                sayln!(self, "{YEL}***Incipient supernova detected at{WHT}{}", sector(x, y));
                if square((x - self.sectx) as f64) + square((y - self.secty) as f64) <= 2.1 {
                    say!(self, "Emergency override attempts t");
                    slowly!(self, "***************");
                    self.io.skip(1);
                    self.stars();
                    self.alldone = true;
                }
            }
            None if self.reports() => {
                self.io.skip(1);
                sayln!(self, "Message from Starfleet Command       Stardate {:.1}", self.d.date);
                sayln!(self, "     Supernova in{}; caution advised.", quadrant(at.0, at.1));
            }
            None => {}
        }

        // Everything there is gone
        let was = self.d.galaxy[at];
        let mut klingons = was / 100;
        self.d.remkl -= klingons;
        let mut supers = 0;
        if at == (self.d.isx, self.d.isy) {
            self.lose_super();
            supers = 1;
            klingons -= 1;
        }
        let mut commanders = 0;
        if self.lose_commander(at) {
            commanders = 1;
            klingons -= 1;
            if self.d.remcom == 0 {
                self.future[event::TBEAM] = NEVER;
            }
        }
        let romulans = self.d.newstuf[at] / 10;
        let planets = self.d.newstuf[at] % 10;
        self.d.newstuf[at] = 0;
        self.d.nromrem -= romulans;
        for l in 1..=self.inplan {
            if (self.d.plnets[l].x, self.d.plnets[l].y) == at {
                self.d.plnets[l] = Planet::default();
            }
        }
        self.lose_base(at);
        if trigger != Trigger::Nature {
            // Our fault, so it goes on our record
            self.d.starkl += was % 10;
            self.d.basekl += was % 100 / 10;
            self.d.killk += klingons;
            self.d.killc += commanders;
            self.d.nsckill += supers;
            self.d.nromkl += romulans;
            self.d.nplankl += planets;
        }
        if at == here || self.reports() {
            self.starch[at] = 1;
        }
        self.d.galaxy[at] = 1000;
        if self.d.remkl == 0 && at != here {
            self.io.skip(2);
            if trigger == Trigger::Nature {
                sayln!(self, "Lucky you!");
            }
            sayln!(self, "A supernova in{} has just destroyed the last Klingons.", quadrant(at.0, at.1));
            self.finish(End::Won);
        } else if self.alldone {
            self.finish(End::Supernova);
        }
    }
}
