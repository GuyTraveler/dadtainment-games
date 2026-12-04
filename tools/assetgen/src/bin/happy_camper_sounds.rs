//! Synthesizes Happy Camper's music, ambiences and sounds into
//! game-modules/happy-camper/assets/. Like the other games' generators,
//! everything is made from code (no samples, no licensed tunes: the melody
//! is our own), so it is ours to ship.
//!
//! Music and ambiences (Ogg Vorbis, 22.05 kHz mono, seamless loops):
//! - music.ogg: a gentle camp tune, G major in 6/8 at 92 bpm, 16 bars: a
//!   fingerpicked guitar (plucked strings) and a soft fiddle-like melody of
//!   our own, a low bass on the beats.
//! - river.ogg: running water (filtered noise in slow layers).
//! - birds.ogg: the forest: a soft breeze and now and then a bird.
//! - fire.ogg: a campfire's crackle and hiss.
//! - lake.ogg: still water at dawn: soft lapping, now and then a plip.
//!
//! Sounds (16-bit mono WAV, 22.05 kHz; the cues of the game's design):
//! - dip.wav: a paddle's dip-and-pull. bonk.wav: a soft wooden bonk on a rock.
//! - splash.wav / bigsplash.wav: a small splash; the canoe landing below the
//!   falls. whoosh.wav: the rush as the canoe tips over the lip.
//! - tick.wav: a rock steered round (a quiet wooden tick).
//! - sparkle.wav: paddling together, a golden marshmallow (a bell run).
//! - chime.wav: home, a beat done (a warm bell chord).
//! - knock.wav: the log set down on the block. thunk.wav: the axe biting in
//!   (a heavy low thunk). crack.wav: the log splitting. clatter.wav: the
//!   halves on the grass.
//! - scrape.wav: the striker down the ferro rod (a bright scrape and fizz).
//! - whoomph.wav: the tinder catching. place.wav: a kindling stick placed.
//! - crackle.wav: the fire taking.
//! - step.wav, bark.wav, peck.wav, cry.wav, stone.wav, reel.wav: the trail's
//!   footstep, the camp dog, a woodpecker, the eagle, a stepping stone and
//!   the fishing reel.
//!
//! usage: cargo run --release --bin happy_camper_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    let data = normalize(x, gain);
    if name.ends_with(".ogg") {
        save_ogg(dir, name, &data, SR as u32);
    } else {
        save_wav(dir, name, &data, SR as u32);
    }
}

fn t_of(secs: f64) -> Vec<f64> {
    t(secs, SR)
}

fn env(n: usize, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, SR, attack, release, curve)
}

fn lp(x: &[f64], cutoff: f64) -> Vec<f64> {
    let (b, a) = butter(2, Band::Low(cutoff.min(SR * 0.45) / (SR / 2.0)));
    lfilter(&b, &a, x)
}

