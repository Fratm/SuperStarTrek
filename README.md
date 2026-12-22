# Super Star Trek for EchoBBS

The classic Super Star Trek as a BBS door, rewritten in Rust. It's a port of
[BBS Door Version 1.1.0](https://github.com/fstltna/SuperStarTrek), which is
Tom Almy's C version of the 1970s Fortran game.

- Runs under EchoBBS over stdin/stdout, with no arguments needed
- ANSI, plain ASCII and 40-column C64 (PETSCII) callers
- A dropped call costs nothing: the game is saved after every command and
  offered back next time
- Each caller has their own saved games
- Tournament games match the C version on Linux: the same number gives the
  same galaxy and the same dice
- 100% Rust

## Build and install

```sh
cargo build --release
mkdir -p /home/bbs/bbs/doors/superstartrek
cp target/release/superstartrek /home/bbs/bbs/doors/superstartrek/
chown -R bbs: /home/bbs/bbs/doors/superstartrek
```

It creates a `data/` folder next to itself, so the `bbs` user needs to be able
to write there. The manual and logo are built in; there are no other files.

Then add it to `doors.toml`, or fill in the same fields in `echobbs-config`:

```toml
[[door]]
key         = "startrek"
name        = "Super Star Trek"
description = "Save the Federation from the Klingons"
command     = "doors/superstartrek/superstartrek"
level       = 10
mode        = "raw"
```

Leave Arguments empty and C64 callers on `translate`. The door reads EchoBBS's
environment variables and DOOR32.SYS by itself. On another BBS, give it the
path to DOOR32.SYS or DOOR.SYS, or the folder they're in.

To play at a terminal: `./target/release/superstartrek --local`

`--help` lists the options. The ones you might want are `--slow 0` to turn off
the letter-by-letter dramatic bits, `--idle MIN` for the idle limit (10
minutes), and `--data DIR` to keep the data somewhere else.

### What's in `data/`

    saves/<caller>/in-progress.auto   the game they're in the middle of
    saves/<caller>/<name>.trk         games they froze (up to 20 each)
    scores.jsonl                      the leaderboard, one finished game per line
    plaques/                          citations for winning at Expert or Emeritus
    superstartrek.log                 anything that went wrong

EchoBBS throws away a door's stderr, so look in the log if it won't start.

### The leaderboard

The top 10 captains, by each caller's best score. It comes up after every
finished game, and callers can type `scores` at the opening question.

- Any finished game with a score above zero counts, won or lost. Quitting
  doesn't.
- Frozen games don't count, just as they don't earn plaques. Resuming after a
  dropped call is fine.
- Tournament games go on separate standings, one for each number, because a
  galaxy you've seen before is easier.

To start over, delete `scores.jsonl`. To remove one score, delete its line.

## Differences from the C version

Changed for the BBS:

- The plaque goes in `data/plaques`. The C version asked the caller for a file
  name and wrote there, so a caller could overwrite any file the BBS user could.
- Frozen games are kept per caller. They all went in one folder, so callers
  could open and overwrite each other's.
- There's a leaderboard. Tournament scores go on it instead of being frozen to a
  file.
- Narrow screens put the status report under the scan, and text wraps.
- Paging follows the caller's screen height.

Bugs fixed:

- Destroying the last Klingon with the Death Ray didn't win the game. It fired
  again at the empty sector, counted -1 Klingons left, and carried on.
- If a tractor beam was due during a move and then fell through, the ship stayed
  where it was but vanished from the map.
- Firing on a Romulan after stardate 2311 counted as breaking the cloaking
  treaty, at 100 points a time, even without a cloak.
- An ordinary Klingon escaping dragged the quadrant's Commander along on paper.
- The Super-commander moved diagonally when he meant to go straight, ignored the
  farthest base when picking a target, and got muddled about which bases had
  Commanders.
- A supernova in your own quadrant was often reported as somewhere else.
- Ramming an enemy while escaping a supernova counted it twice, which could make
  the game unwinnable.
- Manual phasers were charged twice when the shield control jammed.
- Self-destruct skipped some enemies.
- A disarmed Klingon could never be captured.
- Once a base he was attacking was gone, the Super-commander got the blame for
  the next one.
- A backwards time warp in a game with a Super-commander reset the stardate to
  0.3 and handed out a fortune in extra time.
- Bases destroyed counted against your next game too.
- Paging ran lines together while cloaked.
- With the quadrant full of THINGS, the game could hang.
- A debugging line ("Hit 23.4 energy 5000") showed on every hit.
- Several typos.

Left alone: cloaking costs no energy. The C has code to charge 500 units a
stardate, but it never runs, and the manual doesn't mention a cost.


## Credits and license

By David Matuszek and Paul Reynolds, with modifications by Don Smith.
Resurrected in C by Tom Almy, with cloaking and fixes by Erik Olofsen. BBS door
version from SynchronetBBS.org. CAPTURE comes from BSD Trek; its notice is in
`src/battle.rs`.

Rust/EchoBBS conversion by Steve "Fratm" Johnson.  

The door version was released under the GPL version 3 (see `LICENSE`), so this
is too. The original authors' notice, in `assets/sst.doc`, also asks that their
names be kept and that the game not be sold or used for profit.
