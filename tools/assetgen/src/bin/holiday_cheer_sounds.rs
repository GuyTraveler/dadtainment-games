//! Synthesizes Holiday Cheer's music and sounds into
//! game-modules/holiday-cheer/assets/. Like the other games' generators,
//! everything is made from code (no samples, no licensed tunes: the
//! melodies are our own), so it is ours to ship.
//!
//! Music (Ogg Vorbis, 22.05 kHz mono, seamless loops):
//! - music.ogg: the cosy theme (title, tree trimming, snowmen). A G major
//!   waltz at 100 bpm, 32 bars: a celesta melody over an oom-pah-pah plucked
//!   bass, a soft string pad, sleigh bells on the beat and a glockenspiel
//!   that joins the second time round.
//! - music_fast.ogg: the playful theme (snowball fight, sledding). C major,
//!   4/4 at 138 bpm, 32 bars: a bouncy toy-brass tune, walking bass, sleigh
//!   bells on the eighths, a woodblock on two and four.
//!
//! Sounds (16-bit mono WAV, 22.05 kHz):
//! - throw.wav: a snowball leaving the hand (a short airy swish).
//! - poof.wav / poof_soft.wav: a snowball bursting into soft snow (filtered
//!   noise with a crunchy start), and a quieter one landing in the snow.
//! - giggle.wav: a happy "hee-hee" chirp (two quick rising pitched blips;
//!   playful, never a voice of pain).
//! - whoosh.wav: a snowball sailing over a ducked head.
//! - scoop.wav: hands scooping snow (two soft crunches and a pat).
//! - pop.wav: a soft pop (a snowball appears, a step done).
//! - plop.wav: a snowball hopping onto the snowman (a low wooden "plop").
//! - crunch.wav: rolling snow (one soft packed-snow crunch).
//! - star.wav: a star collected (a bright two-note celesta).
//! - present.wav: a present collected (a rising three-note sparkle).
//! - whee.wav: airtime off a ramp (a slide-whistle rise).
//! - chime.wav: home at the village (a warm bell chord).
//! - pick.wav: a decoration picked up (a light tick and shimmer).
//! - ting.wav: a decoration hung (a glass-bauble ting).
//! - lights.wav: fairy lights hung (a little glittering run).
//! - glow.wav: a stage of the tree lights up (a swelling chord with bells).
//! - shimmer.wav: the star appears (a soft cascade of high bells).
//! - rise.wav: the star rising to the top (a rising harp-like sweep).
//! - finale.wav: the tree lit / the snowmen alive (a bright fanfare-like
//!   bell chord with sleigh bells).
//!
//! usage: cargo run --release --bin holiday_cheer_sounds [-- --out DIR] [--preview <wav>]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;

/// Normalises, then writes a WAV, or an Ogg for a `.ogg` name; returns the
/// normalised signal.
fn save(dir: &Path, name: &str, x: &[f64], gain: f64) -> Vec<f64> {
    let data = normalize(x, gain);
    if name.ends_with(".ogg") {
        save_ogg(dir, name, &data, SR as u32);
    } else {
        save_wav(dir, name, &data, SR as u32);
    }
    data
}

fn t_of(secs: f64) -> Vec<f64> {
    t(secs, SR)
}

fn env(n: usize, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, SR, attack, release, curve)
}

fn lp(x: &[f64], cutoff: f64) -> Vec<f64> {
    lowpass(x, cutoff.min(SR * 0.45), SR, 2)
}

fn hp(x: &[f64], cutoff: f64) -> Vec<f64> {
    highpass(x, cutoff, SR, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    bandpass(x, lo, hi.min(SR * 0.45), SR, 2)
}

fn hzi(midi: i32) -> f64 {
    hz(midi as f64)
}

// ---- instruments -------------------------------------------------------

fn celesta(f: f64, dur: f64) -> Vec<f64> {
    let t = t_of(dur + 1.2);
    let e = env(t.len(), 0.004, 0.55 + dur * 0.4, 3.0);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            let x = (2.0 * PI * f * t).sin()
                + 0.35 * (2.0 * PI * 2.0 * f * t).sin() * (-t * 6.0).exp()
                + 0.18 * (2.0 * PI * 4.07 * f * t).sin() * (-t * 9.0).exp();
            x * e
        })
        .collect()
}

