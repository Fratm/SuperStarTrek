//! How the enemy moves. From `ai.c`.

use crate::setup::in_quadrant;
use crate::state::*;
use crate::text::*;

impl Game {
    /// An enemy tries to leave the quadrant through the edge it has reached.
    fn tryexit(&mut self, lookx: i32, looky: i32, who: u8, k: i32, running: bool) -> bool {
        let to = (self.quadx + (lookx + 9) / 10 - 1, self.quady + (looky + 9) / 10 - 1);
        let on_map = (1..=8).contains(&to.0) && (1..=8).contains(&to.1);
        // Not through the barrier, into a supernova, or where 9 Klingons already are
        if !on_map || self.d.galaxy[to] > 899 {
            return false;
        }
        if who == tile::ROMULAN {
            return false; // Romulans never run
        }
        let here = (self.quadx, self.quady);
        if !running {
            if who == tile::COMMANDER {
                // Commanders don't share, and won't leave a base they're attacking
                if (1..=self.d.remcom).any(|l| (self.d.cx[l], self.d.cy[l]) == to) || (self.batx, self.baty) == here {
                    return false;
                }
            }
            if self.kpower[k] > 1000.0 {
                return false;
            }
        }
        if self.damage[dev::SRSENS] == 0.0 || self.damage[dev::LRSENS] == 0.0 || self.docked() {
            sayln!(self, "***{} escapes to{} (and regains strength).", enemy_name(who), quadrant(to.0, to.1));
        }
        self.drop_enemy(k);
        self.klhere -= 1;
        if !self.docked() {
            self.newcnd();
        }
        self.d.galaxy[here] -= 100;
        self.d.galaxy[to] += 100;
        if who == tile::SUPER {
            self.ishere = false;
            self.iscate = false;
            self.ientesc = false;
            self.isatb = 0;
            self.future[event::SCMOVE] = 0.2777 + self.d.date;
            self.future[event::SCDBAS] = NEVER;
            (self.d.isx, self.d.isy) = to;
        } else if who == tile::COMMANDER {
            // The C version did this for ordinary Klingons too, which moved
            // the commander to a quadrant he wasn't in.
            if let Some(l) = (1..=self.d.remcom).find(|&l| (self.d.cx[l], self.d.cy[l]) == here) {
                (self.d.cx[l], self.d.cy[l]) = to;
            }
            self.comhere = false;
        }
        true
    }

    /// Take enemy `k` off the local lists by moving the last one into its place.
    fn drop_enemy(&mut self, k: i32) {
        let last = self.nenhere;
        self.kx[k] = self.kx[last];
        self.ky[k] = self.ky[last];
        self.kavgd[k] = self.kavgd[last];
        self.kpower[k] = self.kpower[last];
        self.kdist[k] = self.kdist[last];
        self.nenhere -= 1;
    }

    /// How far this enemy wants to move: positive is toward the ship.
    ///
    /// It weighs its own strength against what the Enterprise can bring to
    /// bear. A 650 point advantage holds its ground, 800 comes forward one
    /// sector, 950 two, 150 backs off four, and so on. Past 1000 it moves in
    /// for the kill, unless the ship is docked, which makes it keep away.
    fn eagerness(&mut self, k: i32) -> i32 {
        let dist = self.kdist[k];
        let (com, sup) = (self.comhere as i32, self.ishere as i32);
        let allies = if self.skill > 3 {
            (((com * 2 + sup * 2) as f64 + self.klhere as f64 * 1.23 + self.irhere as f64 * 1.5) / 2.0) as i32
        } else {
            com + sup
        };
        let mut forces = self.kpower[k] + 100.0 * self.nenhere as f64 + (400 * (allies - 1)) as f64;
        if !self.shldup {
            forces += 1000.0;
        }
        let phasers = self.damage[dev::PHASER] == 0.0;
        let tubes = self.damage[dev::PHOTON] == 0.0;
        if phasers || tubes {
            forces += if phasers { -(0.2 * (self.energy - 2500.0)) } else { 300.0 };
            forces += if tubes { -(50.0 * self.torps as f64) } else { 300.0 };
        } else {
            forces += 1000.0;
        }
        let mut motion = 0;
        if forces <= 1000.0 && !self.docked() {
            motion = ((forces + 200.0 * self.rand()) / 150.0 - 5.0) as i32;
        } else {
            if forces > 1000.0 {
                motion = ((1.0 - square(self.rand())) * dist + 1.0) as i32;
            }
            if self.docked() {
                motion = (motion as f64 - self.skill as f64 * (2.0 - square(self.rand()))) as i32;
            }
        }
        motion.clamp(-self.skill, self.skill)
    }

