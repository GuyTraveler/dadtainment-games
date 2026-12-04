//! Synthesizes Pet Pals' sounds and music into
//! game-modules/pet-pals/assets/ (16-bit mono WAV). Like the other games'
//! generators, everything is made from code (no samples), so it is ours to
//! ship. Every sound is soft and happy: the animals only ever sound pleased.
//!
//! - yip.wav: the puppy's soft happy yip (two little rising chirps).
//! - meow.wav: the kitten's small meow (a gliding voice through moving
//!   vowel formants).
//! - purr.wav: the kitten's purr (a low rumble).
//! - squeak.wav: the bunny's tiny happy squeak.
//! - wheek.wav: the guinea pig's "wheek wheek" (a rising whistle, twice).
//! - peep.wav: the duckling's peep-peep.
//! - heartbeat.wav: a gentle lub-dub (the stethoscope).
//! - chime.wav: a soft rising bell arpeggio ("all better!").
//! - sparkle.wav: a little tinkle (a step done).
//! - scrub.wav, shower.wav, dryer.wav, brush.wav: suds, water, warm air,
//!   bristles.
//! - munch.wav: little crunchy bites.
//! - toss.wav: the ball's whoosh.
//! - music.wav: a gentle garden loop (F major, 92 bpm): plucked ukulele
//!   chords, a soft bass, a glockenspiel tune in the second half. Seamless,
//!   at 22.05 kHz.
//! - birds.wav: Pet Paradise's meadow: soft birdsong (little whistled
//!   phrases, a trill, a far-off dove), a seamless loop.
//! - water.wav: Pet Paradise's pond and stream: a gentle babble with little
//!   bubbles, a seamless loop.
//!
//! usage: cargo run --release --bin pet_pals_sounds [-- --out DIR]
//!   ONLY=birds.wav,water.wav cargo run --release --bin pet_pals_sounds
//!   (writes only those; the rest come out the same either way)
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const MR: f64 = 22050.0;
const AR: f64 = 22050.0;
const BPM: f64 = 92.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

fn save(dir: &Path, name: &str, x: &[f64], rate: f64, gain: f64) {
    if let Ok(only) = std::env::var("ONLY") {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            return;
        }
    }
    save_wav(dir, name, &normalize(x, gain), rate as u32);
}

fn env(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    env_ar(n, rate, attack, release, curve)
}

/// Rises, then falls smoothly to nothing (a sung note).
fn bell_env(n: usize, rate: f64, attack: f64) -> Vec<f64> {
    let a = 1.max((attack * rate) as usize);
    let mut e: Vec<f64> = (0..n)
        .map(|i| (PI * (i as f64 / n as f64)).sin().powf(0.6))
        .collect();
    for (i, v) in linspace(0.0, 1.0, a).iter().enumerate() {
        e[i] *= v;
    }
    e
}

fn secs(s: f64) -> Vec<f64> {
    t(s, SR)
}

fn silence(s: f64) -> Vec<f64> {
    vec![0.0; (s * SR) as usize]
}

/// A formant: a per-sample (or fixed) centre frequency and width.
enum F {
    Fixed(f64),
    Track(Vec<f64>),
}

impl F {
    fn at(&self, i: usize) -> f64 {
        match self {
            F::Fixed(v) => *v,
            F::Track(v) => v[i],
        }
    }
}

/// A voiced sound: harmonics of the gliding pitch `f0` (per sample), shaped
/// by formants (per-sample centre frequencies, widths).
fn voice(f0: &[f64], formants: &[(F, f64)], rate: f64, harmonics: usize) -> Vec<f64> {
    let phase: Vec<f64> = cumsum(f0).iter().map(|c| 2.0 * PI * c / rate).collect();
    let mut out = vec![0.0; f0.len()];
    for h in 1..=harmonics {
        let hf = h as f64;
        let div = hf.powf(0.6);
        for i in 0..f0.len() {
            let fh = f0[i] * hf;
            let mut gain = 0.0;
            for (centre, width) in formants {
                let q = (fh - centre.at(i)) / width;
                gain += (-(q * q)).exp();
            }
            out[i] += (hf * phase[i]).sin() * gain / div;
        }
    }
    out
}

fn yip(length: f64, lo: f64, hi: f64) -> Vec<f64> {
    let t = secs(length);
    let u: Vec<f64> = t.iter().map(|t| t / length).collect();
    let f0: Vec<f64> = u
        .iter()
        .map(|u| lo + (hi - lo) * (PI * clip(u * 1.2, 0.0, 1.0)).sin().powf(0.8))
        .collect();
    let f1: Vec<f64> = u.iter().map(|u| 1400.0 + 600.0 * u).collect();
    let f = voice(
        &f0,
        &[(F::Track(f1), 500.0), (F::Fixed(2800.0), 700.0)],
        SR,
        14,
    );
    mul(&f, &bell_env(t.len(), SR, 0.008))
}

