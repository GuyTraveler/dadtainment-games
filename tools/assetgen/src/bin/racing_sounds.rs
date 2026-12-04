//! Synthesizes Slipstream's sounds and music into
//! game-modules/racing/assets/ (16-bit mono WAV; the music and the engine
//! loops as Ogg Vorbis). Everything is made from code (no samples), so it
//! is ours to ship.
//!
//! A small racing engine, tyres, kerbs, start lights and a crowd: real and
//! gritty, never cartoon.
//!
//! - engine_loop_0..3.ogg: seamless 2 s engine loops, idle to full revs
//!   (all four play at once; the game crossfades their volumes by speed).
//! - rev.wav: the throttle opening as a player starts to march.
//! - light.wav: a start light coming on (a low beep).
//! - lights_out.wav: lights out: the field launching, engines rising.
//! - chime.wav: a great line (two bright bell tones).
//! - kerb.wav: the kerb's rumble under the tyres.
//! - overtake.wav: a kart going past (a doppler whoosh) and a lift.
//! - whoosh.wav: the slipstream's rush of air.
//! - lap.wav: a lap done (two timing beeps).
//! - best.wav: a personal best (a rising three-note figure).
//! - finish.wav: the finish: a short brass-like fanfare.
//! - cheer.wav: the grandstands cheering.
//! - bump.wav: a kart nudging a barrier (a dull thump, never a crash).
//! - screech.wav: a challenger's lock-up (a short tyre squeal).
//! - music.ogg: the loop (A minor, 124 bpm, about 62 s).
//!
//! The Ogg files are encoded from the 16-bit signal at Vorbis quality 0.4
//! (the old `ffmpeg -c:a libvorbis -q:a 4` step).
//!
//! usage: cargo run --release --bin racing_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    save_wav(dir, name, &normalize(x, gain), SR as u32);
}

/// A 16-bit signal written as Ogg Vorbis (and, with ASSETGEN_WAV_TOO, as
/// NAME.ogg.wav before encoding).
fn save_pcm_ogg(dir: &Path, name: &str, x: &[f64], gain: f64) {
    let pcm = pcm16(&normalize(x, gain));
    if std::env::var_os("ASSETGEN_WAV_TOO").is_some() {
        write_wav(&dir.join(format!("{name}.wav")), &pcm, SR as u32, 1)
            .expect("cannot write the WAV");
    }
    let ch: Vec<f32> = pcm.iter().map(|v| *v as f32 / 32768.0).collect();
    write_ogg(&dir.join(name), &[ch], SR as u32).expect("cannot write the Ogg");
    println!("{name}");
}

fn t_of(secs: f64) -> Vec<f64> {
    t(secs, SR)
}

fn lp(x: &[f64], hz: f64) -> Vec<f64> {
    lowpass(x, hz, SR, 2)
}

fn hp(x: &[f64], hz: f64) -> Vec<f64> {
    highpass(x, hz, SR, 2)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    bandpass(x, lo, hi, SR, 2)
}

fn env(n: usize, attack: f64, release: f64) -> Vec<f64> {
    let mut e = vec![1.0; n];
    let a = 1.max((n / 2).min((attack * SR) as usize));
    let r = 1.max((n / 2).min((release * SR) as usize));
    for (i, v) in linspace(0.0, 1.0, a).iter().enumerate() {
        e[i] = *v;
    }
    for (i, v) in linspace(1.0, 0.0, r).iter().enumerate() {
        e[n - r + i] *= v;
    }
    e
}

fn noise(rng: &mut Rng, secs: f64) -> Vec<f64> {
    rng.normal_n(0.0, 1.0, (secs * SR) as usize)
}

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn concat(parts: &[Vec<f64>]) -> Vec<f64> {
    parts.concat()
}

fn tone(f: f64, secs: f64, decay: f64, harm: &[f64]) -> Vec<f64> {
    let t = t_of(secs);
    let e = env(t.len(), 0.004, 0.05);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            let mut x = 0.0;
            for (k, a) in harm.iter().enumerate() {
                x += a * (2.0 * PI * f * (k + 1) as f64 * t).sin();
            }
            x * (-decay * t).exp() * e
        })
        .collect()
}

const HARM: [f64; 3] = [1.0, 0.35, 0.15];

