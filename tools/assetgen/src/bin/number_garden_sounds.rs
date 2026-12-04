//! Synthesizes Number Garden's sounds and music into
//! game-modules/number-garden/assets/ (16-bit mono WAV). Like the other
//! sound generators, everything is made from code (no samples), so it is
//! ours to ship.
//!
//! Soft, warm, toy-like sounds for small children: nothing harsh, and
//! nothing that sounds like a mistake. A try that didn't land gets a gentle
//! "hmm" chime, never a buzzer.
//!
//! - chime.wav: a right answer, a bright two-note bell and sparkle.
//! - whoosh.wav: a swipe choosing a bubble, an airy rising whoosh.
//! - soft.wav: the hint, a gentle, curious two-note "hmm?" on a soft marimba.
//! - tick.wav: counting along, a tiny wooden tock.
//! - sprout.wav: a new plant blooming, a rising harp run with a shimmer.
//! - hello.wav: a player recognised, a friendly little "ding-dong".
//! - garden.wav: the end, "look what grew!", a happy marimba run and chord.
//! - meadow.wav: the garden's ambience: a breeze, birdsong, a bee (loop).
//! - music.wav: a gentle, playful loop (F major, 88 bpm): kalimba melody,
//!   warm pad, plucked bass, a soft shaker.
//!
//! usage: cargo run --release --bin number_garden_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const AR: f64 = 22050.0;
const MR: f64 = 22050.0;
const BPM: f64 = 88.0;
const BEAT: f64 = 60.0 / BPM;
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
    let parts = [
        (1.0, 1.0, 2.5),
        (2.0, 0.35 * bright, 4.0),
        (3.0, 0.12 * bright, 6.0),
        (4.2, 0.08 * bright, 9.0),
    ];
    (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let mut s = 0.0;
            for (k, a, d) in parts {
                s += (2.0 * PI * f * k * t).sin() * a * (-t * d).exp();
            }
            s * 1f64.min(t / 0.004)
        })
        .collect()
}

fn marimba(m: i32, secs: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let f = note(m);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let s = (2.0 * PI * f * t).sin() * (-t * 5.0).exp()
                + 0.25 * (2.0 * PI * f * 4.0 * t).sin() * (-t * 18.0).exp();
            s * 1f64.min(t / 0.003)
        })
        .collect()
}

fn bell(m: i32, secs: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let f = note(m);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let mut s = 0.0;
            for (k, a, d) in [
                (1.0, 1.0, 3.0),
                (2.76, 0.4, 5.0),
                (5.4, 0.2, 8.0),
                (8.9, 0.08, 12.0),
            ] {
                s += (2.0 * PI * f * k * t).sin() * a * (-t * d).exp();
            }
            s * 1f64.min(t / 0.002)
        })
        .collect()
}

fn scale(x: Vec<f64>, g: f64) -> Vec<f64> {
    x.into_iter().map(|v| v * g).collect()
}

fn mix_at(n: usize, parts: &[(f64, Vec<f64>)]) -> Vec<f64> {
    let mut out = vec![0.0; n];
    for (at, sig) in parts {
        let i = (at * SR) as usize;
        if i < n {
            add_at(&mut out, i, sig, 1.0);
        }
    }
    out
}

fn fade_loop(x: &[f64], rate: f64, secs: f64) -> Vec<f64> {
    let k = (secs * rate) as usize;
    let n = x.len();
    let ramp = linspace(0.0, 1.0, k);
    let mut y = x[..n - k].to_vec();
    for i in 0..k {
        y[i] = x[i] * ramp[i] + x[n - k + i] * (1.0 - ramp[i]);
    }
    y
}

fn tone(m: i32, secs: f64, harmonics: &[(f64, f64)], attack: f64, release: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let e = env(n, MR, attack, release, 3.0);
    (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            let mut s = 0.0;
            for &(k, a) in harmonics {
                s += (2.0 * PI * note(m) * k * t).sin() * a;
            }
            s * e[i]
        })
        .collect()
}

