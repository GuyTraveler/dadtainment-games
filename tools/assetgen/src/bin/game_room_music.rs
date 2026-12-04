//! Synthesises Leisure Lounge's music (original, no samples) into
//! game-modules/game-room/assets/music.ogg: a warm 60s rec-room lounge loop
//! for the lounge (menu and every game), kept low under the play.
//!
//! - 108 bpm, swung eighths, C major, 32 bars (an A and a B section of 16),
//!   seamless (the tails of the last bar wrap round to the start).
//! - A walking upright bass, brushed snare on 2 and 4 with a soft ride, a
//!   vibraphone comping the chords (Cmaj7 Am7 Dm7 G7, a ii-V turnaround at
//!   the end), and a twangy, reverb-y lead playing a simple tune twice (the
//!   second time an octave's colour higher).
//! - Mono 32 kHz, about 71 s, encoded straight to Ogg Vorbis (quality 0.4,
//!   the old `ffmpeg -q:a 4` step). `--wav` also writes music.wav.
//!
//! usage: cargo run --release --bin game_room_music [-- --out DIR] [--wav]
//! (from tools/assetgen)

use std::f64::consts::PI;

use assetgen::*;

const SR: f64 = 32000.0;
const BPM: f64 = 108.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 32;

fn midi(m: i32) -> f64 {
    440.0 * 2f64.powf((m - 69) as f64 / 12.0)
}

/// Swung eighths: an off-beat lands two thirds of the way.
fn swing(beat: f64) -> f64 {
    let whole = beat.floor();
    let frac = beat - whole;
    whole
        + if (frac - 0.5).abs() < 1e-6 {
            0.66
        } else {
            frac
        }
}

struct Song {
    buf: Vec<f64>,
}

impl Song {
    /// Adds `sig` at `beat`, wrapping round the loop's end.
    fn place(&mut self, sig: &[f64], beat: f64, gain: f64) {
        let n = self.buf.len();
        let start = (swing(beat) * BEAT * SR).round_ties_even() as usize % n;
        for (i, v) in sig.iter().enumerate() {
            self.buf[(start + i) % n] += v * gain;
        }
    }
}

fn env(n: usize, attack: f64, decay: f64) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            1f64.min(t / attack.max(1e-4)) * (-t / decay).exp()
        })
        .collect()
}

fn lowpass(x: &[f64], fc: f64) -> Vec<f64> {
    let a = 1.0 - (-2.0 * PI * fc / SR).exp();
    let mut acc = 0.0;
    x.iter()
        .map(|v| {
            acc += a * (v - acc);
            acc
        })
        .collect()
}

fn bass(m: i32, secs: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let f = midi(m);
    let e = env(n, 0.006, 0.45);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            ((2.0 * PI * f * t).sin()
                + 0.35 * (4.0 * PI * f * t).sin()
                + 0.12 * (6.0 * PI * f * t).sin())
                * e[i]
        })
        .collect()
}

fn vibe(ms: &[i32], secs: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let e = env(n, 0.004, 0.9);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let trem = 1.0 + 0.25 * (2.0 * PI * 5.2 * t).sin();
            let mut x = 0.0;
            for &m in ms {
                x += (2.0 * PI * midi(m) * t).sin()
                    + 0.25 * (2.0 * PI * 4.0 * midi(m) * t).sin() * (-t / 0.08).exp();
            }
            x * e[i] * trem / ms.len() as f64
        })
        .collect()
}

fn lead(m: i32, secs: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let f: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            midi(m) * (1.0 + 0.004 * (2.0 * PI * 5.5 * t).sin() * 1f64.min(t / 0.25))
        })
        .collect();
    let x: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| {
            let ph = 2.0 * PI * c / SR;
            let mut x = 0.0;
            for k in 1..7 {
                let k = k as f64;
                x += (k * ph).sin() / k.powf(1.3);
            }
            x
        })
        .collect();
    mul(&lowpass(&x, 2600.0), &env(n, 0.01, 0.6))
}

fn brush(rng: &mut Rng, secs: f64, level: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let a = lowpass(&rng.standard_normal_n(n), 3500.0);
    let b = lowpass(&rng.standard_normal_n(n), 300.0);
    let e = env(n, 0.004, 0.09);
    (0..n).map(|i| (a[i] - b[i] * 0.5) * e[i] * level).collect()
}