    fn movebaddy(&mut self, comx: i32, comy: i32, k: i32, who: u8) {
        let old_dist = self.kdist[k];
        let mdist = (old_dist + 0.5) as i32;
        // A super-commander in trouble runs for it. His spy tells him when.
        let running =
            who == tile::SUPER && (self.kpower[k] <= 500.0 || (self.docked() && self.damage[dev::PHOTON] == 0.0));
        let motion = if running { -10 } else { self.eagerness(k) };
        if motion == 0 {
            return;
        }
        let mut steps = motion.abs();
        if motion > 0 {
            steps = steps.min(mdist); // don't overshoot
        }
        let steps = steps.clamp(1, 10);

        // Preferred direction
        let (dx, dy) = (self.sectx - comx, self.secty - comy);
        let mx = if 2 * dx.abs() < dy.abs() { 0 } else { dx.signum() * motion.signum() };
        let my = if 2 * dy.abs() < dx.abs() { 0 } else { dy.signum() * motion.signum() };
        let (mut nextx, mut nexty) = (comx, comy);
        self.quad[(comx, comy)] = tile::EMPTY;
        for _ in 0..steps {
            let (mut lookx, mut looky) = (nextx + mx, nexty + my);
            // Ways to sidle around whatever is in the way
            let mut krawlx = if mx < 0 { 1 } else { -1 };
            let mut krawly = if my < 0 { 1 } else { -1 };
            let mut success = false;
            for _ in 0..20 {
                if !(1..=10).contains(&lookx) {
                    if motion < 0 && self.tryexit(lookx, looky, who, k, running) {
                        return;
                    }
                    if krawlx == mx || my == 0 {
                        break;
                    }
                    lookx = nextx + krawlx;
                    krawlx = -krawlx;
                } else if !(1..=10).contains(&looky) {
                    if motion < 0 && self.tryexit(lookx, looky, who, k, running) {
                        return;
                    }
                    if krawly == my || mx == 0 {
                        break;
                    }
                    looky = nexty + krawly;
                    krawly = -krawly;
                } else if self.quad[(lookx, looky)] != tile::EMPTY {
                    // Commanders will ram
                    if (lookx, looky) == (self.sectx, self.secty) && (who == tile::COMMANDER || who == tile::SUPER) {
                        self.ram(true, who, comx, comy);
                        return;
                    }
                    if krawlx != mx && my != 0 {
                        lookx = nextx + krawlx;
                        krawlx = -krawlx;
                    } else if krawly != my && mx != 0 {
                        looky = nexty + krawly;
                        krawly = -krawly;
                    } else {
                        break;
                    }
                } else {
                    success = true;
                    break;
                }
            }
            if !success {
                break;
            }
            (nextx, nexty) = (lookx, looky);
        }
        self.quad[(nextx, nexty)] = who;
        if (nextx, nexty) != (comx, comy) {
            self.kx[k] = nextx;
            self.ky[k] = nexty;
            self.kdist[k] = self.sector_dist(nextx, nexty);
            self.kavgd[k] = self.kdist[k];
            if self.damage[dev::SRSENS] == 0.0 || self.docked() {
                let way = if self.kdist[k] < old_dist { "advances" } else { "retreats" };
                sayln!(self, "***{} {way} to{}", enemy_name(who), sector(nextx, nexty));
            }
        }
    }

