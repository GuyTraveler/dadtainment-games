//! Synthesizes Steel Showdown's sounds and music into
//! game-modules/bot-arena/assets/ (16-bit mono WAV, the music Ogg Vorbis).
//! Everything is made from code (no samples), so it is ours to ship.
//!
//! Heavy machines in a steel pit: motors, hydraulics, metal on metal, a
//! crowd. Big and weighty, never gory or cruel: nothing screams, nothing
//! explodes.
//!
//! - whoosh.wav: a hammer arm or flipper lid swinging through the air.
//! - spin.wav: the drum spinning up: a motor whine rising, a howl of air.
//! - rev.wav: a drive motor revving as a machine charges.
//! - claw.wav: a hydraulic clamp closing.
//! - slam.wav: the hammer landing on steel: a deep thud and a ring.
//! - clang.wav: the drum's teeth biting armour: a hard metal crash.
//! - flip.wav: the flipper firing: a pneumatic blast and a clank.
//! - clank.wav: a grab: a heavy clamp on steel.
//! - clatter.wav: nuts and shards bouncing on the steel floor.
//! - block.wav: a hit taken on the brace plate: a dull, solid clonk.
//! - land.wav: a machine landing after a launch: a heavy crash on the floor.
//! - right.wav: a machine kicking itself back onto its wheels.
//! - powerdown.wav: a machine out of power: its motors winding down.
//! - steam.wav: vents hissing.
//! - bell.wav: the bout bell, two hard rings.
//! - cheer.wav: the crowd roaring (noise swells, claps and whistles).
//! - repair.wav: the pit crew: welding crackle and an air ratchet.
//! - pick.wav: the pick carousel stopping: a heavy latch.
//! - paint.wav: a spray-can hiss (a new paint).
//! - motor_lo.wav, motor_hi.wav: drive-motor grains, 0.6 s with long fades
//!   (re-triggered by speed every 0.45 s, so they crossfade, never buzz).
//! - whine_lo.wav, whine_hi.wav: the drum's whine, the same way.
//! - music.ogg: the arena loop (D minor, 104 bpm, about 92 s: a verse, a
//!   lift and a breakdown, over a crowd bed); music_final.ogg: the final
//!   bout's stem (E minor, 116 bpm, faster hats, a riff, a louder crowd).
//!   Stereo 44.1 kHz, Ogg Vorbis at quality 0.5 (the old `ffmpeg -q:a 5`).
//!
//! usage: cargo run --release --bin steel_showdown_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 44100.0;

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    save_wav(dir, name, &normalize(x, gain), SR as u32);
}

fn env(n: usize, attack: f64, release: f64, curve: f64, rate: f64) -> Vec<f64> {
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

fn sc(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Sine,
    Square,
    Saw,
}

fn sweep(secs: f64, f0: f64, f1: f64, shape: Shape, curve: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let f: Vec<f64> = linspace(0.0, 1.0, n)
        .iter()
        .map(|v| f0 + (f1 - f0) * if curve == 1.0 { *v } else { v.powf(curve) })
        .collect();
    cumsum(&f)
        .iter()
        .map(|c| {
            let ph = 2.0 * PI * c / SR;
            match shape {
                Shape::Square => {
                    let s = ph.sin();
                    let sg = if s > 0.0 {
                        1.0
                    } else if s < 0.0 {
                        -1.0
                    } else {
                        0.0
                    };
                    sg * 0.6
                }
                Shape::Saw => 2.0 * ((ph / (2.0 * PI)) % 1.0) - 1.0,
                Shape::Sine => ph.sin(),
            }
        })
        .collect()
}

fn noise(rng: &mut Rng, secs: f64) -> Vec<f64> {
    rng.standard_normal_n((secs * SR) as usize)
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// A struck steel plate: inharmonic partials, each its own decay.
fn metal(freq: f64, secs: f64, decay: f64, bright: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let parts = [
        (1.0, 1.0),
        (2.32, 0.7),
        (3.91, 0.55 * bright),
        (5.43, 0.4 * bright),
        (7.12, 0.3 * bright),
        (9.6, 0.2 * bright),
    ];
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let mut out = 0.0;
            for (k, (ratio, amp)) in parts.iter().enumerate() {
                let k = k as f64;
                out += amp
                    * (2.0 * PI * freq * ratio * t + k).sin()
                    * (-t / (decay / (1.0 + k * 0.6))).exp();
            }
            out
        })
        .collect()
}