fn hp(x: &[f64], cutoff: f64) -> Vec<f64> {
    highpass(x, cutoff, SR, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    let (b, a) = butter(
        2,
        Band::Pass(lo / (SR / 2.0), hi.min(SR * 0.45) / (SR / 2.0)),
    );
    lfilter(&b, &a, x)
}

fn noise(rng: &mut Rng, secs: f64) -> Vec<f64> {
    rng.standard_normal_n((secs * SR) as usize)
}

fn sc(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

fn mix_at(dst: &mut [f64], src: &[f64], at: f64) {
    let i = (at * SR) as usize;
    if i >= dst.len() {
        return;
    }
    for (o, v) in dst[i..].iter_mut().zip(src) {
        *o += v;
    }
}

/// Sums sounds of different lengths.
fn plus(xs: &[Vec<f64>]) -> Vec<f64> {
    let mut out = vec![0.0; xs.iter().map(|x| x.len()).max().unwrap_or(0)];
    for x in xs {
        for (o, v) in out.iter_mut().zip(x) {
            *o += v;
        }
    }
    out
}

/// A seamless loop: the tail crossfaded into the head.
fn loop_seam(x: &[f64], fade: f64) -> Vec<f64> {
    let n = (fade * SR) as usize;
    let len = x.len();
    let k = linspace(0.0, 1.0, n);
    let mut out = x[..len - n].to_vec();
    for i in 0..n {
        out[i] = x[i] * k[i] + x[len - n + i] * (1.0 - k[i]);
    }
    out
}

// ---- instruments ----------------------------------------------------------

/// Karplus-Strong: a warm guitar string.
fn pluck(rng: &mut Rng, f: f64, dur: f64, bright: f64) -> Vec<f64> {
    let n = ((dur + 0.8) * SR) as usize;
    let period = 2.max((SR / f) as usize);
    let mut buf = lp(&rng.uniform_n(-1.0, 1.0, period), 600.0 + bright * 3500.0);
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let v = buf[i % period];
        *o = v;
        buf[i % period] = 0.4985 * (v + buf[(i + 1) % period]);
    }
    mul(&out, &env(n, 0.002, dur + 0.5, 2.2))
}

/// A soft bowed melody voice: a sawtooth with a slow vibrato, filtered.
fn fiddle(f: f64, dur: f64) -> Vec<f64> {
    let t = t_of(dur + 0.25);
    let step: Vec<f64> = t
        .iter()
        .map(|t| {
            2.0 * PI * f * (1.0 + 0.006 * (2.0 * PI * 5.2 * t).sin() * clip(t / 0.25, 0.0, 1.0))
                / SR
        })
        .collect();
    let x: Vec<f64> = cumsum(&step)
        .iter()
        .map(|ph| {
            let mut x = 0.0;
            for k in 1..9 {
                let k = k as f64;
                x += (ph * k).sin() / k;
            }
            x
        })
        .collect();
    let x = lp(&x, 2400.0);
    x.iter()
        .zip(&t)
        .map(|(v, t)| {
            let e = 1f64.min(t / 0.08) * (-(0f64.max(t - dur)) * 14.0).exp();
            v * e * (0.85 + 0.15 * (2.0 * PI * 0.7 * t).sin())
        })
        .collect()
}

fn bell(f: f64, secs: f64) -> Vec<f64> {
    let t = t_of(secs);
    let e = env(t.len(), 0.002, secs * 0.5, 3.0);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            ((2.0 * PI * f * t).sin()
                + 0.45 * (2.0 * PI * 2.76 * f * t).sin() * (-t * 5.0).exp()
                + 0.2 * (2.0 * PI * 5.4 * f * t).sin() * (-t * 9.0).exp())
                * e
        })
        .collect()
}

fn thud(rng: &mut Rng, f: f64, secs: f64, click: f64) -> Vec<f64> {
    let t = t_of(secs);
    let n = t.len();
    let sweep: Vec<f64> = t
        .iter()
        .map(|t| f * (1.0 + 0.6 * (-t * 40.0).exp()))
        .collect();
    let x = mul(&phase_sin(&sweep, SR), &env(n, 0.002, secs * 0.4, 5.0));
    let c = mul(&hp(&noise(rng, secs), 1500.0), &env(n, 0.001, 0.015, 6.0));
    (0..n).map(|i| x[i] + c[i] * click).collect()
}

// ---- music ----------------------------------------------------------------

/// Still water at dawn: soft lapping at the dock, now and then a plip.
fn lake(dir: &Path, rng: &mut Rng) {
    let secs = 20.0;
    let t = t_of(secs + 1.0);
    let w = lp(&noise(rng, secs + 1.0), 350.0);
    let mut x: Vec<f64> = w
        .iter()
        .zip(&t)
        .map(|(v, t)| {
            let s = (2.0 * PI * 0.35 * t).sin();
            v * (0.5 + 0.5 * (s * s)) * 0.5
        })
        .collect();
    for i in 0..10 {
        let d = 0.08;
        let tt = t_of(d);
        let f = rng.uniform(500.0, 900.0);
        let fr: Vec<f64> = tt.iter().map(|t| f * (1.0 + 1.5 * t / d)).collect();
        let plip: Vec<f64> = phase_sin(&fr, SR)
            .iter()
            .zip(&tt)
            .map(|(s, t)| s * (-t * 40.0).exp() * 0.25)
            .collect();
        let at = 0.8 + i as f64 * 1.9 + rng.uniform(0.0, 0.8);
        mix_at(&mut x, &plip, at);
    }
    save(dir, "lake.ogg", &loop_seam(&x, 1.0), 0.45);
}

