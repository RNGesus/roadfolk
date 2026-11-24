/// Tiny deterministic PRNG (xorshift64*). Never use the OS RNG inside the simulation.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng((seed ^ 0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform integer in `0..n`.
    pub fn range(&mut self, n: u32) -> u32 {
        (self.next_u64() % n.max(1) as u64) as u32
    }

    /// True with `pct` percent probability.
    pub fn chance(&mut self, pct: u32) -> bool {
        self.range(100) < pct
    }

    pub fn state(&self) -> u64 {
        self.0
    }

    /// Resume from a saved [`Rng::state`] (never zero: xorshift would stay at zero forever).
    pub fn from_state(state: u64) -> Self {
        Rng(state.max(1))
    }
}
