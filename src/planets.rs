//! Planets, the shuttle, dilithium, and the Death Ray. From `planets.c`.

use crate::finish::End;
use crate::state::*;
use crate::text::*;

impl Game {
    /// Let the time an operation takes go by. True if something interrupted it.
    fn consume_time(&mut self) -> bool {
        self.ididit = true;
        self.events();
        self.alldone || self.supernova_here() || self.justin
    }

    fn planet(&self) -> &Planet {
        &self.d.plnets[self.iplnet]
    }

    fn know(&mut self, known: Known) {
        self.d.plnets[self.iplnet].known = known;
    }

    /// The crystals come aboard along with the landing party.
    fn stow_crystals(&mut self) {
        if std::mem::take(&mut self.imine) {
            self.icrystl = true;
            self.cryprob = 0.05;
        }
    }

    /// The PLANETS command.
    pub fn preport(&mut self) {
        self.io.skip(1);
        self.chew();
        sayln!(self, "{BLU}Spock{WHT}-  \"Planet report follows, Captain.\"");
        self.io.skip(1);
        let mut any = false;
        for i in 1..=self.inplan {
            let p = self.d.plnets[i].clone();
            if p.known == Known::No {
                continue;
            }
            any = true;
            sayln!(
                self,
                "{}   class {}   {}dilithium crystals present.",
                quadrant(p.x, p.y),
                class_name(p.pclass),
                if p.crystals { "" } else { "no " }
            );
            if p.known == Known::ShuttleDown {
                sayln!(self, "    Shuttle Craft Galileo on surface.");
            }
        }
        if !any {
            sayln!(self, "No information available.");
        }
    }

    pub fn orbit(&mut self) {
        self.io.skip(1);
        self.chew();
        self.ididit = false;
        if self.inorbit {
            sayln!(self, "Already in standard orbit.");
            return;
        }
        if self.damage[dev::WARPEN] != 0.0 && self.damage[dev::IMPULS] != 0.0 {
            sayln!(self, "Both warp and impulse engines damaged.");
            return;
        }
        if !self.beside(self.plnetx, self.plnety) {
            sayln!(self, "{} not adjacent to planet.\n", self.ship_name());
            return;
        }
        self.time = 0.02 + 0.03 * self.rand();
        sayln!(self, "{RED}Helmsman Sulu{WHT}-  \"Entering standard orbit, Sir.\"");
        self.newcnd();
        if self.consume_time() {
            return;
        }
        self.height = (1400.0 + 7200.0 * self.rand()) as i32;
        sayln!(self, "{RED}Sulu{WHT}-  \"Entered orbit at altitude {GRN}{:.2}{WHT} kilometers.\"", self.height as f64);
        self.inorbit = true;
    }

    /// The SENSORS command.
    pub fn sensor(&mut self) {
        self.io.skip(1);
        self.chew();
        if self.damage[dev::SRSENS] != 0.0 {
            sayln!(self, "Short range sensors damaged.");
            return;
        }
        if self.plnetx == 0 {
            sayln!(self, "No planet in this quadrant.");
            return;
        }
        let p = self.planet().clone();
        sayln!(self, "{BLU}Spock{WHT}-  \"Sensor scan for{}-", quadrant(self.quadx, self.quady));
        self.io.skip(1);
        let pad = if self.io.narrow() { "  " } else { "         " };
        sayln!(self, "{pad}Planet at{} is of class {}.", sector(self.plnetx, self.plnety), class_name(p.pclass));
        if p.known == Known::ShuttleDown {
            sayln!(self, "{pad}Sensors show Galileo still on surface.");
        }
        sayln!(self, "{pad}Readings indicate{} dilithium crystals present.\"", if p.crystals { "" } else { " no" });
        if p.known == Known::No {
            self.know(Known::Yes);
        }
    }

