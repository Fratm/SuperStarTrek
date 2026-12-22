//! Getting around: warp, impulse, docking, time warps, probes, and calling
//! for help. From `moving.c`.

use crate::battle::step_along;
use crate::finish::End;
use crate::input::Token;
use crate::setup::in_quadrant;
use crate::state::*;
use crate::text::*;

impl Game {
    /// Move the ship `self.dist` quadrants along `self.direc`.
    pub fn lmove(&mut self) {
        if self.inorbit {
            sayln!(self, "{RED}SULU{WHT}- \"Leaving standard orbit.\"");
            self.inorbit = false;
        }
        let angle = (15.0 - self.direc) * 0.5235988;
        let (sin, cos) = (-angle.sin(), angle.cos());
        let bigger = sin.abs().max(cos.abs());
        let (dx, dy) = (sin / bigger, cos / bigger);

        let mut tractored = false;
        if self.d.date + self.time >= self.future[event::TBEAM] {
            if self.iscloaked {
                // They can't beam what they can't see
                self.future[event::TBEAM] =
                    self.d.date + self.time + self.expran(1.5 * self.intime / self.d.remcom as f64);
            }
            if self.d.date + self.time >= self.future[event::TBEAM] {
                // We'll be caught on the way
                tractored = true;
                let until = self.future[event::TBEAM] - self.d.date;
                self.condit = Cond::Red;
                self.dist = self.dist * until / self.time + 0.1;
                self.time = until + 1e-5;
            }
        }
        self.quad[(self.sectx, self.secty)] = tile::EMPTY;
        let (mut x, mut y) = (self.sectx as f64, self.secty as f64);
        let sectors = (10.0 * self.dist * bigger + 0.5) as i32;
        let mut stopped = false;
        for _ in 0..sectors {
            x += dx;
            y += dy;
            let (ix, iy) = ((x + 0.5) as i32, (y + 0.5) as i32);
            if !in_quadrant(ix, iy) {
                self.leave_quadrant(ix, iy, (dx, dy), bigger, tractored);
                return;
            }
            let what = self.quad[(ix, iy)];
            if what == tile::EMPTY {
                continue;
            }
            // Something in the way
            let stopegy = 50.0 * self.dist / self.time;
            self.dist = 0.1 * self.sector_dist(ix, iy);
            stopped = true;
            match what {
                tile::THOLIAN | tile::KLINGON | tile::COMMANDER | tile::SUPER | tile::ROMULAN => {
                    (self.sectx, self.secty) = (ix, iy);
                    self.ram(false, what, ix, iy);
                    if self.alldone {
                        return;
                    }
                }
                tile::BLACK_HOLE => {
                    self.io.skip(1);
                    slowly!(self, "{RED}***RED ALERT!  RED ALERT!{WHT}");
                    self.io.skip(1);
                    sayln!(self, "***{} pulled into black hole at{}", self.ship_name(), sector(ix, iy));
                    self.finish(End::BlackHole);
                    return;
                }
                _ => {
                    self.io.skip(1);
                    let how = if what == tile::WEB { "encounters Tholian web" } else { "blocked by object" };
                    sayln!(self, "{} {how} at{};", self.ship_name(), sector(ix, iy));
                    sayln!(self, "Emergency stop required {GRN}{stopegy:.2}{WHT} units of energy.");
                    self.energy -= stopegy;
                    self.sectx = (x - dx + 0.5) as i32;
                    self.secty = (y - dy + 0.5) as i32;
                    if self.energy <= 0.0 {
                        self.finish(End::NoEnergy);
                        return;
                    }
                }
            }
            break;
        }
        if sectors > 0 && !stopped {
            let (ix, iy) = ((x + 0.5) as i32, (y + 0.5) as i32);
            self.dist = 0.1 * self.sector_dist(ix, iy);
            (self.sectx, self.secty) = (ix, iy);
        }
        // Still in the same quadrant
        self.quad[(self.sectx, self.secty)] = self.ship_tile();
        if self.nenhere > 0 {
            for l in 1..=self.nenhere {
                let now = self.sector_dist(self.kx[l], self.ky[l]);
                self.kavgd[l] = 0.5 * (now + self.kdist[l]);
                self.kdist[l] = now;
            }
            self.sortkl();
            if !self.supernova_here() && self.iattak == 0 {
                self.attack(false);
            }
            for l in 1..=self.nenhere {
                self.kavgd[l] = self.kdist[l];
            }
        }
        self.newcnd();
        self.iattak = 0;
    }