fn crowd(rng: &mut Rng, secs: f64, swell: bool) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let mut x: Vec<f64> = bp(&noise(rng, secs), 300.0, 2600.0)
        .iter()
        .map(|v| v * 0.6)
        .collect();
    // Many voices: amplitude-modulated bands.
    for _ in 0..6 {
        let f = rng.uniform(380.0, 1400.0);
        let rate = rng.uniform(1.5, 4.0);
        let tt = t_of(secs);
        let ph = rng.uniform(0.0, 6.0);
        let band = bp(&noise(rng, secs), f, f * 1.3);
        for i in 0..n {
            let am = 0.5 + 0.5 * (2.0 * PI * rate * tt[i] + ph).sin();
            x[i] += band[i] * am * 0.5;
        }
    }
    // Claps.
    for _ in 0..(secs * 18.0) as usize {
        let i = rng.integers(0, 1.max(n as i64 - 3000)) as usize;
        let m = (0.03 * SR) as usize;
        let c: Vec<f64> = hp(&noise(rng, 0.03), 1200.0)
            .iter()
            .enumerate()
            .take(m)
            .map(|(k, v)| v * (-(k as f64) / (0.006 * SR)).exp())
            .collect();
        let g = rng.uniform(0.3, 0.8);
        add_at(&mut x, i, &c, g);
    }
    let e: Vec<f64> = if swell {
        linspace(0.0, 3.0, n).iter().map(|v| 1f64.min(*v)).collect()
    } else {
        vec![1.0; n]
    };
    let e2 = env(n, 0.05, 0.8f64.min(secs / 3.0));
    (0..n).map(|i| x[i] * e[i] * e2[i]).collect()
}

/// A seamless loop: a whole number of firing cycles, the noise faded across
/// the seam, no envelope.
fn engine_loop(rng: &mut Rng, freq: f64, secs: f64) -> Vec<f64> {
    let cycles = 1.0f64.max((freq * secs).round_ties_even());
    let n = (secs * SR) as usize;
    let phase: Vec<f64> = (0..n).map(|i| (i as f64 * cycles) / n as f64).collect();
    let r = rng.normal_n(0.0, 0.3, n);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let p = phase[i];
            let pulse = (-((p % 1.0) * 7.0)).exp() - 0.14;
            let rough = r[i] * (-((p % 1.0) * 4.0)).exp() * 0.25;
            pulse + 0.35 * (2.0 * PI * p * 2.0).sin() + rough
        })
        .collect();
    // Filter a wrapped copy, keep the middle: the loop joins cleanly.
    let y = concat(&[x.clone(), x.clone(), x]);
    let a = lp(&y, 900.0 + freq * 6.0);
    let b = bp(&y, 1400.0, 3200.0);
    (n..2 * n).map(|i| a[i] + 0.25 * b[i]).collect()
}

fn brass(fs: &[f64], secs: f64) -> Vec<f64> {
    let t = t_of(secs);
    let mut x = vec![0.0; t.len()];
    for &f in fs {
        for d in [1.0, 1.004] {
            let saw: Vec<f64> = t.iter().map(|t| 2.0 * ((t * f * d) % 1.0) - 1.0).collect();
            for (o, v) in x.iter_mut().zip(lp(&saw, 2200.0)) {
                *o += v;
            }
        }
    }
    mul(&x, &env(t.len(), 0.03, 0.25))
}