fn glock(f: f64, _dur: f64) -> Vec<f64> {
    let t = t_of(1.4);
    let e = env(t.len(), 0.002, 0.7, 3.5);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            let x = (2.0 * PI * f * t).sin()
                + 0.4 * (2.0 * PI * 2.76 * f * t).sin() * (-t * 5.0).exp()
                + 0.2 * (2.0 * PI * 5.4 * f * t).sin() * (-t * 12.0).exp();
            x * e
        })
        .collect()
}

/// Karplus-Strong: a warm plucked string.
fn pluck(rng: &mut Rng, f: f64, dur: f64, bright: f64) -> Vec<f64> {
    let n = ((dur + 0.6) * SR) as usize;
    let period = 2.max((SR / f) as usize);
    let buf = rng.uniform_n(-1.0, 1.0, period);
    let mut buf = lp(&buf, 400.0 + bright * 3000.0);
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let v = buf[i % period];
        *o = v;
        buf[i % period] = 0.497 * (v + buf[(i + 1) % period]);
    }
    mul(&out, &env(n, 0.002, dur + 0.3, 2.5))
}

fn pad(rng: &mut Rng, freqs: &[f64], dur: f64) -> Vec<f64> {
    let t = t_of(dur + 0.6);
    let mut x = vec![0.0; t.len()];
    for &f in freqs {
        for d in [-0.004, 0.0, 0.005] {
            let ph = rng.uniform(0.0, 2.0 * PI);
            for (xv, tv) in x.iter_mut().zip(&t) {
                *xv += 2.0 * ((f * (1.0 + d) * tv + ph / (2.0 * PI)) % 1.0) - 1.0;
            }
        }
    }
    let x = lp(&x, 1400.0);
    let k = (freqs.len() * 3) as f64;
    x.iter()
        .zip(&t)
        .map(|(x, t)| {
            let e = 1f64.min(t / 0.35) * 1f64.min(0f64.max((dur + 0.6 - t) / 0.6));
            x * e / k
        })
        .collect()
}

/// A soft toy brass: a few harmonics with a little vibrato and a bloom.
fn brass(f: f64, dur: f64) -> Vec<f64> {
    let t = t_of(dur + 0.15);
    let vib: Vec<f64> = t
        .iter()
        .map(|t| 1.0 + 0.004 * (2.0 * PI * 5.5 * t).sin() * 1f64.min(t / 0.2))
        .collect();
    let x: Vec<f64> = cumsum(&vib)
        .iter()
        .zip(&t)
        .map(|(c, t)| {
            let ph = 2.0 * PI * f * c / SR;
            let x = ph.sin()
                + 0.5 * (2.0 * ph).sin()
                + 0.28 * (3.0 * ph).sin()
                + 0.12 * (4.0 * ph).sin();
            let e = 1f64.min(t / 0.025)
                * (-t * 1.2).exp()
                * 1f64.min(0f64.max((dur + 0.15 - t) / 0.08));
            x * e
        })
        .collect();
    lp(&x, 3200.0)
}

/// Sleigh bells: a cluster of high jingles with a shake.
fn bells(rng: &mut Rng, dur: f64, accent: f64) -> Vec<f64> {
    let t = t_of(dur + 0.1);
    let mut x = vec![0.0; t.len()];
    for _ in 0..7 {
        let f = rng.uniform(4200.0, 8200.0);
        let ph = rng.uniform(0.0, 6.0);
        let d = rng.uniform(18.0, 35.0);
        for (xv, tv) in x.iter_mut().zip(&t) {
            *xv += (2.0 * PI * f * tv + ph).sin() * (-tv * d).exp();
        }
    }
    let noise = hp(&rng.normal_n(0.0, 1.0, t.len()), 6000.0);
    (0..t.len())
        .map(|i| {
            let tv = t[i];
            let shake = 0.6 + 0.4 * (2.0 * PI * 38.0 * tv).sin();
            let nz = noise[i] * (-tv * 40.0).exp() * 0.6;
            (x[i] * shake + nz) * accent * 0.25
        })
        .collect()
}

fn woodblock() -> Vec<f64> {
    t_of(0.12)
        .iter()
        .map(|t| {
            ((2.0 * PI * 880.0 * t).sin() + 0.5 * (2.0 * PI * 1320.0 * t).sin())
                * (-t * 55.0).exp()
                * 0.5
        })
        .collect()
}

fn place(buf: &mut [f64], at: f64, x: &[f64], gain: f64) {
    let i = (at * SR) as usize;
    if i >= buf.len() {
        return;
    }
    add_at(buf, i, x, gain);
}

