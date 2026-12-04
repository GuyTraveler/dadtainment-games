//! Synthesizes Lily Hop's sounds and music into
//! game-modules/lily-pond/assets/ (16-bit mono WAV). Like the other sound
//! generators, everything is made from code (no samples), so it is ours to
//! ship.
//!
//! Soft, round, toy-like sounds for a small child: nothing harsh, nothing
//! that sounds like a mistake (a splash is a playful plop and bubbles).
//!
//! - hop.wav: a hop, a springy little "boing" going up.
//! - leap.wav: a big leap, a rising "wheee" with a soft whoosh.
//! - land.wav: landing on a pad, a soft wet "plip".
//! - splash.wav: into the water, a playful splash and bubbles.
//! - bloom.wav: a bud opening, two harp-like notes with a shimmer.
//! - together.wav: a big lily blooming golden, a warm chord swell and bells.
//! - firefly.wav: a firefly flying to the frog, a tiny twinkle.
//! - croak.wav: the frog's "rib-bit".
//! - home.wav: home to the family, a happy marimba run and chord.
//! - guide.wav: the dragonfly leading the way, two soft chime notes.
//! - pond.wav: the day's ambience: lapping water, birdsong, a breeze (loop).
//! - night.wav: the night's: crickets, far-off frogs, still water (loop).
//! - music.wav: a gentle, playful loop (G major, 84 bpm): kalimba melody,
//!   warm pad, plucked bass, soft shaker.
//!
//! usage: cargo run --release --bin lily_pond_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const AR: f64 = 22050.0;
const MR: f64 = 22050.0;
const BEAT: f64 = 60.0 / 84.0;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

fn lp(x: &[f64], cutoff: f64, rate: f64) -> Vec<f64> {
    let (b, a) = butter(2, Band::Low((cutoff / (rate / 2.0)).min(0.99)));
    lfilter(&b, &a, x)
}