fn thud(f0: f64, secs: f64, drop: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let t = arange_t(n, SR);
    let f: Vec<f64> = t
        .iter()
        .map(|t| f0 * (1.0 + 1.5 * (-t / 0.02).exp()))
        .collect();
    phase_sin(&f, SR)
        .iter()
        .zip(&t)
        .map(|(s, t)| s * (-t / drop).exp())
        .collect()
}

fn mix(parts: &[Vec<f64>]) -> Vec<f64> {
    let n = parts.iter().map(|p| p.len()).max().unwrap_or(0);
    let mut out = vec![0.0; n];
    for p in parts {
        for (o, v) in out.iter_mut().zip(p) {
            *o += v;
        }
    }
    out
}

fn at(x: &[f64], secs: f64) -> Vec<f64> {
    let mut v = vec![0.0; (secs * SR) as usize];
    v.extend_from_slice(x);
    v
}

fn burst(
    rng: &mut Rng,
    secs: f64,
    lo: f64,
    hi: f64,
    attack: f64,
    release: f64,
    curve: f64,
) -> Vec<f64> {
    let b = bp(&noise(rng, secs), lo, hi, SR);
    mul(&b, &env((secs * SR) as usize, attack, release, curve, SR))
}

fn fade_grain(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| 1f64.min(i.min(n - i) as f64 / (0.15 * SR)))
        .collect()
}

fn motor(rng: &mut Rng, f0: f64) -> Vec<f64> {
    let secs = 0.6;
    let n = (secs * SR) as usize;
    let grit = bp(&noise(rng, secs), 80.0, 900.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let mut base = 0.0;
            for (k, a) in [(1.0, 1.0), (2.0, 0.4), (3.0, 0.2)] {
                let s = (2.0 * PI * f0 * k * t + k).sin();
                base += a * if s > 0.0 {
                    1.0
                } else if s < 0.0 {
                    -1.0
                } else {
                    0.0
                };
            }
            base * 0.5 + grit[i] * 0.6
        })
        .collect();
    mul(&lp(&x, 1100.0, SR), &fade_grain(n))
}

fn whine(rng: &mut Rng, f0: f64) -> Vec<f64> {
    let secs = 0.6;
    let n = (secs * SR) as usize;
    let b = bp(&noise(rng, secs), 1500.0, 5000.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let x = (2.0 * PI * f0 * t).sin()
                + 0.5 * (2.0 * PI * f0 * 2.01 * t).sin()
                + 0.25 * (2.0 * PI * f0 * 3.02 * t).sin();
            x * (1.0 + 0.15 * (2.0 * PI * 37.0 * t).sin()) + b[i] * 0.3
        })
        .collect();
    mul(&lp(&x, 6000.0, SR), &fade_grain(n))
}

fn mtone(m: i32, secs: f64, partials: &[(f64, f64)], attack: f64, release: f64) -> Vec<f64> {
    let n = (secs * MR) as usize;
    let f = note(m);
    let e = env(n, attack, release, 4.0, MR);
    (0..n)
        .map(|i| {
            let t = i as f64 / MR;
            let mut x = 0.0;
            for (k, a) in partials {
                x += a * (2.0 * PI * f * k * t).sin();
            }
            x * e[i]
        })
        .collect()
}