fn ride(rng: &mut Rng, level: f64) -> Vec<f64> {
    let n = (0.25 * SR) as usize;
    let a = rng.standard_normal_n(n);
    let b = lowpass(&rng.standard_normal_n(n), 5000.0);
    let e = env(n, 0.001, 0.07);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let x =
                a[i] - b[i] + 0.3 * (2.0 * PI * 3100.0 * t).sin() * (2.0 * PI * 4700.0 * t).sin();
            x * e[i] * level
        })
        .collect()
}

fn kick() -> Vec<f64> {
    let n = (0.3 * SR) as usize;
    let f: Vec<f64> = (0..n)
        .map(|i| 55.0 + 60.0 * (-(i as f64 / SR) / 0.03).exp())
        .collect();
    mul(&phase_sin(&f, SR), &env(n, 0.002, 0.12))
}

type Change = (i32, [i32; 4], [i32; 4]);

// The changes, a bar each: (root, chord tones for the vibes, walking line)
const CHANGES: [Change; 4] = [
    (48, [64, 67, 71, 74], [48, 52, 55, 57]), // Cmaj7
    (45, [64, 67, 69, 72], [45, 48, 52, 55]), // Am7
    (50, [65, 69, 72, 74], [50, 53, 57, 55]), // Dm7
    (43, [65, 67, 71, 74], [43, 47, 50, 52]), // G7
];
const TURN: [([i32; 4], [i32; 2]); 2] =
    [([65, 69, 72, 74], [50, 53]), ([65, 67, 71, 74], [43, 47])];

// The B section (bars 16-31): a lift to the IV and a ii-V home, a lighter
// feel (no kick on 1, the ride on every off-beat).
const CHANGES_B: [Change; 8] = [
    (53, [64, 69, 72, 76], [53, 57, 60, 57]), // Fmaj7
    (53, [63, 68, 72, 74], [53, 56, 60, 62]), // Fm6
    (52, [62, 67, 71, 74], [52, 55, 59, 62]), // Em7
    (45, [61, 67, 69, 73], [45, 49, 52, 55]), // A7
    (50, [65, 69, 72, 76], [50, 53, 57, 60]), // Dm7
    (43, [65, 67, 71, 74], [43, 47, 50, 53]), // G7
    (48, [64, 67, 71, 74], [48, 52, 55, 59]), // Cmaj7
    (45, [64, 67, 69, 72], [45, 48, 52, 54]), // Am7
];

// The tune: an easy, singable line over the changes (twice; the second time
// a little busier and higher).
const TUNE: [(f64, i32, f64); 29] = [
    (0.0, 76, 1.5),
    (1.5, 74, 0.5),
    (2.0, 72, 1.0),
    (3.0, 67, 1.0),
    (4.0, 69, 1.5),
    (5.5, 72, 0.5),
    (6.0, 76, 2.0),
    (8.0, 77, 1.0),
    (9.0, 76, 0.5),
    (9.5, 74, 0.5),
    (10.0, 72, 1.0),
    (11.0, 69, 1.0),
    (12.0, 71, 1.5),
    (13.5, 74, 0.5),
    (14.0, 79, 2.0),
    (16.0, 76, 1.0),
    (17.0, 79, 1.0),
    (18.0, 81, 1.0),
    (19.0, 79, 1.0),
    (20.0, 76, 1.5),
    (21.5, 74, 0.5),
    (22.0, 72, 2.0),
    (24.0, 74, 1.0),
    (25.0, 77, 1.0),
    (26.0, 81, 1.0),
    (27.0, 79, 0.5),
    (27.5, 77, 0.5),
    (28.0, 74, 1.0),
    (29.0, 71, 1.0),
];
const TUNE_END: (f64, i32, f64) = (30.0, 67, 2.0);

// The B tune: the vibraphone takes it (bell-like), the twang answers.
const TUNE_B: [(f64, i32, f64); 27] = [
    (0.0, 72, 1.0),
    (1.0, 76, 1.0),
    (2.0, 79, 2.0),
    (4.0, 80, 1.0),
    (5.0, 79, 0.5),
    (5.5, 77, 0.5),
    (6.0, 75, 2.0),
    (8.0, 74, 1.0),
    (9.0, 76, 1.0),
    (10.0, 79, 1.5),
    (11.5, 78, 0.5),
    (12.0, 76, 1.0),
    (13.0, 73, 1.0),
    (14.0, 69, 2.0),
    (16.0, 74, 1.0),
    (17.0, 77, 1.0),
    (18.0, 81, 2.0),
    (20.0, 79, 1.0),
    (21.0, 77, 0.5),
    (21.5, 74, 0.5),
    (22.0, 71, 2.0),
    (24.0, 72, 1.5),
    (25.5, 74, 0.5),
    (26.0, 76, 1.0),
    (27.0, 79, 1.0),
    (28.0, 76, 2.0),
    (30.0, 72, 2.0),
];
const ANSWER: [(f64, i32, f64); 5] = [
    (3.0, 67, 1.0),
    (7.0, 70, 1.0),
    (15.0, 64, 1.0),
    (23.0, 65, 1.0),
    (31.0, 67, 1.0),
];

