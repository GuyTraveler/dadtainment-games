//! Synthesizes Sky Show's sounds and music into game-modules/sky-show/assets/
//! (mono Ogg Vorbis). Like the other sound generators, everything is made
//! from code (no samples, no recordings), so it is ours to ship.
//!
//! Soft and warm for a family at night: no harsh bangs. The booms are low,
//! round thumps; the crackles are quiet; every burst also rings a chime in
//! key (music.rs picks the notes), so a busy sky still sounds like music.
//!
//! - music_calm.ogg: the backing's calm stem: a warm pad and a soft celesta,
//!   90 bpm, 16 bars (42.7 s), one chord a bar, D major (music.rs
//!   PROGRESSION), looping seamlessly.
//! - music_full.ogg: the full stem, the same length, on the same beat: soft
//!   drums, a plucked bass and strings. The game fades it in as the show gets
//!   busy.
//! - chime_<midi>.ogg: a bell-like celesta note for every D major note from
//!   D4 (62) to D6 (86).
//! - boom.ogg, boom_big.ogg: a burst's soft low thump.
//! - launch.ogg: a shell's soft rising whoosh; comet.ogg: comets' sizzle.
//! - crackle.ogg: crackles' popping; willow.ogg: a willow's long soft hiss.
//! - together.ogg: a warm chord for a heart; chain.ogg: a sparkling run for
//!   a chain; swell.ogg: the finale's swell.
//!
//! usage: cargo run --release --bin sky_show_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const BEAT: f64 = 60.0 / 90.0;
const BAR: f64 = 4.0 * BEAT;
const BARS: usize = 16;

// One chord a bar (music.rs PROGRESSION): pitch classes, root first.
const D: [i32; 3] = [2, 6, 9];
const BM: [i32; 3] = [11, 2, 6];
const G: [i32; 3] = [7, 11, 2];
const A: [i32; 3] = [9, 1, 4];
const FSM: [i32; 3] = [6, 9, 1];
const EM: [i32; 3] = [4, 7, 11];
const PROGRESSION: [[i32; 3]; 16] = [D, BM, G, A, D, FSM, G, A, BM, G, D, A, EM, G, A, D];
const SCALE: [i32; 7] = [2, 4, 6, 7, 9, 11, 1];

fn tt(secs: f64) -> Vec<f64> {
    t(secs, SR)
}