    /// The ship has reached the edge of the quadrant, at sector (ix, iy).
    fn leave_quadrant(&mut self, ix: i32, iy: i32, step: (f64, f64), bigger: f64, tractored: bool) {
        // We're still here until we've gone. The C version left the ship's sector
        // empty, so an enemy could move into it, and if a tractor beam fell
        // through the ship stayed behind but was missing from the scan.
        self.quad[(self.sectx, self.secty)] = self.ship_tile();
        // They get a parting shot, unless a nova is throwing us out
        if self.nenhere != 0 && self.iattak != 2 && !self.iscloaked {
            self.newcnd();
            for l in 1..=self.nenhere {
                self.kavgd[l] = 0.5 * (hypot(ix - self.kx[l], iy - self.ky[l]) + self.kdist[l]);
            }
            if !self.supernova_here() {
                self.attack(false);
            }
            if self.alldone {
                return;
            }
        }
        // Where we'd end up, counting sectors across the whole galaxy
        let far = 10.0 * self.dist * bigger;
        let mut ix = ((10 * (self.quadx - 1) + self.sectx) as f64 + far * step.0 + 0.5) as i32;
        let mut iy = ((10 * (self.quady - 1) + self.secty) as f64 + far * step.1 + 0.5) as i32;
        // The barrier at the edge of the galaxy bounces us back
        let mut bounced = false;
        while !(1..=80).contains(&ix) || !(1..=80).contains(&iy) {
            bounced = true;
            for v in [&mut ix, &mut iy] {
                if *v <= 0 {
                    *v = 1 - *v;
                }
                if *v > 80 {
                    *v = 161 - *v;
                }
            }
        }
        if bounced {
            self.nkinks += 1;
            if self.nkinks == 3 {
                self.finish(End::Barrier);
                return;
            }
            sayln!(
                self,
                "\nYOU HAVE ATTEMPTED TO CROSS THE NEGATIVE ENERGY BARRIER\n\
                 AT THE EDGE OF THE GALAXY.  THE THIRD TIME YOU TRY THIS,\n\
                 YOU WILL BE DESTROYED.\n"
            );
        }
        if tractored {
            return; // the tractor beam decides where we go
        }
        let was = (self.quadx, self.quady);
        (self.quadx, self.quady) = ((ix + 9) / 10, (iy + 9) / 10);
        self.sectx = ix - 10 * (self.quadx - 1);
        self.secty = iy - 10 * (self.quady - 1);
        if (self.quadx, self.quady) != was {
            sayln!(self, "\nEntering{}", quadrant(self.quadx, self.quady));
        } else {
            sayln!(self, "(Negative energy barrier disturbs quadrant.)\n");
        }
        self.newqad(false);
    }

    pub fn dock(&mut self) {
        self.chew();
        if self.docked() {
            sayln!(self, "Already docked.");
            return;
        }
        if self.inorbit {
            sayln!(self, "You must first leave standard orbit.");
            return;
        }
        if !self.beside(self.basex, self.basey) {
            sayln!(self, "{} not adjacent to base.", self.ship_name());
            return;
        }
        if self.iscloaked {
            sayln!(self, "You cannot dock while cloaked.");
            return;
        }
        self.condit = Cond::Docked;
        sayln!(self, "Docked.");
        self.energy = self.energy.max(self.inenrg);
        self.shield = self.inshld;
        self.torps = self.intorps;
        self.lsupres = self.inlsr;
        let brig = self.brigcapacity - self.d.brigfree;
        if brig > 0 {
            sayln!(self, "{GRN}{brig}{WHT} captured Klingons transferred to base.");
            self.d.kcaptured += brig;
            self.d.brigfree = self.brigcapacity;
        }
        if self.stdamtim != NEVER && (self.future[event::CDBAS] < NEVER || self.isatb == 1) && !self.iseenit {
            sayln!(self, "{RED}Lt. Uhura{WHT}- \"Captain, an important message from the starbase:\"");
            self.attakreport();
            self.iseenit = true;
        }
    }

    /// The ship is next to a base or planet at (x, y). Zero means there isn't one.
    pub fn beside(&self, x: i32, y: i32) -> bool {
        x != 0 && (self.sectx - x).abs() <= 1 && (self.secty - y).abs() <= 1
    }

