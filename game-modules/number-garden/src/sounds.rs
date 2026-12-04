//! The storybook's own sounds, made in code (no samples): a page turning
//! (a soft papery swish with a flutter and a little thump as it lands) and
//! the friend fanfare (a bright music-box arpeggio up to a sparkly chord).
//! `SOUNDS=1 cargo test -p number-garden write_sounds` writes them to
//! `assets/` (16-bit mono, 44.1 kHz, like the game's other sounds); a test
//! checks they're there and sane.

#![cfg(test)]

const RATE: f32 = 44_100.0;

/// A small deterministic noise source.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// A page turning: band-passed noise swelling and fading over ~0.55 s,
/// fluttering as the page bends, a soft low thump as it settles.
pub fn page_turn() -> Vec<f32> {
    let n = (RATE * 0.62) as usize;
    let mut out = vec![0.0f32; n];
    let mut noise = Noise(0x9e37_79b9);
    let (mut lp, mut hp_prev, mut hp) = (0.0f32, 0.0f32, 0.0f32);
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let x = noise.next();
        // A gentle band (a one-pole low pass, then a one-pole high pass).
        let cut = 0.12 + 0.18 * (t / 0.5).min(1.0);
        lp += cut * (x - lp);
        hp = 0.97 * (hp + lp - hp_prev);
        hp_prev = lp;
        let swell =
            (t / 0.18).min(1.0).powf(1.5) * (1.0 - ((t - 0.3) / 0.28).clamp(0.0, 1.0)).powi(2);
        let flutter = 0.75 + 0.25 * (t * 38.0 * std::f32::consts::TAU).sin();
        let mut v = hp * swell * flutter * 0.9;
        // The page lands: a soft thump.
        let k = t - 0.42;
        if k > 0.0 {
            v += (k * 95.0 * std::f32::consts::TAU).sin() * (-k * 38.0).exp() * 0.35;
        }
        *o = v;
    }
    normalise(&mut out, 0.7);
    out
}

/// The friend fanfare: a music-box arpeggio (C E G C E) into a held,
/// shimmering chord, with a sparkle on top.
pub fn fanfare() -> Vec<f32> {
    let n = (RATE * 1.9) as usize;
    let mut out = vec![0.0f32; n];
    let notes = [523.25f32, 659.25, 783.99, 1046.5, 1318.5];
    let bell = |f: f32, t: f32| -> f32 {
        if t < 0.0 {
            return 0.0;
        }
        let env = (t / 0.006).min(1.0) * (-t * 3.2).exp();
        let tau = std::f32::consts::TAU;
        env * ((f * tau * t).sin()
            + 0.35 * (2.0 * f * tau * t).sin() * (-t * 6.0).exp()
            + 0.12 * (3.01 * f * tau * t).sin() * (-t * 9.0).exp())
    };
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let mut v = 0.0;
        for (k, &f) in notes.iter().enumerate() {
            v += bell(f, t - k as f32 * 0.11) * 0.55;
        }
        // The chord (C E G), held and shimmering, from 0.6 s.
        for &f in &[523.25f32, 659.25, 783.99] {
            let k = t - 0.6;
            if k > 0.0 {
                let env = (k / 0.05).min(1.0) * (-k * 1.6).exp();
                v += env
                    * (f * std::f32::consts::TAU * k).sin()
                    * (0.8 + 0.2 * (k * 6.0 * std::f32::consts::TAU).sin())
                    * 0.3;
            }
        }
        // A sparkle: high bells running up.
        for k in 0..4 {
            v += bell(2093.0 * (1.0 + k as f32 * 0.25), t - 0.62 - k as f32 * 0.07) * 0.18;
        }
        *o = v;
    }
    normalise(&mut out, 0.75);
    out
}

/// A creature arriving: a short, happy two-note chirp, sliding up.
pub fn chirp() -> Vec<f32> {
    let n = (RATE * 0.42) as usize;
    let mut out = vec![0.0f32; n];
    let mut phase = 0.0f32;
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        // Two notes, each sliding up a little, with a wobble.
        let (t0, f0, f1) = if t < 0.16 {
            (0.0, 880.0, 1180.0)
        } else {
            (0.18, 1170.0, 1560.0)
        };
        let k = ((t - t0) / 0.14).clamp(0.0, 1.0);
        let f = (f0 + (f1 - f0) * k) * (1.0 + 0.02 * (t * 38.0 * std::f32::consts::TAU).sin());
        phase += f / RATE * std::f32::consts::TAU;
        let env = if t < 0.16 {
            (t / 0.01).min(1.0) * (1.0 - (t / 0.16)).max(0.0).powf(0.6)
        } else {
            ((t - 0.18) / 0.01).clamp(0.0, 1.0) * (1.0 - ((t - 0.18) / 0.22)).max(0.0).powf(0.8)
        };
        *o = (phase.sin() + 0.25 * (2.0 * phase).sin()) * env;
    }
    normalise(&mut out, 0.6);
    out
}