fn hzm(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

fn lp(x: &[f64], fc: f64, order: usize) -> Vec<f64> {
    sosfilt(
        &butter_sos(order, Band::Low((fc / (SR / 2.0)).min(0.99))),
        x,
    )
}

fn hp(x: &[f64], fc: f64) -> Vec<f64> {
    sosfilt(&butter_sos(2, Band::High(fc / (SR / 2.0))), x)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    hp(&lp(x, hi, 2), lo)
}

fn sc(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

fn fades(x: &[f64], a: f64, r: f64) -> Vec<f64> {
    let mut x = x.to_vec();
    let (na, nr) = ((a * SR) as usize, (r * SR) as usize);
    let n = x.len();
    for (i, f) in linspace(0.0, 1.0, na).iter().enumerate() {
        x[i] *= f;
    }
    for (i, f) in linspace(1.0, 0.0, nr).iter().enumerate() {
        x[n - nr + i] *= f;
    }
    x
}

fn save(dir: &Path, name: &str, x: &[f64], pk: f64) {
    let m = peak(x);
    let m = if m == 0.0 { 1.0 } else { m };
    let y: Vec<f64> = x.iter().map(|v| ((v / m * pk) as f32) as f64).collect();
    save_ogg(dir, name, &y, SR as u32);
}

fn place(out: &mut [f64], x: &[f64], at: f64) {
    let i = (at * SR) as usize;
    if i >= out.len() {
        return;
    }
    let n = x.len().min(out.len() - i);
    for k in 0..n {
        out[i + k] += x[k];
    }
}

/// A seamless loop: the tail past `length` folds back onto the start.
fn loop_fold(x: &[f64], length: f64) -> Vec<f64> {
    let n = (length * SR) as usize;
    let mut y = x[..n].to_vec();
    for (o, v) in y.iter_mut().zip(&x[n..]) {
        *o += v;
    }
    y
}

// ---- instruments -----------------------------------------------------------

/// A soft bell: a few partials (one a little inharmonic), decaying.
fn celesta(m: i32, secs: f64, bright: f64) -> Vec<f64> {
    let f = hzm(m);
    let k = tt(secs);
    let parts = [
        (1.0, 1.0, 1.6),
        (2.0, 0.42 * bright, 0.9),
        (3.01, 0.12 * bright, 0.5),
        (4.18, 0.1 * bright, 0.3),
    ];
    let x: Vec<f64> = k
        .iter()
        .map(|k| {
            let mut x = 0.0;
            for (ratio, amp, decay) in parts {
                x += amp * (2.0 * PI * f * ratio * k).sin() * (-k / decay).exp();
            }
            x * (1.0 - (-k / 0.004).exp())
        })
        .collect();
    fades(&x, 0.001, 0.08)
}

/// A warm pad voice: detuned soft saws, low-passed, slow in and out.
fn pad_note(m: i32, secs: f64) -> Vec<f64> {
    let k = tt(secs);
    let f = hzm(m);
    let x: Vec<f64> = k
        .iter()
        .map(|k| {
            let mut x = 0.0;
            for det in [-0.08, 0.0, 0.07] {
                let ph = 2.0 * PI * f * (1.0 + det / 100.0) * k;
                for h in 1..7 {
                    let h = h as f64;
                    x += (h * ph + det * 10.0).sin() / h * 0.3;
                }
            }
            x
        })
        .collect();
    let x = lp(&x, 1400.0, 2);
    x.iter()
        .zip(&k)
        .map(|(v, k)| v * clip(1f64.min(k / 0.6) * 1f64.min((secs - k) / 0.9), 0.0, 1.0))
        .collect()
}

/// The chord spread over two octaves from about D3.
fn voicing(chord: &[i32; 3], low: i32) -> Vec<i32> {
    let mut notes = Vec::new();
    let mut m = low;
    while notes.len() < 5 {
        if chord.contains(&(m % 12)) {
            notes.push(m);
        }
        m += 1;
    }
    notes
}

fn pluck_bass(m: i32, secs: f64) -> Vec<f64> {
    let k = tt(secs);
    let f = hzm(m);
    let x: Vec<f64> = k
        .iter()
        .map(|k| {
            ((2.0 * PI * f * k).sin() + 0.35 * (4.0 * PI * f * k).sin() * (-k / 0.15).exp())
                * (-k / 0.6).exp()
        })
        .collect();
    fades(&x, 0.004, 0.05)
}

fn strings(chord: &[i32; 3], secs: f64) -> Vec<f64> {
    let k = tt(secs);
    let mut x = vec![0.0; k.len()];
    for m in voicing(chord, 62).into_iter().take(4) {
        let f = hzm(m);
        for det in [-0.12, 0.1] {
            let fr: Vec<f64> = k
                .iter()
                .map(|k| f * (1.0 + det / 100.0) * (1.0 + 0.003 * (2.0 * PI * 5.2 * k).sin()))
                .collect();
            for (o, c) in x.iter_mut().zip(cumsum(&fr)) {
                let ph = 2.0 * PI * c / SR;
                for h in 1..9 {
                    let h = h as f64;
                    *o += (h * ph).sin() / h * 0.12;
                }
            }
        }
    }
    let x = lp(&x, 2600.0, 2);
    x.iter()
        .zip(&k)
        .map(|(v, k)| v * clip(1f64.min(k / 0.9) * 1f64.min((secs - k) / 0.6), 0.0, 1.0))
        .collect()
}

fn kick() -> Vec<f64> {
    let k = tt(0.5);
    let f: Vec<f64> = k.iter().map(|k| 48.0 + 70.0 * (-k / 0.04).exp()).collect();
    let x: Vec<f64> = phase_sin(&f, SR)
        .iter()
        .zip(&k)
        .map(|(s, k)| s * (-k / 0.16).exp())
        .collect();
    fades(&x, 0.001, 0.05)
}

fn snap(rng: &mut Rng) -> Vec<f64> {
    let k = tt(0.25);
    let n = bp(&rng.standard_normal_n(k.len()), 900.0, 4500.0);
    let x: Vec<f64> = n
        .iter()
        .zip(&k)
        .map(|(v, k)| v * (-k / 0.05).exp() * 0.5)
        .collect();
    fades(&x, 0.001, 0.03)
}

fn shaker(rng: &mut Rng) -> Vec<f64> {
    let k = tt(0.12);
    let n = hp(&rng.standard_normal_n(k.len()), 5000.0);
    let x: Vec<f64> = n
        .iter()
        .zip(&k)
        .map(|(v, k)| v * (-k / 0.025).exp() * 0.18)
        .collect();
    fades(&x, 0.004, 0.02)
}

// ---- the backing -------------------------------------------------------------

fn backing(rng: &mut Rng, full: bool) -> Vec<f64> {
    let total = BARS as f64 * BAR;
    let mut out = vec![0.0; ((total + 4.0) * SR) as usize];
    for (b, chord) in PROGRESSION.iter().enumerate() {
        let at = b as f64 * BAR;
        let tones = voicing(chord, 62);
        if !full {
            // The pad, and the celesta: a gentle arpeggio on the 8ths.
            for m in voicing(chord, 50) {
                place(&mut out, &sc(&pad_note(m, BAR + 0.9), 0.16), at);
            }
            let pattern = [0, 2, 1, 3, 2, 4, 3, 1];
            for (i, p) in pattern.iter().enumerate() {
                let vel = if i % 2 == 0 { 0.32 } else { 0.22 };
                let m = tones[*p] + if i == 5 { 12 } else { 0 };
                place(
                    &mut out,
                    &sc(&celesta(m, 1.8, 0.7), vel),
                    at + i as f64 * BEAT / 2.0,
                );
            }
        } else {
            // Soft drums, a plucked bass on the root and fifth, strings.
            for beat in 0..4 {
                if beat == 0 || beat == 2 {
                    place(&mut out, &sc(&kick(), 0.55), at + beat as f64 * BEAT);
                }
                if beat == 1 || beat == 3 {
                    let s = snap(rng);
                    place(&mut out, &sc(&s, 0.35), at + beat as f64 * BEAT);
                }
            }
            for i in 0..8 {
                let s = shaker(rng);
                place(
                    &mut out,
                    &sc(&s, if i % 2 == 1 { 0.7 } else { 1.0 }),
                    at + i as f64 * BEAT / 2.0,
                );
            }
            let root = 38 + (chord[0] - 38).rem_euclid(12);
            let fifth = root + 7;
            for (i, m) in [root, root, fifth, root, root + 12, root, fifth, root]
                .iter()
                .enumerate()
            {
                place(
                    &mut out,
                    &sc(&pluck_bass(*m, BEAT * 0.9), 0.4),
                    at + i as f64 * BEAT / 2.0,
                );
            }
            place(&mut out, &sc(&strings(chord, BAR + 0.6), 0.22), at);
            // A bell counter-line on the off-beats of every other bar.
            if b % 2 == 1 {
                for (i, p) in [4, 3, 2, 3].iter().enumerate() {
                    place(
                        &mut out,
                        &sc(&celesta(tones[*p] + 12, 1.4, 0.5), 0.12),
                        at + (i * 2 + 1) as f64 * BEAT / 2.0,
                    );
                }
            }
        }
    }
    lp(&loop_fold(&out, total), 9000.0, 2)
}

// ---- effects ---------------------------------------------------------------

fn boom(rng: &mut Rng, secs: f64, f0: f64, f1: f64, rumble: f64) -> Vec<f64> {
    let k = tt(secs);
    let f: Vec<f64> = k
        .iter()
        .map(|k| f1 + (f0 - f1) * (-k / 0.08).exp())
        .collect();
    let body = phase_sin(&f, SR);
    let n = lp(&rng.standard_normal_n(k.len()), 260.0, 4);
    let air = bp(&rng.standard_normal_n(k.len()), 300.0, 1600.0);
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let k = k[i];
            let b = body[i] * (-k / (secs * 0.22)).exp();
            let nn = n[i] * (-k / (secs * 0.35)).exp() * rumble;
            let a = air[i] * (-k / 0.05).exp() * 0.15;
            (b + nn + a) * (1.0 - (-k / 0.006).exp())
        })
        .collect();
    fades(&x, 0.001, 0.2)
}