fn song_of(rng: &mut Rng, bpm: f64, bars: usize, roots: &[i32], fin: bool) -> Vec<f64> {
    let beat = 60.0 / bpm;
    let total = (bars as f64 * 4.0 * beat * MR) as usize;
    let mut song = vec![0.0; total + MR as usize];
    let place = |song: &mut Vec<f64>, sig: &[f64], b: f64, gain: f64| {
        let i = (b * beat * MR) as usize;
        let n = sig.len().min(song.len() - i);
        for k in 0..n {
            song[i + k] += sig[k] * gain;
        }
    };
    let nk = (0.3 * MR) as usize;
    let tt = arange_t(nk, MR);
    let kf: Vec<f64> = tt.iter().map(|t| 90.0 * (-t * 18.0).exp() + 42.0).collect();
    let kick = mul(&phase_sin(&kf, MR), &env(nk, 0.002, 0.14, 3.0, MR));
    for bar in 0..bars {
        let root = roots[bar % roots.len()];
        let section = if !fin { (bar / 8) % 5 } else { 1 };
        let breakdown = section == 4;
        for bt in 0..4 {
            let b = (bar * 4 + bt) as f64;
            for k in 0..2 {
                if !breakdown || k == 0 {
                    let x = mtone(
                        root,
                        beat * 0.42,
                        &[(1.0, 1.0), (2.0, 0.5), (3.0, 0.3), (4.0, 0.15)],
                        0.004,
                        beat * 0.2,
                    );
                    place(&mut song, &lp(&x, 700.0, MR), b + k as f64 * 0.5, 0.4);
                }
            }
            if !breakdown {
                if bt == 0 || bt == 2 || fin {
                    place(
                        &mut song,
                        &kick,
                        b,
                        if bt == 0 || bt == 2 { 0.72 } else { 0.45 },
                    );
                }
                if bt == 3 && bar % 2 == 1 {
                    place(&mut song, &kick, b + 0.5, 0.5);
                }
                if bt == 1 || bt == 3 {
                    let ns = (0.2 * MR) as usize;
                    let snare = mul(
                        &bp(&rng.standard_normal_n(ns), 700.0, 5000.0, MR),
                        &env(ns, 0.001, 0.08, 3.5, MR),
                    );
                    place(&mut song, &snare, b, 0.34);
                }
            }
            let nh = (0.05 * MR) as usize;
            let hat = mul(
                &hp(&rng.standard_normal_n(nh), 7500.0, MR),
                &env(nh, 0.001, 0.02, 4.0, MR),
            );
            place(&mut song, &hat, b + 0.5, 0.06);
            if fin {
                place(&mut song, &hat, b + 0.25, 0.04);
                place(&mut song, &hat, b + 0.75, 0.04);
            }
        }
        if bar % 2 == 1 {
            let nm = (0.6 * MR) as usize;
            let hit: Vec<f64> = (0..nm)
                .map(|j| {
                    let tm = j as f64 / MR;
                    let mut s = 0.0;
                    for (i, (r, a)) in [(1.0, 1.0), (2.32, 0.6), (3.91, 0.4), (5.43, 0.3)]
                        .iter()
                        .enumerate()
                    {
                        s += a
                            * (2.0 * PI * 330.0 * r * tm).sin()
                            * (-tm / (0.25 / (1.0 + i as f64 * 0.5))).exp();
                    }
                    s
                })
                .collect();
            place(&mut song, &hit, (bar * 4) as f64 + 3.5, 0.1);
        }
        // The lift (and the whole final stem): a gritty riff an octave up.
        if section == 2 || section == 3 || fin {
            for (i, o) in [0.0, 0.75, 1.5, 2.5, 3.0].iter().enumerate() {
                let m = root + 12 + [0, 3, 5, 7, 3][i];
                let x = mtone(
                    m,
                    beat * 0.4,
                    &[(1.0, 1.0), (2.0, 0.6), (3.0, 0.4), (5.0, 0.2)],
                    0.004,
                    beat * 0.2,
                );
                place(&mut song, &lp(&x, 2400.0, MR), (bar * 4) as f64 + o, 0.09);
            }
        }
        if bar % 2 == 0 {
            let mut pad: Vec<f64> = Vec::new();
            for m in [root, root + 3, root + 7] {
                let x = mtone(
                    m + 12,
                    beat * 8.0,
                    &[(1.0, 1.0), (2.0, 0.2), (3.0, 0.08)],
                    0.6,
                    beat * 6.0,
                );
                if pad.is_empty() {
                    pad = vec![0.0; x.len()];
                }
                for (p, v) in pad.iter_mut().zip(&x) {
                    *p += v;
                }
            }
            place(
                &mut song,
                &lp(&pad, 1300.0, MR),
                (bar * 4) as f64,
                if breakdown { 0.07 } else { 0.05 },
            );
        }
    }
    // The crowd bed: a low murmur that swells every four bars.
    let n = song.len();
    let bed = lp(
        &bp(&rng.standard_normal_n(n), 200.0, 2200.0, MR),
        1600.0,
        MR,
    );
    let ls = linspace(0.0, bars as f64 / 4.0 * 2.0 * PI, n);
    let c = if !fin { 0.05 } else { 0.08 };
    for i in 0..n {
        let s = ls[i].sin();
        let swell = 0.6 + 0.4 * (s * s);
        song[i] += bed[i] * swell * c;
    }
    let tail = song[total..].to_vec();
    song.truncate(total);
    for (o, v) in song.iter_mut().zip(&tail) {
        *o += v;
    }
    song
}

