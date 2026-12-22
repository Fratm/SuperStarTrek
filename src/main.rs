//! Super Star Trek, as a door for EchoBBS.

// Constants like 0.5235988 are rounded just as the C version has them, so that
// games come out the same.
#![allow(clippy::approx_constant)]

mod ai;
mod battle;
mod commands;
mod dropfile;
mod events;
mod finish;
mod input;
mod moving;
mod planets;
mod reports;
mod rng;
mod scores;
mod setup;
mod state;
mod store;
mod term;
mod text;

use dropfile::Caller;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use store::Store;
use term::{Term, TermSetup};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOGO: &str = include_str!("../assets/logo.txt");

const USAGE: &str = "\
usage: superstartrek [options] [DOOR32.SYS | drop folder]
       superstartrek --local        play at this terminal

EchoBBS tells the door who's calling, so it needs no arguments there.

options:
  -d, --data DIR   where saved games go (default: data/ next to the program)
  -f, --fixed      coordinates as x across and y up, not rows and columns
      --idle MIN   leave after this many minutes without a key (default 10, 0 = never)
      --slow MS    delay per letter for the dramatic bits (default 50, 0 = off)
      --cols N     override the caller's screen width
      --rows N     override the caller's screen height (0 = no paging)
  -V, --version
  -h, --help";

#[derive(Default)]
struct Args {
    drop: Option<PathBuf>,
    data: Option<PathBuf>,
    fixed: bool,
    local: bool,
    idle: Option<u64>,
    slow: Option<u64>,
    cols: Option<usize>,
    rows: Option<usize>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = std::env::args_os().skip(1);
    while let Some(arg) = it.next() {
        let name = arg.to_string_lossy().into_owned();
        let mut value = || it.next().ok_or(format!("{name} needs a value"));
        fn number<T: std::str::FromStr>(name: &str, v: std::ffi::OsString) -> Result<T, String> {
            v.to_string_lossy().parse().map_err(|_| format!("{name} needs a number"))
        }
        match name.as_str() {
            "-d" | "--data" => a.data = Some(value()?.into()),
            "-f" | "--fixed" => a.fixed = true,
            "--local" => a.local = true,
            "--idle" => a.idle = Some(number(&name, value()?)?),
            "--slow" => a.slow = Some(number(&name, value()?)?),
            "--cols" => a.cols = Some(number(&name, value()?)?),
            "--rows" => a.rows = Some(number(&name, value()?)?),
            "-V" | "--version" => {
                println!("super-star-trek {VERSION}");
                std::process::exit(0);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            _ if name.starts_with('-') => return Err(format!("unknown option {name}")),
            _ => a.drop = Some(arg.into()),
        }
    }
    Ok(a)
}

fn main() {
    let args = parse_args().unwrap_or_else(|e| {
        eprintln!("superstartrek: {e}\n\n{USAGE}");
        std::process::exit(2);
    });
    let data = args.data.clone().unwrap_or_else(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        exe.parent().map(PathBuf::from).unwrap_or_default().join("data")
    });
    let env = |k: &str| std::env::var(k).ok();
    let found = if args.local { Ok(Caller::local(&env)) } else { Caller::from_bbs(args.drop.as_deref(), &env) };
    let (caller, local) = match found {
        Ok(c) => (c, args.local),
        // Run by hand with nothing to go on: just play
        Err(_) if args.drop.is_none() && std::io::stdin().is_terminal() => (Caller::local(&env), true),
        Err(e) => {
            // Politely to the caller, precisely to the sysop
            print!("\r\nThe Enterprise is in drydock right now. Let the sysop know.\r\n");
            let _ = std::io::stdout().flush();
            eprintln!("superstartrek: {e}");
            store::log_to(&data, &format!("can't start: {e}"));
            std::process::exit(1);
        }
    };

    let panic_log = data.clone();
    std::panic::set_hook(Box::new(move |p| {
        store::log_to(&panic_log, &format!("bug: {p}"));
        print!("\r\n\nThe computer has malfunctioned. Your game is safe as of your last command.\r\n");
        let _ = std::io::stdout().flush();
        std::process::exit(1);
    }));

    let mut io = Term::stdio(&TermSetup {
        raw: !local,
        color: caller.color,
        cols: args.cols.unwrap_or(caller.cols),
        rows: args.rows.unwrap_or(caller.rows),
        slow_ms: args.slow.unwrap_or(50),
        minutes_left: caller.minutes_left,
        idle_minutes: args.idle.unwrap_or(if local { 0 } else { 10 }),
    });
    title(&mut io);
    let store = Store::new(data, &caller.handle);
    if let Err(e) = store.prepare() {
        store.log(&format!("can't make a folder for saved games: {e}"));
        eprintln!("superstartrek: can't make a folder for saved games: {e}");
        io.put("(Games can't be saved right now. Let the sysop know.)\n\n");
    }
    commands::play(io, store, args.fixed)
}

fn title(io: &mut Term) {
    if !io.narrow() {
        io.put(LOGO);
        io.skip(1);
    }
    io.skip(1);
    io.put("\x1b[1m\x1b[35m-SUPER- STAR TREK\x1b[37m\x1b[0m\n\n");
    io.put("By David Matuszek, Paul Reynolds and Don Smith. C version by Tom Almy.\n");
    io.put(&format!(
        "Door version \x1b[32m{VERSION}\x1b[37m in Rust, from 1.1.0 at \x1b[33mSynchronetBBS.org\x1b[37m\n\n"
    ));
}