fn chirp(length: f64, f_a: f64, f_b: f64, vib: f64) -> Vec<f64> {
    let t = secs(length);
    let f: Vec<f64> = t
        .iter()
        .map(|t| f_a + (f_b - f_a) * (t / length) + vib * (2.0 * PI * 28.0 * t).sin())
        .collect();
    let c = cumsum(&f);
    let e = bell_env(t.len(), SR, 0.005);
    (0..t.len())
        .map(|i| ((2.0 * PI * c[i] / SR).sin() + 0.25 * (4.0 * PI * c[i] / SR).sin()) * e[i])
        .collect()
}

fn thump(f: f64, length: f64) -> Vec<f64> {
    let t = secs(length);
    let fr: Vec<f64> = t
        .iter()
        .map(|t| f * (1.0 + 0.6 * (-t * 30.0).exp()))
        .collect();
    mul(
        &phase_sin(&fr, SR),
        &env(t.len(), SR, 0.004, length * 0.5, 4.0),
    )
}

fn bell(f: f64, length: f64) -> Vec<f64> {
    let t = secs(length);
    let e = env(t.len(), SR, 0.003, length * 0.5, 3.5);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            let mut x = 0.0;
            for (m, a) in [(1.0, 1.0), (2.0, 0.3), (3.0, 0.12)] {
                x += (2.0 * PI * f * m * t).sin() * a;
            }
            x * e
        })
        .collect()
}

fn sin2_window(t: &[f64]) -> Vec<f64> {
    let last = t[t.len() - 1];
    t.iter()
        .map(|t| {
            let s = (PI * t / last).sin();
            s * s
        })
        .collect()
}

fn note(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// A plucked string (Karplus-Strong): the ukulele.
fn pluck(rng: &mut Rng, freq: f64, length: f64) -> Vec<f64> {
    let n = (length * MR) as usize;
    let period = 2.max((MR / freq) as usize);
    let mut buf = rng.uniform_n(-1.0, 1.0, period);
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        *o = buf[i % period];
        buf[i % period] = 0.5 * (buf[i % period] + buf[(i + 1) % period]) * 0.996;
    }
    mul(&out, &env(n, MR, 0.002, length * 0.7, 2.0))
}

fn glock(freq: f64, length: f64) -> Vec<f64> {
    let t = arange_t((length * MR) as usize, MR);
    let e = env(t.len(), MR, 0.002, length * 0.5, 3.0);
    t.iter()
        .zip(&e)
        .map(|(t, e)| {
            ((2.0 * PI * freq * t).sin()
                + 0.25 * (2.0 * PI * freq * 2.76 * t).sin() * (-t * 8.0).exp())
                * e
        })
        .collect()
}

/// A loop: its last `fade` seconds crossfaded into its start.
fn seamless(x: &[f64], rate: f64, fade: f64) -> Vec<f64> {
    let n = (fade * rate) as usize;
    let len = x.len();
    let w = linspace(0.0, 1.0, n);
    let mut out: Vec<f64> = (0..n)
        .map(|i| x[len - n + i] * (1.0 - w[i]) + x[i] * w[i])
        .collect();
    out.extend_from_slice(&x[n..len - n]);
    out
}

/// A soft bird whistle gliding from f_a to f_b.
fn whistle(f_a: f64, f_b: f64, length: f64, vib: f64, rate: f64) -> Vec<f64> {
    let t = arange_t((length * rate) as usize, rate);
    let u: Vec<f64> = t.iter().map(|t| t / length).collect();
    let f: Vec<f64> = (0..t.len())
        .map(|i| f_a + (f_b - f_a) * u[i] + vib * (2.0 * PI * 28.0 * t[i]).sin() * f_a * 0.03)
        .collect();
    let c = cumsum(&f);
    (0..t.len())
        .map(|i| {
            ((2.0 * PI * c[i] / rate).sin() + 0.15 * (4.0 * PI * c[i] / rate).sin())
                * (PI * u[i]).sin().powf(1.5)
        })
        .collect()
}

