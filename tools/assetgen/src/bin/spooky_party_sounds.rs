//! Synthesizes Spooky Party's creatures' music into
//! game-modules/zombie-party/assets/ (16-bit mono WAV; the loops Ogg
//! Vorbis), like zombie_party_sounds (the zombies' own sounds): everything
//! made from code, no samples, so it is ours to ship.
//!
//! - music_skeletons.ogg: the Day of the Dead's fiesta, an original tune in
//!   the style of a mariachi son (D major, 6/8 against 3/4 - the
//!   sesquialtera - at a lively pace): a guitarron's bass, a vihuela's
//!   bright strummed chords, violins in thirds, trumpets answering (loop).
//! - dusk_skeletons.ogg: the plaza at dusk before the party (a warm breeze,
//!   crickets, a far-off church bell now and then, a guitar idly picked far
//!   away) (loop).
//! - leader_skeletons.wav: the mariachi leader's flourish: trumpets in
//!   thirds over a strum and the guitarron.
//! - music_ghosts.ogg: a gentle music-box waltz with a string pad and a harp
//!   (A minor to C) (loop).
//! - music_mummies.ogg: a frame drum's pattern, a plucked lute's figure and
//!   a breathy flute over a drone, unhurried (D dorian) (loop).
//! - music_monsters.ogg: the monsters' ball, a swinging spooky-fun foxtrot:
//!   a walking bass, organ stabs, a xylophone tune (E minor) (loop).
//! - dusk_mummies.ogg: the tomb before the party (a low wind, torches
//!   crackling, a far drum) (loop).
//!
//! usage: cargo run --release --bin spooky_party_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;
const MR: f64 = 22050.0;
const EIGHTH: f64 = 0.19;
const BARS: usize = 16;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    let data = normalize(x, gain);
    if name.ends_with(".ogg") {
        save_ogg(dir, name, &data, rate as u32);
    } else {
        save_wav(dir, name, &data, rate as u32);
    }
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

fn note(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

fn sc(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

fn mix_at(dst: &mut [f64], src: &[f64], at: f64) {
    add_at(dst, at as usize, src, 1.0);
}

/// A plucked string (Karplus-Strong): a noise burst in a delay line that
/// rings and darkens.
fn string(rng: &mut Rng, m: f64, secs: f64, rate: f64, bright: f64, decay: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let period = rate / note(m);
    let p = 2.max(period as usize);
    let buf: Vec<f64> = rng
        .uniform_n(-1.0, 1.0, p)
        .iter()
        .map(|v| v * 0.8)
        .collect();
    let mut buf = lp(&buf, 2000.0 + 6000.0 * bright, rate);
    let mut out = vec![0.0; n];
    let k = 0.5 + 0.49 * 1f64.min(bright);
    let damp = (-1.0 / (decay * note(m))).exp();
    for (i, o) in out.iter_mut().enumerate() {
        let j = i % p;
        let nxt = buf[(i + 1) % p];
        *o = buf[j];
        buf[j] = damp * (k * buf[j] + (1.0 - k) * nxt);
    }
    mul(&out, &env(n, rate, 0.002, secs, 1.5))
}

/// A vihuela's quick strum: the chord's strings a few ms apart.
fn strum(rng: &mut Rng, chord: &[f64], secs: f64, rate: f64, down: bool, bright: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let mut s = vec![0.0; n];
    let order: Vec<f64> = if down {
        chord.to_vec()
    } else {
        chord.iter().rev().copied().collect()
    };
    for (i, m) in order.iter().enumerate() {
        let st = string(rng, *m, secs, rate, bright, 0.6);
        mix_at(&mut s, &st, i as f64 * 0.008 * rate);
    }
    s
}

/// A bowed violin: a bright sawtooth with vibrato, a soft bow attack.
fn violin(m: f64, secs: f64, rate: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = arange_t(n, rate)
        .iter()
        .map(|t| note(m) * (1.0 + 0.006 * (2.0 * PI * 5.8 * t).sin() * 1f64.min(t / 0.15)))
        .collect();
    let saw: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| {
            let ph = c / rate;
            2.0 * (ph - ph.floor()) - 1.0
        })
        .collect();
    let a = bp(&saw, 250.0, 5000.0, rate);
    let b = bp(&saw, 2500.0, 3500.0, rate);
    let s: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a + 0.3 * b).collect();
    mul(&s, &env(n, rate, 0.04, secs * 0.8, 1.2))
}