    /// Move the commanders here. In Expert and Emeritus games everyone moves.
    pub fn movcom(&mut self) {
        for (here, who) in [(self.comhere, tile::COMMANDER), (self.ishere, tile::SUPER)] {
            if !here {
                continue;
            }
            if let Some(i) = (1..=self.nenhere).find(|&i| self.quad[(self.kx[i], self.ky[i])] == who) {
                self.movebaddy(self.kx[i], self.ky[i], i, who);
                if self.alldone {
                    return;
                }
            }
        }
        if self.skill > 3 {
            // Last, so they can go by what the commanders did
            let mut i = 1;
            while i <= self.nenhere {
                let at = (self.kx[i], self.ky[i]);
                let who = self.quad[at];
                if who == tile::KLINGON || who == tile::ROMULAN {
                    self.movebaddy(at.0, at.1, i, who);
                }
                i += 1;
            }
        }
        self.sortkl();
    }

    /// Move the super-commander to a quadrant, if he can go there.
    fn sc_moves_to(&mut self, x: i32, y: i32, avoid_ship: bool, shown: &mut bool) -> bool {
        let on_map = (1..=8).contains(&x) && (1..=8).contains(&y);
        if !on_map || (x, y) == (self.quadx, self.quady) || self.d.galaxy[(x, y)] > 899 {
            return false;
        }
        if avoid_ship && (1..=self.d.rembase).any(|i| (self.d.baseqx[i], self.d.baseqy[i]) == (x, y)) {
            return false; // the Enterprise might turn up at a base
        }
        self.d.galaxy[(self.d.isx, self.d.isy)] -= 100;
        (self.d.isx, self.d.isy) = (x, y);
        self.d.galaxy[(x, y)] += 100;
        if self.iscate {
            // He was here with us, and now he's gone
            self.iscate = false;
            self.isatb = 0;
            self.ishere = false;
            self.ientesc = false;
            self.future[event::SCDBAS] = NEVER;
            if let Some(i) = (1..=self.nenhere).find(|&i| self.quad[(self.kx[i], self.ky[i])] == tile::SUPER) {
                self.quad[(self.kx[i], self.ky[i])] = tile::EMPTY;
                self.drop_enemy(i);
            }
            self.klhere -= 1;
            if !self.docked() {
                self.newcnd();
            }
            self.sortkl();
        }
        // Planets with crystals are no use to him, so nobody else gets them
        let planet = (1..=self.inplan).find(|&i| {
            let p = &self.d.plnets[i];
            (p.x, p.y) == (x, y) && p.crystals
        });
        if let Some(i) = planet {
            self.d.plnets[i] = Planet::default();
            self.d.newstuf[(x, y)] -= 1;
            if self.reports() {
                self.announce(shown);
                sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, Starfleet Intelligence reports");
                sayln!(self, "   a planet in{} has been destroyed", quadrant(x, y));
                sayln!(self, "   by the Super-commander.\"");
            }
        }
        true
    }