fn main() {
    let dir = out_dir("racing");
    let mut rng = Rng::new(29);
    let r = &mut rng;
    for (k, f) in [28.0, 46.0, 66.0, 88.0].iter().enumerate() {
        let x = engine_loop(r, *f, 2.0);
        save_pcm_ogg(&dir, &format!("engine_loop_{k}.ogg"), &x, 0.8);
    }
    // A rev: the throttle opening as a player starts to march (0.7 s).
    let t = t_of(0.7);
    let f: Vec<f64> = t
        .iter()
        .map(|t| {
            (34.0
                + 52.0
                    * (clip(t / 0.35, 0.0, 1.0) * PI / 2.0).sin()
                    * (-(t - 0.35).max(0.0) * 3.0).exp())
                / SR
        })
        .collect();
    let rev: Vec<f64> = cumsum(&f)
        .iter()
        .map(|p| (-((p % 1.0) * 7.0)).exp() - 0.14 + 0.3 * (2.0 * PI * p * 2.0).sin())
        .collect();
    save(
        &dir,
        "rev.wav",
        &mul(&lp(&rev, 1700.0), &env(t.len(), 0.02, 0.25)),
        0.8,
    );
    save(&dir, "light.wav", &tone(330.0, 0.35, 6.0, &[1.0, 0.2]), 0.7);
    // Lights out: a rising engine sweep plus the crowd.
    let t = t_of(2.2);
    let f: Vec<f64> = t
        .iter()
        .map(|t| (30.0 + 60.0 * (1.0 - (-t * 1.6).exp())) / SR)
        .collect();
    let s: Vec<f64> = cumsum(&f)
        .iter()
        .map(|p| ((-((p % 1.0) * 7.0)).exp() - 0.14) + 0.3 * (2.0 * PI * p * 2.0).sin())
        .collect();
    let x = mul(&lp(&s, 1600.0), &env(t.len(), 0.02, 0.6));
    let c = crowd(r, 2.2, true);
    let x: Vec<f64> = x.iter().zip(&c).map(|(a, b)| a + 0.25 * b).collect();
    save(&dir, "lights_out.wav", &x, 0.9);
    save(
        &dir,
        "chime.wav",
        &concat(&[tone(988.0, 0.12, 8.0, &HARM), tone(1319.0, 0.5, 5.0, &HARM)]),
        0.6,
    );
    // The kerb: a rumble (tyres on the ridges, about 40 a second).
    let t = t_of(0.5);
    let nz = bp(&noise(r, 0.5), 80.0, 400.0);
    let x: Vec<f64> = t
        .iter()
        .zip(&nz)
        .map(|(t, n)| sign((2.0 * PI * 38.0 * t).sin()) * 0.6 + n)
        .collect();
    save(
        &dir,
        "kerb.wav",
        &mul(&lp(&x, 500.0), &env(t.len(), 0.02, 0.2)),
        0.7,
    );
    // Overtake: a doppler whoosh and an engine passing.
    let t = t_of(1.0);
    let f: Vec<f64> = t
        .iter()
        .map(|t| 120.0 * (1.15 - 0.3 / (1.0 + (-(t - 0.45) * 12.0).exp())) / SR)
        .collect();
    // The original made (and discarded) an engine() sound here, which drew
    // its combustion noise from the stream.
    r.normal_n(0.0, 0.3, t.len());
    let e: Vec<f64> = cumsum(&f)
        .iter()
        .map(|p| (-((p % 1.0) * 6.0)).exp() - 0.16)
        .collect();
    let eng = lp(&e, 1400.0);
    let w = bp(&noise(r, 1.0), 400.0, 3000.0);
    let x: Vec<f64> = (0..t.len())
        .map(|i| {
            let q = (t[i] - 0.45) / 0.22;
            (eng[i] * 0.8 + w[i] * 0.6) * (-(q * q)).exp()
        })
        .collect();
    save(&dir, "overtake.wav", &x, 0.8);
    let tw = t_of(0.9);
    let w: Vec<f64> = bp(&noise(r, 0.9), 250.0, 2500.0)
        .iter()
        .zip(&tw)
        .map(|(v, t)| {
            let s = (PI * t / 0.9).sin();
            v * (s * s)
        })
        .collect();
    save(&dir, "whoosh.wav", &w, 0.6);
    save(
        &dir,
        "lap.wav",
        &concat(&[
            tone(880.0, 0.12, 10.0, &[1.0]),
            vec![0.0; (0.06 * SR) as usize],
            tone(1175.0, 0.3, 7.0, &[1.0]),
        ]),
        0.6,
    );
    save(
        &dir,
        "best.wav",
        &concat(&[
            tone(784.0, 0.13, 6.0, &HARM),
            tone(988.0, 0.13, 6.0, &HARM),
            tone(1568.0, 0.7, 3.0, &HARM),
        ]),
        0.65,
    );
    // Finish: brass-like stabs (detuned saws through a low-pass), then a chord.
    let gap = vec![0.0; (0.04 * SR) as usize];
    let fan = concat(&[
        brass(&[523.0, 659.0], 0.18),
        gap.clone(),
        brass(&[587.0, 740.0], 0.18),
        gap,
        brass(&[659.0, 784.0, 988.0], 1.1),
    ]);
    save(&dir, "finish.wav", &fan, 0.7);
    save(&dir, "cheer.wav", &crowd(r, 3.5, true), 0.8);
    let t = t_of(0.35);
    let b = lp(&noise(r, 0.35), 180.0);
    let bump: Vec<f64> = (0..t.len())
        .map(|i| {
            b[i] * (-t[i] * 14.0).exp()
                + 0.5 * (2.0 * PI * 70.0 * t[i]).sin() * (-t[i] * 18.0).exp()
        })
        .collect();
    save(&dir, "bump.wav", &bump, 0.8);
    let t = t_of(0.7);
    let f: Vec<f64> = t
        .iter()
        .map(|t| (1900.0 + 140.0 * (2.0 * PI * 11.0 * t).sin()) / SR)
        .collect();
    let nz = bp(&noise(r, 0.7), 1500.0, 3500.0);
    let sq: Vec<f64> = cumsum(&f)
        .iter()
        .zip(&nz)
        .map(|(c, n)| (2.0 * PI * c).sin() * 0.4 + n)
        .collect();
    save(
        &dir,
        "screech.wav",
        &mul(&sq, &env(t.len(), 0.03, 0.3)),
        0.5,
    );
    make_music(&dir, r);
}

