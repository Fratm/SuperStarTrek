//! Everything the game knows.
//!
//! Field names mostly follow the C version (`sst.h`), which followed the
//! 1970s Fortran, so the three can be read side by side. Coordinates start at
//! 1, as they do on screen: quadrants run 1-8 and sectors 1-10.

use crate::rng::Rng;
use crate::store::Store;
use crate::term::Term;
use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

/// A square map indexed by `(row, column)`, counting from 1.
#[derive(Clone, Serialize, Deserialize)]
pub struct Grid<T> {
    size: usize,
    cells: Vec<T>,
}

impl<T: Clone> Grid<T> {
    fn new(size: usize, fill: T) -> Grid<T> {
        Grid { size: size + 1, cells: vec![fill; (size + 1) * (size + 1)] }
    }
}

impl<T> Index<(i32, i32)> for Grid<T> {
    type Output = T;
    fn index(&self, (x, y): (i32, i32)) -> &T {
        assert!((y as usize) < self.size, "column {y} is off the map");
        &self.cells[x as usize * self.size + y as usize]
    }
}

impl<T> IndexMut<(i32, i32)> for Grid<T> {
    fn index_mut(&mut self, (x, y): (i32, i32)) -> &mut T {
        assert!((y as usize) < self.size, "column {y} is off the map");
        &mut self.cells[x as usize * self.size + y as usize]
    }
}

/// A list indexed from 1.
#[derive(Clone, Serialize, Deserialize)]
pub struct List<T>(Vec<T>);

impl<T: Clone> List<T> {
    fn new(size: usize, fill: T) -> List<T> {
        List(vec![fill; size + 1])
    }
}

impl<T> Index<i32> for List<T> {
    type Output = T;
    fn index(&self, i: i32) -> &T {
        &self.0[i as usize]
    }
}

impl<T> IndexMut<i32> for List<T> {
    fn index_mut(&mut self, i: i32) -> &mut T {
        &mut self.0[i as usize]
    }
}

/// "Never", for events that aren't scheduled.
pub const NEVER: f64 = 1e30;
/// Stardate of the Treaty of Algeron, which outlaws cloaking.
pub const ALGERON: f64 = 2311.0;
/// Most planets there can be.
pub const PLNETMAX: usize = 10;
/// Most enemies one quadrant can hold: 9 Klingons plus every Romulan.
const MAX_ENEMIES: usize = 32;

/// What can be in a sector. These are the letters the scan shows.
pub mod tile {
    pub const ROMULAN: u8 = b'R';
    pub const KLINGON: u8 = b'K';
    pub const COMMANDER: u8 = b'C';
    pub const SUPER: u8 = b'S';
    pub const STAR: u8 = b'*';
    pub const PLANET: u8 = b'P';
    pub const BASE: u8 = b'B';
    pub const BLACK_HOLE: u8 = b' ';
    pub const EMPTY: u8 = b'.';
    pub const THING: u8 = b'?';
    pub const ENTERPRISE: u8 = b'E';
    pub const FAERIE_QUEENE: u8 = b'F';
    pub const THOLIAN: u8 = b'T';
    pub const WEB: u8 = b'#';
    /// Holds a corner open for a Tholian while a quadrant is being filled.
    pub const RESERVED: u8 = b'X';
}

/// Devices that can be damaged; indexes into `damage`.
pub mod dev {
    pub const SRSENS: i32 = 1;
    pub const LRSENS: i32 = 2;
    pub const PHASER: i32 = 3;
    pub const PHOTON: i32 = 4;
    pub const LIFSUP: i32 = 5;
    pub const WARPEN: i32 = 6;
    pub const IMPULS: i32 = 7;
    pub const SHIELD: i32 = 8;
    pub const RADIO: i32 = 9;
    pub const SHUTTL: i32 = 10;
    pub const COMPTR: i32 = 11;
    pub const TRANSP: i32 = 12;
    pub const SHCTRL: i32 = 13;
    pub const DRAY: i32 = 14;
    pub const DSP: i32 = 15;
    pub const CLOAK: i32 = 16;
    pub const COUNT: i32 = 16;

    pub const NAMES: [&str; 17] = [
        "",
        "S. R. Sensors",
        "L. R. Sensors",
        "Phasers",
        "Photon Tubes",
        "Life Support",
        "Warp Engines",
        "Impulse Engines",
        "Shields",
        "Subspace Radio",
        "Shuttle Craft",
        "Computer",
        "Transporter",
        "Shield Control",
        "Death Ray",
        "D. S. Probe",
        "Cloaking Device",
    ];
}

