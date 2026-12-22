//! Shields, cloak, phasers, torpedoes, and what comes back. From `battle.c`.

use crate::finish::End;
use crate::input::Token;
use crate::setup::in_quadrant;
use crate::state::*;
use crate::text::*;

/// How much harder phasers hit than the energy put into them.
const PHASEFAC: f64 = 2.0;

enum Shields {
    Up,
    Down,
    Transfer,
}

/// Unit steps along a course, one sector at a time.
pub fn step_along(angle: f64) -> (f64, f64) {
    let (dx, dy) = (-angle.sin(), angle.cos());
    let bigger = dx.abs().max(dy.abs());
    (dx / bigger, dy / bigger)
}

impl Game {
    fn breaks_treaty(&self) -> bool {
        self.irhere > 0 && self.d.date >= ALGERON && !self.isviolreported
    }

    /// A Romulan saw us use the cloaking device.
    pub fn check_treaty(&mut self) {
        if self.breaks_treaty() {
            sayln!(self, "The Romulan ship discovers you are breaking the Treaty of Algeron!");
            self.ncviol += 1;
            self.isviolreported = true;
        }
    }

    pub fn cloak(&mut self) {
        if self.ship == Ship::FaerieQueene {
            sayln!(self, "Ye Faerie Queene has no cloaking device.");
            return;
        }
        let turn_on = match self.scan() {
            Token::Number => return,
            Token::Word if self.isit("on") => {
                if self.iscloaked {
                    sayln!(self, "The cloaking device has already been switched on.");
                    return;
                }
                true
            }
            Token::Word if self.isit("off") => {
                if !self.iscloaked {
                    sayln!(self, "The cloaking device has already been switched off.");
                    return;
                }
                false
            }
            Token::Word => {
                self.huh();
                return;
            }
            Token::End => {
                let on = !self.iscloaked;
                say!(self, "Switch cloaking device {}?", if on { "on" } else { "off" });
                if !self.ja() {
                    return;
                }
                on
            }
        };
        if !turn_on {
            if self.breaks_treaty() {
                sayln!(
                    self,
                    "{BLU}Spock{WHT}- \"Captain, the Treaty of Algeron is in effect.\n   Are you sure this is wise?\""
                );
                if !self.ja() {
                    return;
                }
            }
            sayln!(self, "{RED}Engineer Scott{WHT}- \"Aye, Sir.\"");
            self.iscloaked = false;
            self.check_treaty();
            return;
        }
        if self.damage[dev::CLOAK] != 0.0 {
            sayln!(self, "{RED}Engineer Scott{WHT}- \"The cloaking device is damaged, Sir.\"");
            return;
        }
        if self.docked() {
            sayln!(self, "You cannot cloak while docked.");
            return;
        }
        if self.d.date >= ALGERON && !self.isviolreported {
            sayln!(self, "{BLU}Spock{WHT}- \"Captain, using the cloaking device is a violation");
            sayln!(self, "  of the Treaty of Algeron. Considering the alternatives,");
            say!(self, "  are you sure this is wise?");
            if !self.ja() {
                return;
            }
        }
        sayln!(self, "{RED}Engineer Scott{WHT}- \"The cloaking device has been engaged, Sir.\"");
        self.iscloaking = true;
        self.check_treaty();
    }

    /// The SHIELDS command.
    pub fn shields(&mut self) {
        self.ididit = false;
        let damaged = self.damage[dev::SHIELD] != 0.0;
        let mut action = None;
        if self.scan() == Token::Word {
            if self.isit("transfer") {
                action = Some(Shields::Transfer);
            } else {
                self.chew();
                if damaged {
                    sayln!(self, "{RED}Shields damaged and down{WHT}.");
                    return;
                }
                if self.isit("up") {
                    action = Some(Shields::Up);
                } else if self.isit("down") {
                    action = Some(Shields::Down);
                }
            }
        }
        let action = match action {
            Some(a) => a,
            None => {
                say!(self, "Do you wish to change shield energy? ");
                if self.ja() {
                    say!(self, "Energy to transfer to shields- ");
                    Shields::Transfer
                } else if damaged {
                    sayln!(self, "Shields damaged and down.");
                    return;
                } else {
                    let (now, then) = if self.shldup { ("up", "down") } else { ("down", "up") };
                    say!(self, "Shields are {now}. Do you want them {then}? ");
                    if !self.ja() {
                        return;
                    }
                    if self.shldup {
                        Shields::Down
                    } else {
                        Shields::Up
                    }
                }
            }
        };
        match action {
            Shields::Up => self.raise_shields(),
            Shields::Down if !self.shldup => sayln!(self, "Shields already down."),
            Shields::Down => {
                self.shldup = false;
                self.shldchg = true;
                sayln!(self, "Shields lowered.");
                self.ididit = true;
            }
            Shields::Transfer => self.shield_energy(),
        }
    }

    pub fn raise_shields(&mut self) {
        self.ididit = false;
        if self.shldup {
            sayln!(self, "Shields already up.");
            return;
        }
        self.shldup = true;
        self.shldchg = true;
        if !self.docked() {
            self.energy -= 50.0;
        }
        sayln!(self, "Shields raised.");
        if self.energy <= 0.0 {
            self.io.skip(1);
            sayln!(self, "Shields raising uses up last of energy.");
            self.finish(End::NoEnergy);
            return;
        }
        self.ididit = true;
    }

