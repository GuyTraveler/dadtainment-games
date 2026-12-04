//! Synthesizes Lost Temple's sounds and music into
//! game-modules/lost-temple/assets/ (16-bit mono WAV). Like the other sound
//! generators, everything is made from code (no samples), so it is ours to
//! ship.
//!
//! - jump.wav: a light whoosh up.
//! - relic.wav, relic2.wav: a relic caught, a bright two-note chime (two
//!   pitches, so a trail of them sparkles rather than repeats).
//! - bump.wav: a soft, friendly bonk (a stumble: never harsh).
//! - swing.wav: a vine creak and a long whoosh.
//! - zip.wav: the zip-line's rising whirr.
//! - door.wav: the great stone door grinding up (low rumble, gravel).
//! - open.wav: the temple opens, a warm major chord swelling with a shimmer.
//! - shutter.wav: the temple photo's camera click.
//! - jungle.wav: an ambient loop: leaves in the breeze, distant water, birds.
//! - wind.wav: wind over the canyon and the snowy pass (an ambient loop).
//! - cave.wav: inside the temple: a hollow drone, slow air, echoing drips.
//! - rock.wav: a rock or snowball landing on the path: a soft thud.
//! - music.wav: an adventure loop (D dorian, 112 bpm): marimba ostinato,
//!   log-drum groove, a pan-flute melody in the second half. Seamless.
//! - At your own pace: heartbeat.wav, rumble.wav, rumble_short.wav,
//!   crack.wav, crumble.wav, darts.wav, hum.wav, creak.wav, splash.wav,
//!   cart.wav, click.wav, chime.wav, beam.wav, bats.wav.
//! - The discoveries' reveals (their own random stream): drone.wav,
//!   shimmer.wav, grind.wav, whoosh.wav, awaken.wav.
//! - The restyled set pieces (their own random stream): tumble.wav,
//!   puff.wav, pop.wav.
//!
//! Each later group was appended after the earlier ones (and the reveals
//! and set pieces have their own random generators), so adding sounds never
//! changes the ones made before.
//!
//! usage: cargo run --release --bin lost_temple_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 22050.0;
const BPM: f64 = 112.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

fn lp(x: &[f64], fc: f64, rate: f64) -> Vec<f64> {
    lowpass(x, fc, rate, 2)
}

