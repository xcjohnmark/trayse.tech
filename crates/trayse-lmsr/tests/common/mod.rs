//! Shared test helpers: a deterministic PRNG (SplitMix64) so property tests
//! need no extra dependencies and every failure is reproducible from its seed.
#![allow(dead_code)]

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        debug_assert!(lo <= hi);
        let span = hi - lo;
        if span == u64::MAX {
            return self.next_u64();
        }
        lo + self.next_u64() % (span + 1)
    }

    /// Roughly log-uniform in `1..=hi`.
    pub fn log_uniform(&mut self, hi: u64) -> u64 {
        let bits = 64 - hi.leading_zeros();
        let k = self.range(0, bits as u64) as u32;
        let cap = if k >= 64 {
            u64::MAX
        } else {
            (1u64 << k).min(hi)
        };
        self.range(1, cap.max(1))
    }

    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next_u64() % den < num
    }
}