    fn shield_energy(&mut self) {
        while self.scan() != Token::Number {
            self.chew();
            say!(self, "Energy to transfer to shields- ");
        }
        let amount = self.num();
        self.chew();
        if amount == 0.0 {
            return;
        }
        if amount > self.energy {
            sayln!(self, "Insufficient ship energy.");
            return;
        }
        self.ididit = true;
        if self.shield + amount >= self.inshld {
            sayln!(self, "Shield energy maximized.");
            if self.shield + amount > self.inshld {
                sayln!(self, "Excess energy requested returned to ship energy");
            }
            self.energy -= self.inshld - self.shield;
            self.shield = self.inshld;
            return;
        }
        if amount < 0.0 && self.energy - amount > self.inenrg {
            // Otherwise the shields would hold spare energy for the ship
            self.io.skip(1);
            sayln!(self, "Engineering to bridge--");
            sayln!(self, "  Scott here. Power circuit problem, Captain.");
            sayln!(self, "  I can't drain the shields.");
            self.ididit = false;
            return;
        }
        if self.shield + amount < 0.0 {
            sayln!(self, "All shield energy transferred to ship.");
            self.energy += self.shield;
            self.shield = 0.0;
            return;
        }
        if amount > 0.0 {
            sayln!(self, "Scotty- \"Transferring energy to shields.\"");
        } else {
            sayln!(self, "Scotty- \"Draining energy from shields.\"");
        }
        self.shield += amount;
        self.energy -= amount;
    }

    /// The ship and an enemy collide. `bumped` means they hit us.
    pub fn ram(&mut self, bumped: bool, who: u8, x: i32, y: i32) {
        let weight = match who {
            tile::ROMULAN => 1.5,
            tile::COMMANDER => 2.0,
            tile::SUPER => 2.5,
            tile::THOLIAN => 0.5,
            _ => 1.0,
        };
        slowly!(self, "{RED}***RED ALERT!  RED ALERT!");
        self.io.skip(1);
        sayln!(self, "***COLLISION IMMINENT.");
        self.io.skip(2);
        say!(
            self,
            "***{WHT}{} {} {}",
            self.ship_name(),
            if bumped { "rammed by" } else { "rams" },
            thing_at(who, x, y)
        );
        if bumped {
            say!(self, " (original position)");
        }
        self.io.skip(1);
        self.deadkl(x, y, who, self.sectx, self.secty);
        sayln!(self, "***{} {RED}heavily damaged{WHT}.", self.ship_name());
        let hurt = (10.0 + 20.0 * self.rand()) as i32;
        sayln!(self, "{BLU}***Sickbay reports {GRN}{hurt}{BLU} casualties{WHT}.");
        self.casual += hurt;
        for l in 1..=dev::COUNT {
            if l == dev::DRAY || self.damage[l] < 0.0 {
                continue;
            }
            let extra = (10.0 * weight * self.rand() + 1.0) * self.damfac;
            self.damage[l] += self.time + extra; // it'll be broken at least until we arrive
        }
        self.shldup = false;
        if self.d.remkl > 0 {
            if !self.iscloaked {
                self.io.more();
                self.io.clear();
            }
            self.dreprt();
        } else {
            self.finish(End::Won);
        }
    }

    /// Where a blast along `angle` would knock whatever is at (x, y).
    fn knocked_to(&mut self, angle: f64, x: i32, y: i32) -> (i32, i32) {
        let (dx, dy) = step_along(angle + 2.5 * (self.rand() - 0.5));
        ((x as f64 + dx + 0.5) as i32, (y as f64 + dy + 0.5) as i32)
    }

