//! SciPy's Butterworth design (`scipy.signal.butter`, digital, as
//! transfer-function coefficients or second-order sections) and its two
//! filter loops (`lfilter`, `sosfilt`), with the same arithmetic order, so
//! filtered noise matches the SciPy-made originals to rounding.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub const fn new(re: f64, im: f64) -> Self {
        C { re, im }
    }
    pub const fn real(re: f64) -> Self {
        C { re, im: 0.0 }
    }
    pub fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    pub fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    pub fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    /// NumPy's complex division (Smith's method).
    pub fn div(self, o: C) -> C {
        let (ar, ai, br, bi) = (self.re, self.im, o.re, o.im);
        if br.abs() >= bi.abs() {
            let rat = bi / br;
            let scl = 1.0 / (br + bi * rat);
            C::new((ar + ai * rat) * scl, (ai - ar * rat) * scl)
        } else {
            let rat = br / bi;
            let scl = 1.0 / (bi + br * rat);
            C::new((ar * rat + ai) * scl, (ai * rat - ar) * scl)
        }
    }
    pub fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn neg(self) -> C {
        C::new(-self.re, -self.im)
    }
    pub fn sqrt(self) -> C {
        let (a, b) = (self.re, self.im);
        if a == 0.0 && b == 0.0 {
            return C::new(0.0, b);
        }
        if a >= 0.0 {
            let t = ((a + a.hypot(b)) * 0.5).sqrt();
            C::new(t, b / (2.0 * t))
        } else {
            let t = ((-a + a.hypot(b)) * 0.5).sqrt();
            C::new(b.abs() / (2.0 * t), t.copysign(b))
        }
    }
    fn is_real(self) -> bool {
        self.im == 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Band {
    Low(f64),
    High(f64),
    /// Low and high edges.
    Pass(f64, f64),
}

/// Zeros, poles and gain of a digital Butterworth filter; edges are
/// normalised to Nyquist (0..1), as SciPy's `Wn`.
pub fn butter_zpk(order: usize, band: Band) -> (Vec<C>, Vec<C>, f64) {
    let n = order as i64;
    // buttap
    let p: Vec<C> = (0..order)
        .map(|i| {
            let m = (-n + 1 + 2 * i as i64) as f64;
            let th = PI * m / (2.0 * n as f64);
            C::new(-th.cos(), -th.sin())
        })
        .collect();
    let k = 1.0;
    let fs = 2.0;
    let warp = |wn: f64| 2.0 * fs * (PI * wn / fs).tan();
    let (z, p, k) = match band {
        Band::Low(wn) => {
            let wo = warp(wn);
            let p: Vec<C> = p.iter().map(|&x| C::real(wo).mul(x)).collect();
            (Vec::new(), p, k * wo.powi(order as i32))
        }
        Band::High(wn) => {
            let wo = warp(wn);
            let prod = p.iter().fold(C::real(1.0), |acc, &x| acc.mul(x.neg()));
            let k = k * C::real(1.0).div(prod).re;
            let p: Vec<C> = p.iter().map(|&x| C::real(wo).div(x)).collect();
            (vec![C::real(0.0); order], p, k)
        }
        Band::Pass(lo, hi) => {
            let (w0, w1) = (warp(lo), warp(hi));
            let bw = w1 - w0;
            let wo = (w0 * w1).sqrt();
            let pl: Vec<C> = p
                .iter()
                .map(|&x| x.mul(C::real(bw)).div(C::real(2.0)))
                .collect();
            let root = |x: C| x.mul(x).sub(C::real(wo * wo)).sqrt();
            let mut pb: Vec<C> = pl.iter().map(|&x| x.add(root(x))).collect();
            pb.extend(pl.iter().map(|&x| x.sub(root(x))));
            (vec![C::real(0.0); order], pb, k * bw.powi(order as i32))
        }
    };
    // bilinear_zpk
    let fs2 = C::real(2.0 * fs);
    let degree = p.len() - z.len();
    let mut zz: Vec<C> = z.iter().map(|&x| fs2.add(x).div(fs2.sub(x))).collect();
    let pz: Vec<C> = p.iter().map(|&x| fs2.add(x).div(fs2.sub(x))).collect();
    zz.extend(std::iter::repeat_n(C::real(-1.0), degree));
    let num = z.iter().fold(C::real(1.0), |acc, &x| acc.mul(fs2.sub(x)));
    let den = p.iter().fold(C::real(1.0), |acc, &x| acc.mul(fs2.sub(x)));
    (zz, pz, k * num.div(den).re)
}

/// `np.poly`: the monic polynomial with these roots (real part).
pub fn poly(roots: &[C]) -> Vec<f64> {
    let mut a = vec![C::real(1.0)];
    for &r in roots {
        let mut out = vec![C::real(0.0); a.len() + 1];
        for k in 0..out.len() {
            let mut s = C::real(0.0);
            if k >= 1 {
                s = s.add(a[k - 1].mul(r.neg()));
            }
            if k < a.len() {
                s = s.add(a[k]);
            }
            out[k] = s;
        }
        a = out;
    }
    a.iter().map(|c| c.re).collect()
}

/// `butter(order, Wn, btype)` as (b, a).
pub fn butter(order: usize, band: Band) -> (Vec<f64>, Vec<f64>) {
    let (z, p, k) = butter_zpk(order, band);
    let b = poly(&z).into_iter().map(|c| k * c).collect();
    (b, poly(&p))
}

/// `butter(order, Wn, btype, output="sos")`: SciPy's `zpk2sos` with its
/// default "nearest" pairing, worst (closest to the unit circle) poles last.
pub fn butter_sos(order: usize, band: Band) -> Vec<[f64; 6]> {
    let (z, p, k) = butter_zpk(order, band);
    zpk2sos(z, p, k)
}

fn cplxreal(z: &[C]) -> Vec<C> {
    let mut z = z.to_vec();
    z.sort_by(|a, b| {
        a.re.total_cmp(&b.re)
            .then(a.im.abs().total_cmp(&b.im.abs()))
    });
    let tol = 100.0 * f64::EPSILON;
    let is_r = |x: &C| x.im.abs() <= tol * x.abs();
    let zr: Vec<C> = z
        .iter()
        .filter(|x| is_r(x))
        .map(|x| C::real(x.re))
        .collect();
    let rest: Vec<C> = z.iter().filter(|x| !is_r(x)).copied().collect();
    let zp: Vec<C> = rest.iter().filter(|x| x.im > 0.0).copied().collect();
    let zn: Vec<C> = rest.iter().filter(|x| x.im < 0.0).copied().collect();
    assert_eq!(zp.len(), zn.len(), "unpaired complex roots");
    let mut out: Vec<C> = zp
        .iter()
        .zip(&zn)
        .map(|(a, b)| a.add(b.conj()).div(C::real(2.0)))
        .collect();
    out.extend(zr);
    out
}

fn nearest(v: &[C], to: C, want_real: bool) -> usize {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[a].sub(to).abs().total_cmp(&v[b].sub(to).abs()));
    *order
        .iter()
        .find(|&&i| v[i].is_real() == want_real)
        .expect("no root to pair")
}