fn birds(amb: &mut Rng, length: f64, rate: f64) -> Vec<f64> {
    let mut out = vec![0.0; (length * rate) as usize];
    let put = |out: &mut Vec<f64>, sig: &[f64], at: f64, gain: f64| {
        let len = out.len();
        let i = (at * rate) as usize % len;
        let n = sig.len().min(len - i);
        for k in 0..n {
            out[i + k] += sig[k] * gain;
        }
        for k in n..sig.len() {
            out[k - n] += sig[k] * gain;
        }
    };
    let mut t = 0.3;
    while t < length {
        let kind = amb.integers(0, 4);
        if kind == 0 {
            // "tee-oo, tee-oo": a little falling pair, twice.
            let f = amb.uniform(2600.0, 3400.0);
            for k in 0..2 {
                let k = k as f64;
                put(
                    &mut out,
                    &whistle(f, f * 0.72, 0.12, 0.0, rate),
                    t + k * 0.32,
                    0.5,
                );
                put(
                    &mut out,
                    &whistle(f * 0.9, f * 0.7, 0.1, 0.0, rate),
                    t + k * 0.32 + 0.14,
                    0.4,
                );
            }
            t += amb.uniform(1.4, 2.6);
        } else if kind == 1 {
            // A quick rising trill.
            let f = amb.uniform(3000.0, 3800.0);
            for k in 0..7 {
                let k = k as f64;
                put(
                    &mut out,
                    &whistle(f + k * 60.0, f + 300.0 + k * 60.0, 0.045, 0.0, rate),
                    t + k * 0.06,
                    0.32,
                );
            }
            t += amb.uniform(1.2, 2.2);
        } else if kind == 2 {
            // A far-off dove: "coo-COO-coo", low and soft.
            for (k, (a, b, g)) in [
                (520.0, 560.0, 0.18),
                (560.0, 500.0, 0.26),
                (500.0, 470.0, 0.16),
            ]
            .iter()
            .enumerate()
            {
                let w = lowpass(&whistle(*a, *b, 0.32, 0.0, rate), 1200.0, rate, 2);
                put(&mut out, &w, t + k as f64 * 0.42, *g);
            }
            t += amb.uniform(2.5, 3.5);
        } else {
            // A chirp or two from another bird.
            let f = amb.uniform(4000.0, 5200.0);
            put(&mut out, &whistle(f, f * 1.2, 0.06, 1.0, rate), t, 0.3);
            put(
                &mut out,
                &whistle(f * 1.1, f * 0.9, 0.07, 1.0, rate),
                t + 0.12,
                0.25,
            );
            t += amb.uniform(0.8, 1.6);
        }
    }
    // A whisper of breeze under it.
    let breeze = lowpass(&amb.standard_normal_n(out.len()), 500.0, rate, 2);
    let hp = highpass(&out, 900.0, rate, 2);
    let mixed: Vec<f64> = hp.iter().zip(&breeze).map(|(a, b)| a + b * 0.03).collect();
    seamless(&mixed, rate, 1.0)
}

fn water(amb: &mut Rng, length: f64, rate: f64) -> Vec<f64> {
    let n = (length * rate) as usize;
    let t = arange_t(n, rate);
    // The babble: noise in the water's band, swelling slowly.
    let babble = bandpass(&amb.standard_normal_n(n), 250.0, 2200.0, rate, 2);
    let mut out: Vec<f64> = (0..n)
        .map(|i| {
            let s =
                0.6 + 0.4 * (2.0 * PI * 0.21 * t[i]).sin() * (2.0 * PI * 0.13 * t[i] + 1.0).sin();
            babble[i] * s * 0.35
        })
        .collect();
    // Little bubbles: short rising blips.
    for _ in 0..(length * 9.0) as usize {
        let at = amb.uniform(0.0, length - 0.1);
        let f = amb.uniform(500.0, 1400.0);
        let m = (0.06 * rate) as usize;
        let u = arange_t(m, rate);
        let fr: Vec<f64> = u.iter().map(|u| f * (1.0 + 2.5 * u / 0.06)).collect();
        let blip: Vec<f64> = phase_sin(&fr, rate)
            .iter()
            .zip(&u)
            .map(|(s, u)| s * (-u / 0.018).exp())
            .collect();
        let i = (at * rate) as usize;
        let g = amb.uniform(0.15, 0.4);
        add_at(&mut out, i, &blip, g);
    }
    seamless(&lowpass(&out, 3000.0, rate, 2), rate, 1.0)
}