// ---- region music ---------------------------------------------------------
//
// Each region's loop is about 45 s at 44.1 kHz in stereo: an A section and
// a B section (its own chords, the melody higher and busier, a counter
// line), a soft pad, a bass, light percussion in B, and a small stereo
// room (early reflections and an echo, panned). The test writes WAVs; they
// are encoded to OGG Vorbis for the package (`tools`: see the NOTE).

/// The music's sample rate.
pub const MUSIC_RATE: f32 = 44_100.0;

/// The region music's files (adventure::REGIONS order), before encoding.
pub const MUSIC: [&str; 4] = ["mus-meadow", "mus-pond", "mus-woods", "mus-sky"];

#[derive(Clone, Copy)]
enum Voice {
    /// A music box.
    Bell,
    /// Soft marimba.
    Marimba,
    /// Plucked strings (paper woods).
    Pluck,
    /// An airy flute.
    Flute,
    /// A soft glockenspiel (the counter line).
    Glock,
}

/// A region's loop: key root (Hz), beats per minute, the A and B sections'
/// chords (roots in semitones, major?), the melody's voice, a seed.
struct Piece {
    root: f32,
    bpm: f32,
    a: [(i32, bool); 4],
    b: [(i32, bool); 4],
    voice: Voice,
    seed: u32,
}

fn piece(region: usize) -> Piece {
    match region {
        // Meadow: C major, a music box; A: I V vi IV, B: IV I ii V.
        0 => Piece {
            root: 261.63,
            bpm: 88.0,
            a: [(0, true), (7, true), (9, false), (5, true)],
            b: [(5, true), (0, true), (2, false), (7, true)],
            voice: Voice::Bell,
            seed: 11,
        },
        // Pond: F major, slow marimba; A: I iii IV I, B: vi IV I V.
        1 => Piece {
            root: 174.61,
            bpm: 72.0,
            a: [(0, true), (4, false), (5, true), (0, true)],
            b: [(9, false), (5, true), (0, true), (7, true)],
            voice: Voice::Marimba,
            seed: 23,
        },
        // Woods: G major, plucks; A: I IV I V, B: vi IV V I.
        2 => Piece {
            root: 196.0,
            bpm: 85.0,
            a: [(0, true), (5, true), (0, true), (7, true)],
            b: [(9, false), (5, true), (7, true), (0, true)],
            voice: Voice::Pluck,
            seed: 37,
        },
        // Sky: D major, flute; A: IV I V vi, B: ii V I IV.
        _ => Piece {
            root: 293.66,
            bpm: 80.0,
            a: [(5, true), (0, true), (7, true), (9, false)],
            b: [(2, false), (7, true), (0, true), (5, true)],
            voice: Voice::Flute,
            seed: 53,
        },
    }
}

fn hz(root: f32, semis: i32) -> f32 {
    root * 2f32.powf(semis as f32 / 12.0)
}

/// Stereo out: left and right.
struct Stereo {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl Stereo {
    fn add(&mut self, i: usize, v: f32, pan: f32) {
        // (Equal-power pan, -1 left .. 1 right.)
        let a = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        if i < self.l.len() {
            self.l[i] += v * a.cos();
            self.r[i] += v * a.sin();
        }
    }
}

/// One note from `start` (s).
fn note(
    out: &mut Stereo,
    start: f32,
    dur: f32,
    f: f32,
    vol: f32,
    pan: f32,
    voice: Voice,
    noise: &mut Noise,
) {
    use std::f32::consts::TAU;
    let s0 = (start * MUSIC_RATE) as usize;
    let n = ((dur + 1.4) * MUSIC_RATE) as usize;
    let period = (MUSIC_RATE / f).max(2.0) as usize;
    let mut ring: Vec<f32> = (0..period).map(|_| noise.next() * 0.5).collect();
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / MUSIC_RATE;
        let v = match voice {
            Voice::Bell => {
                let e = (t / 0.004).min(1.0) * (-t * 2.2).exp();
                e * ((f * TAU * t).sin()
                    + 0.4 * (2.0 * f * TAU * t).sin() * (-t * 5.0).exp()
                    + 0.15 * (4.2 * f * TAU * t).sin() * (-t * 9.0).exp())
            }
            Voice::Marimba => {
                let e = (t / 0.005).min(1.0) * (-t * 3.2).exp();
                e * ((f * TAU * t).sin() + 0.3 * (3.93 * f * TAU * t).sin() * (-t * 12.0).exp())
            }
            Voice::Pluck => {
                let k = i % period;
                let next = ring[(k + 1) % period];
                let v = ring[k];
                ring[k] = 0.4975 * (v + next);
                v * (t / 0.002).min(1.0)
            }
            Voice::Flute => {
                ph += f * (1.0 + 0.006 * (t * 5.5 * TAU).sin() * (t / 0.3).min(1.0)) / MUSIC_RATE
                    * TAU;
                let e = (t / 0.07).min(1.0)
                    * if t < dur {
                        1.0
                    } else {
                        (1.0 - (t - dur) / 0.25).max(0.0)
                    };
                e * (ph.sin() + 0.12 * (2.0 * ph).sin() + 0.04 * (3.0 * ph).sin())
                    + e * noise.next() * 0.015
            }
            Voice::Glock => {
                let e = (t / 0.003).min(1.0) * (-t * 4.0).exp();
                e * ((f * TAU * t).sin() + 0.25 * (2.76 * f * TAU * t).sin() * (-t * 8.0).exp())
            }
        };
        out.add(s0 + i, v * vol, pan);
    }
}