/// Scheduled events; indexes into `future`.
pub mod event {
    /// Happens whenever nothing else does: the spy may call in a tractor beam.
    pub const SPY: i32 = 0;
    pub const SUPERNOVA: i32 = 1;
    /// Commander tractor beams the ship.
    pub const TBEAM: i32 = 2;
    /// Snapshot of the galaxy, for time warps.
    pub const SNAPSHOT: i32 = 3;
    /// Commander attacks a base.
    pub const BATTAK: i32 = 4;
    /// Commander destroys a base.
    pub const CDBAS: i32 = 5;
    /// Super-commander moves.
    pub const SCMOVE: i32 = 6;
    /// Super-commander destroys a base.
    pub const SCDBAS: i32 = 7;
    /// Deep space probe moves.
    pub const PROBE: i32 = 8;
    pub const COUNT: i32 = 8;
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Cond {
    Green,
    Yellow,
    Red,
    Docked,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Ship {
    Enterprise,
    FaerieQueene,
    Lost,
}

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub enum Known {
    #[default]
    No,
    Yes,
    /// The Galileo is parked there.
    ShuttleDown,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Planet {
    pub x: i32,
    pub y: i32,
    /// 1, 2, 3 for class M, N, O.
    pub pclass: i32,
    pub crystals: bool,
    pub known: Known,
}

/// The state of the galaxy: the part that goes back when you fly through a
/// time warp. Was the `d` structure in C.
#[derive(Clone, Serialize, Deserialize)]
pub struct Galaxy {
    /// A snapshot has been taken.
    pub snap: bool,
    /// Klingons remaining, commanders included.
    pub remkl: i32,
    pub remcom: i32,
    pub rembase: i32,
    /// Stars, bases and planets destroyed.
    pub starkl: i32,
    pub basekl: i32,
    pub nplankl: i32,
    /// Klingons, commanders, super-commanders and Romulans destroyed.
    pub killk: i32,
    pub killc: i32,
    pub nsckill: i32,
    pub nromkl: i32,
    /// Super-commanders and Romulans remaining.
    pub nscrem: i32,
    pub nromrem: i32,
    /// Contents of each quadrant: Klingons * 100 + bases * 10 + stars, or
    /// 1000 for a supernova.
    pub galaxy: Grid<i32>,
    /// Romulans * 10 + planets.
    pub newstuf: Grid<i32>,
    /// Quadrant of each commander, and of each base.
    pub cx: List<i32>,
    pub cy: List<i32>,
    pub baseqx: List<i32>,
    pub baseqy: List<i32>,
    /// Quadrant of the super-commander.
    pub isx: i32,
    pub isy: i32,
    pub plnets: List<Planet>,
    pub kcaptured: i32,
    pub brigfree: i32,
    /// Stardate.
    pub date: f64,
    /// Federation resources, and the time they'll last.
    pub remres: f64,
    pub remtime: f64,
}

impl Galaxy {
    fn new() -> Galaxy {
        Galaxy {
            snap: false,
            remkl: 0,
            remcom: 0,
            rembase: 0,
            starkl: 0,
            basekl: 0,
            nplankl: 0,
            killk: 0,
            killc: 0,
            nsckill: 0,
            nromkl: 0,
            nscrem: 0,
            nromrem: 0,
            galaxy: Grid::new(8, 0),
            newstuf: Grid::new(8, 0),
            cx: List::new(10, 0),
            cy: List::new(10, 0),
            baseqx: List::new(5, 0),
            baseqy: List::new(5, 0),
            isx: 0,
            isy: 0,
            plnets: List::new(PLNETMAX, Planet::default()),
            kcaptured: 0,
            brigfree: 0,
            date: 0.0,
            remres: 0.0,
            remtime: 0.0,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Game {
    #[serde(skip)]
    pub io: Term,
    #[serde(skip)]
    pub store: Store,
    pub rng: Rng,

    pub d: Galaxy,
    pub snapshot: Galaxy,

    // ----- the current quadrant -----
    pub quad: Grid<u8>,
    /// Enemy sectors, energy, distance, and average distance over the last
    /// move, nearest first.
    pub kx: List<i32>,
    pub ky: List<i32>,
    pub kpower: List<f64>,
    pub kdist: List<f64>,
    pub kavgd: List<f64>,
    /// Klingons, Romulans, and all enemies here.
    pub klhere: i32,
    pub irhere: i32,
    pub nenhere: i32,
    pub comhere: bool,
    /// Super-commander is here.
    pub ishere: bool,
    pub iscate: bool,
    pub basex: i32,
    pub basey: i32,
    pub plnetx: i32,
    pub plnety: i32,
    /// Which planet it is.
    pub iplnet: i32,
    /// Tholian.
    pub ithere: bool,
    pub ithx: i32,
    pub ithy: i32,
    /// In the Romulan Neutral Zone.
    pub neutz: bool,
    /// Just entered the quadrant.
    pub justin: bool,

    // ----- the ship -----
    pub ship: Ship,
    pub condit: Cond,
    pub quadx: i32,
    pub quady: i32,
    pub sectx: i32,
    pub secty: i32,
    pub energy: f64,
    pub shield: f64,
    pub torps: i32,
    /// Full loads.
    pub inenrg: f64,
    pub inshld: f64,
    pub intorps: i32,
    /// Life support reserves.
    pub lsupres: f64,
    pub inlsr: f64,
    pub shldup: bool,
    pub shldchg: bool,
    pub warpfac: f64,
    pub damage: List<f64>,
    pub iscloaked: bool,
    pub iscloaking: bool,
    pub isviolreported: bool,
    pub ncviol: i32,
    pub brigcapacity: i32,
    pub nprobes: i32,
    /// Crystals aboard, and the odds they'll blow up.
    pub icrystl: bool,
    pub cryprob: f64,
    /// Shuttle: 1 aboard, 0 on a planet, -1 gone for good.
    pub iscraft: i32,
    /// Kirk is in the shuttle.
    pub icraft: bool,
    pub inorbit: bool,
    pub height: i32,
    /// Kirk is down on the planet.
    pub landed: bool,
    pub imine: bool,

    // ----- the probe -----
    pub probex: f64,
    pub probey: f64,
    pub probeinx: f64,
    pub probeiny: f64,
    pub probecx: i32,
    pub probecy: i32,
    pub proben: i32,
    pub isarmed: bool,

    // ----- the command in progress -----
    pub time: f64,
    pub dist: f64,
    pub direc: f64,
    /// The command counts as a turn, so the enemy gets one too.
    pub ididit: bool,
    /// Keeps a move, the attack it draws and a nova from chasing each other.
    pub iattak: i32,
    pub resting: bool,

    // ----- the war -----
    pub future: List<f64>,
    /// 0 unknown, 1 current, -1 a base and nothing else known, over 999 as
    /// last seen.
    pub starch: Grid<i32>,
    /// When the star chart stopped updating.
    pub stdamtim: f64,
    /// Base a commander is attacking.
    pub batx: i32,
    pub baty: i32,
    /// Super-commander's base attack: 0 no, 1 under way, 2 done.
    pub isatb: i32,
    /// The player knows about the base attack.
    pub iseenit: bool,
    /// Just tried to get away from the super-commander.
    pub ientesc: bool,
    pub thingx: i32,
    pub thingy: i32,

    // ----- the game -----
    pub skill: i32,
    pub length: i32,
    /// Tournament number, or 0.
    pub tourn: i32,
    pub thawed: bool,
    pub passwd: String,
    pub damfac: f64,
    pub docfac: f64,
    pub inkling: i32,
    pub incom: i32,
    pub inbase: i32,
    pub inplan: i32,
    pub intime: f64,
    pub inresor: f64,
    pub indate: f64,
    pub casual: i32,
    pub nhelp: i32,
    pub nkinks: i32,
    pub alive: bool,
    pub gamewon: bool,
    pub alldone: bool,
    /// Earned a plaque.
    pub citation: bool,
    /// The game just ended and hasn't been scored.
    #[serde(skip)]
    pub unscored: bool,
    /// What it scored, until they've been shown the leaderboard.
    #[serde(skip)]
    pub final_score: Option<i32>,
    /// x across and y up, instead of rows and columns.
    pub coordfixed: bool,

    // ----- what the caller just typed -----
    #[serde(skip)]
    pub input: crate::input::Input,
}

impl Game {
    pub fn new(io: Term, coordfixed: bool) -> Game {
        Game {
            io,
            store: Store::default(),
            rng: Rng::from_clock(),
            d: Galaxy::new(),
            snapshot: Galaxy::new(),
            quad: Grid::new(10, tile::EMPTY),
            kx: List::new(MAX_ENEMIES, 0),
            ky: List::new(MAX_ENEMIES, 0),
            kpower: List::new(MAX_ENEMIES, 0.0),
            kdist: List::new(MAX_ENEMIES, 0.0),
            kavgd: List::new(MAX_ENEMIES, 0.0),
            klhere: 0,
            irhere: 0,
            nenhere: 0,
            comhere: false,
            ishere: false,
            iscate: false,
            basex: 0,
            basey: 0,
            plnetx: 0,
            plnety: 0,
            iplnet: 0,
            ithere: false,
            ithx: 0,
            ithy: 0,
            neutz: false,
            justin: false,
            ship: Ship::Enterprise,
            condit: Cond::Green,
            quadx: 1,
            quady: 1,
            sectx: 1,
            secty: 1,
            energy: 5000.0,
            shield: 2500.0,
            torps: 10,
            inenrg: 5000.0,
            inshld: 2500.0,
            intorps: 10,
            lsupres: 4.0,
            inlsr: 4.0,
            shldup: false,
            shldchg: false,
            warpfac: 5.0,
            damage: List::new(dev::COUNT as usize, 0.0),
            iscloaked: false,
            iscloaking: false,
            isviolreported: false,
            ncviol: 0,
            brigcapacity: 400,
            nprobes: 0,
            icrystl: false,
            cryprob: 0.0,
            iscraft: 1,
            icraft: false,
            inorbit: false,
            height: 0,
            landed: false,
            imine: false,
            probex: 0.0,
            probey: 0.0,
            probeinx: 0.0,
            probeiny: 0.0,
            probecx: 0,
            probecy: 0,
            proben: 0,
            isarmed: false,
            time: 0.0,
            dist: 0.0,
            direc: 0.0,
            ididit: false,
            iattak: 0,
            resting: false,
            future: List::new(event::COUNT as usize, NEVER),
            starch: Grid::new(8, 0),
            stdamtim: NEVER,
            batx: 0,
            baty: 0,
            isatb: 0,
            iseenit: false,
            ientesc: false,
            thingx: 0,
            thingy: 0,
            skill: 0,
            length: 0,
            tourn: 0,
            thawed: false,
            passwd: String::new(),
            damfac: 0.0,
            docfac: 0.25,
            inkling: 0,
            incom: 0,
            inbase: 0,
            inplan: 0,
            intime: 0.0,
            inresor: 0.0,
            indate: 0.0,
            casual: 0,
            nhelp: 0,
            nkinks: 0,
            alive: true,
            gamewon: false,
            alldone: false,
            citation: false,
            unscored: false,
            final_score: None,
            coordfixed,
            input: Default::default(),
        }
    }

    // ----- dice -----

    /// 0 up to 1.
    pub fn rand(&mut self) -> f64 {
        self.rng.unit()
    }

    /// A random wait that averages `average`.
    pub fn expran(&mut self, average: f64) -> f64 {
        -average * (1e-7 + self.rand()).ln()
    }

    pub fn iran8(&mut self) -> (i32, i32) {
        let x = self.rand() * 8.0 + 1.0;
        let y = self.rand() * 8.0 + 1.0;
        (x as i32, y as i32)
    }

    pub fn iran10(&mut self) -> (i32, i32) {
        let x = self.rand() * 10.0 + 1.0;
        let y = self.rand() * 10.0 + 1.0;
        (x as i32, y as i32)
    }

    // ----- questions the rules keep asking -----

    pub fn docked(&self) -> bool {
        self.condit == Cond::Docked
    }

    /// Subspace radio can receive (or the base's can), so we hear the news.
    pub fn reports(&self) -> bool {
        (self.docked() || self.damage[dev::RADIO] <= 0.0) && !self.iscloaked
    }

    /// The quadrant we're in has gone supernova.
    pub fn supernova_here(&self) -> bool {
        self.d.galaxy[(self.quadx, self.quady)] == 1000
    }

    /// Distance from the ship to a sector.
    pub fn sector_dist(&self, x: i32, y: i32) -> f64 {
        hypot(self.sectx - x, self.secty - y)
    }

    pub fn ship_tile(&self) -> u8 {
        match self.ship {
            Ship::Enterprise => tile::ENTERPRISE,
            _ => tile::FAERIE_QUEENE,
        }
    }

    /// Write what a quadrant holds on the star chart. With the radio out it's
    /// only a note of how things looked today.
    pub fn chart_quadrant(&mut self, x: i32, y: i32) {
        self.starch[(x, y)] = if self.damage[dev::RADIO] > 0.0 { self.d.galaxy[(x, y)] + 1000 } else { 1 };
    }
}

/// Straight-line distance for a pair of offsets.
pub fn hypot(dx: i32, dy: i32) -> f64 {
    let (dx, dy) = (dx as f64, dy as f64);
    (dx * dx + dy * dy).sqrt()
}

pub fn square(x: f64) -> f64 {
    x * x
}