/// Wraps the tail past the loop's end onto its start: seamless.
fn loop_fold(buf: &[f64], length: f64) -> Vec<f64> {
    let n = (length * SR) as usize;
    let mut out = buf[..n].to_vec();
    let tail = &buf[n..];
    for (o, v) in out.iter_mut().zip(tail) {
        *o += v;
    }
    out
}

// ---- the cosy waltz ------------------------------------------------------

const G: i32 = 55;
const A: i32 = 57;
const C: i32 = 60;
const D: i32 = 62;
const E: i32 = 64;

fn chord(root: i32, kind: &str) -> Vec<i32> {
    let third = if kind == "m" || kind == "m7" { 3 } else { 4 };
    let mut notes = vec![root, root + third, root + 7];
    if kind == "7" || kind == "m7" {
        notes.push(root + 10);
    }
    notes
}

fn freqs(notes: &[i32]) -> Vec<f64> {
    notes.iter().map(|n| hzi(*n)).collect()
}

fn waltz(rng: &mut Rng) -> Vec<f64> {
    let bpm = 100.0;
    let beat = 60.0 / bpm;
    let bar = beat * 3.0;
    let prog = [
        (G, ""),
        (E - 12 + 12, "m"),
        (C, ""),
        (D, ""),
        (G, ""),
        (E, "m"),
        (A, "m"),
        (D, "7"),
        (G, ""),
        (G, "7"),
        (C, ""),
        (C, "m"),
        (G, ""),
        (E, "m"),
        (A, "m"),
        (G, ""),
    ];
    let melody: [&[(i32, f64)]; 16] = [
        &[(74, 1.0), (71, 1.0), (67, 1.0)],
        &[(76, 2.0), (74, 1.0)],
        &[(72, 1.0), (76, 1.0), (79, 1.0)],
        &[(78, 2.0), (76, 1.0)],
        &[(74, 1.0), (71, 1.0), (74, 1.0)],
        &[(79, 2.0), (76, 1.0)],
        &[(72, 1.0), (76, 1.0), (81, 1.0)],
        &[(78, 3.0)],
        &[(83, 1.0), (81, 1.0), (79, 1.0)],
        &[(77, 2.0), (74, 1.0)],
        &[(76, 1.0), (79, 1.0), (84, 1.0)],
        &[(75, 2.0), (79, 1.0)],
        &[(79, 1.0), (74, 1.0), (71, 1.0)],
        &[(76, 2.0), (79, 1.0)],
        &[(72, 1.0), (74, 1.0), (78, 1.0)],
        &[(79, 3.0)],
    ];
    let bars = 32;
    let length = bars as f64 * bar;
    let mut buf = vec![0.0; ((length + 3.0) * SR) as usize];
    for b in 0..bars {
        let at = b as f64 * bar;
        let (mut root, mut kind) = prog[b % 16];
        if b % 16 == 14 {
            (root, kind) = (A, "m");
        }
        let notes = chord(root, kind);
        // Pad.
        let p = pad(rng, &freqs(&notes), bar);
        place(&mut buf, at, &p, 0.5);
        // Oom-pah-pah: the root low, then the chord's upper notes.
        let p = pluck(rng, hzi(root - 12), beat * 0.9, 0.3);
        place(&mut buf, at, &p, 0.55);
        for k in [1.0, 2.0] {
            for n in &notes[1..3] {
                let p = pluck(rng, hzi(*n), beat * 0.5, 0.6);
                place(&mut buf, at + k * beat, &p, 0.16);
            }
        }
        // Sleigh bells on the beat (accent on one).
        for k in 0..3 {
            let s = bells(rng, 0.18, if k == 0 { 1.0 } else { 0.6 });
            place(&mut buf, at + k as f64 * beat, &s, 1.0);
        }
        // The melody (an octave sparkle the second time round).
        let mut tm = at;
        for &(n, d) in melody[b % 16] {
            place(&mut buf, tm, &celesta(hzi(n), d * beat), 0.42);
            if b >= 16 {
                place(&mut buf, tm, &glock(hzi(n + 12), d * beat), 0.12);
            }
            tm += d * beat;
        }
    }
    let out = loop_fold(&buf, length);
    let l = lp(&out, 7000.0);
    let h = hp(&out, 7000.0);
    l.iter().zip(&h).map(|(l, h)| l + h * 0.6).collect()
}

// ---- the playful theme ---------------------------------------------------