/// Two takes of a song (the same notes; their noise -- crowd, snares,
/// hats -- different) as left and right: a wide, natural stereo.
fn save_stereo(dir: &Path, name: &str, a: &[f64], b: &[f64], rate: f64, gain: f64) {
    let n = a.len().min(b.len());
    let left: Vec<f64> = (0..n).map(|i| a[i] * 0.85 + b[i] * 0.15).collect();
    let right: Vec<f64> = (0..n).map(|i| b[i] * 0.85 + a[i] * 0.15).collect();
    let p = peak(&left).max(peak(&right));
    let p = if p == 0.0 { 1.0 } else { p };
    let q = |x: &[f64]| -> Vec<i16> {
        x.iter()
            .map(|v| (clip(v / p * gain, -1.0, 1.0) * 32767.0) as i16)
            .collect()
    };
    let (l, r) = (q(&left), q(&right));
    if std::env::var_os("ASSETGEN_WAV_TOO").is_some() {
        let inter: Vec<i16> = l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect();
        write_wav(&dir.join(format!("{name}.ogg.wav")), &inter, rate as u32, 2)
            .expect("cannot write the WAV");
    }
    // Ogg Vorbis at quality 0.5 (the original's `ffmpeg -q:a 5`), from the
    // 16-bit samples the WAV held.
    let to_f = |x: &[i16]| -> Vec<f32> { x.iter().map(|v| *v as f32 / 32768.0).collect() };
    let ch = [to_f(&l), to_f(&r)];
    let file = std::io::BufWriter::new(
        std::fs::File::create(dir.join(format!("{name}.ogg"))).expect("cannot write the Ogg"),
    );
    let serial = name.bytes().fold(0x2545_f491u32, |h, b| {
        h.wrapping_mul(31).wrapping_add(b as u32)
    });
    use std::io::Write;
    assetgen::encode_vorbis(file, &ch, rate as u32, 0.5, (serial & 0x7fff_ffff) as i32)
        .and_then(|mut f| f.flush())
        .expect("cannot write the Ogg");
    println!("{name}.ogg: {:.2} s, stereo", n as f64 / rate);
}

