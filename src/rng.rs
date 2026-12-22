//! The random number generator from glibc's `rand()`.
//!
//! The C game seeds `rand()` with the tournament number, so using the same
//! generator means tournament 42 is the same galaxy here as in the C version
//! running on Linux. It also lets the two be compared game for game.

use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Rng {
    /// The last 31 outputs, oldest first starting at `pos`.
    state: Vec<u32>,
    pos: usize,
}

impl Rng {
    /// Same as C's `srand(seed)`.
    pub fn seeded(seed: u32) -> Rng {
        let mut word = if seed == 0 { 1 } else { seed as i32 } as i64;
        let mut state = vec![word as u32];
        for _ in 1..31 {
            let hi = word / 127773;
            let lo = word % 127773;
            word = 16807 * lo - 2836 * hi;
            if word < 0 {
                word += 2147483647;
            }
            state.push(word as u32);
        }
        let mut rng = Rng { state, pos: 0 };
        // glibc starts three places in and throws away the first 310 values.
        for _ in 0..3 {
            let v = rng.state[rng.pos];
            rng.push(v);
        }
        for _ in 0..310 {
            rng.next_u31();
        }
        rng
    }

    /// Seed from the clock, for everything that isn't a tournament game.
    pub fn from_clock() -> Rng {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        let mixed = (now ^ ((std::process::id() as u64) << 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        Rng::seeded((mixed >> 32) as u32)
    }

    fn push(&mut self, v: u32) {
        self.state[self.pos] = v;
        self.pos = (self.pos + 1) % 31;
    }

    /// Same as C's `rand()`: 0 to 2147483647.
    pub fn next_u31(&mut self) -> u32 {
        let v = self.state[self.pos].wrapping_add(self.state[(self.pos + 28) % 31]);
        self.push(v);
        v >> 1
    }

    /// A number from 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f64 {
        self.next_u31() as f64 / 2147483648.0
    }

    /// A loaded generator has to have its full state to be usable.
    pub fn is_valid(&self) -> bool {
        self.state.len() == 31 && self.pos < 31
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_glibc() {
        // The well-known first values of rand() after srand(1).
        let mut r = Rng::seeded(1);
        assert_eq!(r.next_u31(), 1804289383);
        assert_eq!(r.next_u31(), 846930886);
        assert_eq!(r.next_u31(), 1681692777);
    }
}