    /// The TRANSPORT command.
    pub fn beam(&mut self) {
        self.chew();
        self.io.skip(1);
        let shuttle_down = self.planet().known == Known::ShuttleDown;
        if self.damage[dev::TRANSP] != 0.0 {
            sayln!(self, "Transporter damaged.");
            if self.damage[dev::SHUTTL] == 0.0 && (shuttle_down || self.iscraft == 1) {
                self.io.skip(1);
                sayln!(self, "{BLU}Spock{WHT}-  \"May I suggest the shuttle craft, Sir?\" ");
                if self.ja() {
                    self.shuttle();
                }
            }
            return;
        }
        if !self.inorbit {
            sayln!(self, "{} not in standard orbit.", self.ship_name());
            return;
        }
        if self.shldup {
            sayln!(self, "Impossible to transport through shields.");
            return;
        }
        if self.planet().known == Known::No {
            sayln!(self, "{BLU}Spock{WHT}-  \"Captain, we have no information on this planet");
            sayln!(self, "  and Starfleet Regulations clearly state that in this situation");
            sayln!(self, "  you may not go down.\"");
            return;
        }
        if self.landed {
            if shuttle_down {
                say!(self, "{BLU}Spock{WHT}-  \"Wouldn't you rather take the Galileo?\" ");
                if self.ja() {
                    self.chew();
                    return;
                }
                sayln!(self, "Your crew hides the Galileo to prevent capture by aliens.");
            }
            sayln!(self, "Landing party assembled, ready to beam up.");
            self.io.skip(1);
            sayln!(self, "Kirk whips out communicator...");
            slowly!(self, "BEEP  BEEP  BEEP");
            self.io.skip(2);
            sayln!(self, "\"Kirk to Enterprise-  Lock on coordinates...energize.\"");
        } else {
            if !self.planet().crystals {
                sayln!(self, "{BLU}Spock{WHT}-  \"Captain, I fail to see the logic in");
                sayln!(self, "  exploring a planet with no dilithium crystals.");
                say!(self, "  Are you sure this is wise?\" ");
                if !self.ja() {
                    self.chew();
                    return;
                }
            }
            sayln!(self, "{RED}Scotty{WHT}-  \"Transporter room ready, Sir.\"");
            self.io.skip(1);
            sayln!(self, "Kirk, and landing party prepare to beam down to planet surface.");
            self.io.skip(1);
            sayln!(self, "{YEL}Kirk{WHT}-  \"Energize.\"");
        }
        self.io.skip(1);
        slowly!(self, "WWHOOOIIIIIRRRRREEEE.E.E.  .  .  .  .   .    .");
        self.io.skip(2);
        if self.rand() > 0.98 {
            slowly!(self, "BOOOIIIOOOIIOOOOIIIOIING . . .");
            self.io.skip(2);
            sayln!(self, "{RED}Scotty{WHT}-  \"Oh my God!  I've lost them.\"");
            self.finish(End::LostInTransport);
            return;
        }
        slowly!(self, ".    .   .  .  .  .  .E.E.EEEERRRRRIIIIIOOOHWW");
        self.io.skip(2);
        sayln!(self, "Transport complete.");
        self.landed = !self.landed;
        if self.landed {
            if shuttle_down {
                sayln!(self, "The shuttle craft Galileo is here!");
            }
            self.imine = false;
        } else {
            self.stow_crystals();
        }
    }

    pub fn mine(&mut self) {
        self.ididit = false;
        self.io.skip(1);
        self.chew();
        if !self.landed {
            sayln!(self, "Mining party not on planet.");
            return;
        }
        if !self.planet().crystals {
            sayln!(self, "No dilithium crystals on this planet.");
            return;
        }
        if self.imine {
            sayln!(self, "You've already mined enough crystals for this trip.");
            return;
        }
        if self.icrystl && self.cryprob == 0.05 {
            sayln!(self, "With all those fresh crystals aboard the {}", self.ship_name());
            sayln!(self, "there's no reason to mine more at this time.");
            return;
        }
        self.time = (0.1 + 0.2 * self.rand()) * self.planet().pclass as f64;
        if self.consume_time() {
            return;
        }
        sayln!(self, "Mining operation complete.");
        self.imine = true;
    }

    /// The CRYSTALS command: feed raw dilithium to the engines.
    pub fn usecrystals(&mut self) {
        self.io.skip(1);
        self.chew();
        if !self.icrystl {
            sayln!(self, "No dilithium crystals available.");
            return;
        }
        if self.energy >= 1000.0 {
            sayln!(self, "{BLU}Spock{WHT}-  \"Captain, Starfleet Regulations prohibit such an operation");
            sayln!(self, "  except when condition Yellow exists.\"");
            return;
        }
        sayln!(self, "{BLU}Spock{WHT}- \"Captain, I must warn you that loading");
        sayln!(self, "  raw dilithium crystals into the ship's power");
        sayln!(self, "  system may risk a severe explosion.");
        say!(self, "  Are you sure this is wise?\" ");
        if !self.ja() {
            self.chew();
            return;
        }
        self.io.skip(1);
        sayln!(self, "{RED}Engineering Officer Scott{WHT}-  \"(GULP) Aye Sir.");
        sayln!(self, "  Mr. Spock and I will try it.\"");
        self.io.skip(1);
        sayln!(self, "{BLU}Spock{WHT}-  \"Crystals in place, Sir.");
        sayln!(self, "  Ready to activate circuit.\"");
        self.io.skip(1);
        slowly!(self, "{RED}Scotty{WHT}-  \"Keep your fingers crossed, Sir!\"");
        self.io.skip(1);
        if self.rand() <= self.cryprob {
            slowly!(self, "  \"Activating now! - - No good!  It's***");
            self.io.skip(2);
            self.ka_boom();
            return;
        }
        self.energy += 5000.0 * (1.0 + 0.9 * self.rand());
        slowly!(self, "  \"Activating now! - - ");
        sayln!(self, "The instruments");
        sayln!(self, "   are going crazy, but I think it's");
        sayln!(self, "   going to work!!  Congratulations, Sir!\"");
        self.cryprob *= 2.0; // pushing your luck
    }