fn main() {
    let dir = out_dir("game-room");
    let mut rng = Rng::new(11);
    let n = (BARS as f64 * 4.0 * BEAT * SR).round_ties_even() as usize;
    let mut song = Song { buf: vec![0.0; n] };

    for bar in 0..BARS {
        let b0 = (bar * 4) as f64;
        let b_section = bar >= 16;
        let (_root, chord, walk) = if b_section {
            CHANGES_B[(bar - 16) % 8]
        } else {
            CHANGES[bar % 4]
        };
        // The end of each section: a quick ii-V back to the top.
        if bar == 15 || bar == BARS - 1 {
            for (half, (ch, w)) in TURN.iter().enumerate() {
                for (k, m) in w.iter().enumerate() {
                    song.place(&bass(*m, BEAT * 1.0), b0 + (half * 2 + k) as f64, 0.55);
                }
                song.place(&vibe(ch, BEAT * 1.6), b0 + (half * 2) as f64 + 0.5, 0.22);
            }
        } else {
            for (k, m) in walk.iter().enumerate() {
                song.place(&bass(*m, BEAT * 1.0), b0 + k as f64, 0.55);
            }
            song.place(&vibe(&chord, BEAT * 1.4), b0 + 0.5, 0.22);
            song.place(&vibe(&chord, BEAT * 1.4), b0 + 2.5, 0.18);
        }
        // Drums: a soft kick on 1 (A only), brushes on 2 and 4, the ride
        // swinging.
        if !b_section {
            song.place(&kick(), b0, 0.35);
        }
        for k in [1.0, 3.0] {
            let b = brush(&mut rng, 0.3, 0.22);
            song.place(&b, b0 + k, 1.0);
        }
        for k in 0..4 {
            let k = k as f64;
            let r = ride(&mut rng, 0.05);
            song.place(&r, b0 + k, 1.0);
            let r = ride(&mut rng, 0.035);
            song.place(&r, b0 + k + 0.5, 1.0);
        }
    }

    let tune: Vec<(f64, i32, f64)> = TUNE.iter().copied().chain([TUNE_END]).collect();
    for (rep, lift) in [(0.0, 0), (32.0, 0)] {
        for &(beat, m, length) in &tune {
            song.place(
                &lead(m + lift, BEAT * length * 1.1),
                rep + beat,
                if rep == 0.0 { 0.2 } else { 0.24 },
            );
        }
    }
    for rep in [64.0, 96.0] {
        for &(beat, m, length) in &TUNE_B {
            song.place(&vibe(&[m], BEAT * length * 1.2), rep + beat, 0.42);
        }
        for &(beat, m, length) in &ANSWER {
            song.place(&lead(m, BEAT * length * 1.1), rep + beat + 0.5, 0.16);
        }
    }

    // A little room: a short feedback echo, wrapped round the loop.
    let d = (0.21 * SR) as usize;
    let s = &song.buf;
    let mut wet = vec![0.0; n];
    for (k, g) in [0.28, 0.14, 0.07].iter().enumerate() {
        let shift = d * (k + 1) % n;
        for (i, w) in wet.iter_mut().enumerate() {
            *w += s[(i + n - shift) % n] * g;
        }
    }
    let mixed: Vec<f64> = s.iter().zip(&wet).map(|(a, b)| a + b).collect();
    let out = lowpass(&mixed, 6000.0);
    let m = peak(&out) + 1e-9;
    let pcm: Vec<i16> = out.iter().map(|v| (v / m * 0.8 * 32767.0) as i16).collect();
    if std::env::args().any(|a| a == "--wav") {
        write_wav(&dir.join("music.wav"), &pcm, SR as u32, 1).expect("cannot write the WAV");
    }
    let ch: Vec<f32> = pcm.iter().map(|v| *v as f32 / 32768.0).collect();
    write_ogg(&dir.join("music.ogg"), &[ch], SR as u32).expect("cannot write the Ogg");
    println!("music.ogg: {:.1} s", n as f64 / SR);
}