fn music(dir: &Path, rng: &mut Rng) {
    let bpm = 92.0;
    let eighth = 60.0 / bpm / 2.0;
    let bar = eighth * 6.0;
    let bars = 16;
    let total = bars as f64 * bar;
    let mut out = vec![0.0; ((total + 2.0) * SR) as usize];
    // Chords (root midi, minor?): G C G D | Em C D G | C G Am D | G C D G
    let prog = [
        (55, false),
        (60, false),
        (55, false),
        (62, false),
        (52, true),
        (60, false),
        (62, false),
        (55, false),
        (60, false),
        (55, false),
        (57, true),
        (62, false),
        (55, false),
        (60, false),
        (62, false),
        (55, false),
    ];
    for (b, (root, minor)) in prog.iter().enumerate() {
        let third = if *minor { 3 } else { 4 };
        let tones = [root - 12, *root, root + third, root + 7, root + 12];
        // Fingerpicking: bass, then the chord's tones rolling up and down.
        for (i, p) in [0, 2, 3, 4, 3, 2].iter().enumerate() {
            let at = b as f64 * bar + i as f64 * eighth + rng.uniform(0.0, 0.008);
            let vol = if i == 0 { 0.55 } else { 0.32 };
            let pl = pluck(
                rng,
                hz(tones[*p] as f64),
                eighth * 2.5,
                if i > 0 { 0.45 } else { 0.3 },
            );
            mix_at(&mut out, &sc(&pl, vol), at);
        }
    }
    // The melody (our own), in eighths: (midi or rest, length in eighths).
    let mel: [(Option<i32>, f64); 41] = [
        (Some(74), 3.0),
        (Some(71), 1.0),
        (Some(72), 1.0),
        (Some(74), 1.0),
        (Some(76), 3.0),
        (Some(74), 3.0),
        (Some(71), 3.0),
        (Some(69), 2.0),
        (Some(67), 1.0),
        (Some(69), 6.0),
        (Some(67), 3.0),
        (Some(71), 1.0),
        (Some(72), 1.0),
        (Some(74), 1.0),
        (Some(72), 3.0),
        (Some(71), 3.0),
        (Some(69), 3.0),
        (Some(71), 2.0),
        (Some(69), 1.0),
        (Some(67), 6.0),
        (Some(72), 3.0),
        (Some(74), 1.0),
        (Some(76), 1.0),
        (Some(72), 1.0),
        (Some(71), 3.0),
        (Some(74), 3.0),
        (Some(72), 3.0),
        (Some(71), 2.0),
        (Some(69), 1.0),
        (Some(66), 3.0),
        (Some(69), 3.0),
        (Some(71), 3.0),
        (Some(74), 3.0),
        (Some(76), 2.0),
        (Some(74), 1.0),
        (Some(72), 3.0),
        (Some(71), 2.0),
        (Some(69), 1.0),
        (Some(71), 3.0),
        (Some(67), 6.0),
        (None, 3.0),
    ];
    let mut at = 0.0;
    for (m, n) in mel {
        if let Some(m) = m {
            mix_at(
                &mut out,
                &sc(&fiddle(hz(m as f64), n * eighth * 0.95), 0.16),
                at,
            );
        }
        at += n * eighth;
    }
    let out = lp(&out, 5000.0);
    // Fold the tail into the head (seamless loop).
    let cut = (total * SR) as usize;
    let mut song = out[..cut].to_vec();
    for (o, v) in song.iter_mut().zip(&out[cut..]) {
        *o += v;
    }
    save(dir, "music.ogg", &song, 0.7);
}