    /// Fly one torpedo. Returns how hard it hit our own ship.
    fn torpedo(&mut self, course: f64, wobble: f64, inx: i32, iny: i32) -> f64 {
        let angle = (15.0 - (course + 0.25 * wobble)) * 0.5235988;
        let bullseye = (15.0 - course) * 0.5235988;
        let (dx, dy) = step_along(angle);
        let (mut x, mut y) = (inx as f64, iny as f64);
        let mut hit = 0.0;
        for l in 1..=15 {
            x += dx;
            y += dy;
            let (ix, iy) = ((x + 0.5) as i32, (y + 0.5) as i32);
            if !in_quadrant(ix, iy) {
                break;
            }
            if l == 4 || l == 9 {
                self.io.skip(1);
            }
            say!(self, "{x:.1} - {y:.1}   ");
            let what = self.quad[(ix, iy)];
            if what == tile::EMPTY {
                continue;
            }
            self.io.skip(1);
            let blast = |g: &mut Game| {
                (700.0 + 100.0 * g.rand() - 1000.0 * hypot(ix - inx, iy - iny) * (bullseye - angle).sin().abs()).abs()
            };
            // Whatever survives may be shoved into the next sector
            let (jx, jy);
            match what {
                tile::ENTERPRISE | tile::FAERIE_QUEENE => {
                    self.io.skip(1);
                    sayln!(self, "Torpedo hits {}.", self.ship_name());
                    hit = blast(self);
                    self.newcnd(); // no longer docked
                    if self.landed {
                        return hit;
                    }
                    (jx, jy) = self.knocked_to(angle, ix, iy);
                    if !in_quadrant(jx, jy) {
                        return hit;
                    }
                    if self.quad[(jx, jy)] == tile::BLACK_HOLE {
                        self.finish(End::BlackHole);
                        return hit;
                    }
                    if self.quad[(jx, jy)] != tile::EMPTY {
                        return hit;
                    }
                    (self.sectx, self.secty) = (jx, jy);
                    say!(self, "{}", self.ship_name());
                }
                tile::COMMANDER | tile::SUPER | tile::ROMULAN | tile::KLINGON => {
                    let at = thing_at(what, ix, iy);
                    if (what == tile::COMMANDER || what == tile::SUPER) && self.rand() <= 0.05 {
                        sayln!(self, "***{at} uses anti-photon device;");
                        sayln!(self, "   torpedo neutralized.");
                        return hit;
                    }
                    let Some(k) = self.enemy_at(ix, iy) else { return hit };
                    let h = blast(self).min(self.kpower[k].abs());
                    self.kpower[k] -= h.copysign(self.kpower[k]);
                    if self.kpower[k] == 0.0 {
                        self.deadkl(ix, iy, what, ix, iy);
                        return hit;
                    }
                    say!(self, "***{at}");
                    (jx, jy) = self.knocked_to(angle, ix, iy);
                    if in_quadrant(jx, jy) && self.quad[(jx, jy)] == tile::BLACK_HOLE {
                        sayln!(self, " buffeted into black hole.");
                        self.deadkl(ix, iy, what, jx, jy);
                        return hit;
                    }
                    if !self.is_empty((jx, jy)) {
                        sayln!(self, " damaged but not destroyed.");
                        return hit;
                    }
                    sayln!(self, " damaged--");
                    self.kx[k] = jx;
                    self.ky[k] = jy;
                }
                tile::BASE => {
                    let here = (self.quadx, self.quady);
                    sayln!(self, "{RED}***STARBASE DESTROYED..{WHT}");
                    self.starch[here] = self.starch[here].max(0);
                    self.lose_base(here);
                    self.quad[(ix, iy)] = tile::EMPTY;
                    (self.basex, self.basey) = (0, 0);
                    self.d.galaxy[here] -= 10;
                    self.d.basekl += 1;
                    self.newcnd();
                    return hit;
                }
                tile::PLANET => {
                    sayln!(self, "***{} {RED}destroyed{WHT}.", thing_at(what, ix, iy));
                    self.lose_planet(ix, iy);
                    if self.landed {
                        self.finish(End::PlanetShot);
                    }
                    return hit;
                }
                tile::STAR => {
                    if self.rand() > 0.10 {
                        self.nova(ix, iy);
                    } else {
                        sayln!(self, "***{} unaffected by photon blast.", thing_at(what, ix, iy));
                    }
                    return hit;
                }
                tile::THING => {
                    self.io.skip(1);
                    slowly!(self, "{YEL}AAAAIIIIEEEEEEEEAAAAAAAAUUUUUGGGGGHHHHHHHHHHHH!!!{WHT}");
                    self.io.skip(1);
                    slowly!(self, "    HACK!     HACK!    HACK!        *CHOKE!*  ");
                    self.io.skip(1);
                    say!(self, "{BLU}Mr. Spock{WHT}-");
                    slowly!(self, "  \"Fascinating!\"");
                    self.io.skip(1);
                    self.quad[(ix, iy)] = tile::EMPTY;
                    return hit;
                }
                tile::BLACK_HOLE => {
                    self.io.skip(1);
                    sayln!(self, "***{} swallows torpedo.", thing_at(what, ix, iy));
                    return hit;
                }
                tile::WEB => {
                    self.io.skip(1);
                    sayln!(self, "{MAG}***Torpedo absorbed by Tholian web{WHT}.");
                    return hit;
                }
                _ => {
                    // The Tholian
                    self.io.skip(1);
                    say!(self, "***{}", thing_at(what, ix, iy));
                    if blast(self) >= 600.0 {
                        sayln!(self, " {RED}destroyed{WHT}.");
                        self.quad[(ix, iy)] = tile::EMPTY;
                    } else if self.rand() > 0.05 {
                        sayln!(self, " survives photon blast.");
                        return hit;
                    } else {
                        sayln!(self, " {BLU}disappears{WHT}.");
                        self.quad[(ix, iy)] = tile::WEB;
                        self.dropin(tile::BLACK_HOLE);
                    }
                    self.ithere = false;
                    (self.ithx, self.ithy) = (0, 0);
                    return hit;
                }
            }
            self.quad[(jx, jy)] = what;
            self.quad[(ix, iy)] = tile::EMPTY;
            sayln!(self, " displaced by blast to{}", sector(jx, jy));
            for k in 1..=self.nenhere {
                self.kdist[k] = self.sector_dist(self.kx[k], self.ky[k]);
                self.kavgd[k] = self.kdist[k];
            }
            self.sortkl();
            return hit;
        }
        self.io.skip(1);
        sayln!(self, "Torpedo missed.");
        hit
    }

    /// Which enemy is in a sector.
    pub fn enemy_at(&self, x: i32, y: i32) -> Option<i32> {
        (1..=self.nenhere).find(|&k| (self.kx[k], self.ky[k]) == (x, y))
    }

    /// Strike a base off the list.
    pub fn lose_base(&mut self, at: (i32, i32)) {
        if let Some(i) = (1..=self.d.rembase).find(|&i| (self.d.baseqx[i], self.d.baseqy[i]) == at) {
            let last = self.d.rembase;
            self.d.baseqx[i] = self.d.baseqx[last];
            self.d.baseqy[i] = self.d.baseqy[last];
            self.d.rembase -= 1;
        }
    }

    /// The planet in this quadrant is destroyed.
    pub fn lose_planet(&mut self, x: i32, y: i32) {
        self.d.nplankl += 1;
        self.d.newstuf[(self.quadx, self.quady)] -= 1;
        self.d.plnets[self.iplnet] = Planet::default();
        self.iplnet = 0;
        (self.plnetx, self.plnety) = (0, 0);
        self.inorbit = false;
        self.quad[(x, y)] = tile::EMPTY;
    }