fn main() {
    let dir = out_dir("pet-pals");
    let mut rng = Rng::new(23);
    let r = &mut rng;

    // --- The animals ------------------------------------------------------
    save(
        &dir,
        "yip.wav",
        &[
            yip(0.16, 620.0, 980.0),
            silence(0.07),
            yip(0.14, 680.0, 1050.0),
        ]
        .concat(),
        SR,
        0.7,
    );

    let t = secs(0.62);
    let last = t[t.len() - 1];
    let u: Vec<f64> = t.iter().map(|t| t / last).collect();
    let f0: Vec<f64> = u
        .iter()
        .map(|u| 520.0 + 260.0 * (PI * clip(u * 1.1, 0.0, 1.0)).sin() - 60.0 * u)
        .collect();
    let f1: Vec<f64> = u.iter().map(|u| 700.0 + 700.0 * (PI * u).sin()).collect();
    let f2: Vec<f64> = u.iter().map(|u| 1900.0 - 500.0 * u).collect();
    let v = voice(
        &f0,
        &[
            (F::Track(f1), 260.0),
            (F::Track(f2), 400.0),
            (F::Fixed(3200.0), 600.0),
        ],
        SR,
        14,
    );
    save(
        &dir,
        "meow.wav",
        &mul(&v, &bell_env(t.len(), SR, 0.04)),
        SR,
        0.65,
    );

    let t = secs(1.3);
    let last = t[t.len() - 1];
    let lp = lowpass(&r.standard_normal_n(t.len()), 260.0, SR, 2);
    let be = bell_env(t.len(), SR, 0.1);
    let purr: Vec<f64> = (0..t.len())
        .map(|i| {
            let rumble = lp[i] * (0.55 + 0.45 * (2.0 * PI * 24.0 * t[i]).sin());
            let breath = 0.6 + 0.4 * (PI * t[i] / last).sin();
            rumble * breath * be[i]
        })
        .collect();
    save(&dir, "purr.wav", &purr, SR, 0.6);

    save(
        &dir,
        "squeak.wav",
        &[
            chirp(0.07, 1500.0, 1900.0, 0.0),
            silence(0.05),
            chirp(0.06, 1600.0, 2000.0, 0.0),
        ]
        .concat(),
        SR,
        0.45,
    );
    save(
        &dir,
        "wheek.wav",
        &[
            chirp(0.26, 1100.0, 2300.0, 60.0),
            silence(0.08),
            chirp(0.3, 1200.0, 2500.0, 60.0),
        ]
        .concat(),
        SR,
        0.5,
    );
    save(
        &dir,
        "peep.wav",
        &[
            chirp(0.09, 3100.0, 2600.0, 0.0),
            silence(0.07),
            chirp(0.1, 3200.0, 2700.0, 0.0),
        ]
        .concat(),
        SR,
        0.45,
    );

    // --- The vet and the salon ----------------------------------------------
    let second: Vec<f64> = thump(56.0, 0.14).iter().map(|v| 0.7 * v).collect();
    save(
        &dir,
        "heartbeat.wav",
        &[thump(62.0, 0.14), silence(0.06), second].concat(),
        SR,
        0.8,
    );

    let mut chime = vec![0.0; (1.4 * SR) as usize];
    for (k, f) in [523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
        let b = bell(*f, 1.0);
        add_at(&mut chime, (k as f64 * 0.11 * SR) as usize, &b, 1.0);
    }
    save(&dir, "chime.wav", &chime, SR, 0.6);

    let mut sparkle = vec![0.0; (0.6 * SR) as usize];
    for (k, f) in [1760.0, 2349.0, 2637.0, 3136.0].iter().enumerate() {
        let b = bell(*f, 0.35);
        add_at(
            &mut sparkle,
            (k as f64 * 0.05 * SR) as usize,
            &b,
            0.8f64.powf(k as f64),
        );
    }
    save(&dir, "sparkle.wav", &sparkle, SR, 0.45);

    let t = secs(0.5);
    let n = t.len();
    let sq = bandpass(&r.standard_normal_n(n), 500.0, 2200.0, SR, 2);
    let hits = r.random_n(n);
    let amp = r.uniform_n(0.5, 1.0, n);
    let pops: Vec<f64> = hits
        .iter()
        .zip(&amp)
        .map(|(h, a)| if *h < 0.0015 { *a } else { 0.0 })
        .collect();
    let pops = highpass(&pops, 2500.0, SR, 2);
    let be = bell_env(n, SR, 0.03);
    let scrub: Vec<f64> = (0..n)
        .map(|i| (sq[i] * (0.5 + 0.5 * (2.0 * PI * 6.0 * t[i]).sin().abs()) + pops[i]) * be[i])
        .collect();
    save(&dir, "scrub.wav", &scrub, SR, 0.4);

    let t = secs(0.9);
    let s = lowpass(
        &highpass(&r.standard_normal_n(t.len()), 1500.0, SR, 2),
        9000.0,
        SR,
        2,
    );
    save(
        &dir,
        "shower.wav",
        &mul(&s, &bell_env(t.len(), SR, 0.05)),
        SR,
        0.35,
    );

    let t = secs(0.9);
    let s = bandpass(&r.standard_normal_n(t.len()), 250.0, 1400.0, SR, 2);
    let be = bell_env(t.len(), SR, 0.08);
    let dryer: Vec<f64> = (0..t.len())
        .map(|i| s[i] * (1.0 + 0.15 * (2.0 * PI * 90.0 * t[i]).sin()) * be[i])
        .collect();
    save(&dir, "dryer.wav", &dryer, SR, 0.35);

    let t = secs(0.35);
    let s = bandpass(&r.standard_normal_n(t.len()), 2500.0, 7000.0, SR, 2);
    save(&dir, "brush.wav", &mul(&s, &sin2_window(&t)), SR, 0.35);

    let mut bites = vec![0.0; (0.45 * SR) as usize];
    for k in 0..3 {
        let n = (0.06 * SR) as usize;
        let b = mul(
            &bandpass(&r.standard_normal_n(n), 1200.0, 5000.0, SR, 2),
            &env(n, SR, 0.002, 0.025, 4.0),
        );
        add_at(
            &mut bites,
            (k as f64 * 0.14 * SR) as usize,
            &b,
            1.0 - 0.2 * k as f64,
        );
    }
    save(&dir, "munch.wav", &bites, SR, 0.45);

    let t = secs(0.4);
    let s = bandpass(&r.standard_normal_n(t.len()), 300.0, 2000.0, SR, 2);
    save(&dir, "toss.wav", &mul(&s, &sin2_window(&t)), SR, 0.5);

    // --- Music (22.05 kHz) --------------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut mix = Loop::new(total);
    let at = |beats: f64| (beats * BEAT * MR) as usize;
    // F C Dm Bb, twice.
    let chords: [(i32, [i32; 3]); 4] = [
        (53, [0, 4, 7]),
        (48, [4, 7, 12]),
        (50, [3, 7, 12]),
        (46, [4, 7, 12]),
    ];
    let strum = [0.0, 1.0, 1.5, 2.5, 3.0];
    for bar in 0..BARS {
        let (root, tones) = chords[bar % 4];
        let bar4 = (bar * 4) as f64;
        for a in strum {
            for (k, tone) in tones.iter().enumerate() {
                let p = pluck(r, note(root + 12 + tone), 0.6);
                mix.place(&p, at(bar4 + a + k as f64 * 0.02), 0.16);
            }
        }
        for (b, m) in [root - 12, root - 5].iter().enumerate() {
            let t = arange_t((1.6 * BEAT * MR) as usize, MR);
            let f = note(*m);
            let tone: Vec<f64> = t.iter().map(|t| (2.0 * PI * f * t).sin()).collect();
            mix.place(
                &mul(&tone, &env(t.len(), MR, 0.01, 0.8 * BEAT, 2.0)),
                at(bar4 + (b * 2) as f64),
                0.32,
            );
        }
        for b in [1.0, 3.0] {
            let n = (0.06 * MR) as usize;
            let h = mul(
                &bandpass(&r.standard_normal_n(n), 2000.0, 7000.0, MR, 2),
                &env(n, MR, 0.002, 0.03, 3.0),
            );
            mix.place(&h, at(bar4 + b), 0.04);
        }
        if bar >= 4 {
            let tune: &[(f64, i32, f64)] = match bar {
                4 => &[(0.0, 77, 1.0), (1.0, 81, 1.0), (2.0, 84, 2.0)],
                5 => &[(0.0, 79, 1.0), (1.0, 76, 1.0), (2.0, 72, 2.0)],
                6 => &[
                    (0.0, 74, 1.0),
                    (1.0, 77, 1.0),
                    (2.0, 81, 1.0),
                    (3.0, 79, 1.0),
                ],
                _ => &[(0.0, 77, 1.5), (1.5, 76, 0.5), (2.0, 77, 2.0)],
            };
            for &(a, m, length) in tune {
                mix.place(&glock(note(m), length * BEAT + 0.3), at(bar4 + a), 0.12);
            }
        }
    }
    save(
        &dir,
        "music.wav",
        &mix.wrapped(|x| lowpass(x, 7000.0, MR, 2)),
        MR,
        0.5,
    );

    // --- Pet Paradise's ambience (appended: the sounds above come out the same)
    let mut amb = Rng::new(91);
    save(&dir, "birds.wav", &birds(&mut amb, 16.0, AR), AR, 0.6);
    save(&dir, "water.wav", &water(&mut amb, 10.0, AR), AR, 0.6);
}