fn launch(rng: &mut Rng) -> Vec<f64> {
    let k = tt(1.3);
    let n = rng.standard_normal_n(k.len());
    // A band of noise rising from low to high, swelling then gone.
    let lo = bp(&n, 300.0, 900.0);
    let hi = bp(&n, 1200.0, 3200.0);
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let m = clip(k[i] / 1.0, 0.0, 1.0);
            let x = lo[i] * (1.0 - m) + hi[i] * m;
            let env = (PI * clip(k[i] / 1.3, 0.0, 1.0)).sin().powf(1.5);
            x * env * 0.6
        })
        .collect();
    fades(&x, 0.02, 0.1)
}

fn comet(rng: &mut Rng) -> Vec<f64> {
    let k = tt(1.8);
    let n = hp(&rng.standard_normal_n(k.len()), 2500.0);
    let pops: Vec<f64> = rng
        .random_n(k.len())
        .iter()
        .map(|r| if *r < 0.0015 { 1.0 } else { 0.0 })
        .collect();
    let pops = lp(&pops, 6000.0, 2);
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let env = 1f64.min(k[i] / 0.15) * (-k[i] / 0.9).exp();
            (n[i] * 0.25 + pops[i] * 3.0) * env
        })
        .collect();
    fades(&x, 0.01, 0.1)
}