fn romp(rng: &mut Rng) -> Vec<f64> {
    let bpm = 138.0;
    let beat = 60.0 / bpm;
    let bar = beat * 4.0;
    let c4 = 60;
    let prog = [
        (c4, ""),
        (c4 + 5, ""),
        (c4 + 7, ""),
        (c4, ""),
        (c4 + 9, "m"),
        (c4 + 5, ""),
        (c4 + 7, ""),
        (c4 + 7, "7"),
    ];
    // Eight bars of tune (MIDI, beats), played twice with a variation.
    let tune: [&[(i32, f64)]; 8] = [
        &[(72, 0.5), (74, 0.5), (76, 1.0), (79, 1.0), (76, 1.0)],
        &[(77, 1.5), (76, 0.5), (74, 1.0), (72, 1.0)],
        &[(74, 0.5), (76, 0.5), (79, 1.0), (83, 1.0), (81, 1.0)],
        &[(79, 3.0), (0, 1.0)],
        &[(81, 0.5), (79, 0.5), (76, 1.0), (72, 1.0), (76, 1.0)],
        &[(77, 1.0), (81, 1.0), (79, 1.0), (77, 1.0)],
        &[(76, 1.0), (74, 1.0), (79, 1.0), (77, 1.0)],
        &[(74, 2.0), (71, 1.0), (74, 1.0)],
    ];
    let bars = 32;
    let length = bars as f64 * bar;
    let mut buf = vec![0.0; ((length + 3.0) * SR) as usize];
    for b in 0..bars {
        let at = b as f64 * bar;
        let (root, kind) = prog[b % 8];
        let notes = chord(root, kind);
        let p = pad(rng, &freqs(&notes), bar);
        place(&mut buf, at, &p, 0.28);
        // Walking bass: root, fifth, root, a step to the next.
        let nxt = prog[(b + 1) % 8].0;
        let walk = [
            root - 24,
            root - 17,
            root - 24,
            if nxt > root { nxt - 25 } else { nxt - 23 },
        ];
        for (k, n) in walk.iter().enumerate() {
            let p = pluck(rng, hzi(*n), beat * 0.8, 0.4);
            place(&mut buf, at + k as f64 * beat, &p, 0.5);
        }
        for k in 0..8 {
            let s = bells(rng, 0.12, if k % 2 == 0 { 1.0 } else { 0.5 });
            place(&mut buf, at + k as f64 * beat * 0.5, &s, 0.8);
        }
        for k in [1.0, 3.0] {
            place(&mut buf, at + k * beat, &woodblock(), 0.35);
        }
        let mut tm = at;
        for &(n, d) in tune[b % 8] {
            if n > 0 {
                let up = if (b / 8) % 4 == 3 { 12 } else { 0 };
                place(&mut buf, tm, &brass(hzi(n - 12 + up), d * beat * 0.9), 0.32);
                if b >= 16 {
                    place(&mut buf, tm, &celesta(hzi(n + 12), d * beat * 0.5), 0.1);
                }
            }
            tm += d * beat;
        }
    }
    loop_fold(&buf, length)
}

// ---- sounds --------------------------------------------------------------

fn noise(rng: &mut Rng, secs: f64) -> Vec<f64> {
    rng.normal_n(0.0, 1.0, (secs * SR) as usize)
}

fn swish(rng: &mut Rng, secs: f64, lo: f64, hi: f64, up: bool) -> Vec<f64> {
    let n = noise(rng, secs);
    let t = t_of(secs);
    let len = n.len();
    let mut out = vec![0.0; len];
    // A sweeping band: filter in a few pieces.
    let pieces = 8;
    for p in 0..pieces {
        let (a, b) = (p * len / pieces, (p + 1) * len / pieces);
        let u = (p as f64 + 0.5) / pieces as f64;
        let f = lo + (hi - lo) * if up { u } else { 1.0 - u };
        let fl = bp(&n, f * 0.7, f * 1.3);
        out[a..b].copy_from_slice(&fl[a..b]);
    }
    out.iter()
        .zip(&t)
        .map(|(o, t)| o * (PI * (t / secs)).sin().powf(1.5))
        .collect()
}

fn poof(rng: &mut Rng, soft: bool) -> Vec<f64> {
    let secs = 0.5;
    let t = t_of(secs);
    let n = noise(rng, secs);
    let body = lp(&n, if soft { 1200.0 } else { 1800.0 });
    let crunch = bp(&n, 2500.0, 6000.0);
    let (bd, cg) = if soft { (9.0, 0.3) } else { (7.0, 0.6) };
    (0..t.len())
        .map(|i| {
            let t = t[i];
            body[i] * (-t * bd).exp()
                + crunch[i] * (-t * 40.0).exp() * cg
                + (2.0 * PI * 120.0 * t).sin() * (-t * 25.0).exp() * 0.5
        })
        .collect()
}