fn argmin_by(v: &[C], f: impl Fn(C) -> f64) -> usize {
    let mut best = 0;
    for i in 1..v.len() {
        if f(v[i]) < f(v[best]) {
            best = i;
        }
    }
    best
}

fn zpk2sos(mut z: Vec<C>, mut p: Vec<C>, k: f64) -> Vec<[f64; 6]> {
    let n_sections = (p.len().max(z.len()) + 1) / 2;
    if p.len() % 2 == 1 {
        p.push(C::real(0.0));
        z.push(C::real(0.0));
    }
    while z.len() < p.len() {
        z.push(C::real(0.0));
    }
    let mut z = cplxreal(&z);
    let mut p = cplxreal(&p);
    let mut pairs = Vec::new();
    for _ in 0..n_sections {
        let i1 = argmin_by(&p, |x| (1.0 - x.abs()).abs());
        let p1 = p.remove(i1);
        let (p2, z1, z2);
        if p1.is_real() && p.iter().all(|x| !x.is_real()) {
            let i = nearest(&z, p1, true);
            z1 = z.remove(i);
            p2 = C::real(0.0);
            z2 = C::real(0.0);
        } else {
            let zi = if !p1.is_real() && z.iter().filter(|x| x.is_real()).count() == 1 {
                nearest(&z, p1, false)
            } else {
                argmin_by(&z, |x| p1.sub(x).abs())
            };
            z1 = z.remove(zi);
            if !p1.is_real() {
                p2 = p1.conj();
                if !z1.is_real() {
                    z2 = z1.conj();
                } else {
                    let i = nearest(&z, p1, true);
                    z2 = z.remove(i);
                }
            } else if !z1.is_real() {
                z2 = z1.conj();
                let i = nearest(&p, z1, true);
                p2 = p.remove(i);
            } else {
                let mut best = None;
                for (i, x) in p.iter().enumerate() {
                    if x.is_real() {
                        let d = (x.abs() - 1.0).abs();
                        if best.is_none_or(|(_, bd)| d < bd) {
                            best = Some((i, d));
                        }
                    }
                }
                let i2 = best.expect("no real pole").0;
                p2 = p[i2];
                let zi2 = nearest(&z, p2, true);
                z2 = z.remove(zi2);
                p.remove(i2);
            }
        }
        pairs.push(([p1, p2], [z1, z2]));
    }
    pairs.reverse();
    pairs
        .iter()
        .enumerate()
        .map(|(i, (ps, zs))| {
            let g = if i == 0 { k } else { 1.0 };
            let b = poly(zs);
            let a = poly(ps);
            [g * b[0], g * b[1], g * b[2], a[0], a[1], a[2]]
        })
        .collect()
}