    /// See whether a hit broke anything.
    fn fry(&mut self, hit: f64) {
        if hit < (275.0 - 25.0 * self.skill as f64) * (1.0 + 0.5 * self.rand()) {
            return;
        }
        let ncrit = 1.0 + hit / (500.0 + 100.0 * self.rand());
        say!(self, "{RED}***CRITICAL HIT--{WHT}");
        let mut broken: Vec<i32> = Vec::new();
        for _ in 0..ncrit as i32 {
            let j = loop {
                let j = (dev::COUNT as f64 * self.rand() + 1.0) as i32;
                let exempt = self.damage[j] < 0.0
                    || (j == dev::SHUTTL && self.iscraft != 1)
                    || (j == dev::CLOAK && self.ship != Ship::Enterprise)
                    || j == dev::DRAY;
                if !exempt {
                    break j;
                }
            };
            self.damage[j] += (hit * self.damfac) / (ncrit * (75.0 + 25.0 * self.rand()));
            if broken.contains(&j) {
                continue;
            }
            broken.push(j);
            if broken.len() > 1 {
                if broken.len() == 3 {
                    self.io.skip(1);
                }
                say!(self, " and ");
            }
            say!(self, "{}", dev::NAMES[j as usize]);
        }
        sayln!(self, " damaged.");
        if self.damage[dev::SHIELD] != 0.0 && self.shldup {
            sayln!(self, "{YEL}***Shields knocked down{WHT}.");
            self.shldup = false;
        }
        if self.damage[dev::CLOAK] != 0.0 && self.iscloaked {
            sayln!(self, "{RED}***Cloaking device rendered inoperative{WHT}.");
            self.iscloaked = false;
        }
    }

    /// The enemy's turn. Without `torpedoes` they only use phasers.
    pub fn attack(&mut self, torpedoes: bool) {
        if self.iscloaked && !self.iscloaking {
            return;
        }
        self.iattak = 1;
        if self.alldone {
            return;
        }
        self.movetho();
        if self.neutz {
            self.neutz = false; // the one chance not to be attacked
            return;
        }
        if ((self.comhere || self.ishere) && !self.justin) || self.skill == 5 {
            self.movcom();
        }
        if self.nenhere == 0 || self.alldone {
            return;
        }
        let pfac = 1.0 / self.inshld;
        let chgfac = if self.shldchg { 0.25 + 0.5 * self.rand() } else { 1.0 };
        let (mut attempt, mut attacked, mut hurt) = (false, false, false);
        let (mut hitmax, mut hittot) = (0.0f64, 0.0);
        self.io.skip(1);
        let mut l = 0;
        while l < self.nenhere {
            l += 1;
            if self.kpower[l] < 0.0 {
                continue; // disarmed
            }
            // Torpedoes are likelier if we're docked or they're weak
            let mut r = self.rand();
            if self.docked() {
                r *= 0.25;
            }
            if self.kpower[l] < 500.0 {
                r *= 0.25;
            }
            let (jx, jy) = (self.kx[l], self.ky[l]);
            let who = self.quad[(jx, jy)];
            let who_where =
                if self.skill <= 2 { thing_at(who, jx, jy) } else { format!("{} at {jx} - {jy}", enemy_name(who)) };
            let phasers = !torpedoes
                || match who {
                    tile::KLINGON => r > 0.0005,
                    tile::COMMANDER => r > 0.015,
                    tile::ROMULAN => r > 0.3,
                    tile::SUPER => r > 0.07,
                    _ => false,
                };
            let mut hit;
            if phasers {
                if self.docked() {
                    continue; // no use against base shields
                }
                attempt = true;
                let dust = 0.8 + 0.05 * self.rand();
                hit = self.kpower[l] * dust.powf(self.kavgd[l]);
                self.kpower[l] *= 0.75;
            } else {
                attempt = true;
                let course = 1.90985 * ((self.secty - jy) as f64).atan2((jx - self.sectx) as f64);
                say!(self, "{YEL}***TORPEDO INCOMING{WHT}");
                if self.damage[dev::SRSENS] <= 0.0 {
                    say!(self, " From {who_where}");
                }
                sayln!(self, "--");
                let mut wobble = (self.rand() + self.rand()) * 0.5 - 0.5;
                wobble += 0.002 * self.kpower[l] * wobble;
                hit = self.torpedo(course, wobble, jx, jy);
                if self.d.remkl == 0 && !self.alldone {
                    self.finish(End::Won); // did themselves in!
                }
                if self.supernova_here() || self.alldone {
                    return;
                }
                if hit == 0.0 {
                    continue;
                }
            }
            if self.shldup || self.shldchg {
                let proportion = (pfac * self.shield).max(0.1);
                let on_shields = proportion * chgfac * hit + 1.0;
                attacked = true;
                self.shield -= (0.8 * on_shields).min(self.shield);
                hit -= on_shields;
                if proportion > 0.1 && hit < 0.005 * self.energy {
                    continue;
                }
            }
            attacked = true;
            hurt = true;
            say!(self, "{hit:.2} unit hit");
            if (self.damage[dev::SRSENS] > 0.0 && phasers) || self.skill <= 2 {
                say!(self, " on the {}", self.ship_name());
            }
            if self.damage[dev::SRSENS] <= 0.0 && phasers {
                say!(self, " from {who_where}");
            }
            self.io.skip(1);
            hitmax = hitmax.max(hit);
            hittot += hit;
            self.fry(hit);
            self.energy -= hit;
        }
        if self.energy <= 0.0 {
            self.finish(End::Battle);
            return;
        }
        if !attempt && self.docked() {
            sayln!(self, "{YEL}***Enemies decide against attacking your ship{WHT}.");
        }
        if !attacked {
            return;
        }
        let percent = (100.0 * pfac * self.shield + 0.5) as i32;
        if !hurt {
            say!(self, "Enemy attack reduces shield strength to ");
        } else {
            self.io.skip(1);
            let how = if self.shldup {
                "up"
            } else if self.damage[dev::SHIELD] == 0.0 {
                "down"
            } else {
                "damaged"
            };
            say!(self, "Energy left {:.2}    shields {how}, ", self.energy);
        }
        sayln!(self, "{percent}%   torpedoes left {}", self.torps);
        if hitmax >= 200.0 || hittot >= 500.0 {
            let hurt = (hittot * self.rand() * 0.015) as i32;
            if hurt >= 2 {
                self.io.skip(1);
                sayln!(self, "{BLU}McCoy{WHT}-  \"Sickbay to bridge.  We suffered {GRN}{hurt}{WHT} casualties");
                sayln!(self, "   in that last attack.\"");
                self.casual += hurt;
            }
        }
        for l in 1..=self.nenhere {
            self.kavgd[l] = self.kdist[l];
        }
        self.sortkl();
    }