    fn ka_boom(&mut self) {
        slowly!(self, "***RED ALERT!  RED A*L********************************");
        self.io.skip(1);
        self.stars();
        slowly!(self, "******************   KA-BOOM!!!!   *******************");
        self.io.skip(1);
        self.kaboom();
    }

    pub fn shuttle(&mut self) {
        self.chew();
        self.io.skip(1);
        self.ididit = false;
        let shuttle_down = self.planet().known == Known::ShuttleDown;
        let damage = self.damage[dev::SHUTTL];
        let refusal = if damage == -1.0 && self.inorbit && shuttle_down {
            "Ye Faerie Queene has no shuttle craft bay to dock it at.".to_string()
        } else if damage == -1.0 {
            "Ye Faerie Queene had no shuttle craft.".into()
        } else if damage > 0.0 {
            "The Galileo is damaged.".into()
        } else if damage < 0.0 {
            "Shuttle craft is now serving Big Mac's.".into()
        } else if !self.inorbit {
            format!("{} not in standard orbit.", self.ship_name())
        } else if !shuttle_down && self.iscraft != 1 {
            "Shuttle craft not currently available.".into()
        } else if !self.landed && shuttle_down {
            "You will have to beam down to retrieve the shuttle craft.".into()
        } else if self.shldup || self.docked() {
            "Shuttle craft cannot pass through shields.".into()
        } else if self.planet().known == Known::No {
            format!(
                "{BLU}Spock{WHT}-  \"Captain, we have no information on this planet\n  \
                 and Starfleet Regulations clearly state that in this situation\n  \
                 you may not fly down.\""
            )
        } else {
            String::new()
        };
        if !refusal.is_empty() {
            sayln!(self, "{refusal}");
            return;
        }
        self.time = 3.0e-5 * self.height as f64;
        if self.time >= 0.8 * self.d.remtime {
            let percent = 100.0 * self.time / self.d.remtime;
            sayln!(self, "{BLU}First Officer Spock{WHT}-  \"Captain, I compute that such");
            sayln!(self, "  a maneuver would require approximately {percent:.4}% of our");
            sayln!(self, "  remaining time. Are you sure this is wise?\" ");
            if !self.ja() {
                self.time = 0.0;
                return;
            }
        }
        if self.landed && self.iscraft == 1 {
            // Send it down to fetch the captain
            if self.damage[dev::TRANSP] == 0.0 {
                say!(self, "{BLU}Spock{WHT}-  \"Would you rather use the transporter?\" ");
                if self.ja() {
                    self.time = 0.0;
                    self.beam();
                    return;
                }
                say!(self, "Shuttle crew");
            } else {
                say!(self, "Rescue party");
            }
            sayln!(self, " boards Galileo and swoops toward planet surface.");
            self.iscraft = 0;
            self.io.skip(1);
            if self.consume_time() {
                return;
            }
            self.know(Known::ShuttleDown);
            sayln!(self, "Trip complete.");
        } else if self.landed {
            sayln!(self, "You and your mining party board the");
            sayln!(self, "shuttle craft for the trip back to the Enterprise.");
            self.io.skip(1);
            sayln!(self, "The short hop begins . . .");
            self.know(Known::Yes);
            self.icraft = true;
            self.io.skip(1);
            self.landed = false;
            if self.consume_time() {
                return;
            }
            self.iscraft = 1;
            self.icraft = false;
            self.stow_crystals();
            sayln!(self, "Trip complete.");
        } else {
            sayln!(self, "Mining party assembles in the hangar deck,");
            sayln!(self, "ready to board the shuttle craft \"Galileo\".");
            self.io.skip(1);
            slowly!(self, "The hangar doors open; the trip begins.");
            self.io.skip(1);
            self.icraft = true;
            self.iscraft = 0;
            if self.consume_time() {
                return;
            }
            self.know(Known::ShuttleDown);
            self.landed = true;
            self.icraft = false;
            sayln!(self, "Trip complete.");
        }
    }

    pub fn deathray(&mut self) {
        let works = self.rand() > 0.30;
        self.ididit = false;
        self.io.skip(1);
        self.chew();
        if self.ship != Ship::Enterprise {
            sayln!(self, "Ye Faerie Queene has no death ray.");
            return;
        }
        if self.nenhere == 0 {
            sayln!(self, "{RED}Sulu{WHT}-  \"But Sir, there are no enemies in this quadrant.\"");
            return;
        }
        if self.damage[dev::DRAY] > 0.0 {
            sayln!(self, "Death Ray is damaged.");
            return;
        }
        sayln!(self, "{BLU}Spock{WHT}-  \"Captain, the 'Experimental Death Ray'");
        sayln!(self, "  is highly unpredictable.  Considering the alternatives,");
        sayln!(self, "  are you sure this is wise?\" ");
        if !self.ja() {
            return;
        }
        self.fire_death_ray(works);
    }