fn blip(f0: f64, f1: f64, secs: f64) -> Vec<f64> {
    let t = t_of(secs);
    let f: Vec<f64> = t.iter().map(|t| f0 + (f1 - f0) * t / secs).collect();
    let e = env(t.len(), 0.005, secs * 0.6, 3.0);
    cumsum(&f)
        .iter()
        .zip(&e)
        .map(|(c, e)| {
            let ph = 2.0 * PI * c / SR;
            (ph.sin() + 0.3 * (2.0 * ph).sin()) * e
        })
        .collect()
}

fn zeros(secs: f64) -> Vec<f64> {
    vec![0.0; (secs * SR) as usize]
}

fn sounds(dir: &Path, r: &mut Rng) {
    let s = swish(r, 0.32, 600.0, 2400.0, true);
    save(dir, "throw.wav", &s, 0.7);
    let s = poof(r, false);
    save(dir, "poof.wav", &s, 0.85);
    let s = poof(r, true);
    save(dir, "poof_soft.wav", &s, 0.6);
    let mut g = blip(900.0, 1300.0, 0.09);
    g.extend(zeros(0.04));
    g.extend(blip(1000.0, 1500.0, 0.1));
    g.extend(zeros(0.04));
    g.extend(blip(1150.0, 1700.0, 0.12));
    save(dir, "giggle.wav", &g, 0.6);
    let s = swish(r, 0.55, 2200.0, 500.0, false);
    save(dir, "whoosh.wav", &s, 0.6);
    let mut sc = zeros(0.7);
    for (at, s) in [(0.0, 1.0), (0.18, 0.8)] {
        let nz = lp(&noise(r, 0.2), 2500.0);
        let x: Vec<f64> = nz
            .iter()
            .zip(&t_of(0.2))
            .map(|(v, t)| v * (-t * 18.0).exp() * s)
            .collect();
        place(&mut sc, at, &x, 1.0);
    }
    let p: Vec<f64> = poof(r, true).iter().map(|v| v * 0.5).collect();
    place(&mut sc, 0.42, &p, 1.0);
    save(dir, "scoop.wav", &sc, 0.7);
    let x: Vec<f64> = t_of(0.18)
        .iter()
        .map(|t| (2.0 * PI * (500.0 + 900.0 * (-t * 30.0).exp()) * t).sin() * (-t * 22.0).exp())
        .collect();
    save(dir, "pop.wav", &x, 0.6);
    let t = t_of(0.3);
    let nz = lp(&noise(r, 0.3), 900.0);
    let x: Vec<f64> = t
        .iter()
        .zip(&nz)
        .map(|(t, n)| {
            (2.0 * PI * (180.0 + 260.0 * (-t * 20.0).exp()) * t).sin() * (-t * 14.0).exp()
                + n * (-t * 20.0).exp() * 0.4
        })
        .collect();
    save(dir, "plop.wav", &x, 0.7);
    let t = t_of(0.35);
    let a = lp(&noise(r, 0.35), 2200.0);
    let b = bp(&noise(r, 0.35), 3000.0, 6000.0);
    let x: Vec<f64> = (0..t.len())
        .map(|i| {
            (a[i] + b[i] * 0.4) * (-t[i] * 9.0).exp() * (0.6 + 0.4 * (2.0 * PI * 30.0 * t[i]).sin())
        })
        .collect();
    save(dir, "crunch.wav", &x, 0.5);
    let mut st = zeros(1.4);
    place(&mut st, 0.0, &celesta(hzi(88), 0.15), 0.6);
    place(&mut st, 0.08, &celesta(hzi(95), 0.3), 0.6);
    save(dir, "star.wav", &st, 0.6);
    let mut pr = zeros(1.8);
    for (k, n) in [79, 83, 86, 91].iter().enumerate() {
        place(&mut pr, k as f64 * 0.07, &glock(hzi(*n), 0.3), 0.5);
    }
    let b = bells(r, 0.3, 1.0);
    place(&mut pr, 0.0, &b, 1.0);
    save(dir, "present.wav", &pr, 0.7);
    let t = t_of(0.7);
    let f: Vec<f64> = t.iter().map(|t| 500.0 * 2f64.powf(2.2 * t / 0.7)).collect();
    let ph: Vec<f64> = cumsum(&f).iter().map(|c| 2.0 * PI * c / SR).collect();
    let h = hp(&noise(r, 0.7), 3000.0);
    let x: Vec<f64> = (0..t.len())
        .map(|i| {
            let t = t[i];
            ph[i].sin() * 1f64.min(t / 0.05) * 1f64.min((0.7 - t) / 0.15 + 0.01)
                + 0.15 * h[i] * (PI * t / 0.7).sin()
        })
        .collect();
    save(dir, "whee.wav", &x, 0.55);
    let mut ch = zeros(2.6);
    for n in [67, 71, 74, 79] {
        place(&mut ch, 0.0, &glock(hzi(n), 1.0), 0.35);
        place(&mut ch, 0.0, &celesta(hzi(n), 1.5), 0.25);
    }
    save(dir, "chime.wav", &ch, 0.7);
    let mut pk = zeros(0.9);
    let h: Vec<f64> = hp(&noise(r, 0.03), 3000.0)
        .iter()
        .map(|v| v * 0.5)
        .collect();
    place(&mut pk, 0.0, &h, 1.0);
    place(&mut pk, 0.02, &glock(hzi(96), 0.2), 0.3);
    save(dir, "pick.wav", &pk, 0.5);
    let mut tg = zeros(1.4);
    place(&mut tg, 0.0, &glock(hzi(91), 0.3), 0.7);
    place(&mut tg, 0.0, &glock(hzi(98), 0.3), 0.25);
    save(dir, "ting.wav", &tg, 0.6);
    let mut lt = zeros(1.6);
    for (k, n) in [84, 88, 91, 96, 100, 103].iter().enumerate() {
        place(&mut lt, k as f64 * 0.05, &glock(hzi(*n), 0.2), 0.3);
    }
    save(dir, "lights.wav", &lt, 0.55);
    let mut gl = zeros(3.0);
    let p = pad(r, &freqs(&[55, 62, 67, 71, 74]), 2.2);
    place(&mut gl, 0.0, &p, 1.0);
    for (k, n) in [79, 83, 86, 91, 95].iter().enumerate() {
        place(&mut gl, 0.3 + k as f64 * 0.12, &glock(hzi(*n), 0.4), 0.35);
    }
    save(dir, "glow.wav", &gl, 0.7);
    let mut sh = zeros(2.4);
    for k in 0..12 {
        let n = 96 - k + (k % 3) * 2;
        place(
            &mut sh,
            k as f64 * 0.09,
            &glock(hzi(n), 0.2),
            0.25 * (1.0 - k as f64 / 14.0),
        );
    }
    save(dir, "shimmer.wav", &sh, 0.55);
    let mut rs = zeros(2.8);
    for (k, n) in [55, 59, 62, 67, 71, 74, 79, 83, 86, 91].iter().enumerate() {
        let p = pluck(r, hzi(*n), 0.6, 0.8);
        place(&mut rs, k as f64 * 0.2, &p, 0.4);
    }
    save(dir, "rise.wav", &rs, 0.65);
    let mut fi = zeros(4.0);
    for (k, n) in [67, 71, 74, 79].iter().enumerate() {
        place(
            &mut fi,
            k as f64 * 0.1,
            &brass(hzi(*n), 1.6 - k as f64 * 0.1),
            0.3,
        );
    }
    for n in [79, 83, 86, 91] {
        place(&mut fi, 0.45, &glock(hzi(n), 1.5), 0.3);
    }
    for k in 0..10 {
        let b = bells(r, 0.2, 0.8);
        place(&mut fi, k as f64 * 0.18, &b, 0.9);
    }
    let p = pad(r, &freqs(&[55, 62, 67, 71]), 2.8);
    place(&mut fi, 0.45, &p, 0.8);
    save(dir, "finale.wav", &fi, 0.8);
}

fn main() {
    let dir = out_dir("holiday-cheer");
    let mut rng = Rng::new(1225);
    sounds(&dir, &mut rng);
    let wz = waltz(&mut rng);
    let w = save(&dir, "music.ogg", &wz, 0.62);
    let rp = romp(&mut rng);
    let f = save(&dir, "music_fast.ogg", &rp, 0.62);
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--preview") {
        // A short WAV of both themes (for listening without the game).
        let path = Path::new(&args[i + 1]);
        let mut clip = w[..(20.0 * SR) as usize].to_vec();
        clip.extend(zeros(0.6));
        clip.extend_from_slice(&f[..(15.0 * SR) as usize]);
        write_wav(path, &pcm16(&clip), SR as u32, 1).expect("cannot write the preview");
        println!("preview: {}", path.display());
    }
}