    /// An enemy is destroyed. It was at (x, y), and ends up at (toward_x, toward_y).
    pub fn deadkl(&mut self, x: i32, y: i32, who: u8, toward_x: i32, toward_y: i32) {
        let here = (self.quadx, self.quady);
        sayln!(self, "***{} {RED}destroyed{WHT}.", thing_at(who, toward_x, toward_y));
        self.quad[(x, y)] = tile::EMPTY;
        // A supernova has already counted everyone here. Ramming one of them on
        // the way out mustn't count it twice, or the war can't be won.
        if !self.supernova_here() {
            self.count_kill(who, here);
        }
        if who == tile::THOLIAN {
            self.ithere = false;
        }
        if self.d.remkl == 0 {
            return;
        }
        self.d.remtime = self.d.remres / (self.d.remkl + 4 * self.d.remcom) as f64;
        if who == tile::THOLIAN {
            return;
        }
        // Close up the list
        let Some(k) = self.enemy_at(x, y) else { return };
        for j in k..self.nenhere {
            self.kx[j] = self.kx[j + 1];
            self.ky[j] = self.ky[j + 1];
            self.kpower[j] = self.kpower[j + 1];
            self.kdist[j] = self.kdist[j + 1];
            self.kavgd[j] = self.kdist[j];
        }
        self.nenhere -= 1;
    }

    /// Take an enemy off the galaxy's books and add it to ours.
    fn count_kill(&mut self, who: u8, here: (i32, i32)) {
        match who {
            tile::ROMULAN => {
                self.d.newstuf[here] -= 10;
                self.irhere -= 1;
                self.d.nromkl += 1;
                self.d.nromrem -= 1;
            }
            tile::THOLIAN => {}
            _ => {
                self.d.galaxy[here] -= 100;
                self.klhere -= 1;
                self.d.remkl -= 1;
            }
        }
        match who {
            tile::COMMANDER => {
                self.comhere = false;
                self.lose_commander(here);
                self.future[event::TBEAM] = if self.d.remcom > 0 {
                    self.d.date + self.expran(self.incom as f64 / self.d.remcom as f64)
                } else {
                    NEVER
                };
                self.d.killc += 1;
            }
            tile::KLINGON => self.d.killk += 1,
            tile::SUPER => {
                self.lose_super();
                self.d.nsckill = 1;
            }
            _ => {}
        }
    }

    /// Strike a commander off the list. False if there wasn't one there.
    pub fn lose_commander(&mut self, at: (i32, i32)) -> bool {
        let last = self.d.remcom;
        let Some(i) = (1..=last).find(|&i| (self.d.cx[i], self.d.cy[i]) == at) else { return false };
        self.d.cx[i] = self.d.cx[last];
        self.d.cy[i] = self.d.cy[last];
        self.d.cx[last] = 0;
        self.d.cy[last] = 0;
        self.d.remcom -= 1;
        true
    }

    pub fn lose_super(&mut self) {
        self.d.nscrem = 0;
        (self.d.isx, self.d.isy) = (0, 0);
        self.ishere = false;
        self.iscate = false;
        self.isatb = 0;
        self.future[event::SCMOVE] = NEVER;
        self.future[event::SCDBAS] = NEVER;
    }

    /// Course from the ship to a target sector, or None if it makes no sense.
    fn target_course(&mut self, (x, y): (f64, f64)) -> Option<f64> {
        if !(1.0..=10.0).contains(&x) || !(1.0..=10.0).contains(&y) {
            self.huh();
            return None;
        }
        let dx = 0.1 * (y - self.secty as f64);
        let dy = 0.1 * (self.sectx as f64 - x);
        if dx == 0.0 && dy == 0.0 {
            self.io.skip(1);
            sayln!(self, "{BLU}Spock{WHT}-  \"Bridge to sickbay.  Dr. McCoy,");
            sayln!(self, "  I recommend an immediate review of");
            sayln!(self, "  the Captain's psychological profile.\"");
            self.chew();
            return None;
        }
        Some(1.90985932 * dx.atan2(dy))
    }

    /// The second half of a pair of numbers, `x` having been read already.
    fn target_pair(&mut self, first: Token) -> Option<(f64, f64)> {
        let x = self.num();
        if first != Token::Number || self.scan() != Token::Number {
            self.huh();
            return None;
        }
        Some((x, self.num()))
    }