    /// The super-commander's move: keep clear of the ship, or go after a base.
    pub fn scom(&mut self, shown: &mut bool) {
        let elapsed = self.d.date - self.indate;
        let kills = (self.d.killc + self.d.killk) as f64;
        let passive = kills / (self.d.date + 0.01 - self.indate) < 0.1 * self.skill as f64 * (self.skill as f64 + 1.0)
            || elapsed < 3.0;
        let (mut dx, mut dy);
        if !self.iscate && passive {
            (dx, dy) = (self.d.isx - self.quadx, self.d.isy - self.quady);
            if hypot(dx, dy) > 2.0 {
                (dx, dy) = (self.d.isy - self.quady, self.quadx - self.d.isx); // circle
            }
        } else {
            if self.d.rembase <= 0 {
                self.future[event::SCMOVE] = NEVER;
                return;
            }
            let mut bases: Vec<(f64, i32)> = (1..=self.d.rembase)
                .map(|i| (hypot(self.d.baseqx[i] - self.d.isx, self.d.baseqy[i] - self.d.isy), i))
                .collect();
            bases.sort_by(|a, b| a.0.total_cmp(&b.0));
            // The nearest base with no commander, no Enterprise, no crowd, and
            // not already under attack. Failing that, one with a commander.
            let mut pick = None;
            for (_, i) in bases {
                let b = (self.d.baseqx[i], self.d.baseqy[i]);
                if b == (self.quadx, self.quady) || b == (self.batx, self.baty) || self.d.galaxy[b] > 899 {
                    continue;
                }
                if (1..=self.d.remcom).any(|j| (self.d.cx[j], self.d.cy[j]) == b) {
                    pick = pick.or(Some(b));
                } else {
                    pick = Some(b);
                    break;
                }
            }
            let Some(b) = pick else { return };
            (dx, dy) = (b.0 - self.d.isx, b.1 - self.d.isy);
        }
        (dx, dy) = (dx.signum(), dy.signum());

        let (x, y) = (self.d.isx, self.d.isy);
        if !self.sc_moves_to(x + dx, y + dy, passive, shown) {
            // Try something near what he wanted
            let others = if dx == 0 {
                [(x + 1, y + dy), (x - 1, y + dy)]
            } else if dy == 0 {
                [(x + dx, y + 1), (x + dx, y - 1)]
            } else {
                [(x + dx, y), (x, y + dy)]
            };
            for (x, y) in others {
                if self.sc_moves_to(x, y, passive, shown) {
                    break;
                }
            }
        }

        if self.d.rembase == 0 {
            self.future[event::SCMOVE] = NEVER;
        }
        let at = (self.d.isx, self.d.isy);
        let base_here = (1..=self.d.rembase).any(|i| (self.d.baseqx[i], self.d.baseqy[i]) == at);
        if base_here && at != (self.batx, self.baty) {
            if passive {
                return;
            }
            self.iseenit = false;
            self.isatb = 1;
            self.future[event::SCDBAS] = self.d.date + 1.0 + 2.0 * self.rand();
            if self.batx != 0 {
                self.future[event::SCDBAS] += self.future[event::CDBAS] - self.d.date;
            }
            if !self.reports() {
                return;
            }
            self.iseenit = true;
            self.announce(shown);
            sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, the starbase in{}", quadrant(at.0, at.1));
            sayln!(self, "   reports that it is under attack from the Klingon Super-commander.");
            sayln!(self, "   It can survive until stardate {:.1} .\"", self.future[event::SCDBAS]);
            if self.resting {
                sayln!(self, "Mr. Spock-  \"Captain, shall we cancel the rest period?\"");
                if self.ja() {
                    self.resting = false;
                    self.time = 0.0;
                }
            }
            return;
        }
        if self.rand() > 0.2 || !self.reports() || self.starch[at] > 0 {
            return;
        }
        self.announce(shown);
        sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, Starfleet Intelligence reports");
        sayln!(self, "   the Super-commander is in{}.\"", quadrant(at.0, at.1));
    }

    /// The Tholian goes corner to corner, spinning a web around the quadrant.
    pub fn movetho(&mut self) {
        if !self.ithere || self.justin {
            return;
        }
        let from = (self.ithx, self.ithy);
        let to = match from {
            (1, 1) => (1, 10),
            (1, 10) => (10, 10),
            (10, 10) => (10, 1),
            (10, 1) => (1, 1),
            _ => {
                self.ithere = false;
                return;
            }
        };
        if self.quad[to] != tile::EMPTY && self.quad[to] != tile::WEB {
            return; // blocked
        }
        self.quad[from] = tile::WEB;
        let step = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
        let mut at = from;
        while at != to {
            at = (at.0 + step.0, at.1 + step.1);
            if self.quad[at] == tile::EMPTY {
                self.quad[at] = tile::WEB;
            }
        }
        self.quad[to] = tile::THOLIAN;
        (self.ithx, self.ithy) = to;

        let sealed = (1..=10).all(|i| {
            [(1, i), (10, i), (i, 1), (i, 10)]
                .iter()
                .all(|&e| self.quad[e] == tile::WEB || self.quad[e] == tile::THOLIAN)
        });
        if sealed {
            self.quad[to] = tile::WEB;
            self.dropin(tile::BLACK_HOLE);
            sayln!(self, "***{} completes web.", thing_at(tile::THOLIAN, to.0, to.1));
            self.ithere = false;
            (self.ithx, self.ithy) = (0, 0);
        }
    }

    /// True if there's a place to be put at `at`.
    pub fn is_empty(&self, at: (i32, i32)) -> bool {
        in_quadrant(at.0, at.1) && self.quad[at] == tile::EMPTY
    }
}