/// A trumpet: bright odd-and-even harmonics, a crisp attack, a little
/// vibrato on long notes.
fn trumpet(m: f64, secs: f64, rate: f64, bright: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = arange_t(n, rate)
        .iter()
        .map(|t| note(m) * (1.0 + 0.004 * (2.0 * PI * 5.5 * t).sin() * 1f64.min(t / 0.25)))
        .collect();
    let s: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| {
            let ph = 2.0 * PI * c / rate;
            let mut s = 0.0;
            for k in 1..10 {
                let k = k as f64;
                s += (ph * k + k).sin() * (1.0 / k) * 1f64.min(bright * 2.0 / k);
            }
            s
        })
        .collect();
    mul(
        &lp(&s, 1800.0 + 3500.0 * bright, rate),
        &env(n, rate, 0.015, secs * 0.7, 1.6),
    )
}

fn fade_loop(x: &[f64], rate: f64, secs: f64) -> Vec<f64> {
    let k = (secs * rate) as usize;
    let len = x.len();
    let ramp = linspace(0.0, 1.0, k);
    let mut out = x[..len - k].to_vec();
    for i in 0..k {
        out[i] = x[i] * ramp[i] + x[len - k + i] * (1.0 - ramp[i]);
    }
    out
}

fn loop_band(bars: f64, beats_per_bar: f64, beat: f64) -> Vec<f64> {
    vec![0.0; (bars * beats_per_bar * beat * MR) as usize]
}

fn put(dst: &mut [f64], sig: &[f64], at_secs: f64, gain: f64) {
    let len = dst.len();
    let mut i = (at_secs * MR) as usize % len;
    let scaled = sc(sig, gain);
    let mut rest: &[f64] = &scaled;
    while !rest.is_empty() {
        let end = len.min(i + rest.len());
        for (o, v) in dst[i..end].iter_mut().zip(rest) {
            *o += v;
        }
        rest = &rest[end - i..];
        i = 0;
    }
}

/// A music-box tine or celesta: a sine with a bright inharmonic shimmer
/// that fades fast.
fn tine(m: f64, secs: f64, bright: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let f = note(m);
    arange_t(n, MR)
        .iter()
        .map(|t| {
            let s = (2.0 * PI * f * t).sin() * (-t * 2.2).exp()
                + bright * 0.3 * (2.0 * PI * f * 4.2 * t).sin() * (-t * 9.0).exp();
            s * 1f64.min(t / 0.002)
        })
        .collect()
}

/// A soft string pad: detuned saws, slow in and out.
fn pad(chord: &[f64], secs: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let t = arange_t(n, MR);
    let mut s = vec![0.0; n];
    for &m in chord {
        for d in [0.997, 1.003] {
            for (o, t) in s.iter_mut().zip(&t) {
                let ph = note(m) * d * t;
                *o += 2.0 * (ph - ph.floor()) - 1.0;
            }
        }
    }
    let s = lp(&s, 1400.0, MR);
    (0..n)
        .map(|i| s[i] * (1f64.min(t[i] / (secs * 0.3)) * 1f64.min((secs - t[i]) / (secs * 0.3))))
        .collect()
}

/// A breathy wooden flute: a sine with breath noise, a slow vibrato.
fn flute(rng: &mut Rng, m: f64, secs: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let f: Vec<f64> = arange_t(n, MR)
        .iter()
        .map(|t| note(m) * (1.0 + 0.006 * (2.0 * PI * 5.0 * t).sin() * 1f64.min(t / 0.3)))
        .collect();
    let c = cumsum(&f);
    let breath = bp(&rng.standard_normal_n(n), note(m), note(m) * 3.0, MR);
    let e = env(n, MR, 0.06, secs * 0.8, 1.2);
    (0..n)
        .map(|i| {
            let s = (2.0 * PI * c[i] / MR).sin() + 0.15 * (4.0 * PI * c[i] / MR).sin();
            (s + breath[i] * 0.25) * e[i]
        })
        .collect()
}

fn drum_hit(rng: &mut Rng, kind: &str) -> Vec<f64> {
    let n = (0.4 * MR) as usize;
    let t = arange_t(n, MR);
    match kind {
        "doum" => t
            .iter()
            .map(|t| (2.0 * PI * (70.0 + 50.0 * (-t * 25.0).exp()) * t).sin() * (-t * 9.0).exp())
            .collect(),
        "tek" => {
            let s = bp(&rng.standard_normal_n(n), 1500.0, 7000.0, MR);
            (0..n)
                .map(|i| {
                    s[i] * (-t[i] * 45.0).exp()
                        + (2.0 * PI * 420.0 * t[i]).sin() * (-t[i] * 35.0).exp() * 0.3
                })
                .collect()
        }
        _ => {
            let s = hp(&rng.standard_normal_n(n), 5000.0, MR);
            s.iter()
                .zip(&t)
                .map(|(v, t)| v * (-t * 70.0).exp())
                .collect()
        }
    }
}