    pub fn photon(&mut self) {
        self.ididit = false;
        if self.damage[dev::PHOTON] != 0.0 {
            sayln!(self, "{YEL}Photon tubes damaged{WHT}.");
            self.chew();
            return;
        }
        if self.torps == 0 {
            sayln!(self, "No torpedoes left.");
            self.chew();
            return;
        }
        let mut key = self.scan();
        let n = loop {
            match key {
                Token::Word => {
                    self.huh();
                    return;
                }
                Token::End => {
                    sayln!(self, "{} torpedoes left.", self.torps);
                    say!(self, "Number of torpedoes to fire- ");
                    key = self.scan();
                }
                Token::Number => {
                    let n = self.whole();
                    if n <= 0 {
                        self.chew();
                        return;
                    }
                    if n > 3 {
                        sayln!(self, "Maximum of 3 torpedoes per burst.");
                    } else if n <= self.torps {
                        break n as usize;
                    }
                    self.chew();
                    key = Token::End;
                }
            }
        };
        let mut courses = Vec::new();
        while courses.len() < n {
            let key = self.scan();
            if key == Token::End && courses.is_empty() {
                break; // prompt for them instead
            }
            if key == Token::End && courses.len() == 1 {
                courses = vec![courses[0]; n]; // all at the one target
                break;
            }
            let Some(target) = self.target_pair(key) else { return };
            let Some(course) = self.target_course(target) else { return };
            courses.push(course);
        }
        self.chew();
        while courses.len() < n {
            say!(self, "Target sector for torpedo number{:2}- ", courses.len() + 1);
            let key = self.scan();
            let Some(target) = self.target_pair(key) else { return };
            self.chew();
            let Some(course) = self.target_course(target) else { return };
            courses.push(course);
        }
        self.ididit = true;
        for (i, course) in (1..).zip(courses) {
            if !self.docked() {
                self.torps -= 1;
            }
            let mut r = (self.rand() + self.rand()) * 0.5 - 0.5;
            let misfire = r.abs() >= 0.47;
            if misfire {
                r *= self.rand() + 1.2;
                if n > 1 {
                    slowly!(self, "{RED}***TORPEDO NUMBER{GRN}{i:2}{RED} MISFIRES{WHT}.");
                } else {
                    slowly!(self, "{RED}***TORPEDO MISFIRES{WHT}.");
                }
                self.io.skip(1);
                if i < n {
                    sayln!(self, "  Remainder of burst aborted.");
                }
                if self.rand() <= 0.2 {
                    sayln!(self, "{RED}***Photon tubes damaged by misfire{WHT}.");
                    self.damage[dev::PHOTON] = self.damfac * (1.0 + 2.0 * self.rand());
                    break;
                }
            }
            // Shields and cloaks both spoil the aim
            if self.iscloaked {
                r *= 1.2;
            } else if self.shldup || self.docked() {
                r *= 1.0 + 0.0001 * self.shield;
            }
            self.io.skip(1);
            if n > 1 {
                say!(self, "Track for torpedo number{i:2}-   ");
            } else {
                say!(self, "Torpedo track- ");
            }
            self.torpedo(course, r, self.sectx, self.secty);
            if self.alldone || self.supernova_here() {
                return;
            }
            if misfire {
                break;
            }
        }
        if self.d.remkl == 0 {
            self.finish(End::Won);
        }
    }

    fn overheat(&mut self, power: f64) {
        if power > 1500.0 {
            let chance = (power - 1500.0) * 0.00038;
            if self.rand() <= chance {
                sayln!(self, "{RED}Weapons officer Sulu{WHT}-  \"Phasers overheated, sir.\"");
                self.damage[dev::PHASER] = self.damfac * (1.0 + self.rand()) * (1.0 + chance);
            }
        }
    }