/// One region's music (left, right): A (8 bars), B (8 bars), a seamless
/// loop of about 45 s.
pub fn region_music(region: usize) -> (Vec<f32>, Vec<f32>) {
    use std::f32::consts::TAU;
    let p = piece(region);
    let beat = 60.0 / p.bpm;
    let bar = 4.0 * beat;
    let bars = 16;
    let len = (bars as f32 * bar * MUSIC_RATE) as usize;
    let tail = (MUSIC_RATE * 3.0) as usize;
    let mut out = Stereo {
        l: vec![0.0; len + tail],
        r: vec![0.0; len + tail],
    };
    let mut noise = Noise(p.seed.wrapping_mul(2_654_435_761) | 1);
    let pent = [0, 2, 4, 7, 9, 12, 14, 16, 19];
    let mut step = 3i32;
    for b in 0..bars {
        let in_b = b >= 8;
        let chords = if in_b { p.b } else { p.a };
        let (ch, major) = chords[(b % 8) / 2];
        let third = if major { 4 } else { 3 };
        let t_bar = b as f32 * bar;
        // (B lifts a little: a touch louder and fuller.)
        let gain = if in_b { 1.18 } else { 1.0 };
        // A soft pad: the chord, swelling and easing, detuned a hair left
        // and right for width.
        for (k, semis) in [ch, ch + third, ch + 7].into_iter().enumerate() {
            let f = hz(p.root, semis - 12);
            let s0 = (t_bar * MUSIC_RATE) as usize;
            let n = (bar * MUSIC_RATE) as usize;
            let pan = (k as f32 - 1.0) * 0.5;
            for i in 0..n {
                let t = i as f32 / MUSIC_RATE;
                let x = t / bar;
                let e = (x * 4.0).min(1.0) * (1.0 - ((x - 0.75) * 4.0).max(0.0)) * 0.6;
                let v = ((f * TAU * t).sin() + 0.5 * (f * 1.004 * TAU * t).sin()) * e * 0.05 * gain;
                out.add(s0 + i, v, pan);
            }
        }
        // The bass on beats 1 and 3 (B: and a walk up on 4).
        for (bt, semis) in [(0.0f32, ch), (2.0, ch + 7)] {
            note(
                &mut out,
                t_bar + bt * beat,
                beat * 1.5,
                hz(p.root, semis - 24),
                0.2 * gain,
                0.0,
                Voice::Marimba,
                &mut noise,
            );
        }
        if in_b {
            note(
                &mut out,
                t_bar + 3.0 * beat,
                beat * 0.8,
                hz(p.root, ch - 24 + third),
                0.12,
                0.0,
                Voice::Marimba,
                &mut noise,
            );
            // Light percussion: a soft shaker on the off-beats.
            for e in 0..4 {
                let s0 = ((t_bar + (e as f32 + 0.5) * beat) * MUSIC_RATE) as usize;
                for i in 0..(0.06 * MUSIC_RATE) as usize {
                    let t = i as f32 / MUSIC_RATE;
                    let v = noise.next() * (-t * 70.0).exp() * 0.05;
                    out.add(s0 + i, v, if e % 2 == 0 { -0.4 } else { 0.4 });
                }
            }
        }
        // The melody: a gentle walk on the scale; B sits higher and moves
        // more, with a glockenspiel answering.
        let rest = if in_b { 0.22 } else { 0.38 };
        let lift = if in_b { 2 } else { 0 };
        for e in 0..8 {
            if (noise.next() + 1.0) * 0.5 < rest {
                continue;
            }
            step =
                (step + (noise.next() * 2.4).round() as i32).clamp(0, pent.len() as i32 - 1 - lift);
            let semis = if e == 0 {
                ch + 12
            } else {
                pent[(step + lift) as usize]
            };
            let vol = if e % 2 == 0 { 0.2 } else { 0.14 } * gain;
            note(
                &mut out,
                t_bar + e as f32 * beat * 0.5,
                beat * 0.5,
                hz(p.root, semis),
                vol,
                -0.25,
                p.voice,
                &mut noise,
            );
            if in_b && e % 4 == 2 {
                note(
                    &mut out,
                    t_bar + (e as f32 + 1.0) * beat * 0.5,
                    beat * 0.5,
                    hz(p.root, semis + 12 - 5),
                    0.07,
                    0.45,
                    Voice::Glock,
                    &mut noise,
                );
            }
        }
    }
    // A small room: early reflections and an echo, crossed for width.
    let reflect = [(0.031f32, 0.18f32), (0.047, 0.14), (0.29, 0.12)];
    let (dry_l, dry_r) = (out.l.clone(), out.r.clone());
    for (k, (d, g)) in reflect.into_iter().enumerate() {
        let off = (d * MUSIC_RATE) as usize;
        for i in 0..dry_l.len() - off {
            let (sl, sr) = if k % 2 == 0 {
                (dry_r[i], dry_l[i])
            } else {
                (dry_l[i], dry_r[i])
            };
            out.l[i + off] += sl * g;
            out.r[i + off] += sr * g;
        }
    }
    // Fold the tail onto the start: a seamless loop.
    for i in 0..tail {
        out.l[i] += out.l[len + i];
        out.r[i] += out.r[len + i];
    }
    out.l.truncate(len);
    out.r.truncate(len);
    let m = out
        .l
        .iter()
        .chain(&out.r)
        .fold(0.0f32, |m, v| m.max(v.abs()))
        .max(1e-6);
    for v in out.l.iter_mut().chain(out.r.iter_mut()) {
        *v *= 0.5 / m;
    }
    (out.l, out.r)
}