fn river(dir: &Path, rng: &mut Rng) {
    let secs = 20.0;
    let mut x = vec![0.0; ((secs + 1.0) * SR) as usize];
    for (lo, hi, g) in [
        (120.0, 500.0, 1.0),
        (400.0, 1600.0, 0.6),
        (1500.0, 5000.0, 0.25),
    ] {
        let layer = bp(&noise(rng, secs + 1.0), lo, hi);
        let t = t_of(secs + 1.0);
        let off = rng.uniform(0.0, 6.0);
        for i in 0..x.len() {
            let m = 0.7 + 0.3 * (2.0 * PI * (0.11 + lo * 1e-4) * t[i] + off).sin();
            x[i] += layer[i] * m * g;
        }
    }
    // Little gurgles.
    for _ in 0..40 {
        let f = rng.uniform(300.0, 900.0);
        let d = rng.uniform(0.04, 0.12);
        let t = t_of(d);
        let fr: Vec<f64> = t.iter().map(|t| f * (1.0 + 2.0 * t / d)).collect();
        let g: Vec<f64> = phase_sin(&fr, SR)
            .iter()
            .zip(&t)
            .map(|(s, t)| s * (PI * t / d).sin() * 0.25)
            .collect();
        let at = rng.uniform(0.0, secs);
        mix_at(&mut x, &g, at);
    }
    save(dir, "river.ogg", &loop_seam(&x, 1.0), 0.6);
}

fn birds(dir: &Path, rng: &mut Rng) {
    let secs = 24.0;
    let t = t_of(secs + 1.0);
    let b = lp(&noise(rng, secs + 1.0), 500.0);
    let mut x: Vec<f64> = b
        .iter()
        .zip(&t)
        .map(|(v, t)| v * 0.25 * (0.6 + 0.4 * (2.0 * PI * 0.07 * t).sin()))
        .collect();
    for i in 0..9 {
        let at = 1.0 + i as f64 * 2.5 + rng.uniform(0.0, 1.2);
        let base = rng.uniform(2600.0, 4200.0);
        let count = rng.integers(2, 5);
        for j in 0..count {
            let d = rng.uniform(0.06, 0.14);
            let tt = t_of(d);
            let u = rng.uniform(-0.15, 0.25);
            let f: Vec<f64> = tt.iter().map(|t| base * (1.0 + u * t / d)).collect();
            let chirp: Vec<f64> = phase_sin(&f, SR)
                .iter()
                .zip(&tt)
                .map(|(s, t)| {
                    let w = (PI * t / d).sin();
                    s * (w * w) * 0.22
                })
                .collect();
            mix_at(&mut x, &chirp, at + j as f64 * (d + 0.05));
        }
    }
    save(dir, "birds.ogg", &loop_seam(&x, 1.0), 0.45);
}

fn fire(dir: &Path, rng: &mut Rng) {
    let secs = 16.0;
    let a = lp(&noise(rng, secs + 1.0), 900.0);
    let b = hp(&noise(rng, secs + 1.0), 3000.0);
    let mut x: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a * 0.35 + b * 0.05).collect();
    for _ in 0..260 {
        let d = rng.uniform(0.004, 0.03);
        let p = mul(
            &hp(&noise(rng, d), 800.0),
            &env((d * SR) as usize, 0.0005, d * 0.3, 5.0),
        );
        let g = rng.uniform(0.3, 1.0);
        let at = rng.uniform(0.0, secs);
        mix_at(&mut x, &sc(&p, g), at);
    }
    save(dir, "fire.ogg", &loop_seam(&x, 1.0), 0.55);
}

// ---- sounds ---------------------------------------------------------------