fn make_music(dir: &Path, r: &mut Rng) {
    let bpm = 124.0;
    let beat = 60.0 / bpm;
    let bars = 32usize;
    let secs = (bars * 4) as f64 * beat;
    let n = (secs * SR) as usize;
    let mut x = vec![0.0; n];
    // A minor: Am, F, C, G (two bars each).
    let prog = [
        [220.0, 261.6, 329.6],
        [174.6, 220.0, 261.6],
        [261.6, 329.6, 392.0],
        [196.0, 246.9, 293.7],
    ];
    let put = |x: &mut Vec<f64>, sig: &[f64], at: f64| add_at(x, (at * SR) as usize, sig, 1.0);
    let tk = t_of(0.25);
    let kick: Vec<f64> = linspace(120.0, 45.0, (0.25 * SR) as usize)
        .iter()
        .map(|f| f / SR)
        .collect::<Vec<f64>>();
    let kick: Vec<f64> = cumsum(&kick)
        .iter()
        .zip(&tk)
        .map(|(c, t)| (2.0 * PI * c).sin() * (-t * 14.0).exp())
        .collect();
    let th = t_of(0.05);
    let hat: Vec<f64> = hp(&noise(r, 0.05), 7000.0)
        .iter()
        .zip(&th)
        .map(|(v, t)| v * (-t * 70.0).exp())
        .collect();
    let ts = t_of(0.2);
    let sn = bp(&noise(r, 0.2), 1500.0, 6000.0);
    let snare: Vec<f64> = (0..ts.len())
        .map(|i| (sn[i] * 0.7 + (2.0 * PI * 190.0 * ts[i]).sin() * 0.4) * (-ts[i] * 20.0).exp())
        .collect();
    let scale = |s: &[f64], g: f64| -> Vec<f64> { s.iter().map(|v| v * g).collect() };
    for b in 0..bars * 4 {
        let at = b as f64 * beat;
        let bar = b / 4;
        let section = bar / 8;
        put(&mut x, &scale(&kick, 0.9), at);
        if (b % 4 == 1 || b % 4 == 3) && section > 0 {
            put(&mut x, &scale(&snare, 0.45), at);
        }
        for h in 0..2 {
            put(
                &mut x,
                &scale(&hat, if h == 1 { 0.25 } else { 0.15 }),
                at + h as f64 * beat / 2.0,
            );
        }
        let chord = prog[(bar / 2) % 4];
        // Bass: eighth notes on the root, an octave down.
        for e in 0..2 {
            let t = t_of(beat / 2.0);
            let f = chord[0] / 2.0;
            let saw: Vec<f64> = t.iter().map(|t| 2.0 * ((t * f) % 1.0) - 1.0).collect();
            let en = env(t.len(), 0.005, 0.03);
            let bass: Vec<f64> = lp(&saw, 500.0)
                .iter()
                .enumerate()
                .map(|(i, v)| v * (-t[i] * 4.0).exp() * en[i] * 0.35)
                .collect();
            put(&mut x, &bass, at + e as f64 * beat / 2.0);
        }
        if b % 8 == 0 {
            let t = t_of(beat * 8.0);
            let en = env(t.len(), 0.5, 0.8);
            let g = if section != 2 { 0.12 } else { 0.2 };
            let pad: Vec<f64> = t
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut p = 0.0;
                    for f in chord {
                        p += (2.0 * PI * f * t + (2.0 * PI * 0.3 * t).sin()).sin();
                    }
                    p / 3.0 * en[i] * g
                })
                .collect();
            put(&mut x, &pad, at);
        }
        // A plucked arpeggio in the second half.
        if section >= 2 {
            let f = chord[(b * 3) % 3] * 2.0;
            put(
                &mut x,
                &scale(&tone(f, beat * 0.9, 5.0, &[1.0, 0.3]), 0.12),
                at + beat / 2.0,
            );
        }
    }
    // A gentle fade at the ends so the loop joins.
    let x = mul(&x, &env(n, 0.02, 0.02));
    save_pcm_ogg(dir, "music.ogg", &x, 0.85);
    println!("music.ogg: {secs:.1} s");
}