    pub fn fire_death_ray(&mut self, works: bool) {
        sayln!(self, "{BLU}Spock{WHT}-  \"Acknowledged.\"");
        self.io.skip(1);
        self.ididit = true;
        slowly!(self, "WHOOEE ... WHOOEE ... WHOOEE ... WHOOEE");
        self.io.skip(1);
        sayln!(self, "Crew scrambles in emergency preparation.");
        sayln!(self, "Spock and Scotty ready the death ray and");
        sayln!(self, "prepare to channel all ship's power to the device.");
        self.io.skip(1);
        sayln!(self, "{BLU}Spock{WHT}-  \"Preparations complete, sir.\"");
        sayln!(self, "{YEL}Kirk{WHT}-  \"Engage!\"");
        self.io.skip(1);
        slowly!(self, "WHIRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRRR");
        self.io.skip(1);
        if works {
            slowly!(self, "{RED}Sulu{WHT}- \"Captain!  It's working!\"");
            self.io.skip(2);
            // Stop when the last Klingon goes. The C version carried on, fired
            // at the empty sector, counted -1 Klingons left, and lost the win.
            while self.nenhere > 0 && self.d.remkl > 0 {
                let (x, y) = (self.kx[1], self.ky[1]);
                self.deadkl(x, y, self.quad[(x, y)], x, y);
            }
            sayln!(self, "{YEL}Ensign Chekov{WHT}-  \"Congratulations, Captain!\"");
            if self.d.remkl == 0 {
                self.finish(End::Won);
                return;
            }
            sayln!(self, "{BLU}Spock{WHT}-  \"Captain, I believe the `Experimental Death Ray'");
            if self.rand() <= 0.05 {
                sayln!(self, "   is still operational.\"");
            } else {
                sayln!(self, "   has been rendered dysfunctional.\"");
                self.damage[dev::DRAY] = 39.95;
            }
            return;
        }
        // So many ways to go wrong
        let r = self.rand();
        if r <= 0.30 {
            slowly!(self, "{RED}Sulu{WHT}- \"Captain!  It's working!\"");
            self.io.skip(1);
            slowly!(self, "***RED ALERT!  RED ALERT!");
            self.io.skip(1);
            sayln!(self, "***MATTER-ANTIMATTER IMPLOSION IMMINENT!");
            self.io.skip(1);
            self.ka_boom();
        } else if r <= 0.55 {
            slowly!(self, "{RED}Sulu{WHT}- \"Captain!  Yagabandaghangrapl, brachriigringlanbla!\"");
            self.io.skip(1);
            sayln!(self, "{RED}Lt. Uhura{WHT}-  \"Graaeek!  Graaeek!\"");
            self.io.skip(1);
            sayln!(self, "{BLU}Spock{WHT}-  \"Fascinating!  . . . All humans aboard");
            sayln!(self, "  have apparently been transformed into strange mutations.");
            sayln!(self, "  Vulcans do not seem to be affected.\"");
            self.io.skip(1);
            sayln!(self, "{YEL}Kirk{WHT}-  \"Raauch!  Raauch!\"");
            self.finish(End::DeathRay);
        } else if r <= 0.75 {
            slowly!(self, "{RED}Sulu{WHT}- \"Captain!  It's   --WHAT?!?!\"");
            self.io.skip(2);
            say!(self, "{BLU}Spock{WHT}-  \"I believe the word is");
            slowly!(self, " *ASTONISHING*");
            sayln!(self, " Mr. Sulu.");
            for x in 1..=10 {
                for y in 1..=10 {
                    if self.quad[(x, y)] == tile::EMPTY {
                        self.quad[(x, y)] = tile::THING;
                    }
                }
            }
            sayln!(self, "  Captain, our quadrant is now infested with");
            slowly!(self, " - - - - - -  *THINGS*.");
            self.io.skip(1);
            sayln!(self, "  I have no logical explanation.\"");
        } else {
            slowly!(self, "{RED}Sulu{WHT}- \"Captain!  The Death Ray is creating tribbles!\"");
            self.io.skip(1);
            sayln!(self, "{RED}Scotty{WHT}-  \"There are so many tribbles down here");
            sayln!(self, "  in Engineering, we can't move for 'em, Captain.\"");
            self.finish(End::Tribbles);
        }
    }
}

fn class_name(pclass: i32) -> &'static str {
    match pclass {
        1 => "M",
        2 => "N",
        3 => "O",
        _ => "",
    }
}