fn wav_stereo(l: &[f32], r: &[f32], rate: f32) -> Vec<u8> {
    let data = (l.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend(b"RIFF");
    b.extend((36 + data).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend((rate as u32).to_le_bytes());
    b.extend((rate as u32 * 4).to_le_bytes());
    b.extend(4u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data.to_le_bytes());
    for (a, c) in l.iter().zip(r) {
        b.extend(((a.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        b.extend(((c.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

fn normalise(s: &mut [f32], peak: f32) {
    let m = s.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    for v in s.iter_mut() {
        *v *= peak / m;
    }
    // (A short fade at the ends: no clicks.)
    let f = 220.min(s.len() / 2);
    let len = s.len();
    for i in 0..f {
        let k = i as f32 / f as f32;
        s[i] *= k;
        s[len - 1 - i] *= k;
    }
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let rate = RATE;
    let data = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend(b"RIFF");
    b.extend((36 + data).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((rate as u32).to_le_bytes());
    b.extend((rate as u32 * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data.to_le_bytes());
    for &s in samples {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

#[test]
fn the_region_music_loops_gently() {
    // (`SOUNDS=1`: writes target/music/<name>.wav to be encoded to OGG for
    // assets/; the game ships the .ogg.)
    for (r, name) in MUSIC.iter().enumerate() {
        let (l, rr) = region_music(r);
        assert_eq!(l.len(), rr.len());
        assert!(
            l.iter()
                .chain(&rr)
                .all(|v| v.is_finite() && v.abs() <= 0.51),
            "{name}"
        );
        let secs = l.len() as f32 / MUSIC_RATE;
        assert!((38.0..62.0).contains(&secs), "{name}: {secs} s");
        // Stereo, really: the two sides differ.
        let diff: f32 = l.iter().zip(&rr).map(|(a, b)| (a - b).abs()).sum::<f32>() / l.len() as f32;
        assert!(diff > 0.002, "{name}: {diff}");
        if std::env::var("SOUNDS").is_ok() {
            let dir = format!("{}/../../target/music", env!("CARGO_MANIFEST_DIR"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(format!("{dir}/{name}.wav"), wav_stereo(&l, &rr, MUSIC_RATE)).unwrap();
        }
    }
    for name in MUSIC {
        let ogg = format!("{}/assets/{name}.ogg", env!("CARGO_MANIFEST_DIR"));
        assert!(
            std::path::Path::new(&ogg).exists(),
            "{name}.ogg: encode it (NOTE)"
        );
    }
}

#[test]
fn the_sounds_are_short_clean_and_written() {
    for (name, s) in [
        ("page.wav", page_turn()),
        ("fanfare.wav", fanfare()),
        ("chirp.wav", chirp()),
    ] {
        assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 0.76), "{name}");
        assert!(s.len() < (RATE * 2.0) as usize, "{name}");
        let path = format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"));
        if std::env::var("SOUNDS").is_ok() {
            std::fs::write(&path, wav(&s)).unwrap();
        }
        assert!(
            std::path::Path::new(&path).exists(),
            "{name}: run with SOUNDS=1 to write it"
        );
    }
}