    /// Ask for a course, setting `direc` and `dist`. False if we're not going.
    ///
    /// For a probe, `first` is what was already typed after PROBE.
    fn getcd(&mut self, first: Option<Token>) -> bool {
        let isprobe = first.is_some();
        if self.landed && !isprobe {
            sayln!(self, "Dummy! You can't leave standard orbit until you");
            sayln!(self, "are back aboard the {}.", self.ship_name());
            self.chew();
            return false;
        }
        let kind = if isprobe { "navigation" } else { "movement" };
        let mut prompted = false;
        let mut first = first;
        let mut key;
        let automatic = loop {
            if self.damage[dev::COMPTR] != 0.0 {
                sayln!(self, "{YEL}Computer damaged; manual {kind} only{WHT}");
                self.chew();
                key = Token::End;
                break false;
            }
            key = match first.take() {
                Some(k) => k,
                None => self.scan(),
            };
            match key {
                Token::End => {
                    say!(self, "Manual or automatic- ");
                    prompted = true;
                    self.chew();
                }
                Token::Word if self.isit("manual") => {
                    key = self.scan();
                    break false;
                }
                Token::Word if self.isit("automatic") => {
                    key = self.scan();
                    break true;
                }
                Token::Word => {
                    self.huh();
                    return false;
                }
                Token::Number => {
                    sayln!(self, "(Manual {kind} assumed.)");
                    break false;
                }
            }
        };
        let (dx, dy);
        if automatic {
            while key == Token::End {
                let where_to = if isprobe { "Target quadrant" } else { "Destination sector" };
                say!(self, "{where_to} or quadrant&sector- ");
                self.chew();
                prompted = true;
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
                [qx, qy] if isprobe => (qx, qy, 5, 5),
                [sx, sy] => (self.quadx, self.quady, sx, sy),
                _ => {
                    self.huh();
                    return false;
                }
            };
            if !(1..=8).contains(&qx) || !(1..=8).contains(&qy) || !in_quadrant(sx, sy) {
                self.huh();
                return false;
            }
            self.io.skip(1);
            if !isprobe {
                if n.len() == 4 {
                    sayln!(self, "{YEL}Ensign Chekov{WHT}- \"Course laid in, Captain.\"");
                } else if prompted {
                    sayln!(self, "{RED}Helmsman Sulu{WHT}- \"Course locked in for{}.\"", sector(sx, sy));
                }
            }
            dx = (qy - self.quady) as f64 + 0.1 * (sy - self.secty) as f64;
            dy = (self.quadx - qx) as f64 + 0.1 * (self.sectx - sx) as f64;
        } else {
            while key == Token::End {
                say!(self, "X and Y displacements- ");
                self.chew();
                key = self.scan();
            }
            if key != Token::Number {
                self.huh();
                return false;
            }
            let x = self.num();
            let y = match self.scan() {
                Token::End => 0.0,
                Token::Number => self.num(),
                Token::Word => {
                    self.huh();
                    return false;
                }
            };
            (dx, dy) = if self.coordfixed { (y, -x) } else { (x, y) };
        }
        self.chew();
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        if !automatic && !isprobe {
            self.io.skip(1);
            sayln!(self, "{RED}Helmsman Sulu{WHT}- \"Aye, Sir.\"");
        }
        self.dist = (dx * dx + dy * dy).sqrt();
        self.direc = dx.atan2(dy) * 1.90985932;
        if self.direc < 0.0 {
            self.direc += 12.0;
        }
        true
    }

    pub fn impuls(&mut self) {
        self.ididit = false;
        if self.damage[dev::IMPULS] != 0.0 {
            self.chew();
            self.io.skip(1);
            sayln!(self, "{RED}Engineer Scott{WHT}- \"The impulse engines are damaged, Sir.\"");
            return;
        }
        let power = if self.energy > 30.0 {
            if !self.getcd(None) {
                return;
            }
            20.0 + 100.0 * self.dist
        } else {
            30.0
        };
        if power >= self.energy {
            self.io.skip(1);
            sayln!(self, "{BLU}First Officer Spock{WHT}- \"Captain, the impulse engines");
            sayln!(self, "require 20.0 units to engage, plus 100.0 units per");
            if self.energy > 30.0 {
                let max = 0.01 * (self.energy - 20.0) - 0.05;
                sayln!(self, "quadrant.  We can go, therefore, a maximum of {max:.1} quadrants.\"");
            } else {
                sayln!(self, "quadrant.  They are, therefore, useless.\"");
            }
            self.chew();
            return;
        }
        self.time = self.dist / 0.095;
        if self.time >= self.d.remtime {
            sayln!(self, "{BLU}First Officer Spock{WHT}- \"Captain, our speed under impulse");
            sayln!(self, "power is only 0.95 sectors per stardate. Are you sure");
            sayln!(self, "we dare spend the time?\"");
            if !self.ja() {
                self.time = 0.0;
                return;
            }
        }
        self.lmove();
        self.ididit = true;
        if self.alldone {
            return;
        }
        // lmove may have changed how far we got
        self.energy -= 20.0 + 100.0 * self.dist;
        if self.energy <= 0.0 {
            self.finish(End::NoEnergy);
        }
    }