fn organ(chord: &[f64], secs: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let e = env(n, MR, 0.01, secs, 0.8);
    arange_t(n, MR)
        .iter()
        .zip(&e)
        .map(|(t, e)| {
            let mut s = 0.0;
            for &m in chord {
                for k in [1.0, 2.0, 4.0] {
                    s += (2.0 * PI * note(m) * k * t).sin() / k;
                }
            }
            s * e
        })
        .collect()
}

fn third(m: f64) -> f64 {
    match m as i32 {
        74 => 71.0,
        76 => 73.0,
        78 => 74.0,
        69 => 66.0,
        73 => 69.0,
        71 => 67.0,
        79 => 76.0,
        81 => 78.0,
        83 => 79.0,
        _ => m - 3.0,
    }
}

fn main() {
    let dir = out_dir("zombie-party");
    let mut rng = Rng::new(1102);
    let r = &mut rng;

    // ------------------------------------------------------------ the fiesta
    // D major. Each bar is six eighths, alternately felt as 6/8 (two groups
    // of three) and 3/4 (three of two): the strum's accents follow.
    let total = ((BARS * 6) as f64 * EIGHTH * MR) as usize;
    let mut band = Loop::new(total);
    let at_of = |e: f64| (e * EIGHTH * MR) as usize;
    let d: &[f64] = &[62.0, 66.0, 69.0, 74.0];
    let g: &[f64] = &[62.0, 67.0, 71.0, 74.0];
    let a7: &[f64] = &[61.0, 64.0, 67.0, 69.0];
    let prog = [d, d, a7, a7, a7, a7, d, d, d, g, d, a7, d, g, a7, d];
    let root = |c: &[f64]| {
        if c == d {
            (38.0, 45.0)
        } else if c == g {
            (43.0, 38.0)
        } else {
            (33.0, 40.0)
        }
    };
    // The tune: violins (bars 0-7, in thirds), trumpets answering (8-15).
    let tune: [&[(f64, f64, f64)]; 16] = [
        &[
            (0.0, 74.0, 2.0),
            (2.0, 76.0, 1.0),
            (3.0, 78.0, 2.0),
            (5.0, 76.0, 1.0),
        ],
        &[(0.0, 74.0, 3.0), (3.0, 69.0, 3.0)],
        &[
            (0.0, 73.0, 2.0),
            (2.0, 74.0, 1.0),
            (3.0, 76.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 69.0, 3.0), (3.0, 71.0, 2.0), (5.0, 73.0, 1.0)],
        &[
            (0.0, 76.0, 2.0),
            (2.0, 78.0, 1.0),
            (3.0, 79.0, 2.0),
            (5.0, 78.0, 1.0),
        ],
        &[(0.0, 76.0, 3.0), (3.0, 73.0, 3.0)],
        &[
            (0.0, 74.0, 2.0),
            (2.0, 73.0, 1.0),
            (3.0, 71.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 74.0, 6.0)],
        &[
            (0.0, 78.0, 1.0),
            (1.0, 81.0, 2.0),
            (3.0, 78.0, 1.0),
            (4.0, 74.0, 2.0),
        ],
        &[(0.0, 79.0, 3.0), (3.0, 83.0, 3.0)],
        &[(0.0, 81.0, 2.0), (2.0, 78.0, 1.0), (3.0, 74.0, 3.0)],
        &[(0.0, 76.0, 3.0), (3.0, 73.0, 3.0)],
        &[
            (0.0, 78.0, 1.0),
            (1.0, 81.0, 2.0),
            (3.0, 78.0, 1.0),
            (4.0, 74.0, 2.0),
        ],
        &[(0.0, 79.0, 2.0), (2.0, 81.0, 1.0), (3.0, 83.0, 3.0)],
        &[
            (0.0, 81.0, 2.0),
            (2.0, 79.0, 1.0),
            (3.0, 76.0, 2.0),
            (5.0, 73.0, 1.0),
        ],
        &[(0.0, 74.0, 6.0)],
    ];
    for bar in 0..BARS {
        let chord = prog[bar];
        let (a, b) = root(chord);
        let at = (bar * 6) as f64;
        let six_eight = bar % 2 == 0;
        // The guitarron: on the bar's strong beats.
        let beats: &[f64] = if six_eight {
            &[0.0, 3.0]
        } else {
            &[0.0, 2.0, 4.0]
        };
        for (k, e) in beats.iter().enumerate() {
            let s = string(
                r,
                if k % 2 == 0 { a } else { b },
                EIGHTH * 2.5,
                MR,
                0.5,
                1.2,
            );
            band.place(&lp(&s, 1200.0, MR), at_of(at + e), 0.75);
        }
        // The vihuela: strums on every eighth, accented on the beats.
        let up: Vec<f64> = chord.iter().map(|m| m + 12.0).collect();
        for e in 0..6 {
            let e = e as f64;
            let acc = beats.contains(&e);
            let s = strum(r, &up, EIGHTH * 0.9, MR, e as usize % 2 == 0, 1.4);
            band.place(&s, at_of(at + e), if acc { 0.32 } else { 0.16 });
        }
        // The tune: violins then trumpets, in thirds.
        for &(e, m, length) in tune[bar] {
            if bar < 8 {
                band.place(&violin(m, EIGHTH * length * 0.95, MR), at_of(at + e), 0.22);
                band.place(
                    &violin(third(m), EIGHTH * length * 0.95, MR),
                    at_of(at + e),
                    0.15,
                );
            } else {
                band.place(
                    &trumpet(m - 12.0 + 12.0, EIGHTH * length * 0.9, MR, 1.0),
                    at_of(at + e),
                    0.2,
                );
                band.place(
                    &trumpet(third(m), EIGHTH * length * 0.9, MR, 1.0),
                    at_of(at + e),
                    0.14,
                );
            }
        }
    }
    save(
        &dir,
        "music_skeletons.ogg",
        &lp(&band.buf, 9000.0, MR),
        MR,
        0.6,
    );

    // ------------------------------------------------------------ dusk
    let secs = 16.0;
    let n = (secs * MR) as usize;
    let t = arange_t(n, MR);
    let bn = lp(&r.standard_normal_n(n), 500.0, MR);
    let breeze: Vec<f64> = (0..n)
        .map(|i| bn[i] * (0.6 + 0.4 * (2.0 * PI * t[i] / 8.0).sin()) * 0.25)
        .collect();
    let mut crickets = vec![0.0; n];
    for k in 0..5 {
        let kf = k as f64;
        let f = 4200.0 + 300.0 * kf;
        let rate = 14.0 + 2.0 * kf;
        for (c, t) in crickets.iter_mut().zip(&t) {
            let on = (2.0 * PI * rate * t + kf).sin() > 0.6
                && (2.0 * PI * 0.4 * t + kf * 1.3).sin() > -0.2;
            let mask = if on { 1.0 } else { 0.0 };
            *c += (2.0 * PI * f * t).sin() * mask * 0.05;
        }
    }
    let crickets = lp(&crickets, 7000.0, MR);
    let mut bell = vec![0.0; n];
    for at in [1.0, 9.0] {
        let m = ((secs - at) * MR) as usize;
        let b: Vec<f64> = arange_t(m, MR)
            .iter()
            .map(|tt| {
                let mut b = 0.0;
                for (r, g) in [(1.0, 1.0), (2.0, 0.5), (2.4, 0.3), (3.0, 0.2), (4.2, 0.12)] {
                    b += (2.0 * PI * note(57.0) * r * tt).sin() * g;
                }
                b * (-tt * 0.7).exp()
            })
            .collect();
        mix_at(&mut bell, &sc(&lp(&b, 2500.0, MR), 0.25), at * MR);
    }
    let mut guitar = vec![0.0; n];
    for (at, m) in [
        (2.5, 62.0),
        (3.1, 66.0),
        (3.7, 69.0),
        (5.5, 64.0),
        (6.1, 67.0),
        (6.7, 73.0),
        (11.0, 62.0),
        (11.6, 69.0),
        (12.2, 74.0),
    ] {
        let s = string(r, m, 2.0, MR, 0.6, 1.5);
        mix_at(&mut guitar, &sc(&lp(&s, 3000.0, MR), 0.12), at * MR);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| breeze[i] + crickets[i] + bell[i] + guitar[i])
        .collect();
    save(&dir, "dusk_skeletons.ogg", &fade_loop(&x, MR, 1.0), MR, 0.5);

    // ------------------------------------------------------------ the leader
    let n = (2.4 * SR) as usize;
    let mut s = vec![0.0; n];
    for (at, m, length) in [
        (0.0, 69.0, 0.18),
        (0.2, 74.0, 0.18),
        (0.4, 78.0, 0.18),
        (0.6, 81.0, 1.2),
    ] {
        mix_at(&mut s, &sc(&trumpet(m, length, SR, 1.2), 0.5), at * SR);
        let m2 = if m != 74.0 { m - 4.0 } else { 71.0 };
        mix_at(&mut s, &sc(&trumpet(m2, length, SR, 1.1), 0.35), at * SR);
    }
    let st = strum(r, &[62.0, 66.0, 69.0, 74.0, 78.0], 1.4, SR, true, 1.4);
    mix_at(&mut s, &sc(&st, 0.5), 0.6 * SR);
    let g38 = string(r, 38.0, 1.6, SR, 0.5, 1.2);
    mix_at(&mut s, &sc(&lp(&g38, 1200.0, SR), 0.8), 0.6 * SR);
    save(&dir, "leader_skeletons.wav", &s, SR, 0.7);

    // ------------------------------------------------------------ the others
    // The ghosts: a gentle music-box waltz (3/4), a soft string pad, a harp.
    let beat = 0.6;
    let mut gh = loop_band(16.0, 3.0, beat);
    let waltz: [[f64; 3]; 4] = [
        [57.0, 60.0, 64.0],
        [53.0, 57.0, 60.0],
        [48.0, 52.0, 55.0],
        [52.0, 55.0, 59.0],
    ];
    let tune = [
        76.0, 74.0, 72.0, 71.0, 72.0, 74.0, 76.0, 79.0, 81.0, 79.0, 77.0, 76.0, 74.0, 72.0, 71.0,
        69.0,
    ];
    for bar in 0..16 {
        let ch = waltz[bar % 4];
        let t0 = (bar * 3) as f64 * beat;
        let up: Vec<f64> = ch.iter().map(|m| m + 12.0).collect();
        put(&mut gh, &pad(&up, 3.0 * beat * 1.1), t0, 0.06);
        let s = string(r, ch[0] - 12.0, beat * 2.5, MR, 0.4, 1.5);
        put(&mut gh, &lp(&s, 1500.0, MR), t0, 0.4);
        for k in [1usize, 2] {
            let s = string(r, ch[k % 3] + 12.0, beat * 1.5, MR, 0.8, 1.0);
            put(&mut gh, &s, t0 + k as f64 * beat, 0.16);
        }
        put(&mut gh, &tine(tune[bar], beat * 2.8, 1.0), t0, 0.35);
        put(
            &mut gh,
            &tine(tune[(bar + 3) % 16] - 5.0, beat * 1.0, 0.6),
            t0 + 2.0 * beat,
            0.18,
        );
    }
    save(&dir, "music_ghosts.ogg", &gh, MR, 0.55);

    // The mummies: a frame drum's pattern, a plucked lute's figure, a
    // breathy flute over a drone, in D (dorian), unhurried.
    let beat = 0.32;
    let mut mu = loop_band(16.0, 4.0, beat);
    let pattern = [
        ("doum", 0.0),
        ("tek", 1.5),
        ("tek", 2.0),
        ("doum", 2.5),
        ("tek", 3.0),
    ];
    let figure = [62.0, 65.0, 67.0, 69.0, 67.0, 65.0, 64.0, 62.0];
    let melody = [
        (0.0, 74.0, 3.0),
        (3.0, 72.0, 1.0),
        (4.0, 71.0, 2.0),
        (6.0, 69.0, 2.0),
        (8.0, 67.0, 3.0),
        (11.0, 69.0, 1.0),
        (12.0, 65.0, 4.0),
    ];
    for bar in 0..16 {
        let t0 = (bar * 4) as f64 * beat;
        for (kind, b) in pattern {
            let h = drum_hit(r, kind);
            put(
                &mut mu,
                &h,
                t0 + b * beat,
                if kind == "doum" { 0.5 } else { 0.25 },
            );
        }
        for k in 0..8 {
            let s = string(r, figure[(k + bar) % 8], beat * 1.2, MR, 1.0, 0.8);
            put(&mut mu, &s, t0 + k as f64 * beat * 0.5, 0.16);
        }
        put(&mut mu, &pad(&[50.0, 57.0], 4.0 * beat * 1.05), t0, 0.04);
        if bar % 4 == 1 || bar % 4 == 3 {
            for (b, m, length) in melody {
                if b < 8.0 {
                    let fl = flute(r, m, length * beat * 0.5 * 0.95);
                    put(&mut mu, &fl, t0 + b * beat * 0.5, 0.2);
                }
            }
        }
    }
    save(&dir, "music_mummies.ogg", &lp(&mu, 8000.0, MR), MR, 0.6);

    // The monsters' ball: a swinging spooky-fun foxtrot - a plucked walking
    // bass, an organ's stabs, a xylophone of bones for the tune (E minor).
    let beat = 0.42;
    let mut mo = loop_band(16.0, 4.0, beat);
    let chords: [&[f64]; 8] = [
        &[52.0, 55.0, 59.0],
        &[52.0, 55.0, 59.0],
        &[57.0, 60.0, 64.0],
        &[52.0, 55.0, 59.0],
        &[54.0, 57.0, 60.0, 63.0],
        &[59.0, 63.0, 66.0],
        &[52.0, 55.0, 59.0],
        &[59.0, 63.0, 66.0],
    ];
    let walk: [[f64; 4]; 8] = [
        [40.0, 43.0, 47.0, 43.0],
        [40.0, 42.0, 43.0, 44.0],
        [45.0, 47.0, 48.0, 47.0],
        [40.0, 43.0, 47.0, 45.0],
        [42.0, 45.0, 48.0, 47.0],
        [47.0, 45.0, 43.0, 42.0],
        [40.0, 43.0, 47.0, 43.0],
        [47.0, 46.0, 45.0, 44.0],
    ];
    let xylo: [&[(f64, f64)]; 2] = [
        &[
            (0.0, 76.0),
            (1.0, 79.0),
            (1.66, 78.0),
            (2.0, 76.0),
            (3.0, 71.0),
        ],
        &[(0.0, 72.0), (1.0, 71.0), (2.0, 69.0), (3.0, 71.0)],
    ];
    for bar in 0..16 {
        let t0 = (bar * 4) as f64 * beat;
        for (k, m) in walk[bar % 8].iter().enumerate() {
            let s = string(r, *m, beat * 1.4, MR, 0.4, 0.8);
            put(&mut mo, &lp(&s, 1000.0, MR), t0 + k as f64 * beat, 0.55);
        }
        let up: Vec<f64> = chords[bar % 8].iter().map(|m| m + 12.0).collect();
        for k in [1.0, 3.0] {
            put(
                &mut mo,
                &organ(&up, beat * 0.5),
                t0 + (k + 0.66) * beat * 0.98,
                0.08,
            );
        }
        let h = drum_hit(r, "tek");
        put(&mut mo, &h, t0 + 1.0 * beat, 0.12);
        let h = drum_hit(r, "tek");
        put(&mut mo, &h, t0 + 3.0 * beat, 0.12);
        for &(b, m) in xylo[bar % 2] {
            put(
                &mut mo,
                &tine(m + 12.0, beat * 0.9, 1.4),
                t0 + b * beat,
                0.22,
            );
        }
    }
    save(&dir, "music_monsters.ogg", &lp(&mo, 9000.0, MR), MR, 0.6);

    // The tomb before the party: a low wind through the halls, torches
    // crackling, a far deep drum now and then.
    let secs = 16.0;
    let n = (secs * MR) as usize;
    let t = arange_t(n, MR);
    let wn = bp(&r.standard_normal_n(n), 150.0, 700.0, MR);
    let cn = hp(&r.standard_normal_n(n), 2000.0, MR);
    let hits = r.random_n(n);
    let crackle: Vec<f64> = cn
        .iter()
        .zip(&hits)
        .map(|(v, h)| {
            let mask = if *h < 0.004 { 1.0 } else { 0.0 };
            v * mask * 0.8
        })
        .collect();
    let crackle = lp(&crackle, 6000.0, MR);
    let mut dr = vec![0.0; n];
    for at in [3.0, 11.0] {
        let h = drum_hit(r, "doum");
        put(&mut dr, &h, at, 0.6);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let wind = wn[i] * (0.5 + 0.5 * (2.0 * PI * t[i] / 5.3).sin()) * 0.4;
            wind + crackle[i] + dr[i]
        })
        .collect();
    save(&dir, "dusk_mummies.ogg", &fade_loop(&x, MR, 1.0), MR, 0.45);
}