fn sounds(dir: &Path, r: &mut Rng) {
    // The paddle's dip-and-pull.
    let n = mul(
        &bp(&noise(r, 0.45), 400.0, 2600.0),
        &env((0.45 * SR) as usize, 0.01, 0.12, 4.0),
    );
    let t = t_of(0.45);
    let pull = lp(&noise(r, 0.45), 500.0);
    let dip: Vec<f64> = (0..t.len())
        .map(|i| n[i] + pull[i] * (PI * clip((t[i] - 0.08) / 0.35, 0.0, 1.0)).sin() * 0.6)
        .collect();
    save(dir, "dip.wav", &dip, 0.7);
    let a = thud(r, 210.0, 0.35, 0.3);
    let b = sc(&thud(r, 420.0, 0.2, 0.0), 0.5);
    save(dir, "bonk.wav", &plus(&[a, b]), 0.8);
    let s = mul(
        &lp(&noise(r, 0.6), 2500.0),
        &env((0.6 * SR) as usize, 0.005, 0.2, 4.0),
    );
    save(dir, "splash.wav", &s, 0.7);
    let n16 = (1.6 * SR) as usize;
    let a = mul(&lp(&noise(r, 1.6), 2000.0), &env(n16, 0.01, 0.7, 4.0));
    let b = mul(&lp(&noise(r, 1.6), 300.0), &env(n16, 0.02, 0.5, 3.0));
    let big: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a + b).collect();
    save(dir, "bigsplash.wav", &big, 0.85);
    let t = t_of(1.4);
    let w: Vec<f64> = bp(&noise(r, 1.4), 300.0, 3000.0)
        .iter()
        .zip(&t)
        .map(|(v, t)| {
            let s = (PI * t / 1.4).sin();
            v * (s * s)
        })
        .collect();
    save(dir, "whoosh.wav", &w, 0.6);
    let tk = thud(r, 900.0, 0.08, 0.2);
    save(dir, "tick.wav", &tk, 0.4);
    let mut x = vec![0.0; (1.4 * SR) as usize];
    for (i, m) in [84.0, 88.0, 91.0, 96.0].iter().enumerate() {
        mix_at(&mut x, &sc(&bell(hz(*m), 1.0), 0.5), i as f64 * 0.07);
    }
    save(dir, "sparkle.wav", &x, 0.7);
    let mut x = vec![0.0; (2.2 * SR) as usize];
    for m in [67.0, 71.0, 74.0, 79.0] {
        mix_at(&mut x, &sc(&bell(hz(m), 2.0), 0.4), 0.0);
    }
    save(dir, "chime.wav", &x, 0.7);
    let a = thud(r, 120.0, 0.3, 0.6);
    let b = sc(&thud(r, 260.0, 0.15, 0.0), 0.4);
    save(dir, "knock.wav", &plus(&[a, b]), 0.8);
    let th = thud(r, 85.0, 0.45, 0.8);
    let b = mul(
        &bp(&noise(r, 0.45), 200.0, 900.0),
        &env((0.45 * SR) as usize, 0.001, 0.05, 5.0),
    );
    let thunk: Vec<f64> = th.iter().zip(&b).map(|(a, b)| a + b * 0.6).collect();
    save(dir, "thunk.wav", &thunk, 0.9);
    let mut crack = mul(
        &hp(&noise(r, 0.5), 1200.0),
        &env((0.5 * SR) as usize, 0.001, 0.06, 5.0),
    );
    for _ in 0..8 {
        let c = sc(&hp(&noise(r, 0.01), 2000.0), 0.5);
        let at = r.uniform(0.02, 0.25);
        mix_at(&mut crack, &c, at);
    }
    let tc = sc(&thud(r, 150.0, 0.4, 0.0), 0.5);
    save(dir, "crack.wav", &plus(&[crack, tc]), 0.9);
    let mut x = vec![0.0; (0.9 * SR) as usize];
    for at in [0.0, 0.11, 0.19, 0.33, 0.42] {
        let f = r.uniform(180.0, 320.0);
        let th = thud(r, f, 0.18, 0.5);
        let g = r.uniform(0.5, 1.0);
        mix_at(&mut x, &sc(&th, g), at);
    }
    save(dir, "clatter.wav", &x, 0.75);
    let t = t_of(0.32);
    let mut scrape: Vec<f64> = bp(&noise(r, 0.32), 2500.0, 9000.0)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * (PI * t / 0.32).sin().sqrt())
        .collect();
    for _ in 0..14 {
        let c = sc(&hp(&noise(r, 0.006), 4000.0), 0.8);
        let at = r.uniform(0.05, 0.3);
        mix_at(&mut scrape, &c, at);
    }
    save(dir, "scrape.wav", &scrape, 0.65);
    let t = t_of(1.0);
    let wh: Vec<f64> = lp(&noise(r, 1.0), 400.0)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * (1f64.min(t / 0.12) * (-t * 3.0).exp()))
        .collect();
    save(dir, "whoomph.wav", &wh, 0.8);
    let pl = thud(r, 340.0, 0.16, 0.5);
    save(dir, "place.wav", &pl, 0.6);
    let mut x = vec![0.0; (0.9 * SR) as usize];
    for _ in 0..14 {
        let d = r.uniform(0.004, 0.02);
        let c = mul(
            &hp(&noise(r, d), 900.0),
            &env((d * SR) as usize, 0.0005, d * 0.3, 5.0),
        );
        let at = r.uniform(0.0, 0.8);
        mix_at(&mut x, &c, at);
    }
    let low = lp(&noise(r, 0.9), 700.0);
    let cr: Vec<f64> = x.iter().zip(&low).map(|(a, b)| a + b * 0.1).collect();
    save(dir, "crackle.wav", &cr, 0.7);
    // A footstep on the trail (a soft earthy crunch).
    let step = mul(
        &bp(&noise(r, 0.16), 300.0, 2500.0),
        &env((0.16 * SR) as usize, 0.005, 0.05, 5.0),
    );
    let st = sc(&thud(r, 90.0, 0.12, 0.0), 0.5);
    save(dir, "step.wav", &plus(&[step, st]), 0.5);
    // The camp dog's friendly "woof" (two short voiced bursts).
    let mut x = vec![0.0; (0.55 * SR) as usize];
    for (at, f0) in [(0.0, 260.0), (0.24, 300.0)] {
        let d = 0.16;
        let tt = t_of(d);
        let step: Vec<f64> = tt
            .iter()
            .map(|t| 2.0 * PI * (f0 * (1.25 - 0.4 * t / d)) / SR)
            .collect();
        let v: Vec<f64> = cumsum(&step)
            .iter()
            .zip(&tt)
            .map(|(ph, t)| {
                let mut s = 0.0;
                for k in 1..7 {
                    let k = k as f64;
                    s += (ph * k).sin() / k;
                }
                s * (PI * t / d).sin().powf(0.6)
            })
            .collect();
        let nz = noise(r, d);
        let vv: Vec<f64> = v.iter().zip(&nz).map(|(a, b)| a + b * 0.15).collect();
        mix_at(&mut x, &bp(&vv, 200.0, 2500.0), at);
    }
    save(dir, "bark.wav", &x, 0.6);
    // A woodpecker's drum (a fast run of taps).
    let mut x = vec![0.0; (0.8 * SR) as usize];
    for i in 0..14 {
        let th = thud(r, 1100.0 - i as f64 * 20.0, 0.03, 0.4);
        mix_at(&mut x, &sc(&th, 1.0 - i as f64 / 18.0), i as f64 * 0.045);
    }
    save(dir, "peck.wav", &x, 0.55);
    // The eagle's call: a high, falling whistle.
    let d = 0.9;
    let tt = t_of(d);
    let step: Vec<f64> = tt
        .iter()
        .map(|t| 2.0 * PI * (2400.0 - 900.0 * t / d + 120.0 * (2.0 * PI * 14.0 * t).sin()) / SR)
        .collect();
    let cry: Vec<f64> = cumsum(&step)
        .iter()
        .zip(&tt)
        .map(|(ph, t)| ph.sin() * (PI * t / d).sin().sqrt() * (-t * 1.2).exp())
        .collect();
    save(dir, "cry.wav", &cry, 0.45);
    // A splashy step onto a stepping stone.
    let a = thud(r, 200.0, 0.15, 0.4);
    let b = sc(
        &mul(
            &lp(&noise(r, 0.3), 1800.0),
            &env((0.3 * SR) as usize, 0.005, 0.1, 4.0),
        ),
        0.4,
    );
    save(dir, "stone.wav", &plus(&[a, b]), 0.55);
    // The reel's ratchet (a few quick clicks).
    let mut x = vec![0.0; (0.3 * SR) as usize];
    for i in 0..6 {
        let c = mul(
            &hp(&noise(r, 0.006), 2500.0),
            &env((0.006 * SR) as usize, 0.0005, 0.002, 5.0),
        );
        mix_at(&mut x, &c, i as f64 * 0.045);
    }
    save(dir, "reel.wav", &x, 0.5);
}

fn main() {
    let dir = out_dir("happy-camper");
    let mut rng = Rng::new(1129);
    sounds(&dir, &mut rng);
    river(&dir, &mut rng);
    birds(&dir, &mut rng);
    fire(&dir, &mut rng);
    music(&dir, &mut rng);
    lake(&dir, &mut rng);
}