    /// Energy to go `dist` at the current warp. Shields double it.
    fn warp_power(&self, dist: f64) -> f64 {
        dist * self.warpfac * self.warpfac * self.warpfac * if self.shldup { 2.0 } else { 1.0 }
    }

    /// The MOVE command.
    pub fn warp(&mut self) {
        self.ididit = false;
        let refusal = if self.iscloaked {
            "The warp engines had better not be used while cloaked, Sir.\""
        } else if self.damage[dev::WARPEN] > 10.0 {
            "The warp engines are damaged, Sir.\""
        } else if self.damage[dev::WARPEN] > 0.0 && self.warpfac > 4.0 {
            "Sorry, Captain. Until this damage\n  is repaired, I can only give you warp 4.\""
        } else {
            ""
        };
        if !refusal.is_empty() {
            self.chew();
            self.io.skip(1);
            sayln!(self, "{RED}Engineer Scott{WHT}- \"{refusal}");
            return;
        }
        if !self.getcd(None) {
            return;
        }
        let power = self.warp_power(self.dist + 0.05);
        if power >= self.energy {
            self.io.skip(1);
            sayln!(self, "Engineering to bridge--");
            if !self.shldup || 0.5 * power > self.energy {
                let best = (self.energy / (self.dist + 0.05)).powf(0.333333333) as i32;
                if best <= 0 {
                    sayln!(self, "{YEL}We can't do it, Captain. We haven't the energy{WHT}.");
                } else {
                    say!(self, "We haven't the energy, but we could do it at warp {GRN}{best}");
                    sayln!(self, "{WHT}{}", if self.shldup { ",\nif you'll lower the shields." } else { "." });
                }
            } else {
                sayln!(self, "{YEL}We haven't the energy to go that far with the shields up{WHT}.");
            }
            return;
        }
        self.time = 10.0 * self.dist / square(self.warpfac);
        if self.time >= 0.8 * self.d.remtime {
            self.io.skip(1);
            let percent = 100.0 * self.time / self.d.remtime;
            sayln!(self, "{BLU}First Officer Spock{WHT}- \"Captain, I compute that such");
            sayln!(self, "  a trip would require approximately {GRN}{percent:.2}{WHT} percent of our");
            sayln!(self, "  remaining time.  Are you sure this is wise?\"");
            if !self.ja() {
                self.time = 0.0;
                return;
            }
        }
        self.engage();
    }

    /// Go to warp on the course already set.
    fn engage(&mut self) {
        let (mut damaged, mut timewarp) = (false, false);
        if self.warpfac > 6.0 {
            // Pushing it. Engines may blow...
            if self.dist * square(6.0 - self.warpfac) / 66.666666666 > self.rand() {
                damaged = true;
                self.dist *= self.rand();
            }
            // ...and so may the space-time continuum
            if 0.5 * self.dist * 7.0f64.powf(self.warpfac - 10.0) > self.rand() {
                timewarp = true;
            }
            if (damaged || timewarp) && self.path_blocked() {
                (damaged, timewarp) = (false, false);
            }
        }
        self.lmove();
        if self.alldone {
            return;
        }
        self.energy -= self.warp_power(self.dist);
        if self.energy <= 0.0 {
            self.finish(End::NoEnergy);
            return;
        }
        self.time = 10.0 * self.dist / square(self.warpfac);
        if timewarp {
            self.timwrp();
        }
        if damaged {
            self.damage[dev::WARPEN] = self.damfac * (3.0 * self.rand() + 1.0);
            self.io.skip(1);
            sayln!(self, "Engineering to bridge--");
            sayln!(self, "  Scott here.  The warp engines are damaged.");
            sayln!(self, "  We'll have to reduce speed to warp 4.");
        }
        self.ididit = true;
    }

