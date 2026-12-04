//! NumPy's default random generator (`np.random.default_rng(seed)`):
//! SeedSequence seeding, PCG64 (XSL-RR 128/64) and the Generator methods
//! the generators use, drawing the same stream as NumPy, so a port of a
//! NumPy-based generator makes the same noise, the same picks and the same
//! timings as the original.

use std::sync::OnceLock;

const INIT_A: u32 = 0x43b0_d7e5;
const MULT_A: u32 = 0x931e_8875;
const INIT_B: u32 = 0x8b51_f9dd;
const MULT_B: u32 = 0x58f3_8ded;
const MIX_MULT_L: u32 = 0xca01_f9dd;
const MIX_MULT_R: u32 = 0x4973_f715;
const POOL: usize = 4;

/// NumPy's `SeedSequence(seed).generate_state(n_words, uint32)`.
fn seed_sequence(seed: u64, n_words: usize) -> Vec<u32> {
    let mut entropy = vec![seed as u32];
    if seed >> 32 != 0 {
        entropy.push((seed >> 32) as u32);
    }
    while entropy.len() < POOL {
        entropy.push(0);
    }
    let mut hash_a = INIT_A;
    let mut hashmix = |v: u32| {
        let mut v = v ^ hash_a;
        hash_a = hash_a.wrapping_mul(MULT_A);
        v = v.wrapping_mul(hash_a);
        v ^ (v >> 16)
    };
    let mix = |x: u32, y: u32| {
        let r = MIX_MULT_L
            .wrapping_mul(x)
            .wrapping_sub(MIX_MULT_R.wrapping_mul(y));
        r ^ (r >> 16)
    };
    let mut pool = [0u32; POOL];
    for (i, p) in pool.iter_mut().enumerate() {
        *p = hashmix(entropy[i]);
    }
    for src in 0..POOL {
        for dst in 0..POOL {
            if src != dst {
                let h = hashmix(pool[src]);
                pool[dst] = mix(pool[dst], h);
            }
        }
    }
    for &e in &entropy[POOL..] {
        for dst in 0..POOL {
            let h = hashmix(e);
            pool[dst] = mix(pool[dst], h);
        }
    }
    let mut hash_b = INIT_B;
    (0..n_words)
        .map(|i| {
            let mut v = pool[i % POOL] ^ hash_b;
            hash_b = hash_b.wrapping_mul(MULT_B);
            v = v.wrapping_mul(hash_b);
            v ^ (v >> 16)
        })
        .collect()
}

const PCG_MULT: u128 = (2_549_297_995_355_413_924u128 << 64) | 4_865_540_595_714_422_341u128;

/// `np.random.Generator(PCG64(seed))`, i.e. `np.random.default_rng(seed)`.
#[derive(Clone)]
pub struct Rng {
    state: u128,
    inc: u128,
    has_u32: bool,
    u32_buf: u32,
}

struct Zig {
    ki: [u64; 256],
    wi: [f64; 256],
    fi: [f64; 256],
    ke: [u64; 256],
    we: [f64; 256],
    fe: [f64; 256],
}

const NOR_R: f64 = 3.654_152_885_361_008_8;
const NOR_INV_R: f64 = 0.273_661_237_329_758_3;
const EXP_R: f64 = 7.697_117_470_131_05;