/// `scipy.signal.lfilter(b, a, x)` (direct form II transposed).
pub fn lfilter(b: &[f64], a: &[f64], x: &[f64]) -> Vec<f64> {
    let a0 = a[0];
    let n = b.len().max(a.len());
    let mut bb = vec![0.0; n];
    let mut aa = vec![0.0; n];
    for (i, v) in b.iter().enumerate() {
        bb[i] = v / a0;
    }
    for (i, v) in a.iter().enumerate() {
        aa[i] = v / a0;
    }
    let mut zst = vec![0.0; n.saturating_sub(1)];
    let mut y = Vec::with_capacity(x.len());
    for &xn in x {
        if n > 1 {
            let yn = zst[0] + bb[0] * xn;
            for j in 0..n - 2 {
                zst[j] = zst[j + 1] + xn * bb[j + 1] - yn * aa[j + 1];
            }
            zst[n - 2] = xn * bb[n - 1] - yn * aa[n - 1];
            y.push(yn);
        } else {
            y.push(xn * bb[0]);
        }
    }
    y
}

/// `scipy.signal.sosfilt(sos, x)`.
pub fn sosfilt(sos: &[[f64; 6]], x: &[f64]) -> Vec<f64> {
    let sos: Vec<[f64; 6]> = sos
        .iter()
        .map(|s| {
            let a0 = s[3];
            [s[0] / a0, s[1] / a0, s[2] / a0, 1.0, s[4] / a0, s[5] / a0]
        })
        .collect();
    let mut zi = vec![[0.0f64; 2]; sos.len()];
    x.iter()
        .map(|&xn| {
            let mut cur = xn;
            for (s, z) in sos.iter().zip(zi.iter_mut()) {
                let new = s[0] * cur + z[0];
                z[0] = s[1] * cur - s[4] * new + z[1];
                z[1] = s[2] * cur - s[5] * new;
                cur = new;
            }
            cur
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() < 1e-8, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn butter_low_half_band() {
        // scipy.signal.butter(2, 0.5)
        let (b, a) = butter(2, Band::Low(0.5));
        close(&b, &[0.292_893_22, 0.585_786_44, 0.292_893_22]);
        close(&a, &[1.0, 0.0, 0.171_572_88]);
    }

    #[test]
    fn butter_high_and_band() {
        // scipy.signal.butter(2, 0.5, "high")
        let (b, a) = butter(2, Band::High(0.5));
        close(&b, &[0.292_893_22, -0.585_786_44, 0.292_893_22]);
        close(&a, &[1.0, 0.0, 0.171_572_88]);
        // A band-pass's sections multiply back to its transfer function.
        let (b, a) = butter(2, Band::Pass(0.2, 0.4));
        let sos = butter_sos(2, Band::Pass(0.2, 0.4));
        assert_eq!(sos.len(), 2);
        let mut imp = vec![0.0; 64];
        imp[0] = 1.0;
        close(&sosfilt(&sos, &imp), &lfilter(&b, &a, &imp));
    }

    #[test]
    fn odd_order_sections() {
        let (b, a) = butter(3, Band::Low(0.1));
        let sos = butter_sos(3, Band::Low(0.1));
        let mut imp = vec![0.0; 64];
        imp[0] = 1.0;
        close(&sosfilt(&sos, &imp), &lfilter(&b, &a, &imp));
    }
}