fn hp(x: &[f64], cutoff: f64, rate: f64) -> Vec<f64> {
    highpass(x, cutoff, rate, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64, rate: f64) -> Vec<f64> {
    hp(&lp(x, hi, rate), lo, rate)
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

fn sc(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

/// A sine gliding from f0 to f1 (shape > 1: slow start).
fn glide(secs: f64, f0: f64, f1: f64, rate: f64, shape: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = linspace(0.0, 1.0, n)
        .iter()
        .map(|t| f0 + (f1 - f0) * if shape == 1.0 { *t } else { t.powf(shape) })
        .collect();
    phase_sin(&f, rate)
}

/// A soft plucked note (harp, kalimba): a few decaying partials.
fn pluck(m: i32, secs: f64, rate: f64, bright: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f = note(m);
    (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let mut s = 0.0;
            for (k, a, d) in [
                (1.0, 1.0, 2.5),
                (2.0, 0.35 * bright, 4.0),
                (3.0, 0.12 * bright, 6.0),
                (4.2, 0.08 * bright, 9.0),
            ] {
                s += (2.0 * PI * f * k * t).sin() * a * (-t * d).exp();
            }
            s * 1f64.min(t / 0.004)
        })
        .collect()
}

/// `s[at:] += pluck(m, (n - at) / SR, bright=b)[: n - at] * g`.
fn add_pluck(s: &mut [f64], at: usize, m: i32, bright: f64, g: f64) {
    let n = s.len();
    let p = pluck(m, (n - at) as f64 / SR, SR, bright);
    for (o, v) in s[at..].iter_mut().zip(&p) {
        *o += v * g;
    }
}

/// Makes a loop seamless: the end crossfades into the start.
fn fade_loop(x: &[f64], rate: f64, secs: f64) -> Vec<f64> {
    let k = (secs * rate) as usize;
    let n = x.len();
    let ramp = linspace(0.0, 1.0, k);
    let mut out = x[..n - k].to_vec();
    for i in 0..k {
        out[i] = x[i] * ramp[i] + x[n - k + i] * (1.0 - ramp[i]);
    }
    out
}

fn step(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

/// The croak: "rib-bit", a buzzy pulse through a frog-mouth formant.
fn ribbit_part(secs: f64, f0: f64, f1: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let t = arange_t(n, SR);
    let f: Vec<f64> = t.iter().map(|t| f0 + (f1 - f0) * t / secs).collect();
    let pulse: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| step((2.0 * PI * (c / SR)).sin() > 0.6) - 0.2)
        .collect();
    let a = bp(&pulse, 350.0, 1400.0, SR);
    let b = bp(&pulse, 1800.0, 2600.0, SR);
    (0..n)
        .map(|i| (a[i] + b[i] * 0.3) * (PI * t[i] / secs).sin().powf(0.6))
        .collect()
}

fn tone(m: i32, secs: f64, harmonics: &[(f64, f64)], attack: f64, release: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let e = env(n, MR, attack, release, 3.0);
    (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            let mut s = 0.0;
            for (k, a) in harmonics {
                s += (2.0 * PI * note(m) * k * t).sin() * a;
            }
            s * e[i]
        })
        .collect()
}

fn main() {
    let dir = out_dir("lily-pond");
    let mut rng = Rng::new(41);

    // A hop: a springy little boing, upwards.
    let n = (0.28 * SR) as usize;
    let g1 = mul(
        &glide(0.28, 260.0, 720.0, SR, 0.6),
        &env(n, SR, 0.005, 0.12, 3.0),
    );
    let g2 = mul(
        &glide(0.28, 520.0, 1440.0, SR, 0.6),
        &env(n, SR, 0.005, 0.08, 3.0),
    );
    let b: Vec<f64> = (0..n).map(|i| g1[i] + g2[i] * 0.25).collect();
    save(&dir, "hop.wav", &lp(&b, 4000.0, SR), SR, 0.5);

    // A big leap: a rising "wheee" with vibrato and a soft whoosh.
    let n = (0.75 * SR) as usize;
    let t = arange_t(n, SR);
    let f: Vec<f64> = t
        .iter()
        .map(|t| 320.0 + 700.0 * (t / 0.75).powf(0.7) + 18.0 * (2.0 * PI * 7.0 * t).sin())
        .collect();
    let ph = phase_sin(&f, SR);
    let air = bp(&rng.standard_normal_n(n), 900.0, 3500.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let whee = ph[i] * (PI * 1f64.min(t[i] / 0.75)).sin().powf(0.8);
            let s = (PI * t[i] / 0.75).sin();
            whee * 0.8 + air[i] * (s * s) * 0.25
        })
        .collect();
    save(&dir, "leap.wav", &lp(&x, 5000.0, SR), SR, 0.55);

    // Landing on a pad: a soft wet plip.
    let n = (0.25 * SR) as usize;
    let plip = mul(
        &glide(0.25, 620.0, 200.0, SR, 0.35),
        &env(n, SR, 0.002, 0.06, 3.5),
    );
    let drip = mul(
        &bp(&rng.standard_normal_n(n), 1500.0, 4000.0, SR),
        &env(n, SR, 0.001, 0.02, 5.0),
    );
    let x: Vec<f64> = (0..n).map(|i| plip[i] + drip[i] * 0.15).collect();
    save(&dir, "land.wav", &lp(&x, 3500.0, SR), SR, 0.45);

    // A splash: a burst of water, a plop, then bubbles rising.
    let n = SR as usize;
    let t = arange_t(n, SR);
    let water = bp(&rng.standard_normal_n(n), 700.0, 5500.0, SR);
    let plop = glide(1.0, 380.0, 120.0, SR, 0.3);
    let mut bubbles = vec![0.0; n];
    for _ in 0..10 {
        let at = (rng.uniform(0.12, 0.7) * SR) as usize;
        let m = (0.05 * SR) as usize;
        let f0 = rng.uniform(500.0, 1100.0);
        let g = mul(
            &glide(0.05, f0, f0 * 1.8, SR, 1.0),
            &env(m, SR, 0.002, 0.02, 4.0),
        );
        let gain = rng.uniform(0.2, 0.45);
        add_at(&mut bubbles, at, &g, gain);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let w = water[i] * (-t[i] * 6.0).exp() * 1f64.min(t[i] / 0.008);
            let p = plop[i] * (-t[i] * 14.0).exp() * 0.9;
            w * 0.7 + p + bubbles[i]
        })
        .collect();
    save(&dir, "splash.wav", &lp(&x, 6000.0, SR), SR, 0.6);

    // A bloom: two harp notes (G5, D6) and a shimmer above.
    let n = (1.3 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, m) in [79, 86].iter().enumerate() {
        add_pluck(&mut s, (i as f64 * 0.09 * SR) as usize, *m, 1.0, 0.8);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let mut sh = 0.0;
            for m in [98, 103] {
                sh += (2.0 * PI * note(m) * t).sin();
            }
            s[i] + sh * (-t * 3.0).exp() * 1f64.min(t / 0.1) * 0.12
        })
        .collect();
    save(&dir, "bloom.wav", &lp(&x, 7000.0, SR), SR, 0.5);

    // Together: a warm G major swell, with bells.
    let n = (2.0 * SR) as usize;
    let mut bells = vec![0.0; n];
    for (i, m) in [86, 91, 95, 98].iter().enumerate() {
        add_pluck(
            &mut bells,
            ((0.15 + i as f64 * 0.12) * SR) as usize,
            *m,
            0.6,
            0.35,
        );
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let swell = 1f64.min(t / 0.3) * (-0f64.max(t - 0.6) * 1.8).exp();
            let mut chord = 0.0;
            for m in [67, 71, 74, 79] {
                chord += (2.0 * PI * note(m) * t).sin() + 0.25 * (4.0 * PI * note(m) * t).sin();
            }
            chord * swell * 0.5 + bells[i]
        })
        .collect();
    save(&dir, "together.wav", &lp(&x, 7000.0, SR), SR, 0.55);

    // A firefly: a tiny twinkle.
    let n = (0.3 * SR) as usize;
    let tw: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            ((2.0 * PI * 2637.0 * t).sin() * (-t * 18.0).exp()
                + (2.0 * PI * 3520.0 * t).sin()
                    * (-0f64.max(t - 0.06) * 18.0).exp()
                    * step(t > 0.06))
                * 1f64.min(t / 0.003)
        })
        .collect();
    save(&dir, "firefly.wav", &tw, SR, 0.35);

    let mut croak = ribbit_part(0.1, 95.0, 105.0);
    croak.extend(vec![0.0; (0.05 * SR) as usize]);
    croak.extend(ribbit_part(0.14, 105.0, 130.0));
    save(&dir, "croak.wav", &lp(&croak, 3000.0, SR), SR, 0.55);

    // Home: a happy marimba run up, then a chord.
    let n = (1.9 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, m) in [67, 71, 74, 79, 83].iter().enumerate() {
        add_pluck(&mut s, (i as f64 * 0.1 * SR) as usize, *m, 1.3, 0.7);
    }
    let at = (0.55 * SR) as usize;
    for m in [67, 74, 79, 83] {
        add_pluck(&mut s, at, m, 0.8, 0.45);
    }
    save(&dir, "home.wav", &lp(&s, 7000.0, SR), SR, 0.55);

    // The guide: two soft chime notes, rising.
    let n = (0.9 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, m) in [79, 86].iter().enumerate() {
        add_pluck(&mut s, (i as f64 * 0.14 * SR) as usize, *m, 0.4, 1.0);
    }
    save(&dir, "guide.wav", &lp(&s, 5000.0, SR), SR, 0.4);

    // --- Ambience (22.05 kHz, seamless loops) ------------------------------
    let secs_total = 14.0;
    let n = ((secs_total + 0.6) * AR) as usize;
    let t = arange_t(n, AR);

    // Day: lapping water, a soft breeze, birdsong now and then.
    let lap = lp(&rng.standard_normal_n(n), 500.0, AR);
    let breeze = bp(&rng.standard_normal_n(n), 300.0, 1500.0, AR);
    let mut birds = vec![0.0; n];
    for _ in 0..9 {
        let at = (rng.uniform(0.5, secs_total - 1.0) * AR) as usize;
        let f0 = rng.uniform(2200.0, 3600.0);
        let count = rng.integers(2, 5);
        for k in 0..count {
            let m = (rng.uniform(0.06, 0.12) * AR) as usize;
            let s = at + (k as f64 * 0.13 * AR) as usize;
            if s + m < n {
                let f1 = f0 * rng.uniform(1.15, 1.4);
                let g = glide((m + 1) as f64 / AR, f0, f1, AR, 1.0);
                let e = env(m, AR, 0.01, m as f64 / AR * 0.5, 3.0);
                for j in 0..m {
                    birds[s + j] += g[j] * e[j] * 0.18;
                }
            }
        }
    }
    let pond: Vec<f64> = (0..n)
        .map(|i| {
            let tt = t[i];
            let l = lap[i]
                * (0.6 + 0.4 * (2.0 * PI * 0.23 * tt).sin() * (2.0 * PI * 0.11 * tt + 1.0).sin());
            let b = breeze[i] * (0.3 + 0.25 * (2.0 * PI * 0.07 * tt).sin()) * 0.4;
            l * 0.5 + b + birds[i]
        })
        .collect();
    save(
        &dir,
        "pond.wav",
        &fade_loop(&lp(&pond, 6000.0, AR), AR, 0.6),
        AR,
        0.5,
    );

    // Night: crickets in pulsed trains, far-off frogs, quiet water.
    let mut crick = vec![0.0; n];
    for (f0, rate, depth) in [(4300.0, 2.2, 0.5), (4700.0, 1.7, 0.4)] {
        let off = rng.uniform(0.0, 6.0);
        for (i, c) in crick.iter_mut().enumerate() {
            let tt = t[i];
            let carrier = (2.0 * PI * f0 * tt).sin();
            let trill = step((2.0 * PI * 28.0 * tt).sin() > 0.2);
            let chirp = step((2.0 * PI * rate * tt + off).sin() > 0.3);
            *c += carrier * trill * chirp * depth;
        }
    }
    let crick = sc(&lp(&crick, 6000.0, AR), 0.12);
    let mut frogs = vec![0.0; n];
    for _ in 0..7 {
        let at = (rng.uniform(0.5, secs_total - 1.0) * AR) as usize;
        for k in 0..2 {
            let m = (0.12 * AR) as usize;
            let s = at + (k as f64 * 0.2 * AR) as usize;
            let tt = arange_t(m, AR);
            let f = rng.uniform(70.0, 110.0);
            let buzz: Vec<f64> = tt
                .iter()
                .map(|t| step((2.0 * PI * f * t).sin() > 0.5))
                .collect();
            let bz = bp(&buzz, 250.0, 900.0, AR);
            let len = m as f64 / AR;
            for j in 0..m {
                frogs[s + j] += bz[j] * (PI * tt[j] / len).sin() * 0.25;
            }
        }
    }
    let still = lp(&rng.standard_normal_n(n), 350.0, AR);
    let night: Vec<f64> = (0..n)
        .map(|i| {
            crick[i] + frogs[i] + still[i] * (0.5 + 0.3 * (2.0 * PI * 0.17 * t[i]).sin()) * 0.35
        })
        .collect();
    save(&dir, "night.wav", &fade_loop(&night, AR, 0.6), AR, 0.45);

    // --- Music (22.05 kHz) -------------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Loop::new(total);
    let at_of = |b: f64| (b * BEAT * MR) as usize;
    // G - Em - C - D, two bars each.
    let chords = [(55, 59, 62), (52, 55, 59), (48, 52, 55), (50, 54, 57)];
    // The kalimba tune: a lazy, hopping line over the chords (beats, notes).
    let tune: [&[(f64, i32)]; 8] = [
        &[(0.0, 74), (1.0, 71), (1.5, 74), (2.0, 79), (3.0, 76)],
        &[(0.0, 74), (2.0, 71), (3.0, 69)],
        &[(0.0, 71), (1.0, 67), (1.5, 71), (2.0, 74), (3.0, 71)],
        &[(0.0, 69), (2.0, 67), (3.0, 64)],
        &[(0.0, 72), (1.0, 76), (1.5, 72), (2.0, 79), (3.0, 76)],
        &[(0.0, 74), (1.0, 72), (2.0, 71), (3.0, 72)],
        &[(0.0, 74), (1.0, 78), (1.5, 74), (2.0, 81), (3.0, 78)],
        &[(0.0, 79), (2.0, 74), (3.0, 71)],
    ];
    for bar in 0..BARS {
        let (root, third, fifth) = chords[(bar / 2) % 4];
        let bar4 = (bar * 4) as f64;
        for &(at, m) in tune[bar] {
            mix.place(
                &lp(&pluck(m, 0.9, MR, 0.9), 5000.0, MR),
                at_of(bar4 + at),
                0.22,
            );
        }
        for beat in 0..4 {
            let at = (bar * 4 + beat) as f64;
            // Plucked bass on 1 and 3, a soft fifth on the "and" of 2.
            if beat % 2 == 0 {
                let x = tone(
                    root - 12,
                    BEAT * 0.9,
                    &[(1.0, 1.0), (2.0, 0.3)],
                    0.004,
                    BEAT * 0.35,
                );
                mix.place(&lp(&x, 700.0, MR), at_of(at), 0.4);
            }
            if beat == 1 {
                let x = tone(
                    fifth - 12,
                    BEAT * 0.5,
                    &[(1.0, 1.0), (2.0, 0.2)],
                    0.004,
                    BEAT * 0.25,
                );
                mix.place(&lp(&x, 700.0, MR), at_of(at + 0.5), 0.25);
            }
            // A soft shaker on the off-beats.
            let n = (0.07 * MR) as usize;
            let sh = mul(
                &hp(&rng.standard_normal_n(n), 5000.0, MR),
                &env(n, MR, 0.004, 0.03, 4.0),
            );
            mix.place(&sh, at_of(at + 0.5), 0.05);
        }
        // A warm pad on each chord change.
        if bar % 2 == 0 {
            let mut pad = vec![0.0; (BEAT * 8.0 * MR) as usize];
            for m in [root, third, fifth] {
                let x = tone(
                    m + 12,
                    BEAT * 8.0,
                    &[(1.0, 1.0), (2.0, 0.15)],
                    0.8,
                    BEAT * 6.0,
                );
                for (p, v) in pad.iter_mut().zip(&x) {
                    *p += v;
                }
            }
            mix.place(&lp(&pad, 1500.0, MR), at_of(bar4), 0.1);
        }
    }
    save(&dir, "music.wav", &mix.buf, MR, 0.55);
}