/// Marsaglia and Tsang's ziggurat tables (256 layers) as NumPy builds them
/// (52-bit normal, 53-bit exponential).
fn zig() -> &'static Zig {
    static Z: OnceLock<Zig> = OnceLock::new();
    Z.get_or_init(|| {
        let mut z = Zig {
            ki: [0; 256],
            wi: [0.0; 256],
            fi: [0.0; 256],
            ke: [0; 256],
            we: [0.0; 256],
            fe: [0.0; 256],
        };
        let m1 = 4_503_599_627_370_496.0; // 2^52
        let (mut dn, vn) = (NOR_R, 0.004_928_673_233_99);
        let mut tn = dn;
        let q = vn / (-0.5 * dn * dn).exp();
        z.ki[0] = ((dn / q) * m1) as u64;
        z.ki[1] = 0;
        z.wi[0] = q / m1;
        z.wi[255] = dn / m1;
        z.fi[0] = 1.0;
        z.fi[255] = (-0.5 * dn * dn).exp();
        for i in (1..=254).rev() {
            dn = (-2.0 * (vn / dn + (-0.5 * dn * dn).exp()).ln()).sqrt();
            z.ki[i + 1] = ((dn / tn) * m1) as u64;
            tn = dn;
            z.fi[i] = (-0.5 * dn * dn).exp();
            z.wi[i] = dn / m1;
        }
        let m2 = 9_007_199_254_740_992.0; // 2^53
        let (mut de, ve) = (EXP_R, 0.003_949_659_822_581_557);
        let mut te = de;
        let q = ve / (-de).exp();
        z.ke[0] = ((de / q) * m2) as u64;
        z.ke[1] = 0;
        z.we[0] = q / m2;
        z.we[255] = de / m2;
        z.fe[0] = 1.0;
        z.fe[255] = (-de).exp();
        for i in (1..=254).rev() {
            de = -(ve / de + (-de).exp()).ln();
            z.ke[i + 1] = ((de / te) * m2) as u64;
            te = de;
            z.fe[i] = (-de).exp();
            z.we[i] = de / m2;
        }
        z
    })
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let w = seed_sequence(seed, 8);
        let v: Vec<u64> = w
            .chunks(2)
            .map(|c| c[0] as u64 | (c[1] as u64) << 32)
            .collect();
        let init_state = (v[0] as u128) << 64 | v[1] as u128;
        let init_seq = (v[2] as u128) << 64 | v[3] as u128;
        let mut r = Rng {
            state: 0,
            inc: (init_seq << 1) | 1,
            has_u32: false,
            u32_buf: 0,
        };
        r.step();
        r.state = r.state.wrapping_add(init_state);
        r.step();
        r
    }

    fn step(&mut self) {
        self.state = self.state.wrapping_mul(PCG_MULT).wrapping_add(self.inc);
    }

    pub fn next_u64(&mut self) -> u64 {
        self.step();
        let s = self.state;
        let x = ((s >> 64) as u64) ^ (s as u64);
        x.rotate_right((s >> 122) as u32)
    }

    pub fn next_u32(&mut self) -> u32 {
        if self.has_u32 {
            self.has_u32 = false;
            return self.u32_buf;
        }
        let n = self.next_u64();
        self.has_u32 = true;
        self.u32_buf = (n >> 32) as u32;
        n as u32
    }

    /// `rng.random()`: a double in [0, 1).
    pub fn random(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `rng.random(n)`.
    pub fn random_n(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.random()).collect()
    }

    /// `rng.uniform(lo, hi)`.
    pub fn uniform(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.random()
    }

    /// `rng.uniform(lo, hi, n)`.
    pub fn uniform_n(&mut self, lo: f64, hi: f64, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.uniform(lo, hi)).collect()
    }

    /// `rng.standard_normal()` (NumPy's ziggurat).
    pub fn standard_normal(&mut self) -> f64 {
        let z = zig();
        loop {
            let mut r = self.next_u64();
            let idx = (r & 0xff) as usize;
            r >>= 8;
            let sign = r & 1;
            let rabs = (r >> 1) & 0x000f_ffff_ffff_ffff;
            let mut x = rabs as f64 * z.wi[idx];
            if sign & 1 == 1 {
                x = -x;
            }
            if rabs < z.ki[idx] {
                return x;
            }
            if idx == 0 {
                loop {
                    let xx = -NOR_INV_R * (-self.random()).ln_1p();
                    let yy = -(-self.random()).ln_1p();
                    if yy + yy > xx * xx {
                        return if (rabs >> 8) & 1 == 1 {
                            -(NOR_R + xx)
                        } else {
                            NOR_R + xx
                        };
                    }
                }
            } else if (z.fi[idx - 1] - z.fi[idx]) * self.random() + z.fi[idx] < (-0.5 * x * x).exp()
            {
                return x;
            }
        }
    }

    /// `rng.standard_normal(n)`.
    pub fn standard_normal_n(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.standard_normal()).collect()
    }

    /// `rng.normal(loc, scale)`.
    pub fn normal(&mut self, loc: f64, scale: f64) -> f64 {
        loc + scale * self.standard_normal()
    }

    /// `rng.normal(loc, scale, n)` (also `rng.normal(size=n)`).
    pub fn normal_n(&mut self, loc: f64, scale: f64, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.normal(loc, scale)).collect()
    }

    /// `rng.standard_exponential()`.
    pub fn standard_exponential(&mut self) -> f64 {
        let z = zig();
        loop {
            let mut ri = self.next_u64();
            ri >>= 3;
            let idx = (ri & 0xff) as usize;
            ri >>= 8;
            let x = ri as f64 * z.we[idx];
            if ri < z.ke[idx] {
                return x;
            }
            if idx == 0 {
                return EXP_R - (-self.random()).ln_1p();
            }
            if (z.fe[idx - 1] - z.fe[idx]) * self.random() + z.fe[idx] < (-x).exp() {
                return x;
            }
        }
    }

    /// `rng.exponential(scale)`.
    pub fn exponential(&mut self, scale: f64) -> f64 {
        scale * self.standard_exponential()
    }

    /// `rng.integers(lo, hi)`: lo..hi, hi exclusive (int64, Lemire's method).
    pub fn integers(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(hi > lo, "integers: empty range");
        let rng = (hi - lo - 1) as u64;
        if rng == 0 {
            return lo;
        }
        if rng <= 0xffff_ffff {
            let excl = rng + 1;
            let mut m = self.next_u32() as u64 * excl;
            let mut left = m & 0xffff_ffff;
            if left < excl {
                let threshold = (0xffff_ffffu64 - rng) % excl;
                while left < threshold {
                    m = self.next_u32() as u64 * excl;
                    left = m & 0xffff_ffff;
                }
            }
            lo + (m >> 32) as i64
        } else {
            let excl = rng as u128 + 1;
            let mut m = self.next_u64() as u128 * excl;
            let mut left = m as u64;
            if (left as u128) < excl {
                let threshold = (u64::MAX - rng) % (excl as u64);
                while left < threshold {
                    m = self.next_u64() as u128 * excl;
                    left = m as u64;
                }
            }
            lo + (m >> 64) as i64
        }
    }

    /// `rng.integers(n)`: 0..n.
    pub fn below(&mut self, n: usize) -> usize {
        self.integers(0, n as i64) as usize
    }

    /// `rng.choice(items)`: one item, uniformly.
    pub fn choice<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    /// `rng.choice(items, n)`: n items with replacement.
    pub fn choice_n<T: Copy>(&mut self, items: &[T], n: usize) -> Vec<T> {
        (0..n).map(|_| self.choice(items)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f64], b: &[f64]) {
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-7, "{x} vs {y}");
        }
    }

    #[test]
    fn matches_numpy_random() {
        // np.random.default_rng(42).random(3)
        let mut r = Rng::new(42);
        close(&r.random_n(3), &[0.773_956_05, 0.438_878_44, 0.858_597_92]);
    }

    #[test]
    fn matches_numpy_standard_normal() {
        // np.random.default_rng(42).standard_normal(5)
        let mut r = Rng::new(42);
        close(
            &r.standard_normal_n(5),
            &[
                0.304_717_08,
                -1.039_984_11,
                0.750_451_2,
                0.940_564_72,
                -1.951_035_19,
            ],
        );
    }

    #[test]
    fn integers_in_range() {
        let mut r = Rng::new(7);
        for _ in 0..1000 {
            let v = r.integers(2, 5);
            assert!((2..5).contains(&v));
        }
        assert_eq!(r.integers(3, 4), 3);
    }
}