    /// Something between here and the edge of the quadrant would stop us.
    fn path_blocked(&self) -> bool {
        let angle = (15.0 - self.direc) * 0.5235998;
        let (dx, dy) = step_along(angle);
        let bigger = angle.sin().abs().max(angle.cos().abs());
        let (mut x, mut y) = (self.sectx as f64, self.secty as f64);
        for _ in 0..(10.0 * self.dist * bigger + 0.5) as i32 {
            x += dx;
            y += dy;
            let at = ((x + 0.5) as i32, (y + 0.5) as i32);
            if !in_quadrant(at.0, at.1) {
                break;
            }
            if self.quad[at] != tile::EMPTY {
                return true;
            }
        }
        false
    }

    /// The WARP command.
    pub fn setwrp(&mut self) {
        let key = loop {
            let key = self.scan();
            if key != Token::End {
                break key;
            }
            self.chew();
            say!(self, "Warp factor-");
        };
        let factor = self.num();
        self.chew();
        if key != Token::Number {
            self.huh();
            return;
        }
        let engines = self.damage[dev::WARPEN];
        if engines > 10.0 {
            sayln!(self, "{RED}Warp engines inoperative{WHT}.");
            return;
        }
        if engines > 0.0 && factor > 4.0 {
            sayln!(
                self,
                "{RED}Engineer Scott{WHT}- \"I'm doing my best, Captain,\n  but right now we can only go warp 4.\""
            );
            return;
        }
        if factor > 10.0 {
            sayln!(self, "{RED}Helmsman Sulu{WHT}- \"Our top speed is warp 10, Captain.\"");
            return;
        }
        if factor < 1.0 {
            sayln!(self, "{RED}Helmsman Sulu{WHT}- \"We can't go below warp 1, Captain.\"");
            return;
        }
        let old = std::mem::replace(&mut self.warpfac, factor);
        if factor <= old || factor <= 6.0 {
            sayln!(self, "{RED}Helmsman Sulu{WHT}- \"Warp factor {GRN}{factor:.1}{WHT}, Captain.\"");
            return;
        }
        let scotty = if factor < 8.0 {
            "Aye, but our maximum safe speed is warp 6."
        } else if factor == 10.0 {
            "Aye, Captain, we'll try it."
        } else {
            "Aye, Captain, but our engines may not take it."
        };
        sayln!(self, "{RED}Engineer Scott{WHT}- \"{scotty}\"");
    }

    /// Emergency automatic override: get out of a supernova. With `grab`, a
    /// tractor beam is taking the ship, so just rescue the captain.
    pub fn atover(&mut self, grab: bool) {
        self.chew();
        if self.landed {
            if self.damage[dev::TRANSP] != 0.0 {
                self.finish(End::PlanetNova);
                return;
            }
            sayln!(self, "Scotty rushes to the transporter controls.");
            if self.shldup {
                sayln!(self, "But with the shields up it's hopeless.");
                self.finish(End::PlanetNova);
                return;
            }
            slowly!(self, "His desperate attempt to rescue you . . .");
            if self.rand() <= 0.5 {
                sayln!(self, "{RED}fails{WHT}.");
                self.finish(End::PlanetNova);
                return;
            }
            sayln!(self, "{GRN}SUCCEEDS{WHT}!");
            self.landed = false;
            if self.imine {
                self.imine = false;
                say!(self, "The crystals mined were ");
                if self.rand() <= 0.25 {
                    sayln!(self, "{RED}lost{WHT}.");
                } else {
                    sayln!(self, "{GRN}saved{WHT}.");
                    self.icrystl = true;
                    self.cryprob = 0.05;
                }
            }
        }
        if grab {
            return;
        }
        if self.icraft {
            self.finish(End::ShuttleSupernova);
            return;
        }
        self.io.skip(1);
        loop {
            if self.justin {
                slowly!(self, "{RED}***RED ALERT!  RED ALERT!{WHT}");
                self.io.skip(1);
                sayln!(self, "The {} has stopped in a quadrant containing", self.ship_name());
                slowly!(self, "   a supernova.");
                self.io.skip(2);
            }
            sayln!(self, "{RED}***Emergency automatic override attempts to hurl {}", self.ship_name());
            sayln!(self, "safely out of quadrant{WHT}.");
            self.chart_quadrant(self.quadx, self.quady);
            if self.damage[dev::WARPEN] != 0.0 {
                self.io.skip(1);
                sayln!(self, "{RED}Warp engines damaged{WHT}.");
                self.finish(End::Supernova);
                return;
            }
            self.warpfac = 6.0 + 2.0 * self.rand();
            sayln!(self, "Warp factor set to {:.1}", self.warpfac);
            let far = 0.75 * self.energy / self.warp_power(1.0);
            self.dist = (1.4142 + self.rand()).min(far);
            self.time = 10.0 * self.dist / square(self.warpfac);
            self.direc = 12.0 * self.rand(); // how dumb!
            self.justin = false;
            self.inorbit = false;
            self.engage();
            if self.alldone {
                return;
            }
            if !self.justin {
                self.io.skip(1);
                sayln!(self, "{YEL}Insufficient energy to leave quadrant{WHT}.");
                self.finish(End::Supernova);
                return;
            }
            if !self.supernova_here() {
                break;
            }
        }
        if self.d.remkl == 0 {
            self.finish(End::Won); // the supernova got the last of them
        }
    }