fn main() {
    let dir = out_dir("number-garden");
    let mut rng = Rng::new(53);
    let r = &mut rng;

    // A right answer: two bright bell notes (C6, G6) and a sparkle.
    let n = (1.1 * SR) as usize;
    let t = arange_t(n, SR);
    let s = mix_at(
        n,
        &[
            (0.0, scale(bell(84, 1.1), 0.8)),
            (0.08, scale(bell(91, 1.0), 0.7)),
        ],
    );
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let mut sp = 0.0;
            for (m, d) in [(100, 0.12), (103, 0.17), (108, 0.22)] {
                let on = if t > d { 1.0 } else { 0.0 };
                sp += (2.0 * PI * note(m) * t).sin() * (-0f64.max(t - d) * 9.0).exp() * on;
            }
            s[i] + sp * 0.08
        })
        .collect();
    save(&dir, "chime.wav", &lp(&x, 9000.0, SR), SR, 0.55);

    // A swipe: an airy whoosh rising a little.
    let n = (0.32 * SR) as usize;
    let t = arange_t(n, SR);
    let air = bp(&r.standard_normal_n(n), 700.0, 4200.0, SR);
    let g = glide(0.32, 420.0, 760.0, SR, 0.8);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let w = (PI * t[i] / 0.32).sin();
            let a = air[i] * w.powf(1.5);
            let tone = g[i] * (w * w) * 0.25;
            a * 0.8 + tone
        })
        .collect();
    save(&dir, "whoosh.wav", &lp(&x, 6000.0, SR), SR, 0.45);

    // The hint: a curious, gentle "hmm?" (A4 then C5 on a soft marimba).
    let n = (0.9 * SR) as usize;
    let s = mix_at(
        n,
        &[
            (0.0, marimba(69, 0.9)),
            (0.16, scale(marimba(72, 0.7), 0.8)),
        ],
    );
    save(&dir, "soft.wav", &lp(&s, 3500.0, SR), SR, 0.42);

    // Counting along: a tiny wooden tock.
    let n = (0.12 * SR) as usize;
    let tock: Vec<f64> = arange_t(n, SR)
        .iter()
        .map(|t| {
            (2.0 * PI * 1250.0 * t).sin() * (-t * 60.0).exp()
                + (2.0 * PI * 2600.0 * t).sin() * (-t * 90.0).exp() * 0.3
        })
        .collect();
    save(&dir, "tick.wav", &tock, SR, 0.35);

    // A new plant blooming: a rising harp run (F major) and a shimmer.
    let n = (1.6 * SR) as usize;
    let t = arange_t(n, SR);
    let parts: Vec<(f64, Vec<f64>)> = [65, 69, 72, 77, 81, 84]
        .iter()
        .enumerate()
        .map(|(i, m)| (i as f64 * 0.07, scale(pluck(*m, 1.4, SR, 1.0), 0.7)))
        .collect();
    let run = mix_at(n, &parts);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let mut sh = 0.0;
            for m in [96, 101] {
                sh += (2.0 * PI * note(m) * t).sin();
            }
            run[i] + sh * (-t * 2.5).exp() * 1f64.min(t / 0.3) * 0.08
        })
        .collect();
    save(&dir, "sprout.wav", &lp(&x, 8000.0, SR), SR, 0.5);

    // Recognised: a friendly ding-dong (E5, C5).
    let n = (1.0 * SR) as usize;
    let s = mix_at(
        n,
        &[(0.0, bell(76, 1.0)), (0.22, scale(bell(72, 0.8), 0.9))],
    );
    save(&dir, "hello.wav", &lp(&s, 6000.0, SR), SR, 0.45);

    // The end: a happy marimba run up, then a warm chord.
    let n = (2.2 * SR) as usize;
    let mut parts: Vec<(f64, Vec<f64>)> = [65, 69, 72, 77, 81]
        .iter()
        .enumerate()
        .map(|(i, m)| (i as f64 * 0.09, scale(marimba(*m, 1.0), 0.7)))
        .collect();
    for m in [65, 72, 77, 81] {
        parts.push((0.55, scale(pluck(m, 1.6, SR, 0.8), 0.5)));
    }
    let s = mix_at(n, &parts);
    save(&dir, "garden.wav", &lp(&s, 7000.0, SR), SR, 0.55);

    // --- Ambience (22.05 kHz, a seamless loop) ------------------------------
    let secs = 16.0;
    let n = ((secs + 0.6) * AR) as usize;
    let t = arange_t(n, AR);
    let b = bp(&r.standard_normal_n(n), 250.0, 1400.0, AR);
    let breeze: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            b[i] * (0.35 + 0.25 * (2.0 * PI * 0.06 * t).sin() * (2.0 * PI * 0.13 * t + 1.0).sin())
                * 0.5
        })
        .collect();
    let l = bp(&r.standard_normal_n(n), 2500.0, 6000.0, AR);
    let leaves: Vec<f64> = (0..n)
        .map(|i| l[i] * (0.5 + 0.5 * (2.0 * PI * 0.09 * t[i]).sin()).powf(3.0) * 0.05)
        .collect();
    let mut birds = vec![0.0; n];
    for _ in 0..11 {
        let at = (r.uniform(0.5, secs - 1.0) * AR) as usize;
        let f0 = r.uniform(2300.0, 3800.0);
        let calls = r.integers(2, 5);
        for k in 0..calls {
            let m = (r.uniform(0.06, 0.12) * AR) as usize;
            let s0 = at + (k as f64 * 0.14 * AR) as usize;
            if s0 + m < n {
                let f1 = f0 * r.uniform(1.12, 1.4);
                let g = glide((m + 1) as f64 / AR, f0, f1, AR, 1.0);
                let e = env(m, AR, 0.01, m as f64 / AR * 0.5, 3.0);
                for j in 0..m {
                    birds[s0 + j] += g[j] * e[j] * 0.16;
                }
            }
        }
    }
    // A bee drifting past, now and then.
    let mut bee = vec![0.0; n];
    for at in [3.0, 10.5] {
        let m = (2.2 * AR) as usize;
        let i = (at * AR) as usize;
        let tt = arange_t(m, AR);
        let buzz: Vec<f64> = tt
            .iter()
            .map(|t| {
                let v = (2.0 * PI * (220.0 + 8.0 * (2.0 * PI * 3.0 * t).sin()) * t).sin();
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            })
            .collect();
        let f = bp(&buzz, 200.0, 1200.0, AR);
        for j in 0..m {
            let w = (PI * tt[j] / 2.2).sin();
            bee[i + j] += f[j] * (w * w) * 0.06;
        }
    }
    let meadow: Vec<f64> = (0..n)
        .map(|i| breeze[i] + leaves[i] + birds[i] + bee[i])
        .collect();
    save(
        &dir,
        "meadow.wav",
        &fade_loop(&lp(&meadow, 7000.0, AR), AR, 0.6),
        AR,
        0.45,
    );

    // --- Music (22.05 kHz) --------------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut music = Loop::new(total);
    let place = |music: &mut Loop, sig: &[f64], at_beats: f64, gain: f64| {
        music.place(sig, (at_beats * BEAT * MR) as usize, gain);
    };
    // F - Dm - Bb - C, two bars each.
    let chords = [(53, 57, 60), (50, 53, 57), (46, 50, 53), (48, 52, 55)];
    let tune: [&[(f64, i32)]; 8] = [
        &[(0.0, 72), (1.0, 69), (1.5, 72), (2.0, 77), (3.0, 74)],
        &[(0.0, 72), (2.0, 69), (3.0, 67)],
        &[(0.0, 69), (1.0, 65), (1.5, 69), (2.0, 72), (3.0, 69)],
        &[(0.0, 74), (2.0, 72), (3.0, 70)],
        &[(0.0, 70), (1.0, 74), (1.5, 70), (2.0, 77), (3.0, 74)],
        &[(0.0, 72), (1.0, 70), (2.0, 69), (3.0, 70)],
        &[(0.0, 72), (1.0, 76), (1.5, 72), (2.0, 79), (3.0, 76)],
        &[(0.0, 77), (2.0, 72), (3.0, 69)],
    ];
    for bar in 0..BARS {
        let (root, third, fifth) = chords[(bar / 2) % 4];
        for &(at, m) in tune[bar] {
            place(
                &mut music,
                &lp(&pluck(m, 0.9, MR, 0.9), 5000.0, MR),
                (bar * 4) as f64 + at,
                0.2,
            );
        }
        for beat in 0..4 {
            let at = (bar * 4 + beat) as f64;
            if beat % 2 == 0 {
                let s = lp(
                    &tone(
                        root - 12,
                        BEAT * 0.9,
                        &[(1.0, 1.0), (2.0, 0.3)],
                        0.004,
                        BEAT * 0.35,
                    ),
                    700.0,
                    MR,
                );
                place(&mut music, &s, at, 0.38);
            }
            if beat == 1 {
                let s = lp(
                    &tone(
                        fifth - 12,
                        BEAT * 0.5,
                        &[(1.0, 1.0), (2.0, 0.2)],
                        0.004,
                        BEAT * 0.25,
                    ),
                    700.0,
                    MR,
                );
                place(&mut music, &s, at + 0.5, 0.22);
            }
            let n = (0.07 * MR) as usize;
            let s = mul(
                &hp(&r.standard_normal_n(n), 5000.0, MR),
                &env(n, MR, 0.004, 0.03, 4.0),
            );
            place(&mut music, &s, at + 0.5, 0.045);
        }
        if bar % 2 == 0 {
            let mut pad: Vec<f64> = Vec::new();
            for m in [root, third, fifth] {
                let s = tone(
                    m + 12,
                    BEAT * 8.0,
                    &[(1.0, 1.0), (2.0, 0.15)],
                    0.8,
                    BEAT * 6.0,
                );
                if pad.is_empty() {
                    pad = s;
                } else {
                    for (p, v) in pad.iter_mut().zip(&s) {
                        *p += v;
                    }
                }
            }
            place(&mut music, &lp(&pad, 1500.0, MR), (bar * 4) as f64, 0.1);
        }
    }
    save(&dir, "music.wav", &music.buf, MR, 0.5);
}