fn hp(x: &[f64], fc: f64, rate: f64) -> Vec<f64> {
    highpass(x, fc, rate, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64, rate: f64) -> Vec<f64> {
    hp(&lp(x, hi, rate), lo, rate)
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// `np.sign`.
fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// A signal of `n` samples at `rate` from a function of time.
fn sig(n: usize, rate: f64, f: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..n).map(|i| f(i as f64 / rate)).collect()
}

/// `np.sin(2 * np.pi * np.cumsum(f) / rate)` for f a function of time.
fn sweep(n: usize, rate: f64, f: impl Fn(f64) -> f64) -> Vec<f64> {
    phase_sin(&sig(n, rate, f), rate)
}

fn scale(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

/// Noise swept through a band (a body moving through the air).
fn whoosh(rng: &mut Rng, secs: f64, lo: f64, hi: f64, up: bool) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let noise = rng.standard_normal_n(n);
    let mut out = vec![0.0; n];
    let steps = 24;
    for k in 0..steps {
        let (a, b) = (k * n / steps, (k + 1) * n / steps);
        let u = k as f64 / (steps - 1) as f64;
        let f = lo + (hi - lo) * if up { u } else { 1.0 - u };
        let fl = bp(&noise, f * 0.7, f * 1.3, SR);
        out[a..b].copy_from_slice(&fl[a..b]);
    }
    let w = linspace(0.0, PI, n);
    out.iter()
        .zip(&w)
        .map(|(o, w)| o * w.sin().powf(1.5))
        .collect()
}

fn chime(m1: i32, m2: i32) -> Vec<f64> {
    let len = (0.5 * SR) as usize;
    let mut out = vec![0.0; len];
    for (i, m) in [m1, m2].iter().enumerate() {
        let start = (i as f64 * 0.06 * SR) as usize;
        let n = len - start;
        let e = env(n, SR, 0.002, 0.25, 3.5);
        for j in 0..n {
            let t = j as f64 / SR;
            let mut tone = 0.0;
            for (k, a) in [(1.0, 1.0), (2.0, 0.3), (3.01, 0.12)] {
                tone += (2.0 * PI * note(*m) * k * t).sin() * a;
            }
            out[start + j] += tone * e[j];
        }
    }
    out
}

fn thump(secs: f64, f0: f64, f1: f64, decay: f64) -> Vec<f64> {
    let m = (secs * SR) as usize;
    let s = sweep(m, SR, |t| f1 + (f0 - f1) * (-t * 30.0).exp());
    s.iter()
        .enumerate()
        .map(|(i, v)| v * (-(i as f64 / SR) * decay).exp())
        .collect()
}

/// `out[a:a+len(x)] += x[:len(out)-a]`.
fn add_into(out: &mut [f64], a: usize, x: &[f64], g: f64) {
    add_at(out, a, x, g);
}

/// A small choir: each note sung by three slightly detuned voices
/// (harmonics 1/k), through two vowel formants ("ah": 700 and 1150 Hz).
fn voices(rv: &mut Rng, midis: &[i32], secs: f64, rate: f64) -> Vec<f64> {
    let (spread, vib) = (0.004, 4.6);
    let n = (secs * rate) as usize;
    let mut dry = vec![0.0; n];
    for &m in midis {
        for d in [-spread, 0.0, spread] {
            let u1 = rv.uniform(-0.6, 0.6);
            let u2 = rv.uniform(0.0, 6.3);
            let base = note(m) * (1.0 + d);
            let f = sig(n, rate, |t| {
                base * (1.0 + 0.003 * (2.0 * PI * (vib + u1) * t + u2).sin())
            });
            let ph: Vec<f64> = cumsum(&f).iter().map(|c| 2.0 * PI * c / rate).collect();
            for k in 1..18 {
                if note(m) * k as f64 > rate * 0.45 {
                    break;
                }
                let kf = k as f64;
                for (dv, p) in dry.iter_mut().zip(&ph) {
                    *dv += (kf * p).sin() / kf;
                }
            }
        }
    }
    let a = bp(&dry, 550.0, 900.0, rate);
    let b = bp(&dry, 950.0, 1400.0, rate);
    let c = lp(&dry, 400.0, rate);
    let sung: Vec<f64> = (0..n)
        .map(|i| a[i] * 1.0 + b[i] * 0.55 + c[i] * 0.5)
        .collect();
    lp(&sung, 3200.0, rate)
}

/// Bell-like partials (1, 2.76, 5.4), each note a little after the last,
/// with a slow shimmer.
fn bells(rv: &mut Rng, midis: &[i32], secs: f64, rate: f64, step: f64, decay: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let mut out = vec![0.0; n];
    for (i, &m) in midis.iter().enumerate() {
        let a = (i as f64 * step * rate) as usize;
        let len = n - a;
        let f = note(m);
        let mut tone = vec![0.0; len];
        for (p, g) in [(1.0, 1.0), (2.76, 0.35), (5.4, 0.12)] {
            let ph = rv.uniform(0.0, 6.3);
            let on = if f * p < rate * 0.45 { 1.0 } else { 0.0 };
            for (j, tv) in tone.iter_mut().enumerate() {
                let t = j as f64 / rate;
                *tv += (2.0 * PI * f * p * t + ph).sin() * g * on;
            }
        }
        let e = env(len, rate, 0.04, decay, 3.0);
        for j in 0..len {
            let t = j as f64 / rate;
            out[a + j] += tone[j] * e[j] * (0.8 + 0.2 * (2.0 * PI * 5.5 * t).sin());
        }
    }
    out
}

/// A big clay pot knocked: a hollow body mode and two clay partials, a
/// short woody knock on top.
fn clonk(rp: &mut Rng, f0: f64, secs: f64) -> Vec<f64> {
    let m = (secs * SR) as usize;
    let mut body = vec![0.0; m];
    for (p, g, d) in [(1.0, 1.0, 11.0), (2.32, 0.45, 18.0), (3.9, 0.18, 26.0)] {
        let ph = rp.uniform(0.0, 6.3);
        for (j, b) in body.iter_mut().enumerate() {
            let t = j as f64 / SR;
            *b += (2.0 * PI * f0 * p * t + ph).sin() * g * (-t * d).exp();
        }
    }
    let knock = lp(&rp.standard_normal_n(m), 900.0, SR);
    (0..m)
        .map(|j| {
            let t = j as f64 / SR;
            (body[j] + knock[j] * (-t * 70.0).exp() * 0.6) * 1f64.min(t / 0.002)
        })
        .collect()
}

fn main() {
    let dir = out_dir("lost-temple");
    let mut rng = Rng::new(11);
    let r = &mut rng;

    // --- Effects (44.1 kHz) -------------------------------------------------
    let w = whoosh(r, 0.32, 500.0, 2200.0, true);
    save(&dir, "jump.wav", &w, SR, 0.5);
    save(&dir, "relic.wav", &chime(84, 91), SR, 0.55);
    save(&dir, "relic2.wav", &chime(86, 93), SR, 0.55);

    let n = (0.3 * SR) as usize;
    let bonk = mul(
        &sweep(n, SR, |t| 220.0 * (-t * 6.0).exp()),
        &env(n, SR, 0.003, 0.12, 3.0),
    );
    let nz = lp(&r.standard_normal_n(n), 400.0, SR);
    let e = env(n, SR, 0.001, 0.04, 4.0);
    let x: Vec<f64> = (0..n).map(|i| bonk[i] + 0.3 * nz[i] * e[i]).collect();
    save(&dir, "bump.wav", &lp(&x, 1800.0, SR), SR, 0.5);

    // Vine: a woody creak (a few rough pitch-wobbling grains), then a whoosh.
    let n = (0.35 * SR) as usize;
    let c: Vec<f64> = sweep(n, SR, |t| 140.0 + 40.0 * (2.0 * PI * 9.0 * t).sin())
        .iter()
        .map(|v| sign(*v))
        .collect();
    let creak = scale(
        &bp(&mul(&c, &env(n, SR, 0.02, 0.2, 2.0)), 300.0, 1800.0, SR),
        0.4,
    );
    let mut swing = creak;
    swing.extend(vec![0.0; (0.05 * SR) as usize]);
    let w = whoosh(r, 1.3, 300.0, 1200.0, false);
    let ov = (0.2 * SR) as usize;
    let mut out = vec![0.0; swing.len() + w.len() - ov];
    add_into(&mut out, 0, &swing, 1.0);
    let start = swing.len() - ov;
    add_into(&mut out, start, &w, 1.0);
    save(&dir, "swing.wav", &out, SR, 0.6);

    // Zip-line: a pulley's whirr rising, with wind.
    let n = (1.6 * SR) as usize;
    let f: Vec<f64> = sig(n, SR, |t| 90.0 + 160.0 * (1.0 - (-t * 2.2).exp()));
    let f2: Vec<f64> = f.iter().map(|v| v * 2.0).collect();
    let s1 = phase_sin(&f, SR);
    let s2 = phase_sin(&f2, SR);
    let whirr: Vec<f64> = (0..n).map(|i| sign(s1[i]) * 0.3 + s2[i] * 0.2).collect();
    let whirr = mul(&lp(&whirr, 1500.0, SR), &env(n, SR, 0.05, 1.2, 1.5));
    let w = whoosh(r, 1.6, 400.0, 1600.0, true);
    let x: Vec<f64> = (0..n).map(|i| whirr[i] + w[i] * 0.8).collect();
    save(&dir, "zip.wav", &x, SR, 0.6);

    // The stone door: a slow low rumble with gravel trickling.
    let n = (2.6 * SR) as usize;
    let t = arange_t(n, SR);
    let rl = lp(&r.standard_normal_n(n), 120.0, SR);
    let rumble: Vec<f64> = (0..n)
        .map(|i| {
            rl[i] * 4.0
                + (2.0 * PI * 42.0 * t[i]).sin() * 0.4 * (1.0 + 0.3 * (2.0 * PI * 7.0 * t[i]).sin())
        })
        .collect();
    let gh = hp(&r.standard_normal_n(n), 2500.0, SR);
    let gate = r.random_n(n);
    let grit: Vec<f64> = (0..n)
        .map(|i| gh[i] * (if gate[i] < 0.02 { 1.0 } else { 0.0 }) * 2.0)
        .collect();
    let gl = lp(&grit, 6000.0, SR);
    let door: Vec<f64> = (0..n)
        .map(|i| (rumble[i] + gl[i]) * 1f64.min(t[i] / 0.3) * 1f64.min((2.6 - t[i]) / 0.6))
        .collect();
    save(&dir, "door.wav", &door, SR, 0.75);

    // The temple opens: D major swelling, with a high shimmer.
    let n = (2.8 * SR) as usize;
    let x = sig(n, SR, |t| {
        let swell = 1f64.min(t / 0.8) * (-0f64.max(t - 1.2) * 1.4).exp();
        let mut chord = 0.0;
        for m in [50, 57, 62, 66, 69, 74] {
            chord += (2.0 * PI * note(m) * t + (2.0 * PI * 0.3 * t).sin()).sin();
        }
        let mut sh = 0.0;
        for (m, rr) in [(86, 5.0), (90, 6.3), (93, 7.1)] {
            sh += (2.0 * PI * note(m) * t).sin() * (0.5 + 0.5 * (2.0 * PI * rr * t).sin());
        }
        (chord + sh * 0.25) * swell
    });
    save(&dir, "open.wav", &lp(&x, 5000.0, SR), SR, 0.6);

    let n = (0.18 * SR) as usize;
    let mut click = mul(
        &hp(&r.standard_normal_n(n), 1500.0, SR),
        &env(n, SR, 0.0005, 0.02, 5.0),
    );
    let q = (0.07 * SR) as usize;
    let c2 = mul(
        &hp(&r.standard_normal_n(n - q), 2000.0, SR),
        &env(n - q, SR, 0.0005, 0.03, 5.0),
    );
    add_into(&mut click, q, &c2, 0.7);
    save(&dir, "shutter.wav", &click, SR, 0.6);

    // --- Ambient and music (22.05 kHz) --------------------------------------

    // Jungle bed: breeze in leaves (slowly swelling filtered noise), a
    // distant river, and birds (chirps and a two-note call) here and there.
    // 24 s, seamless (built twice over and the middle kept).
    let n = 24 * MR as usize;
    let t = arange_t(2 * n, MR);
    let br = bp(&r.standard_normal_n(2 * n), 600.0, 3000.0, MR);
    let rv_ = lp(&r.standard_normal_n(2 * n), 500.0, MR);
    let mut bed: Vec<f64> = (0..2 * n)
        .map(|i| {
            let s = (2.0 * PI * t[i] / 12.0).sin();
            br[i] * (0.5 + 0.5 * (s * s)) * 0.25 + rv_[i] * 0.35
        })
        .collect();
    for k in 0..28 {
        let at = r.uniform(0.0, (2 * n) as f64 - MR) as usize;
        let call = match k % 3 {
            0 => {
                // A quick chirp.
                let m = (0.09 * MR) as usize;
                let tt = arange_t(m, MR);
                let last = tt[m - 1];
                let f0 = r.uniform(2500.0, 4200.0);
                let f: Vec<f64> = tt.iter().map(|t| f0 * (1.0 + 0.5 * t / last)).collect();
                mul(&phase_sin(&f, MR), &env(m, MR, 0.005, 0.05, 3.0))
            }
            1 => {
                // A two-note whistle.
                let m = (0.5 * MR) as usize;
                let tt = arange_t(m, MR);
                let a = r.uniform(1400.0, 1900.0);
                let b = r.uniform(1100.0, 1400.0);
                let f: Vec<f64> = tt.iter().map(|t| if *t < 0.22 { a } else { b }).collect();
                let s = mul(&phase_sin(&f, MR), &env(m, MR, 0.02, 0.4, 2.0));
                s.iter()
                    .zip(&tt)
                    .map(|(v, t)| v * if t % 0.22 < 0.18 { 1.0 } else { 0.0 })
                    .collect()
            }
            _ => {
                // A trill.
                let m = (0.4 * MR) as usize;
                let f = sig(m, MR, |t| {
                    3000.0 + 300.0 * sign((2.0 * PI * 22.0 * t).sin())
                });
                mul(&phase_sin(&f, MR), &env(m, MR, 0.01, 0.3, 2.5))
            }
        };
        let g = r.uniform(0.04, 0.09);
        add_into(&mut bed, at, &call, g);
    }
    save(&dir, "jungle.wav", &bed[n / 2..n / 2 + n], MR, 0.45);

    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Loop::new(total);
    let place = |mix: &mut Loop, s: &[f64], at_beats: f64, gain: f64| {
        mix.place(s, (at_beats * BEAT * MR) as usize, gain);
    };
    let marimba = |freq: f64, secs: f64| -> Vec<f64> {
        let n = (secs * MR) as usize;
        let s = sig(n, MR, |t| {
            (2.0 * PI * freq * t).sin()
                + 0.25 * (2.0 * PI * freq * 4.0 * t).sin() * (-t * 30.0).exp()
        });
        mul(&s, &env(n, MR, 0.002, secs * 0.4, 3.0))
    };
    let log_drum = |freq: f64| -> Vec<f64> {
        let n = (0.3 * MR) as usize;
        mul(
            &sweep(n, MR, |t| freq * (1.0 + 0.4 * (-t * 40.0).exp())),
            &env(n, MR, 0.001, 0.15, 3.0),
        )
    };
    let flute = |r: &mut Rng, freq: f64, secs: f64| -> Vec<f64> {
        let n = (secs * MR) as usize;
        let vib = sig(n, MR, |t| {
            1.0 + 0.006 * (2.0 * PI * 5.2 * t).sin() * 1f64.min(t / 0.3)
        });
        let f1: Vec<f64> = vib.iter().map(|v| freq * v).collect();
        let f2: Vec<f64> = vib.iter().map(|v| 2.0 * freq * v).collect();
        let s1 = phase_sin(&f1, MR);
        let s2 = phase_sin(&f2, MR);
        let breath = bp(&r.standard_normal_n(n), freq, freq * 3.0, MR);
        let e = env(n, MR, 0.06, secs * 0.6, 1.5);
        (0..n)
            .map(|i| (s1[i] + 0.15 * s2[i] + breath[i] * 0.08) * e[i])
            .collect()
    };
    // D dorian: Dm, C, G (as Dm-C-Dm-G) under a marimba ostinato.
    let chords: [(i32, [i32; 3]); 4] = [
        (50, [0, 3, 7]),
        (48, [0, 4, 7]),
        (50, [0, 3, 7]),
        (43, [0, 4, 7]),
    ];
    for bar in 0..BARS {
        let (root, tones) = chords[bar % 4];
        let bar4 = (bar * 4) as f64;
        let pattern = [0, 2, 1, 2, 0, 2, 1, 2];
        for (e, k) in pattern.iter().enumerate() {
            let m = if e % 4 != 3 {
                root + 24 + tones[*k]
            } else {
                root + 24 + tones[*k] + 12
            };
            let s = marimba(note(m), BEAT * 0.8);
            place(
                &mut mix,
                &s,
                bar4 + e as f64 * 0.5,
                if e % 2 == 0 { 0.18 } else { 0.12 },
            );
        }
        // A round bass.
        for (at, m, length) in [(0.0, root - 12, 1.8), (2.5, root - 12 + 7, 1.2)] {
            let n = (length * BEAT * MR) as usize;
            let f = note(m);
            let s = mul(
                &sig(n, MR, |t| (2.0 * PI * f * t).sin()),
                &env(n, MR, 0.01, length * BEAT * 0.6, 2.0),
            );
            place(&mut mix, &s, bar4 + at, 0.4);
        }
        // Log drums: a skipping groove; shaker on the eighths.
        for (at, f) in [
            (0.0, 120.0),
            (1.5, 160.0),
            (2.0, 120.0),
            (2.75, 180.0),
            (3.5, 160.0),
        ] {
            place(&mut mix, &log_drum(f), bar4 + at, 0.3);
        }
        for s in 0..8 {
            let n = (0.04 * MR) as usize;
            let sh = mul(
                &hp(&r.standard_normal_n(n), 5000.0, MR),
                &env(n, MR, 0.001, 0.012, 5.0),
            );
            place(
                &mut mix,
                &sh,
                bar4 + s as f64 * 0.5,
                if s % 2 == 1 { 0.05 } else { 0.03 },
            );
        }
        // Second half: the pan-flute tune.
        if bar >= 4 {
            let tune: &[(f64, i32, f64)] = match bar {
                4 => &[(0.0, 74, 1.5), (1.5, 77, 0.5), (2.0, 79, 2.0)],
                5 => &[(0.0, 76, 1.0), (1.0, 74, 1.0), (2.0, 72, 2.0)],
                6 => &[
                    (0.0, 74, 1.0),
                    (1.0, 77, 1.0),
                    (2.0, 81, 1.5),
                    (3.5, 79, 0.5),
                ],
                _ => &[(0.0, 79, 1.5), (1.5, 77, 0.5), (2.0, 74, 2.0)],
            };
            for &(at, m, length) in tune {
                let s = flute(r, note(m), length * BEAT);
                place(&mut mix, &s, bar4 + at, 0.16);
            }
        }
    }
    save(
        &dir,
        "music.wav",
        &mix.wrapped(|x| lp(x, 7000.0, MR)),
        MR,
        0.5,
    );

    // --- The other regions and the temple's inside --------------------------

    // Wind over the canyon and the mountain pass: two bands of noise
    // swelling slowly out of step, and a soft whistle now and then. 20 s,
    // seamless.
    let n = 20 * MR as usize;
    let t = arange_t(2 * n, MR);
    let low = lp(&r.standard_normal_n(2 * n), 350.0, MR);
    let hiss = bp(&r.standard_normal_n(2 * n), 1200.0, 4500.0, MR);
    let ws = sweep(2 * n, MR, |t| 700.0 + 120.0 * (2.0 * PI * t / 5.0).sin());
    let wind: Vec<f64> = (0..2 * n)
        .map(|i| {
            let t = t[i];
            let s = (2.0 * PI * t / 10.0).sin();
            let l = low[i] * (0.6 + 0.4 * (s * s));
            let h = hiss[i] * (0.3 + 0.7 * (2.0 * PI * t / 6.7 + 1.0).sin().powf(4.0)) * 0.25;
            let wh = ws[i] * (2.0 * PI * t / 20.0).sin().powf(8.0) * 0.04;
            l * 0.5 + h + wh
        })
        .collect();
    save(&dir, "wind.wav", &wind[n / 2..n / 2 + n], MR, 0.4);

    // Inside the temple: a low hollow drone, slow air, and water drips with
    // a stone echo. 20 s, seamless.
    let air = lp(&r.standard_normal_n(2 * n), 600.0, MR);
    let mut cave: Vec<f64> = (0..2 * n)
        .map(|i| {
            let t = t[i];
            let mut d = 0.0;
            for (f, p, a) in [(55.0, 0.0, 0.5), (82.5, 1.0, 0.25), (110.3, 2.0, 0.12)] {
                d += (2.0 * PI * f * t + p).sin() * a;
            }
            let s = (2.0 * PI * t / 10.0).sin();
            d *= 0.6 + 0.4 * (s * s);
            d * 0.25 + air[i] * 0.3
        })
        .collect();
    for _ in 0..22 {
        let at = r.uniform(0.0, (2 * n) as f64 - MR) as usize;
        let m = (0.25 * MR) as usize;
        let f0 = r.uniform(900.0, 1600.0);
        let drip: Vec<f64> = sweep(m, MR, |t| f0 * (1.0 + 0.6 * (-t * 40.0).exp()))
            .iter()
            .enumerate()
            .map(|(i, v)| v * (-(i as f64 / MR) * 28.0).exp())
            .collect();
        for (echo, g) in [
            (0, 1.0),
            ((0.11 * MR) as usize, 0.4),
            ((0.23 * MR) as usize, 0.18),
        ] {
            for (j, d) in drip.iter().enumerate() {
                cave[at + echo + j] += d * g * 0.12;
            }
        }
    }
    save(&dir, "cave.wav", &cave[n / 2..n / 2 + n], MR, 0.45);

    // A rock (or a snowball) landing on the path: a soft, round thud with a
    // little gravel. Friendly, never a crash.
    let m = (0.5 * SR) as usize;
    let tt = arange_t(m, SR);
    let th = sweep(m, SR, |t| 90.0 * (-t * 6.0).exp() + 45.0);
    let gr = bp(&r.standard_normal_n(m), 800.0, 3000.0, SR);
    let x: Vec<f64> = (0..m)
        .map(|i| th[i] * (-tt[i] * 9.0).exp() + gr[i] * (-tt[i] * 14.0).exp() * 0.25)
        .collect();
    save(&dir, "rock.wav", &x, SR, 0.5);

    // --- At your own pace: suspense, the raft, the cart, the puzzles --------

    // The heartbeat: lub-dub at 72 bpm, low and round. 5 beats, seamless.
    let beat = (60.0 / 72.0 * MR) as usize;
    let mut hb = vec![0.0; beat * 5];
    for k in 0..5 {
        for (off, g) in [(0, 1.0), ((0.22 * MR) as usize, 0.7)] {
            let m = (0.3 * MR) as usize;
            let s: Vec<f64> = sweep(m, MR, |t| 48.0 + 40.0 * (-t * 25.0).exp())
                .iter()
                .enumerate()
                .map(|(i, v)| v * (-(i as f64 / MR) * 14.0).exp() * g)
                .collect();
            add_into(&mut hb, k * beat + off, &s, 1.0);
        }
    }
    save(&dir, "heartbeat.wav", &lp(&hb, 400.0, MR), MR, 0.6);

    // The boulder's rumble: low noise rolling, with a slow wobble. 6 s loop.
    let n6 = 6 * MR as usize;
    let t6 = arange_t(2 * n6, MR);
    let rl = lp(&r.standard_normal_n(2 * n6), 120.0, MR);
    let gr = bp(&r.standard_normal_n(2 * n6), 300.0, 900.0, MR);
    let rum: Vec<f64> = (0..2 * n6)
        .map(|i| {
            let s = (2.0 * PI * t6[i] * 1.3).sin();
            let roll = rl[i] * (0.7 + 0.3 * (s * s));
            let grit = gr[i] * (0.5 + 0.5 * (2.0 * PI * t6[i] * 2.1).sin().powf(6.0)) * 0.15;
            roll + grit
        })
        .collect();
    save(&dir, "rumble.wav", &rum[n6 / 2..n6 / 2 + n6], MR, 0.6);
    let m = (1.4 * SR) as usize;
    let x: Vec<f64> = lp(&r.standard_normal_n(m), 140.0, SR)
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let s = (PI * (i as f64 / SR) / 1.4).sin();
            v * (s * s)
        })
        .collect();
    save(&dir, "rumble_short.wav", &x, SR, 0.55);

    // Cracking: a few sharp ticks of stone; crumbling: a cascade of thuds
    // and gravel.
    let m = (0.6 * SR) as usize;
    let mut crack = vec![0.0; m];
    for _ in 0..5 {
        let a = (r.uniform(0.0, 0.45) * SR) as usize;
        let q = (0.04 * SR) as usize;
        let h = hp(&r.standard_normal_n(q), 1800.0, SR);
        let g = r.uniform(0.5, 1.0);
        let s: Vec<f64> = h
            .iter()
            .enumerate()
            .map(|(i, v)| v * (-(i as f64) / SR * 90.0).exp() * g)
            .collect();
        add_into(&mut crack, a, &s, 1.0);
    }
    save(&dir, "crack.wav", &crack, SR, 0.5);
    let m = (1.2 * SR) as usize;
    let cb = bp(&r.standard_normal_n(m), 200.0, 2500.0, SR);
    let e = env(m, SR, 0.01, 0.9, 3.0);
    let mut crumble: Vec<f64> = (0..m).map(|i| cb[i] * e[i] * 0.5).collect();
    for _ in 0..7 {
        let a = (r.uniform(0.0, 0.8) * SR) as usize;
        let s = thump(0.3, 160.0, 60.0, 14.0);
        let g = r.uniform(0.4, 0.9);
        add_into(&mut crumble, a, &s, g);
    }
    save(&dir, "crumble.wav", &crumble, SR, 0.6);

    // Darts: three quick whistles past; the eyes waking: a rising hum.
    let m = (0.6 * SR) as usize;
    let mut darts = vec![0.0; m];
    for k in 0..3 {
        let a = (k as f64 * 0.09 * SR) as usize;
        let w = whoosh(r, 0.25, 2500.0, 900.0, false);
        add_into(&mut darts, a, &w, 1.0);
    }
    save(&dir, "darts.wav", &darts, SR, 0.5);
    let m = (1.0 * SR) as usize;
    let s1 = sweep(m, SR, |t| 180.0 + 120.0 * t);
    let s2 = sweep(m, SR, |t| 271.0 + 180.0 * t);
    let hum: Vec<f64> = (0..m)
        .map(|i| {
            let s = (PI * (i as f64 / SR)).sin();
            (s1[i] + 0.5 * s2[i]) * (s * s)
        })
        .collect();
    save(&dir, "hum.wav", &hum, SR, 0.4);

    // The log drawn back: a slow wooden creak (a rough, pitch-wobbling buzz).
    let m = (0.9 * SR) as usize;
    let tt = arange_t(m, SR);
    let s = sweep(m, SR, |t| 140.0 + 40.0 * (2.0 * PI * 3.0 * t).sin());
    let creak: Vec<f64> = (0..m)
        .map(|i| {
            let w = (2.0 * PI * 23.0 * tt[i]).sin();
            sign(s[i]) * (0.5 + 0.5 * (w * w))
        })
        .collect();
    let x: Vec<f64> = bp(&creak, 200.0, 1600.0, SR)
        .iter()
        .zip(&tt)
        .map(|(v, t)| v * (PI * t / 0.9).sin())
        .collect();
    save(&dir, "creak.wav", &x, SR, 0.45);

    // The raft: a splash; the cart: a rattle on the rails (loop, 2 s).
    let m = (0.7 * SR) as usize;
    let sb = mul(
        &bp(&r.standard_normal_n(m), 400.0, 5000.0, SR),
        &env(m, SR, 0.005, 0.5, 4.0),
    );
    let th = thump(0.7, 120.0, 70.0, 10.0);
    let splash: Vec<f64> = (0..m).map(|i| sb[i] + th[i] * 0.4).collect();
    save(&dir, "splash.wav", &splash, SR, 0.5);
    let n2 = 2 * SR as usize;
    let mut cart = scale(&lp(&r.standard_normal_n(n2), 250.0, SR), 0.3);
    for k in 0..16 {
        let a = (k as f64 * n2 as f64 / 16.0) as usize;
        let th = thump(0.08, 300.0, 180.0, 60.0);
        let q = (0.08 * SR) as usize;
        let h = hp(&r.standard_normal_n(q), 2000.0, SR);
        let s: Vec<f64> = (0..th.len())
            .map(|i| th[i] + h[i] * (-(i as f64) / SR * 80.0).exp() * 0.3)
            .collect();
        add_into(&mut cart, a, &s, if k % 2 == 0 { 1.0 } else { 0.6 });
    }
    save(&dir, "cart.wav", &cart, SR, 0.45);
    let m = (0.12 * SR) as usize;
    let h = hp(&r.standard_normal_n(m), 1500.0, SR);
    let th = thump(0.12, 900.0, 500.0, 50.0);
    let x: Vec<f64> = (0..m)
        .map(|i| h[i] * (-(i as f64) / SR * 60.0).exp() + th[i] * 0.5)
        .collect();
    save(&dir, "click.wav", &x, SR, 0.5);

    // A pose copied: a bright chime; the beam on the gem: a shimmering chord.
    save(&dir, "chime.wav", &chime(88, 95), SR, 0.55);
    let m = (1.6 * SR) as usize;
    let e = env(m, SR, 0.3, 1.2, 3.0);
    let beam: Vec<f64> = (0..m)
        .map(|i| {
            let t = i as f64 / SR;
            let mut s = 0.0;
            for (k, a) in [(76, 0.5), (83, 0.35), (88, 0.3), (95, 0.15)] {
                s += (2.0 * PI * note(k) * t).sin() * a;
            }
            s * (1.0 + 0.3 * (2.0 * PI * 6.0 * t).sin()) * e[i]
        })
        .collect();
    save(&dir, "beam.wav", &beam, SR, 0.45);

    // Bats: soft, quick wing flutters, rising and fading (never a screech).
    let m = (1.8 * SR) as usize;
    let fb = bp(&r.standard_normal_n(m), 600.0, 3000.0, SR);
    let flutter: Vec<f64> = (0..m)
        .map(|i| {
            let t = i as f64 / SR;
            fb[i]
                * (0.5 + 0.5 * sign((2.0 * PI * 18.0 * t + 3.0 * (2.0 * PI * 2.0 * t).sin()).sin()))
                * (PI * t / 1.8).sin().powf(1.5)
        })
        .collect();
    save(&dir, "bats.wav", &lp(&flutter, 3500.0, SR), SR, 0.4);

    // --- The discoveries' reveals: mysterious, ancient, calm ----------------
    // (Their own random generator.) Awe rather than a party: no cheer, no
    // fanfare, nothing sharp or scary.
    let mut rv = Rng::new(23);

    // The hum: D and A in a low choir, swelling in and out (22 kHz: all low).
    let secs = 4.6;
    let n = (secs * MR) as usize;
    let v = voices(&mut rv, &[50, 57, 62], secs, MR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            let a = 1f64.min(t / 1.6);
            let swell = (a * a) * 1f64.min((secs - t) / 1.6);
            (v[i] + (2.0 * PI * note(38) * t).sin() * 0.6) * swell
        })
        .collect();
    save(&dir, "drone.wav", &x, MR, 0.5);

    // The shimmer: a pentatonic cluster of bells, high and soft.
    let b = bells(&mut rv, &[86, 90, 93, 98, 102], 2.6, SR, 0.07, 1.4);
    save(&dir, "shimmer.wav", &lp(&b, 9000.0, SR), SR, 0.45);

    // Stone grinding: a scrape (stick and slip) over a low rumble.
    let secs = 2.6;
    let n = (secs * SR) as usize;
    let ab: Vec<f64> = rv.standard_normal_n(n).iter().map(|v| v.abs()).collect();
    let slip = lp(&ab, 11.0, SR);
    let mx = slip.iter().fold(f64::NEG_INFINITY, |m, v| m.max(*v));
    let mx = if mx == 0.0 { 1.0 } else { mx };
    let slip: Vec<f64> = slip.iter().map(|v| v / mx).collect();
    let sc = bp(&rv.standard_normal_n(n), 160.0, 900.0, SR);
    let low = lp(&rv.standard_normal_n(n), 70.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            (sc[i] * (0.35 + slip[i]) + low[i] * 3.0)
                * 1f64.min(t / 0.4)
                * 1f64.min((secs - t) / 0.8)
        })
        .collect();
    save(&dir, "grind.wav", &x, SR, 0.55);

    // A soft breath of air: noise swept down through a band, and a faint sigh.
    let secs = 1.5;
    let n = (secs * SR) as usize;
    let t = arange_t(n, SR);
    let centre: Vec<f64> = t
        .iter()
        .map(|t| 2400.0 * (500.0f64 / 2400.0).powf(t / secs))
        .collect();
    let mut air = vec![0.0; n];
    let noise = rv.standard_normal_n(n);
    for k in 0..10 {
        let (a, b) = (k * n / 10, (k + 1) * n / 10);
        let f = centre[(a + b) / 2];
        let fl = bp(&noise, f * 0.6, (f * 1.5).min(SR * 0.45), SR);
        air[a..b].copy_from_slice(&fl[a..b]);
    }
    let sigh: Vec<f64> = sweep(n, SR, |t| note(74) * (1.0 - 0.06 * t / secs))
        .iter()
        .map(|v| v * 0.05)
        .collect();
    let x: Vec<f64> = (0..n)
        .map(|i| (air[i] + sigh[i]) * (PI * t[i] / secs).sin().powf(1.5))
        .collect();
    save(&dir, "whoosh.wav", &x, SR, 0.45);

    // The treasure wakes: a fuller choir (D, A, D, F sharp, A) swelling to
    // its height as it rises (about 4 s), a glimmer climbing through it,
    // then a warm open chord fading.
    let secs = 7.4;
    let n = (secs * MR) as usize;
    let v = voices(&mut rv, &[38, 50, 57, 62, 66, 69], secs, MR);
    let choir: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            v[i] * (1f64.min(t / 3.8).powf(1.6) * 1f64.min((secs - t) / 2.0))
        })
        .collect();
    let g = scale(
        &bells(
            &mut rv,
            &[74, 78, 81, 86, 90, 93, 98],
            secs - 2.6,
            MR,
            0.22,
            2.2,
        ),
        0.6,
    );
    let mut rise = vec![0.0; n];
    let s0 = (2.6 * MR) as usize;
    rise[s0..].copy_from_slice(&g[..n - s0]);
    let x: Vec<f64> = (0..n).map(|i| choir[i] + rise[i] * 0.5).collect();
    save(&dir, "awaken.wav", &lp(&x, 6000.0, MR), MR, 0.6);

    // --- The restyled set pieces (2026-11-28) -------------------------------
    // (Their own random generator.)
    let mut rp = Rng::new(31);

    // The Pot Tumble's loop: six pots hopping at their own rates (as the
    // game moves them, ~1.75 hops a second), two rolling. 4 s, seamless
    // (events wrap round the end).
    let secs = 4.0;
    let n = (secs * SR) as usize;
    let mut tumble = vec![0.0; n];
    let wrap_add = |tumble: &mut [f64], s: &[f64], a: usize| {
        for (i, v) in s.iter().enumerate() {
            tumble[(i + a) % n] += v;
        }
    };
    for (f0, rate_hz, ph) in [
        (118.0, 1.75, 0.0),
        (96.0, 1.75, 0.31),
        (140.0, 1.75, 0.62),
        (105.0, 1.75, 0.84),
        (128.0, 1.5, 0.15),
    ] {
        let mut t0 = ph / rate_hz;
        while t0 < secs {
            let fu = rp.uniform(0.96, 1.04);
            let c = clonk(&mut rp, f0 * fu, 0.35);
            let g = rp.uniform(0.55, 1.0);
            let s = scale(&c, g);
            wrap_add(&mut tumble, &s, (t0 * SR) as usize);
            t0 += 1.0 / rate_hz * rp.uniform(0.92, 1.08);
        }
    }
    // Two pots bumping now and then: a quick double knock.
    for t0 in [0.9, 2.7] {
        for dt in [0.0, 0.06] {
            let s = scale(&clonk(&mut rp, 165.0, 0.25), 0.5);
            wrap_add(&mut tumble, &s, ((t0 + dt) * SR) as usize);
        }
    }
    // The rolling ones: a soft hollow rumble with a slow wobble (a whole
    // number of wobbles in the loop).
    let rl = lp(&rp.standard_normal_n(n), 160.0, SR);
    let gr = bp(&rp.standard_normal_n(n), 500.0, 1600.0, SR);
    let mut lp_: Vec<f64> = (0..n)
        .map(|i| {
            let s = (2.0 * PI * (i as f64 / SR) * 2.0).sin();
            tumble[i] + rl[i] * (0.6 + 0.4 * (s * s)) * 0.5 + gr[i] * 0.04
        })
        .collect();
    // Seamless: crossfade the filtered noise's ends.
    let fade = (0.05 * SR) as usize;
    let w = linspace(0.0, 1.0, fade);
    for i in 0..fade {
        lp_[i] = lp_[i] * w[i] + lp_[n - fade + i] * (1.0 - w[i]);
    }
    save(&dir, "tumble.wav", &lp(&lp_, 5000.0, SR), SR, 0.55);

    // A wind face blowing: "pff" (lips), then the gust sweeping by.
    let secs = 1.3;
    let n = (secs * SR) as usize;
    let tt = arange_t(n, SR);
    let noise = rp.standard_normal_n(n);
    let pb = bp(&noise, 700.0, 3200.0, SR);
    let mut gust = vec![0.0; n];
    for k in 0..13 {
        let (a, b) = (k * n / 13, (k + 1) * n / 13);
        let f = 500.0 + 1500.0 * (PI * k as f64 / 12.0).sin();
        let fl = bp(&noise, f * 0.6, f * 1.6, SR);
        gust[a..b].copy_from_slice(&fl[a..b]);
    }
    let rh = hp(&rp.standard_normal_n(n), 3000.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = tt[i];
            let q = (t - 0.06) / 0.05;
            let pff = pb[i] * (-(q * q)).exp();
            let shape = 1f64.min(t / 0.18) * (-0f64.max(t - 0.35) * 3.2).exp();
            let rustle = rh[i] * (0.5 + 0.5 * sign((2.0 * PI * 23.0 * t).sin())) * shape * 0.12;
            pff * 0.8 + gust[i] * shape + rustle
        })
        .collect();
    save(&dir, "puff.wav", &x, SR, 0.5);

    // A pot bursting into petals: a soft hollow pop, a papery flutter, and a
    // little rising sparkle (the relics).
    let secs = 1.6;
    let n = (secs * SR) as usize;
    let tt = arange_t(n, SR);
    let ps = sweep(n, SR, |t| 180.0 * (-t * 18.0).exp() + 70.0);
    let pn = bp(&rp.standard_normal_n(n), 300.0, 1500.0, SR);
    let fl = bp(&rp.standard_normal_n(n), 1500.0, 6000.0, SR);
    let mut x: Vec<f64> = (0..n)
        .map(|i| {
            let t = tt[i];
            let pop = ps[i] * (-t * 16.0).exp() + pn[i] * (-t * 40.0).exp() * 0.5;
            let flutter = fl[i]
                * (0.5
                    + 0.5 * sign((2.0 * PI * 17.0 * t + 2.0 * (2.0 * PI * 3.0 * t).sin()).sin()))
                * (-t * 3.0).exp()
                * 0.12;
            pop + flutter
        })
        .collect();
    let mut spark = vec![0.0; n];
    for (i, m) in [88, 91, 95, 98].iter().enumerate() {
        let a = ((0.12 + i as f64 * 0.07) * SR) as usize;
        for j in 0..n - a {
            let t2 = j as f64 / SR;
            spark[a + j] += (2.0 * PI * note(*m) * t2).sin() * (-t2 * 6.0).exp() * 0.22;
        }
    }
    for (v, s) in x.iter_mut().zip(&spark) {
        *v += s;
    }
    save(&dir, "pop.wav", &x, SR, 0.55);
}