fn main() {
    let dir = out_dir("bot-arena");
    let mut rng = Rng::new(73);
    let r = &mut rng;

    // ---- the machines
    let x = sc(&burst(r, 0.4, 180.0, 1600.0, 0.14, 0.1, 3.0), 0.8);
    save(&dir, "whoosh.wav", &x, 0.9);
    let wh = mul(
        &sweep(1.1, 110.0, 880.0, Shape::Saw, 0.55),
        &env((1.1 * SR) as usize, 0.05, 0.6, 1.5, SR),
    );
    let p1 = sc(&lp(&wh, 2600.0, SR), 0.45);
    let p2 = sc(&burst(r, 1.1, 400.0, 2600.0, 0.3, 0.5, 1.5), 0.35);
    let p3 = sc(
        &mul(
            &sweep(1.1, 55.0, 160.0, Shape::Square, 0.7),
            &env((1.1 * SR) as usize, 0.05, 0.6, 2.0, SR),
        ),
        0.25,
    );
    save(&dir, "spin.wav", &mix(&[p1, p2, p3]), 0.9);
    let p1 = sc(
        &mul(
            &lp(&sweep(0.7, 60.0, 170.0, Shape::Saw, 0.8), 900.0, SR),
            &env((0.7 * SR) as usize, 0.03, 0.35, 2.0, SR),
        ),
        0.6,
    );
    let p2 = sc(&burst(r, 0.7, 100.0, 700.0, 0.05, 0.3, 3.0), 0.3);
    save(&dir, "rev.wav", &mix(&[p1, p2]), 0.9);
    let p1 = sc(&burst(r, 0.35, 300.0, 3000.0, 0.02, 0.2, 2.5), 0.5);
    let p2 = sc(
        &mul(
            &lp(&sweep(0.35, 90.0, 60.0, Shape::Saw, 1.0), 500.0, SR),
            &env((0.35 * SR) as usize, 0.02, 0.2, 4.0, SR),
        ),
        0.4,
    );
    let hyd = mix(&[p1, p2]);
    save(
        &dir,
        "claw.wav",
        &mix(&[hyd, at(&sc(&metal(240.0, 0.5, 0.15, 0.5), 0.6), 0.3)]),
        0.9,
    );
    let p1 = sc(&thud(55.0, 0.9, 0.25), 1.0);
    let p2 = sc(&metal(180.0, 1.2, 0.35, 0.8), 0.55);
    let p3 = sc(&burst(r, 0.12, 500.0, 6000.0, 0.001, 0.05, 3.0), 0.5);
    let p4 = at(&sc(&burst(r, 0.3, 80.0, 600.0, 0.01, 0.15, 3.0), 0.3), 0.02);
    save(&dir, "slam.wav", &mix(&[p1, p2, p3, p4]), 0.9);
    let p1 = sc(&metal(410.0, 1.0, 0.25, 1.4), 0.8);
    let p2 = sc(&metal(655.0, 0.8, 0.2, 1.2), 0.4);
    let p3 = sc(&burst(r, 0.18, 1500.0, 9000.0, 0.001, 0.07, 3.0), 0.7);
    let p4 = sc(&thud(80.0, 0.4, 0.12), 0.5);
    save(&dir, "clang.wav", &mix(&[p1, p2, p3, p4]), 0.9);
    let pneu = burst(r, 0.3, 600.0, 7000.0, 0.002, 0.12, 2.5);
    let flip = mix(&[
        sc(&pneu, 0.7),
        sc(&thud(70.0, 0.5, 0.15), 0.8),
        at(&sc(&metal(300.0, 0.8, 0.25, 0.9), 0.5), 0.06),
    ]);
    save(&dir, "flip.wav", &flip, 0.9);
    save(
        &dir,
        "clank.wav",
        &mix(&[metal(220.0, 0.6, 0.18, 0.7), sc(&thud(90.0, 0.3, 0.1), 0.6)]),
        0.9,
    );
    let mut bounces = Vec::new();
    for _ in 0..14 {
        let t0 = r.uniform(0.0, 0.9);
        let f = r.uniform(1800.0, 3600.0);
        let m = metal(f, 0.12, 0.03, 1.0);
        let g = r.uniform(0.2, 0.6);
        bounces.push(at(&sc(&m, g), t0));
    }
    save(&dir, "clatter.wav", &sc(&mix(&bounces), 0.7), 0.9);
    let p1 = thud(95.0, 0.45, 0.12);
    let p2 = sc(&metal(260.0, 0.5, 0.08, 0.4), 0.5);
    let p3 = sc(&burst(r, 0.06, 300.0, 2000.0, 0.001, 0.03, 3.0), 0.4);
    save(&dir, "block.wav", &mix(&[p1, p2, p3]), 0.9);
    let p1 = sc(&thud(45.0, 0.9, 0.3), 1.0);
    let p2 = sc(&metal(150.0, 0.9, 0.3, 0.7), 0.45);
    let p3 = sc(&at(&bounces[0], 0.05), 0.4);
    let p4 = sc(&burst(r, 0.25, 100.0, 1200.0, 0.002, 0.1, 3.0), 0.4);
    save(&dir, "land.wav", &mix(&[p1, p2, p3, p4]), 0.9);
    let right = mix(&[
        sc(&pneu, 0.5),
        at(&thud(60.0, 0.6, 0.2), 0.25),
        at(&sc(&metal(200.0, 0.6, 0.2, 0.6), 0.4), 0.27),
    ]);
    save(&dir, "right.wav", &right, 0.9);
    let p1 = sc(
        &mul(
            &lp(&sweep(1.6, 520.0, 40.0, Shape::Saw, 0.6), 1800.0, SR),
            &env((1.6 * SR) as usize, 0.01, 1.3, 1.2, SR),
        ),
        0.6,
    );
    let p2 = at(
        &sc(&burst(r, 1.0, 2500.0, 8000.0, 0.05, 0.6, 2.0), 0.3),
        0.6,
    );
    save(&dir, "powerdown.wav", &mix(&[p1, p2]), 0.9);
    save(
        &dir,
        "steam.wav",
        &sc(&burst(r, 1.4, 2200.0, 9000.0, 0.05, 0.8, 2.0), 0.7),
        0.9,
    );
    let ring = metal(880.0, 1.4, 0.6, 0.6);
    save(
        &dir,
        "bell.wav",
        &mix(&[ring.clone(), at(&ring, 0.28)]),
        0.9,
    );
    // The crowd: a roar that swells, with claps and a few whistles.
    let n = (2.8 * SR) as usize;
    let c = lp(&bp(&noise(r, 2.8), 250.0, 2600.0, SR), 2000.0, SR);
    let e = env(n, 0.35, 1.6, 2.0, SR);
    let crowd: Vec<f64> = (0..n)
        .map(|i| c[i] * e[i] * (1.0 + 0.25 * (2.0 * PI * 3.1 * i as f64 / SR).sin()))
        .collect();
    let mut parts = vec![sc(&crowd, 0.7)];
    for _ in 0..50 {
        let b = mul(
            &bp(&noise(r, 0.02), 1000.0, 5000.0, SR),
            &linspace(1.0, 0.0, (0.02 * SR) as usize),
        );
        let t0 = r.uniform(0.0, 2.3);
        let g = r.uniform(0.15, 0.4);
        parts.push(sc(&at(&b, t0), g));
    }
    for f in [1800.0, 2300.0] {
        let w = sc(
            &mul(
                &sweep(0.5, f, f * 1.25, Shape::Sine, 0.5),
                &env((0.5 * SR) as usize, 0.05, 0.3, 4.0, SR),
            ),
            0.12,
        );
        let t0 = r.uniform(0.2, 1.4);
        parts.push(at(&w, t0));
    }
    save(&dir, "cheer.wav", &mix(&parts), 0.9);
    let wn = noise(r, 1.6);
    let hits = r.random_n((1.6 * SR) as usize);
    let weld: Vec<f64> = wn
        .iter()
        .zip(&hits)
        .map(|(v, h)| (v * if *h < 0.02 { 1.0 } else { 0.0 }) * 3.0)
        .collect();
    let wb = bp(&weld, 1500.0, 9000.0, SR);
    let bu = burst(r, 1.6, 3000.0, 9000.0, 0.05, 1.2, 1.0);
    let weld: Vec<f64> = wb.iter().zip(&bu).map(|(a, b)| a + b * 0.15).collect();
    let mut rat = Vec::new();
    for _ in 0..10 {
        rat.extend(mul(
            &bp(&noise(r, 0.012), 800.0, 4000.0, SR),
            &linspace(1.0, 0.0, (0.012 * SR) as usize),
        ));
        rat.extend(vec![0.0; (0.045 * SR) as usize]);
    }
    save(
        &dir,
        "repair.wav",
        &mix(&[sc(&weld, 0.6), at(&sc(&rat, 0.7), 0.9)]),
        0.9,
    );
    save(
        &dir,
        "pick.wav",
        &mix(&[
            sc(&metal(1200.0, 0.2, 0.04, 0.5), 0.6),
            sc(&thud(140.0, 0.15, 0.04), 0.6),
        ]),
        0.9,
    );
    save(
        &dir,
        "paint.wav",
        &sc(&burst(r, 0.6, 3000.0, 10000.0, 0.03, 0.3, 1.5), 0.6),
        0.9,
    );

    // ---- loops made of grains (the game re-triggers them: the SDK's
    // sounds are one-shots): a drive motor, low and high, and the drum's
    // whine.
    let m = motor(r, 38.0);
    save(&dir, "motor_lo.wav", &m, 0.8);
    let m = motor(r, 62.0);
    save(&dir, "motor_hi.wav", &m, 0.8);
    let w = whine(r, 420.0);
    save(&dir, "whine_lo.wav", &w, 0.7);
    let w = whine(r, 760.0);
    save(&dir, "whine_hi.wav", &w, 0.7);

    // ---- music: two stems, both seamless loops, stereo at 44.1 kHz (two
    // takes of the noise, left and right). music: the title and bouts one
    // and two (D minor, 104 bpm, 40 bars, about 92 s: a verse, a lift and
    // a breakdown, under a crowd bed). music_final: the final bout and the
    // finish (E minor, 116 bpm, 32 bars: double-time hats, a driving riff,
    // the crowd louder).
    let roots = [38, 38, 34, 36, 38, 38, 41, 36];
    let a = song_of(r, 104.0, 40, &roots, false);
    let b = song_of(r, 104.0, 40, &roots, false);
    save_stereo(&dir, "music", &a, &b, MR, 0.6);
    let roots = [40, 40, 36, 38, 40, 43, 38, 36];
    let a = song_of(r, 116.0, 32, &roots, true);
    let b = song_of(r, 116.0, 32, &roots, true);
    save_stereo(&dir, "music_final", &a, &b, MR, 0.62);
}