    fn timwrp(&mut self) {
        sayln!(self, "{BLU}***TIME WARP ENTERED.{WHT}");
        if self.d.snap && self.rand() < 0.5 {
            let back = self.d.date - self.snapshot.date;
            sayln!(self, "You are traveling backwards in time {back:.2} stardates.");
            self.d = self.snapshot.clone();
            self.d.snap = false;
            // The brig may be the Enterprise's, but we could be on the Faerie Queene
            self.d.brigfree = self.d.brigfree.min(self.brigcapacity);
            let now = self.d.date;
            if self.d.remcom > 0 {
                self.future[event::TBEAM] = now + self.expran(self.intime / self.d.remcom as f64);
                self.future[event::BATTAK] = now + self.expran(0.3 * self.intime);
            }
            self.future[event::SUPERNOVA] = now + self.expran(0.5 * self.intime);
            self.future[event::SNAPSHOT] = now + self.expran(0.25 * self.d.remtime);
            if self.d.nscrem > 0 {
                self.future[event::SCMOVE] = now + 0.2777;
            }
            self.isatb = 0;
            self.future[event::CDBAS] = NEVER;
            self.future[event::SCDBAS] = NEVER;
            (self.batx, self.baty) = (0, 0);

            // The Galileo can't be in two places, or none
            let on_planet = (1..=self.inplan).any(|l| self.d.plnets[l].known == Known::ShuttleDown);
            if on_planet && self.iscraft == 1 && self.ship == Ship::Enterprise {
                sayln!(self, "{YEL}Chekov{WHT}-  \"Security reports the Galileo has disappeared, Sir!\"");
                self.iscraft = 0;
            }
            if !on_planet && self.iscraft == 0 && self.damage[dev::SHUTTL] >= 0.0 {
                sayln!(self, "{YEL}Chekov{WHT}-  \"Security reports the Galileo has reappeared in the dock!\"");
                self.iscraft = 1;
            }
            let radio = self.damage[dev::RADIO];
            if radio == 0.0 || self.stdamtim > now {
                for l in 1..=8 {
                    for ll in 1..=8 {
                        if self.starch[(l, ll)] > 1 {
                            self.chart_quadrant(l, ll);
                        }
                    }
                }
                sayln!(self, "Spock has reconstructed a correct star chart from memory");
                if radio > 0.0 {
                    self.stdamtim = now;
                }
            }
        } else {
            self.time = -0.5 * self.intime * self.rand().max(1e-9).ln();
            sayln!(self, "You are traveling forward in time {:.2} stardates.", self.time);
            // Cheat: no tractor beams during a time warp
            self.future[event::TBEAM] += self.time;
            self.damage[dev::RADIO] += self.time;
        }
        self.newqad(false);
    }