fn crackle(rng: &mut Rng) -> Vec<f64> {
    let k = tt(1.8);
    let mut x = vec![0.0; k.len()];
    let m = (0.012 * SR) as usize;
    for _ in 0..140 {
        let at = rng.random().powf(0.7) * 1.5;
        let c = bp(&rng.standard_normal_n(m), 1500.0, 7000.0);
        let g = rng.uniform(0.3, 1.0);
        let c: Vec<f64> = c
            .iter()
            .enumerate()
            .map(|(j, v)| v * (-(j as f64) / (0.003 * SR)).exp() * g * (-at / 1.0).exp())
            .collect();
        place(&mut x, &c, at);
    }
    fades(&x, 0.002, 0.05)
}

fn willow(rng: &mut Rng) -> Vec<f64> {
    let k = tt(3.4);
    let n = hp(&rng.standard_normal_n(k.len()), 3000.0);
    let mut x: Vec<f64> = (0..k.len())
        .map(|i| n[i] * (1f64.min(k[i] / 0.3) * (-k[i] / 1.4).exp()) * 0.3)
        .collect();
    for _ in 0..40 {
        let at = rng.random() * 2.6;
        let m = rng.choice(&[86, 90, 93, 98]);
        place(&mut x, &sc(&celesta(m, 0.4, 0.2), 0.03), at);
    }
    fades(&x, 0.01, 0.2)
}

fn together() -> Vec<f64> {
    let mut out = vec![0.0; (2.4 * SR) as usize];
    for (i, m) in [62, 66, 69, 74, 76].iter().enumerate() {
        place(&mut out, &sc(&pad_note(*m, 2.2), 0.25), 0.0);
        place(
            &mut out,
            &sc(&celesta(m + 12, 1.8, 1.0), 0.3),
            i as f64 * 0.06,
        );
    }
    out
}

fn chain() -> Vec<f64> {
    let mut out = vec![0.0; (1.8 * SR) as usize];
    for (i, m) in [74, 76, 78, 81, 83, 86].iter().enumerate() {
        place(
            &mut out,
            &sc(&celesta(*m, 1.2, 1.0), 0.5 + 0.08 * i as f64),
            i as f64 * BEAT / 4.0,
        );
    }
    out
}

fn swell() -> Vec<f64> {
    let k = tt(3.5);
    let mut x = vec![0.0; k.len()];
    for m in voicing(&A, 45) {
        for (o, v) in x.iter_mut().zip(pad_note(m, 3.5)) {
            *o += v * 0.3;
        }
    }
    for (o, v) in x.iter_mut().zip(strings(&A, 3.5)) {
        *o += v * 0.5;
    }
    x.iter()
        .zip(&k)
        .map(|(v, k)| {
            let c = clip(k / 2.8, 0.0, 1.0);
            v * ((c * c) * 1f64.min((3.5 - k) / 0.4))
        })
        .collect()
}

fn main() {
    let dir = out_dir("sky-show");
    let mut rng = Rng::new(29);
    let r = &mut rng;
    save(&dir, "music_calm.ogg", &backing(r, false), 0.8);
    save(&dir, "music_full.ogg", &backing(r, true), 0.8);
    for m in 62..87 {
        if SCALE.contains(&(m % 12)) {
            save(&dir, &format!("chime_{m}.ogg"), &celesta(m, 2.4, 1.0), 0.8);
        }
    }
    save(&dir, "boom.ogg", &boom(r, 1.6, 110.0, 46.0, 0.5), 0.8);
    save(&dir, "boom_big.ogg", &boom(r, 2.4, 90.0, 36.0, 0.7), 0.85);
    save(&dir, "launch.ogg", &launch(r), 0.6);
    save(&dir, "comet.ogg", &comet(r), 0.55);
    save(&dir, "crackle.ogg", &crackle(r), 0.6);
    save(&dir, "willow.ogg", &willow(r), 0.5);
    save(&dir, "together.ogg", &together(), 0.75);
    save(&dir, "chain.ogg", &chain(), 0.75);
    save(&dir, "swell.ogg", &swell(), 0.7);
}