    /// Drop the shields to fire. False if they jam and take the shot themselves.
    fn shields_part(&mut self, power: f64) -> bool {
        self.io.skip(1);
        if self.rand() < 0.998 {
            sayln!(self, "Shields lowered.");
            return true;
        }
        slowly!(self, "{RED}***RED ALERT!  RED ALERT!{WHT}");
        self.io.skip(2);
        let hit = power * self.shield / self.inshld;
        self.energy -= power + hit * 0.8;
        self.shield -= hit * 0.2;
        if self.energy <= 0.0 {
            slowly!(self, "{RED}Sulu{WHT}-  \"Captain! Shield malf{MAG}***********************{WHT}\"");
            self.io.skip(1);
            self.stars();
            self.finish(End::OwnPhasers);
            return false;
        }
        slowly!(self, "{RED}Sulu{WHT}-  \"Captain! Shield malfunction! Phaser fire contained!\"");
        self.io.skip(2);
        sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Sir, all decks reporting damage.\"");
        let hurt = (hit * self.rand() * 0.012) as i32;
        self.io.skip(1);
        self.fry(0.8 * hit);
        if hurt > 0 {
            self.io.skip(1);
            sayln!(self, "{BLU}McCoy{WHT} to bridge- \"Severe radiation burns, Jim.");
            sayln!(self, "  {GRN}{hurt}{WHT} casualties so far.\"");
            self.casual += hurt;
        }
        self.io.skip(1);
        sayln!(self, "Phaser energy dispersed by shields.");
        sayln!(self, "Enemy unaffected.");
        self.overheat(power);
        false
    }

    pub fn phasers(&mut self) {
        self.io.skip(1);
        // Automatic fire needs short-range sensors and the computer
        let computer = self.damage[dev::SRSENS] + self.damage[dev::COMPTR] <= 0.0;
        if self.docked() {
            sayln!(self, "Phasers can't be fired through base shields.");
            self.chew();
            return;
        }
        if self.damage[dev::PHASER] != 0.0 {
            sayln!(self, "{RED}Phaser control damaged{WHT}.");
            self.chew();
            return;
        }
        let fast = self.shldup; // drop the shields only for the instant of firing
        if fast {
            if self.damage[dev::SHCTRL] != 0.0 {
                sayln!(self, "High speed shield control damaged.");
                self.chew();
                return;
            }
            if self.energy <= 200.0 {
                sayln!(self, "Insufficient energy to activate high-speed shield control.");
                self.chew();
                return;
            }
            sayln!(self, "{RED}Weapons Officer Sulu{WHT}-  \"High-speed shield control enabled, sir.\"");
        }
        self.ididit = true;
        let mut stay_down = false;
        let mut key;
        let automatic = loop {
            key = self.scan();
            if key == Token::Word {
                if self.isit("manual") {
                    if self.nenhere == 0 {
                        sayln!(self, "There is no enemy present to select.");
                        self.chew();
                        key = Token::End;
                        break true;
                    }
                    key = self.scan();
                    break false;
                }
                if self.isit("automatic") {
                    if !computer && self.nenhere != 0 {
                        key = self.must_aim();
                        break false;
                    }
                    if self.nenhere == 0 {
                        sayln!(self, "Energy will be expended into space.");
                    }
                    key = self.scan();
                    break true;
                }
                if !self.isit("no") {
                    self.huh();
                    self.ididit = false;
                    return;
                }
                stay_down = true;
            } else if self.nenhere == 0 {
                sayln!(self, "Energy will be expended into space.");
                break true;
            } else if !computer {
                key = self.must_aim();
                break false;
            } else if key == Token::Number {
                break true;
            } else {
                say!(self, "Manual or automatic? ");
            }
        };
        let power = if automatic {
            self.phasers_auto(key, fast, &mut stay_down)
        } else {
            self.phasers_manual(key, computer, fast, &mut stay_down)
        };
        let Some(power) = power else { return };
        if self.alldone {
            return;
        }
        if fast {
            self.io.skip(1);
            if stay_down {
                self.shldup = false;
            } else if self.rand() >= 0.99 {
                sayln!(self, "{RED}Sulu{WHT}-  \"Sir, the high-speed shield control has malfunctioned . . .");
                slowly!(self, "         CLICK   CLICK   POP  . . .");
                sayln!(self, " No  response, sir!\"");
                self.shldup = false;
            } else {
                sayln!(self, "Shields raised.");
            }
        }
        self.overheat(power);
    }

    /// Explain why automatic fire isn't available.
    fn must_aim(&mut self) -> Token {
        self.chew();
        if self.damage[dev::COMPTR] != 0.0 {
            sayln!(self, "{RED}Battle computer damaged, manual fire only{WHT}.");
        } else {
            self.io.skip(1);
            slowly!(self, "{MAG}---WORKING---{WHT}");
            self.io.skip(1);
            sayln!(self, "{YEL}Short-range-sensors-damaged");
            sayln!(self, "Insufficient-data-for-automatic-phaser-fire");
            sayln!(self, "Manual-fire-must-be-used{WHT}");
            self.io.skip(1);
        }
        Token::End
    }

    /// Phaser energy needed to destroy an enemy outright.
    fn needed(&self, k: i32) -> f64 {
        self.kpower[k].abs() / (PHASEFAC * 0.90f64.powf(self.kdist[k]))
    }

    /// Returns the energy fired, or None if nothing more should happen.
    fn phasers_auto(&mut self, mut key: Token, fast: bool, stay_down: &mut bool) -> Option<f64> {
        let available = if fast { self.energy - 200.0 } else { self.energy };
        if key == Token::Word && self.isit("no") {
            *stay_down = true;
            key = self.scan();
        }
        if key != Token::Number && self.nenhere != 0 {
            sayln!(self, "Phasers locked on target. Energy available ={available:.2}");
        }
        let power = loop {
            while key != Token::Number {
                self.chew();
                say!(self, "Units to fire=");
                key = self.scan();
            }
            if self.num() < available {
                break self.num();
            }
            sayln!(self, "Energy available= {available:.2}");
            key = Token::End;
        };
        if power <= 0.0 {
            self.ididit = false;
            self.chew();
            return None;
        }
        if self.scan() == Token::Word && self.isit("no") {
            *stay_down = true;
        }
        if fast {
            self.energy -= 200.0;
            if !self.shields_part(power) {
                return None;
            }
        }
        self.chew();
        self.energy -= power;
        let mut extra = power;
        if self.nenhere > 0 {
            // Give each enemy what it takes, nearest first, plus a bit
            extra = 0.0;
            let mut left = power;
            let mut hits = Vec::new();
            for k in 1..=self.nenhere {
                if left <= 0.0 {
                    hits.push(0.0);
                    continue;
                }
                let mut hit = self.needed(k);
                let mut over = (0.01 + 0.05 * self.rand()) * hit;
                let had = left;
                left -= hit + over;
                if left <= 0.0 {
                    hit = hit.min(had);
                    over = 0.0;
                }
                hits.push(hit);
                extra += over;
            }
            extra += left.max(0.0);
            self.hittem(&hits);
        }
        if extra > 0.0 && !self.alldone {
            if self.ithere {
                let excess = if self.nenhere > 0 { "excess " } else { "" };
                sayln!(self, "{YEL}*** Tholian web absorbs {excess}phaser energy{WHT}.");
            } else {
                sayln!(self, "{extra:.2} expended on empty space.");
            }
        }
        Some(power)
    }

    fn phasers_manual(&mut self, mut key: Token, computer: bool, fast: bool, stay_down: &mut bool) -> Option<f64> {
        let available = if fast { self.energy - 200.0 } else { self.energy };
        let mut hits: Vec<f64> = Vec::new();
        let mut power = 0.0;
        let mut show_energy = true;
        let mut advised = 0; // show the computer's advice once per enemy
        while (hits.len() as i32) < self.nenhere {
            let k = hits.len() as i32 + 1;
            let (x, y) = (self.kx[k], self.ky[k]);
            let who = self.quad[(x, y)];
            if show_energy {
                sayln!(self, "Energy available= {:.2}", self.energy - 0.006 - if fast { 200.0 } else { 0.0 });
                show_energy = false;
                power = 0.0;
            }
            let adjacent = (self.sectx - x).abs() < 2 && (self.secty - y).abs() < 2;
            if self.damage[dev::SRSENS] != 0.0 && !adjacent && (who == tile::COMMANDER || who == tile::SUPER) {
                sayln!(self, "{} can't be located without short range scan.", enemy_name(who));
                self.chew();
                key = Token::End;
                hits.push(0.0);
                continue;
            }
            if key == Token::End {
                self.chew();
                if computer && k > advised {
                    let advice = (self.needed(k) * (1.01 + 0.05 * self.rand()) + 1.0) as i32;
                    advised = k;
                    say!(self, "({advice})  ");
                }
                say!(self, "units to fire at {}-  ", thing_at(who, x, y));
                key = self.scan();
            }
            match key {
                Token::Word if self.isit("no") => {
                    *stay_down = true;
                    key = self.scan();
                    continue;
                }
                Token::Word => {
                    self.huh();
                    self.ididit = false;
                    return None;
                }
                Token::End => {
                    show_energy = k == 1;
                    continue;
                }
                Token::Number => {}
            }
            if self.num() < 0.0 {
                self.ididit = false;
                self.chew();
                return None;
            }
            hits.push(self.num());
            power += self.num();
            if power >= available {
                sayln!(self, "Available energy exceeded -- try again.");
                self.chew();
                key = Token::End;
                hits.clear();
                show_energy = true;
                continue;
            }
            key = self.scan();
        }
        if power == 0.0 {
            self.ididit = false;
            self.chew();
            return None;
        }
        if key == Token::Word && self.isit("no") {
            *stay_down = true;
        }
        self.chew();
        // The C version took the energy here and again when the shields jammed
        if fast {
            self.energy -= 200.0;
            if !self.shields_part(power) {
                return None;
            }
        }
        self.energy -= power;
        self.hittem(&hits);
        self.ididit = true;
        Some(power)
    }

    /// Land phaser hits on the enemies here, in list order.
    fn hittem(&mut self, hits: &[f64]) {
        self.io.skip(1);
        let mut k = 0;
        for &wham in hits {
            k += 1;
            if wham == 0.0 {
                continue;
            }
            let dust: f64 = 0.9 + 0.01 * self.rand();
            let hit = wham * dust.powf(self.kdist[k]);
            let before = self.kpower[k];
            self.kpower[k] -= (PHASEFAC * hit).min(before.abs()).copysign(before);
            let after = self.kpower[k];
            let (x, y) = (self.kx[k], self.ky[k]);
            let who = self.quad[(x, y)];
            if hit > 0.005 {
                sayln!(self, "{hit:.2} unit hit on {}", thing_at(who, x, y));
            } else {
                sayln!(self, "Very small hit on {}", thing_at(who, x, y));
            }
            if after == 0.0 {
                self.deadkl(x, y, who, x, y);
                if self.d.remkl == 0 {
                    self.finish(End::Won);
                }
                if self.alldone {
                    return;
                }
                k -= 1; // the list closed up
            } else if after > 0.0 && self.rand() >= 0.9 && after <= (0.4 + 0.4 * self.rand()) * before {
                sayln!(self, "{YEL}***{BLU}Mr. Spock{WHT}-  \"Captain, the vessel at{}", sector(x, y));
                sayln!(self, "   has just lost its firepower.\"");
                self.kpower[k] = -after;
            }
        }
    }

    // The CAPTURE command below comes from BSD Trek:
    //
    // Copyright (c) 1980, 1993
    //     The Regents of the University of California.  All rights reserved.
    //
    // Redistribution and use in source and binary forms, with or without
    // modification, are permitted provided that the following conditions
    // are met:
    // 1. Redistributions of source code must retain the above copyright
    //    notice, this list of conditions and the following disclaimer.
    // 2. Redistributions in binary form must reproduce the above copyright
    //    notice, this list of conditions and the following disclaimer in the
    //    documentation and/or other materials provided with the distribution.
    // 3. Neither the name of the University nor the names of its contributors
    //    may be used to endorse or promote products derived from this software
    //    without specific prior written permission.
    //
    // THIS SOFTWARE IS PROVIDED BY THE REGENTS AND CONTRIBUTORS ``AS IS'' AND
    // ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
    // IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
    // ARE DISCLAIMED.  IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS BE LIABLE
    // FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
    // DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
    // OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
    // HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
    // LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
    // OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
    // SUCH DAMAGE.

    /// Ask the weakest Klingon here to surrender. (Fat chance.)
    pub fn capture(&mut self) {
        self.ididit = false;
        self.time = 0.0;
        if self.d.brigfree == 0 {
            sayln!(self, "Security reports the brig is already full.");
            return;
        }
        if !self.reports() {
            sayln!(self, "{RED}Uhura{WHT}- \"We have no subspace radio communication, sir.\"");
            return;
        }
        if self.damage[dev::TRANSP] != 0.0 {
            sayln!(self, "{RED}Scotty{WHT}- \"Transporter damaged, sir.\"");
            return;
        }
        let weakest = (1..=self.nenhere)
            .filter(|&k| self.quad[(self.kx[k], self.ky[k])] != tile::ROMULAN)
            .min_by(|&a, &b| self.kpower[a].abs().total_cmp(&self.kpower[b].abs()));
        let Some(k) = weakest else {
            sayln!(self, "{RED}Uhura{WHT}- \"Getting no response, sir.\"");
            return;
        };
        self.time = 0.05;
        self.ididit = true;
        let odds = (self.energy / (self.kpower[k].abs() * self.nenhere as f64) * 2.5) as i32;
        if odds as f64 <= 100.0 * self.rand() {
            sayln!(self, "Fat chance, captain");
            return;
        }
        let (x, y) = (self.kx[k], self.ky[k]);
        sayln!(self, "Klingon captain at {x},{y} surrenders");
        let mut taken = (200.0 * self.rand()) as i32;
        if taken > 0 {
            sayln!(self, "{GRN}{}{WHT} Klingons commit suicide rather than be taken captive", 200 - taken);
        }
        if taken > self.d.brigfree {
            let spare = taken - self.d.brigfree;
            sayln!(self, "{GRN}{spare}{WHT} Klingons die because there is no room for them in the brig.");
            taken = self.d.brigfree;
        }
        self.d.brigfree -= taken;
        sayln!(self, "{GRN}{taken}{WHT} captives taken");
        self.deadkl(x, y, self.quad[(x, y)], x, y);
        if self.d.remkl == 0 {
            self.finish(End::Won);
        }
    }
}