    pub fn probe(&mut self) {
        let refusal = if self.nprobes == 0 && self.ship == Ship::Enterprise {
            format!("{RED}Engineer Scott{WHT}- \"We have no more deep space probes, Sir.\"")
        } else if self.nprobes == 0 {
            "Ye Faerie Queene has no deep space probes.".into()
        } else if self.damage[dev::DSP] != 0.0 {
            format!("{RED}Engineer Scott{WHT}- \"The probe launcher is damaged, Sir.\"")
        } else if self.future[event::PROBE] != NEVER && self.reports() {
            format!("{RED}Uhura{WHT}- \"The previous probe is still reporting data, Sir.\"")
        } else if self.future[event::PROBE] != NEVER {
            format!("{BLU}Spock{WHT}-  \"Records show the previous probe has not yet\n   reached its destination.\"")
        } else {
            String::new()
        };
        if !refusal.is_empty() {
            self.chew();
            self.io.skip(1);
            sayln!(self, "{refusal}");
            return;
        }
        let mut key = self.scan();
        if key == Token::End {
            sayln!(self, "{} probe{} left.", self.nprobes, s(self.nprobes));
            say!(self, "Are you sure you want to fire a probe? ");
            if !self.ja() {
                return;
            }
        }
        let mut armed = false;
        if key == Token::Word && self.input.word == "armed" {
            armed = true;
            key = self.scan();
        } else if key == Token::End {
            say!(self, "Arm NOVAMAX warhead?");
            armed = self.ja();
        }
        if !self.getcd(Some(key)) {
            return;
        }
        self.isarmed = armed;
        self.nprobes -= 1;
        let angle = (15.0 - self.direc) * 0.5235988;
        (self.probeinx, self.probeiny) = step_along(angle);
        let bigger = angle.sin().abs().max(angle.cos().abs());
        self.proben = (10.0 * self.dist * bigger + 0.5) as i32;
        self.probex = (self.quadx * 10 + self.sectx - 1) as f64;
        self.probey = (self.quady * 10 + self.secty - 1) as f64;
        (self.probecx, self.probecy) = (self.quadx, self.quady);
        self.future[event::PROBE] = self.d.date + 0.01;
        sayln!(self, "{YEL}Ensign Chekov{WHT}-  \"The deep space probe is launched, Captain.\"");
    }

    /// The CALL command: ask a starbase to beam the whole ship in. There's
    /// more than one way to move in this game!
    pub fn help(&mut self) {
        self.chew();
        if self.docked() {
            sayln!(self, "{RED}Lt. Uhura{WHT}-  \"But Captain, we're already docked.\"");
            return;
        }
        if self.damage[dev::RADIO] != 0.0 {
            sayln!(self, "Subspace radio damaged.");
            return;
        }
        if self.d.rembase == 0 {
            sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, I'm not getting any response from Starbase.\"");
            return;
        }
        if self.landed {
            sayln!(self, "You must be aboard the {}.", self.ship_name());
            return;
        }
        self.nhelp += 1;
        let far;
        if self.basex != 0 {
            far = self.sector_dist(self.basex, self.basey);
        } else {
            let nearest = (1..=self.d.rembase)
                .map(|l| (self.d.baseqx[l], self.d.baseqy[l]))
                .min_by(|&a, &b| self.quad_dist(a).total_cmp(&self.quad_dist(b)));
            let Some(base) = nearest else { return };
            far = 10.0 * self.quad_dist(base);
            (self.quadx, self.quady) = base;
            self.newqad(true);
        }
        self.quad[(self.sectx, self.secty)] = tile::EMPTY;
        sayln!(self, "Starbase in{} responds--{} dematerializes.", quadrant(self.quadx, self.quady), self.ship_name());
        // Three tries, with worse odds the farther away it is
        let odds = (1.0 - 0.98f64.powf(far)).powf(0.33333333);
        let mut made_it = false;
        for nth in ["1st", "2nd", "3rd"] {
            say!(self, "{nth} attempt to re-materialize {}", self.ship_name());
            slowly!(self, " . . . . . ");
            if self.rand() > odds {
                made_it = true;
                break;
            }
            sayln!(self, "{RED}fails{WHT}.");
        }
        if made_it {
            for _ in 0..5 {
                let ix = (self.basex as f64 + 3.0 * self.rand() - 1.0) as i32;
                let iy = (self.basey as f64 + 3.0 * self.rand() - 1.0) as i32;
                if self.is_empty((ix, iy)) {
                    sayln!(self, "{GRN}succeeds{WHT}.");
                    (self.sectx, self.secty) = (ix, iy);
                    self.quad[(ix, iy)] = self.ship_tile();
                    self.dock();
                    self.io.skip(1);
                    sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Captain, we made it!\"");
                    return;
                }
            }
        }
        self.finish(End::Materialize);
    }

    fn quad_dist(&self, q: (i32, i32)) -> f64 {
        hypot(q.0 - self.quadx, q.1 - self.quady)
    }
}
