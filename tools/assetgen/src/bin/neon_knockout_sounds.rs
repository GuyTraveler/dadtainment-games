//! Synthesises Beat Dojo's sounds (package id neon-knockout) into
//! game-modules/neon-knockout/assets/. Everything is made from code (no
//! samples, no recordings), so it is ours to ship.
//!
//! Three upbeat songs, each a full production split into stems the game
//! mixes live (docs/NEON-KNOCKOUT.md):
//! - song_<id>.txt: the song's chart, read by the game (src/music.rs): the
//!   tempo, the sections (kind, bars, chords), the call-and-response phrases,
//!   the chords' notes and each voice's lowest note. This generator is its
//!   one source, so the game and the stems always agree.
//! - song_<id>_core.ogg: the beat, the bass, the chords, the band's "calls",
//!   the builds' risers and snare rolls, the drops' impacts. Always on.
//! - song_<id>_band.ogg: the extra rhythm section (funk: clav, congas and
//!   tambourine; dance: supersaw stabs, claps and shaker; parade: tenor
//!   drums, cymbals, glockenspiel and horn stabs). The game fades it in as
//!   the players' hits power the band.
//! - song_<id>_hook.ogg: the lead melody (funk: the horn riff; dance: the
//!   lead synth; parade: the trumpets). It joins when the band is powered up.
//! - song_<id>_loop.ogg: a four-bar groove that loops while players choose
//!   their instruments (the previews play over it, in time).
//! - <voice>_<midi>.ogg, drums_<piece>.ogg: the players' instruments.
//! - fx_*.ogg: crowd cheer and roar, applause, the pyro whoosh, the pick
//!   chime.
//!
//! All mono, 22.05 kHz, Ogg Vorbis.
//!
//! usage: cargo run --release --bin neon_knockout_sounds [-- --out DIR] [--demo out.wav]
//! (from tools/assetgen)
//! --demo also writes a listening clip: the dance song's build, drop and big
//! finish at full power, with a player's trumpet answering the cues.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;

// ---- the songs ----------------------------------------------------------------

// Pitch classes, root first (C major / A minor: every chord diatonic, so
// the players' samples serve every song).
const CHORDS: [(&str, [i32; 3]); 6] = [
    ("C", [0, 4, 7]),
    ("Dm", [2, 5, 9]),
    ("Em", [4, 7, 11]),
    ("F", [5, 9, 0]),
    ("G", [7, 11, 2]),
    ("Am", [9, 0, 4]),
];
// The song's shape: (kind, bars). Every song builds the same way: an
// intro, a verse, call and response, a build, the drop (the chorus), a
// breakdown, more call and response, a second build, the big finale and
// the final hit.
const FORM: [(&str, usize); 10] = [
    ("intro", 4),
    ("verse", 8),
    ("call", 8),
    ("build", 4),
    ("drop", 8),
    ("break", 4),
    ("call", 8),
    ("build", 4),
    ("finale", 8),
    ("end", 2),
];
const SONG_IDS: [&str; 3] = ["funk", "dance", "parade"];

fn song_bpm(id: &str) -> f64 {
    match id {
        "funk" => 108.0,
        "dance" => 124.0,
        _ => 116.0,
    }
}

fn song_chords(id: &str, kind: &str) -> &'static [&'static str] {
    match (id, kind) {
        ("funk", "intro") => &["Am"],
        ("funk", "verse") | ("funk", "call") => &["Am", "Dm"],
        ("funk", "build") => &["F", "G"],
        ("funk", "drop") | ("funk", "finale") => &["F", "G", "Em", "Am"],
        ("funk", "break") => &["Dm"],
        ("funk", "end") => &["Am"],
        ("dance", "intro") | ("dance", "verse") | ("dance", "drop") | ("dance", "finale") => {
            &["Am", "F", "C", "G"]
        }
        ("dance", "call") => &["Am", "F"],
        ("dance", "build") => &["F", "G"],
        ("dance", "break") => &["F", "C"],
        ("dance", "end") => &["Am"],
        ("parade", "intro") => &["C"],
        ("parade", "verse") => &["C", "F", "G", "C"],
        ("parade", "call") => &["C", "G"],
        ("parade", "build") => &["F", "G"],
        ("parade", "drop") | ("parade", "finale") => &["C", "Am", "F", "G"],
        ("parade", "break") => &["F", "C"],
        ("parade", "end") => &["C"],
        _ => panic!("no chords for {id} {kind}"),
    }
}

// Call and response: the band plays a phrase in a call bar, the players
// answer it in the next. (beat, pad rank) pairs: the ranks climb with the
// pads (music.rs PITCH_ORDER: 0-1 the knees, 2-3 the middle pads, 4-5 the
// high pads), so the answer echoes the call's shape.
const CALLS: [&[(i32, usize)]; 4] = [
    &[(0, 2), (1, 3), (2, 4)],
    &[(0, 4), (1, 5), (2, 3), (3, 2)],
    &[(0, 2), (1, 4), (2, 0)],
    &[(0, 3), (1, 2), (2, 4), (3, 5)],
];
// Each melodic voice's lowest note (MIDI): the pads climb from there.
const VOICES: [(&str, i32); 5] = [
    ("marimba", 60),
    ("trumpet", 58),
    ("bass", 36),
    ("lead", 62),
    ("laser", 60),
];
const DRUMS: [&str; 6] = ["kick", "tom_low", "snare", "tom_high", "hat", "crash"];
const ANCHORS: usize = 6;
const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

fn pcs(chord: &str) -> [i32; 3] {
    CHORDS.iter().find(|(n, _)| *n == chord).expect("chord").1
}

/// The pads' notes for a chord: its first six tones from `base` up (the
/// game's `anchor_notes`, music.rs).
fn anchor_notes(chord: &str, base: i32) -> Vec<i32> {
    chord_tones(chord, base, ANCHORS)
}

fn chord_tones(chord: &str, low: i32, count: usize) -> Vec<i32> {
    let p = pcs(chord);
    let mut out = Vec::new();
    let mut n = low;
    while out.len() < count {
        if p.contains(&n.rem_euclid(12)) {
            out.push(n);
        }
        n += 1;
    }
    out
}

fn root(chord: &str, low: i32) -> i32 {
    let pc = pcs(chord)[0];
    let mut n = low;
    while n.rem_euclid(12) != pc {
        n += 1;
    }
    n
}

/// The diatonic third under a note (the horn section's harmony).
fn third_below(m: i32) -> i32 {
    let pc = m.rem_euclid(12);
    let Some(i) = SCALE.iter().position(|s| *s == pc) else {
        return m - 3;
    };
    let j = i as i32 - 2;
    let down = SCALE[i] - SCALE[j.rem_euclid(7) as usize] + if j < 0 { 12 } else { 0 };
    m - down
}

/// One bar: (kind, chord, index within its section, section length, how
/// many sections of that kind came before).
type Bar = (&'static str, &'static str, usize, usize, usize);

struct Song {
    id: &'static str,
    bpm: f64,
    beat: f64,
    bar: f64,
    bars: Vec<Bar>,
    length: f64,
}

impl Song {
    fn new(id: &'static str) -> Self {
        let bpm = song_bpm(id);
        let beat = 60.0 / bpm;
        let bar = 4.0 * beat;
        let mut bars = Vec::new();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (kind, n) in FORM {
            let chords = song_chords(id, kind);
            let k = *seen.get(kind).unwrap_or(&0);
            seen.insert(kind, k + 1);
            for i in 0..n {
                bars.push((kind, chords[i % chords.len()], i, n, k));
            }
        }
        let length = bars.len() as f64 * bar;
        Song {
            id,
            bpm,
            beat,
            bar,
            bars,
            length,
        }
    }

    fn chart(&self) -> String {
        let mut lines = vec![
            format!(
                "# Beat Dojo's {} song: made by tools/assetgen/src/bin/neon_knockout_sounds.rs",
                self.id
            ),
            "# (the stems are rendered from it; the game reads it).".to_string(),
            format!("bpm {}", self.bpm as i64),
        ];
        for (kind, n) in FORM {
            lines.push(format!(
                "section {kind} {n} {}",
                song_chords(self.id, kind).join(" ")
            ));
        }
        for c in CALLS {
            let parts: Vec<String> = c.iter().map(|(b, r)| format!("{b}:{r}")).collect();
            lines.push(format!("call {}", parts.join(" ")));
        }
        for (name, p) in CHORDS {
            let parts: Vec<String> = p.iter().map(|v| v.to_string()).collect();
            lines.push(format!("chord {name} {}", parts.join(" ")));
        }
        for (name, base) in VOICES {
            lines.push(format!("voice {name} {base}"));
        }
        // Text mode on Windows, as the shipped charts were written.
        lines.join("\r\n") + "\r\n"
    }

    /// For a call section's bar: (is the call, its pattern). The game
    /// does the same (music.rs, `Chart::call_at`).
    fn call_of(&self, bar_index: usize) -> Option<(bool, &'static [(i32, usize)])> {
        let (kind, _, i, _, k) = self.bars[bar_index];
        if kind != "call" {
            return None;
        }
        let pair = k * 4 + i / 2;
        Some((i % 2 == 0, CALLS[pair % CALLS.len()]))
    }
}

// ---- helpers ------------------------------------------------------------------

fn t(secs: f64) -> Vec<f64> {
    arange_t(1.max((secs * SR) as usize), SR)
}

fn hzm(midi: i32) -> f64 {
    440.0 * 2f64.powf((midi as f64 - 69.0) / 12.0)
}

fn lp(x: &[f64], fc: f64) -> Vec<f64> {
    let (b, a) = butter(2, Band::Low(fc.min(SR * 0.45) / (SR / 2.0)));
    lfilter(&b, &a, x)
}

fn hp(x: &[f64], fc: f64) -> Vec<f64> {
    let (b, a) = butter(2, Band::High(fc / (SR / 2.0)));
    lfilter(&b, &a, x)
}

fn bp(x: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    let sos = butter_sos(
        2,
        Band::Pass(lo / (SR / 2.0), hi.min(SR * 0.45) / (SR / 2.0)),
    );
    sosfilt(&sos, x)
}

/// A band-limited (PolyBLEP) sawtooth, -1..1, following `f` per sample.
fn saw(f: &[f64], phase: f64) -> Vec<f64> {
    let dt: Vec<f64> = f.iter().map(|v| clip(v / SR, 1e-6, 0.45)).collect();
    let cs = cumsum(&dt);
    let mut out = Vec::with_capacity(f.len());
    for (c, d) in cs.iter().zip(&dt) {
        let ph = (phase + c) % 1.0;
        let mut y = 2.0 * ph - 1.0;
        if ph < *d {
            let a = ph / d;
            y -= a + a - a * a - 1.0;
        }
        if ph > 1.0 - d {
            let a = (ph - 1.0) / d;
            y -= a * a + a + a + 1.0;
        }
        out.push(y);
    }
    out
}

fn sawc(f: f64, n: usize, phase: f64) -> Vec<f64> {
    saw(&vec![f; n], phase)
}

fn square(f: &[f64], width: f64, phase: f64) -> Vec<f64> {
    let a = saw(f, phase);
    let b = saw(f, phase + width);
    a.iter().zip(&b).map(|(x, y)| 0.5 * (x - y)).collect()
}

fn squarec(f: f64, n: usize, width: f64) -> Vec<f64> {
    square(&vec![f; n], width, 0.0)
}

fn sine(f: &[f64]) -> Vec<f64> {
    cumsum(f)
        .iter()
        .map(|c| (2.0 * PI * (0.0 + c / SR)).sin())
        .collect()
}

fn sinec(f: f64, n: usize) -> Vec<f64> {
    sine(&vec![f; n])
}

/// Attack, decay to sustain, hold, release (seconds), n samples long.
fn env(n: usize, a: f64, d: f64, s: f64, r: f64, hold: f64) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let k = i as f64 / SR;
            let e = if k < a {
                k / a.max(1e-4)
            } else {
                s + (1.0 - s) * (-(k - a) / d.max(1e-4)).exp()
            };
            let rel = clip((k - a - hold) / r.max(1e-4), 0.0, 1.0);
            e * ((1.0 - rel) * (1.0 - rel))
        })
        .collect()
}

fn fades(x: &[f64], a: f64, r: f64) -> Vec<f64> {
    let mut x = x.to_vec();
    let n = x.len();
    let na = ((a * SR) as usize).min(n);
    let nr = ((r * SR) as usize).min(n);
    for (i, f) in linspace(0.0, 1.0, na).iter().enumerate() {
        x[i] *= f;
    }
    for (i, f) in linspace(1.0, 0.0, nr).iter().enumerate() {
        x[n - nr + i] *= f;
    }
    x
}

/// A low-pass swept from f0 to f1 across x (cross-faded filtered copies).
fn sweep_filter(x: &[f64], f0: f64, f1: f64) -> Vec<f64> {
    let steps = 6;
    let mut out = vec![0.0; x.len()];
    let w = linspace(0.0, 1.0, x.len());
    for i in 0..steps {
        let fc = f0 * (f1 / f0).powf(i as f64 / (steps - 1) as f64);
        let f = lp(x, fc);
        for j in 0..x.len() {
            let c = clip(1.0 - (w[j] * (steps - 1) as f64 - i as f64).abs(), 0.0, 1.0);
            out[j] += f[j] * c;
        }
    }
    out
}

fn rms9(x: &[f64]) -> f64 {
    rms(x) + 1e-9
}

fn loudness(x: &[f64]) -> f64 {
    rms9(&x[..((0.3 * SR) as usize).min(x.len())])
}

fn place(out: &mut [f64], x: &[f64], at: f64, gain: f64) {
    let i = (at * SR).round_ties_even();
    if i < 0.0 || i as usize >= out.len() {
        return;
    }
    let i = i as usize;
    for (o, v) in out[i..].iter_mut().zip(x) {
        *o += v * gain;
    }
}

fn soft_limit(x: &[f64], ceiling: f64) -> Vec<f64> {
    x.iter().map(|v| (v / ceiling).tanh() * ceiling).collect()
}

fn ex(k: &[f64], rate: f64) -> Vec<f64> {
    k.iter().map(|k| (-k * rate).exp()).collect()
}

fn madd(x: &mut [f64], y: &[f64]) {
    for (a, b) in x.iter_mut().zip(y) {
        *a += b;
    }
}

fn scale(x: &[f64], g: f64) -> Vec<f64> {
    x.iter().map(|v| v * g).collect()
}

fn xfade(bright: &[f64], dark: &[f64], w: &[f64]) -> Vec<f64> {
    (0..bright.len())
        .map(|i| bright[i] * w[i] + dark[i] * (1.0 - w[i]))
        .collect()
}

type Inst = fn(&mut G, i32, f64) -> Vec<f64>;

// ---- the generator (the random stream and the memo cache) ----------------------

struct G {
    rng: Rng,
    cache: HashMap<String, Vec<f64>>,
}

macro_rules! memo {
    ($self:ident, $key:expr, $body:block) => {{
        let key: String = $key;
        if let Some(v) = $self.cache.get(&key) {
            return v.clone();
        }
        let v: Vec<f64> = $body;
        $self.cache.insert(key, v.clone());
        v
    }};
}

impl G {
    fn randn(&mut self, n: usize) -> Vec<f64> {
        self.rng.standard_normal_n(n)
    }

    /// A small hall: convolution with decaying, darkened noise.
    fn reverb(&mut self, x: &[f64], secs: f64, mix: f64) -> Vec<f64> {
        let k = t(secs);
        let r = self.randn(k.len());
        let ir: Vec<f64> = r
            .iter()
            .zip(&k)
            .map(|(r, k)| r * (-k * 6.9 / secs).exp())
            .collect();
        let mut ir = lp(&ir, 4500.0);
        let z = ((0.012 * SR) as usize).min(ir.len());
        for v in ir[..z].iter_mut() {
            *v = 0.0;
        }
        let sq: Vec<f64> = ir.iter().map(|v| v * v).collect();
        let norm = sum(&sq).sqrt();
        for v in ir.iter_mut() {
            *v /= norm;
        }
        let wet = fftconvolve(x, &ir);
        (0..x.len()).map(|i| x[i] + wet[i] * mix).collect()
    }

    // ---- drums ----------------------------------------------------------------

    fn kick(&mut self, kind: &str) -> Vec<f64> {
        memo!(self, format!("kick {kind}"), {
            let x = if kind == "dance" {
                let k = t(0.55);
                let f: Vec<f64> = k.iter().map(|k| 48.0 + 130.0 * (-k * 32.0).exp()).collect();
                let s = sine(&f);
                let mut x: Vec<f64> = (0..k.len())
                    .map(|i| (s[i] * (-k[i] * 5.5).exp() * 1.8).tanh() / 1.8f64.tanh())
                    .collect();
                let r = self.randn(k.len());
                let h = hp(&r, 2500.0);
                for i in 0..k.len() {
                    x[i] += h[i] * (-k[i] * 300.0).exp() * 0.35;
                }
                x
            } else if kind == "parade" {
                // A marching bass drum: deep, a felt beater, a boom.
                let k = t(0.7);
                let f: Vec<f64> = k.iter().map(|k| 55.0 + 40.0 * (-k * 20.0).exp()).collect();
                let s = sine(&f);
                let mut x: Vec<f64> = (0..k.len()).map(|i| s[i] * (-k[i] * 5.0).exp()).collect();
                let r = self.randn(k.len());
                let l = lp(&r, 900.0);
                for i in 0..k.len() {
                    x[i] += l[i] * (-k[i] * 40.0).exp() * 0.4;
                }
                x
            } else {
                let k = t(0.4);
                let f: Vec<f64> = k.iter().map(|k| 52.0 + 110.0 * (-k * 38.0).exp()).collect();
                let s = sine(&f);
                let mut x: Vec<f64> = (0..k.len()).map(|i| s[i] * (-k[i] * 9.0).exp()).collect();
                let r = self.randn(k.len());
                let h = hp(&r, 3000.0);
                for i in 0..k.len() {
                    x[i] += h[i] * (-k[i] * 350.0).exp() * 0.3;
                }
                x
            };
            fades(&x, 0.0005, 0.03)
        })
    }

    fn snare(&mut self, kind: &str) -> Vec<f64> {
        memo!(self, format!("snare {kind}"), {
            // (secs, body f, bend, bend rate, body decay, wires lo, wires decay, body gain, wires gain)
            let (secs, bf, bend, br, bd, lo, wd, gb, gw) = match kind {
                // Tight and crisp, with lots of wire rattle.
                "parade" => (0.3, 260.0, 0.2, 50.0, 30.0, 2500.0, 18.0, 0.5, 0.8),
                "dance" => (0.4, 200.0, 0.3, 40.0, 20.0, 1200.0, 11.0, 0.55, 0.7),
                _ => (0.32, 210.0, 0.25, 50.0, 24.0, 1800.0, 17.0, 0.6, 0.6),
            };
            let hi = if kind == "parade" { 9500.0 } else { 9000.0 };
            let k = t(secs);
            let f: Vec<f64> = k
                .iter()
                .map(|k| bf * (1.0 + bend * (-k * br).exp()))
                .collect();
            let s = sine(&f);
            let r = self.randn(k.len());
            let w = bp(&r, lo, hi);
            let x: Vec<f64> = (0..k.len())
                .map(|i| gb * (s[i] * (-k[i] * bd).exp()) + gw * (w[i] * (-k[i] * wd).exp()))
                .collect();
            fades(&x, 0.0005, 0.03)
        })
    }

    fn clap(&mut self) -> Vec<f64> {
        memo!(self, "clap".to_string(), {
            let k = t(0.35);
            let r = self.randn(k.len());
            let noise = bp(&r, 900.0, 3200.0);
            let mut e = vec![0.0; k.len()];
            for d in [0.0, 0.011, 0.022] {
                for i in 0..k.len() {
                    e[i] += if k[i] >= d {
                        (-(k[i] - d) * 180.0).exp()
                    } else {
                        0.0
                    };
                }
            }
            for i in 0..k.len() {
                e[i] += if k[i] >= 0.03 {
                    (-(k[i] - 0.03) * 14.0).exp() * 0.6
                } else {
                    0.0
                };
            }
            fades(&mul(&noise, &e), 0.0005, 0.03)
        })
    }

    fn hat(&mut self, open: bool) -> Vec<f64> {
        memo!(self, format!("hat {open}"), {
            let k = t(if open { 0.42 } else { 0.09 });
            let n = k.len();
            let mut metal = vec![0.0; n];
            for f in [3140.0, 4170.0, 5310.0, 6620.0] {
                madd(&mut metal, &squarec(f, n, 0.5));
            }
            let r = self.randn(n);
            let src: Vec<f64> = (0..n).map(|i| r[i] * 0.7 + metal[i] * 0.2).collect();
            let x = hp(&src, 7000.0);
            let d = if open { 9.0 } else { 55.0 };
            fades(&mul(&x, &ex(&k, d)), 0.0005, 0.02)
        })
    }

    fn shaker(&mut self) -> Vec<f64> {
        memo!(self, "shaker".to_string(), {
            let k = t(0.1);
            let r = self.randn(k.len());
            let h = hp(&r, 5500.0);
            (0..k.len())
                .map(|i| {
                    let s = (PI * clip(k[i] / 0.1, 0.0, 1.0)).sin();
                    h[i] * (s * s)
                })
                .collect()
        })
    }

    fn tambourine(&mut self) -> Vec<f64> {
        memo!(self, "tambourine".to_string(), {
            let k = t(0.25);
            let n = k.len();
            let mut j = vec![0.0; n];
            for f in [5100.0, 6900.0, 8300.0, 9800.0] {
                let u = self.rng.uniform(0.0, 6.0);
                for i in 0..n {
                    j[i] += (2.0 * PI * f * k[i] + u).sin();
                }
            }
            let r = self.randn(n);
            let src: Vec<f64> = (0..n).map(|i| r[i] * 0.6 + j[i] * 0.15).collect();
            let x = hp(&src, 4500.0);
            fades(&mul(&x, &ex(&k, 16.0)), 0.0005, 0.02)
        })
    }

    fn conga(&mut self, high: bool) -> Vec<f64> {
        memo!(self, format!("conga {high}"), {
            let k = t(0.35);
            let f0 = if high { 330.0 } else { 220.0 };
            let f: Vec<f64> = k
                .iter()
                .map(|k| f0 * (1.0 + 0.15 * (-k * 40.0).exp()))
                .collect();
            let s = sine(&f);
            let r = self.randn(k.len());
            let b = bp(&r, 1000.0, 4000.0);
            let x: Vec<f64> = (0..k.len())
                .map(|i| s[i] * (-k[i] * 11.0).exp() + b[i] * (-k[i] * 120.0).exp() * 0.25)
                .collect();
            fades(&x, 0.0005, 0.02)
        })
    }

    fn tom(&mut self, f0: i32) -> Vec<f64> {
        memo!(self, format!("tom {f0}"), {
            let k = t(0.5);
            let f0 = f0 as f64;
            let f: Vec<f64> = k
                .iter()
                .map(|k| f0 * (1.0 + 0.4 * (-k * 20.0).exp()))
                .collect();
            let s = sine(&f);
            let r = self.randn(k.len());
            let b = bp(&r, 400.0, 3000.0);
            let x: Vec<f64> = (0..k.len())
                .map(|i| s[i] * (-k[i] * 7.0).exp() + b[i] * (-k[i] * 60.0).exp() * 0.12)
                .collect();
            fades(&x, 0.0005, 0.03)
        })
    }

    /// `crash()` (2 s) and `crash(secs)` are separate memo entries, as in
    /// the original.
    fn crash(&mut self, secs: Option<f64>) -> Vec<f64> {
        memo!(self, format!("crash {secs:?}"), {
            let k = t(secs.unwrap_or(2.0));
            let n = k.len();
            let r = self.randn(n);
            let h = hp(&r, 3800.0);
            let mut x: Vec<f64> = (0..n).map(|i| h[i] * (-k[i] * 2.2).exp()).collect();
            for p in [3510.0, 4890.0, 6230.0, 7710.0, 8740.0] {
                let u = self.rng.uniform(0.0, 6.0);
                for i in 0..n {
                    x[i] += 0.07 * (2.0 * PI * p * k[i] + u).sin() * (-k[i] * 3.0).exp();
                }
            }
            let l = lp(&x, 10000.0);
            let x: Vec<f64> = (0..n)
                .map(|i| l[i] * clip(k[i] / 0.002, 0.0, 1.0))
                .collect();
            fades(&x, 0.0005, 0.1)
        })
    }

    fn sticks(&mut self) -> Vec<f64> {
        memo!(self, "sticks".to_string(), {
            let k = t(0.1);
            let r = self.randn(k.len());
            let b = bp(&r, 2000.0, 6000.0);
            (0..k.len())
                .map(|i| (b[i] * 0.6 + (2.0 * PI * 1800.0 * k[i]).sin()) * (-k[i] * 70.0).exp())
                .collect()
        })
    }

    /// The drop's downbeat: a deep boom, a noise burst and a crash.
    fn impact(&mut self) -> Vec<f64> {
        memo!(self, "impact".to_string(), {
            let k = t(2.4);
            let n = k.len();
            let f: Vec<f64> = k.iter().map(|k| 30.0 + 60.0 * (-k * 9.0).exp()).collect();
            let s = sine(&f);
            let r = self.randn(n);
            let l = lp(&r, 3000.0);
            let c = self.crash(Some(2.4));
            let x: Vec<f64> = (0..n)
                .map(|i| {
                    let boom = s[i] * (-k[i] * 2.2).exp();
                    let burst = l[i] * (-k[i] * 12.0).exp() * 0.5;
                    ((boom + burst) * 1.5).tanh() * 0.8 + c[i] * 0.6
                })
                .collect();
            fades(&x, 0.0005, 0.2)
        })
    }

    /// A build's rising whoosh: noise through a climbing filter, and a
    /// climbing tone under it.
    fn riser(&mut self, secs: f64) -> Vec<f64> {
        let k = t(secs);
        let noise = self.randn(k.len());
        let sf = sweep_filter(&noise, 400.0, 9000.0);
        let f: Vec<f64> = k
            .iter()
            .map(|k| 110.0 * 2f64.powf(k / secs * 3.0))
            .collect();
        let tone = scale(&saw(&f, 0.0), 0.12);
        let lt = lp(&tone, 3000.0);
        (0..k.len())
            .map(|i| (sf[i] * 0.5 + lt[i]) * (k[i] / secs).powf(1.8))
            .collect()
    }

    // ---- pitched instruments ------------------------------------------------

    fn bass_note(&mut self, style: &str, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("bass {style} {m} {dur:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.08);
            let n = k.len();
            let (e, x) = if style == "parade" {
                // Tuba: soft-edged brass, round.
                let e = env(n, 0.025, 0.2, 0.75, 0.08, dur * 0.8);
                let s = sawc(f, n, 0.0);
                let si = sinec(f, n);
                let x: Vec<f64> = (0..n).map(|i| s[i] * 0.5 + si[i]).collect();
                (e, lp(&x, 900.0))
            } else if style == "dance" {
                let e = env(n, 0.004, 0.15, 0.8, 0.04, dur * 0.85);
                let a = sawc(f * 0.997, n, 0.0);
                let b = sawc(f * 1.003, n, 0.3);
                let si = sinec(f, n);
                let x: Vec<f64> = (0..n).map(|i| 0.5 * (a[i] + b[i]) + 0.7 * si[i]).collect();
                (e, xfade(&lp(&x, 2200.0), &lp(&x, 450.0), &ex(&k, 10.0)))
            } else {
                // Funk: a snappy synth bass, the filter popping open on each note.
                let e = env(n, 0.003, 0.12, 0.55, 0.04, dur * 0.8);
                let a = sawc(f, n, 0.0);
                let b = squarec(f, n, 0.5);
                let si = sinec(f, n);
                let x: Vec<f64> = (0..n)
                    .map(|i| a[i] * 0.6 + b[i] * 0.4 + 0.6 * si[i])
                    .collect();
                (e, xfade(&lp(&x, 3000.0), &lp(&x, 380.0), &ex(&k, 18.0)))
            };
            fades(&mul(&x, &e), 0.001, 0.03)
        })
    }

    fn rhodes(&mut self, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("rhodes {m} {dur:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.3);
            let x: Vec<f64> = k
                .iter()
                .map(|k| {
                    let md = (2.0 * PI * f * k).sin() * 1.4 * (-k * 7.0).exp();
                    let mut x = (2.0 * PI * f * k + md).sin() * (-k * 2.2).exp();
                    x += 0.25 * (2.0 * PI * f * 4.0 * k).sin() * (-k * 12.0).exp();
                    let rel = clip((dur - k) / 0.08 + 1.0, 0.0, 1.0);
                    x * rel
                })
                .collect();
            fades(&x, 0.001, 0.05)
        })
    }

    fn clav(&mut self, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("clav {m} {dur:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.05);
            let x = bp(&squarec(f, k.len(), 0.2), 400.0, 4500.0);
            let x: Vec<f64> = (0..k.len())
                .map(|i| x[i] * (-k[i] * 9.0).exp() * clip((dur - k[i]) / 0.02 + 1.0, 0.0, 1.0))
                .collect();
            fades(&x, 0.0005, 0.01)
        })
    }

    /// A brass note (trumpet, trombone, horn section): the upper harmonics
    /// bloom with the loudness.
    fn brass(&mut self, m: i32, dur: f64, bright: f64) -> Vec<f64> {
        memo!(self, format!("brass {m} {dur:?} {bright:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.12);
            let n = k.len();
            let e = env(n, 0.02, 0.15, 0.75, 0.1, dur);
            let fv: Vec<f64> = k
                .iter()
                .map(|k| {
                    f * (1.0
                        + 0.003 * (2.0 * PI * 5.5 * k).sin() * clip((k - 0.25) * 3.0, 0.0, 1.0))
                })
                .collect();
            let x = saw(&fv, 0.0);
            let lo = lp(&x, 600.0 * bright);
            let hi = lp(&x, 2600.0 * bright);
            let x: Vec<f64> = (0..n)
                .map(|i| {
                    let w = clip(e[i] * 1.2, 0.0, 1.0).powf(1.5);
                    (lo[i] * (1.0 - w) + hi[i] * w) * e[i]
                })
                .collect();
            fades(&x, 0.001, 0.04)
        })
    }

    fn supersaw(&mut self, m: i32, dur: f64, pluck: bool) -> Vec<f64> {
        memo!(self, format!("supersaw {m} {dur:?} {pluck}"), {
            let f = hzm(m);
            let k = t(dur + if pluck { 0.15 } else { 0.25 });
            let n = k.len();
            let mut x = vec![0.0; n];
            for (i, d) in [-0.012, -0.006, 0.0, 0.006, 0.012].iter().enumerate() {
                madd(&mut x, &sawc(f * (1.0 + d), n, i as f64 * 0.21));
            }
            let x = scale(&x, 0.3);
            let (x, e) = if pluck {
                let w = ex(&k, 14.0);
                let bd = xfade(&lp(&x, 5000.0), &lp(&x, 800.0), &w);
                let x: Vec<f64> = (0..n).map(|i| bd[i] * (-k[i] * 4.0).exp()).collect();
                let e: Vec<f64> = k
                    .iter()
                    .map(|k| clip((dur - k) / 0.05 + 1.0, 0.0, 1.0))
                    .collect();
                (x, e)
            } else {
                (lp(&x, 4200.0), env(n, 0.006, 0.2, 0.8, 0.15, dur))
            };
            fades(&mul(&x, &e), 0.001, 0.04)
        })
    }

    fn pad_note(&mut self, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("pad {m} {dur:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.6);
            let n = k.len();
            let mut x = vec![0.0; n];
            for (d, p) in [(0.996, 0.0), (1.0, 0.33), (1.004, 0.66)] {
                madd(&mut x, &sawc(f * d, n, p));
            }
            let x: Vec<f64> = x.iter().map(|v| v / 3.0).collect();
            let x = lp(&x, 1500.0);
            (0..n)
                .map(|i| {
                    x[i] * (clip(k[i] / 0.25, 0.0, 1.0) * clip((dur + 0.6 - k[i]) / 0.6, 0.0, 1.0))
                })
                .collect()
        })
    }

    fn glock(&mut self, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("glock {m} {dur:?}"), {
            let f = hzm(m);
            let x: Vec<f64> = t(1.2)
                .iter()
                .map(|k| {
                    let mut x = (2.0 * PI * f * k).sin() * (-k * 3.5).exp();
                    x += 0.4 * (2.0 * PI * f * 2.76 * k).sin() * (-k * 9.0).exp();
                    x += 0.2 * (2.0 * PI * f * 5.4 * k).sin() * (-k * 16.0).exp();
                    x
                })
                .collect();
            fades(&x, 0.0005, 0.05)
        })
    }

    fn lead_note(&mut self, m: i32, dur: f64) -> Vec<f64> {
        memo!(self, format!("lead {m} {dur:?}"), {
            let f = hzm(m);
            let k = t(dur + 0.15);
            let n = k.len();
            let vib: Vec<f64> = k
                .iter()
                .map(|k| {
                    1.0 + 0.004 * (2.0 * PI * 5.8 * k).sin() * clip((k - 0.15) * 4.0, 0.0, 1.0)
                })
                .collect();
            let f1: Vec<f64> = vib.iter().map(|v| f * v * 0.997).collect();
            let f2: Vec<f64> = vib.iter().map(|v| f * v * 1.003).collect();
            let f3: Vec<f64> = vib.iter().map(|v| f * v * 2.0).collect();
            let a = saw(&f1, 0.0);
            let b = saw(&f2, 0.5);
            let s = square(&f3, 0.5, 0.0);
            let x: Vec<f64> = (0..n).map(|i| 0.5 * (a[i] + b[i]) + 0.3 * s[i]).collect();
            let x = lp(&x, 3800.0);
            let e = env(n, 0.006, 0.18, 0.7, 0.12, dur);
            fades(&mul(&x, &e), 0.001, 0.04)
        })
    }

    fn stab(&mut self, out: &mut [f64], inst: Inst, notes: &[i32], at: f64, dur: f64, gain: f64) {
        for &m in notes {
            let x = inst(self, m, dur);
            place(out, &x, at, gain / (notes.len() as f64).sqrt());
        }
    }
}

fn pluck_saw(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.supersaw(m, d, true)
}
fn pad_saw(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.supersaw(m, d, false)
}
fn brass_soft(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.brass(m, d, 0.8)
}
fn brass_mid(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.brass(m, d, 0.9)
}
fn brass_full(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.brass(m, d, 1.0)
}
fn brass_bright(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.brass(m, d, 1.2)
}
fn rhodes_i(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.rhodes(m, d)
}
fn clav_i(g: &mut G, m: i32, d: f64) -> Vec<f64> {
    g.clav(m, d)
}

// ---- arrangement ------------------------------------------------------------

type Hook = &'static [(f64, f64, i32)];

// The hook's melodies over the drop's four chords, one bar each:
// (beat, length in beats, MIDI note).
fn hooks(style: &str) -> [Hook; 4] {
    match style {
        "funk" => [
            &[
                (0.0, 0.25, 72),
                (0.75, 0.25, 72),
                (1.5, 0.5, 77),
                (2.5, 0.25, 76),
                (3.0, 0.5, 72),
            ],
            &[
                (0.0, 0.25, 74),
                (0.75, 0.25, 74),
                (1.5, 0.5, 79),
                (2.5, 0.25, 77),
                (3.0, 0.5, 74),
            ],
            &[
                (0.0, 0.25, 71),
                (0.75, 0.25, 71),
                (1.5, 0.5, 76),
                (2.5, 0.25, 74),
                (3.0, 0.5, 71),
            ],
            &[
                (0.0, 0.25, 72),
                (0.5, 0.25, 72),
                (1.0, 0.5, 76),
                (1.75, 0.25, 74),
                (2.0, 0.5, 72),
                (3.0, 1.0, 69),
            ],
        ],
        "dance" => [
            &[
                (0.0, 0.75, 76),
                (0.75, 0.75, 76),
                (1.5, 0.5, 74),
                (2.0, 1.0, 72),
                (3.0, 0.5, 69),
                (3.5, 0.5, 72),
            ],
            &[
                (0.0, 0.75, 77),
                (0.75, 0.75, 76),
                (1.5, 0.5, 72),
                (2.0, 1.5, 69),
                (3.5, 0.5, 72),
            ],
            &[
                (0.0, 0.75, 79),
                (0.75, 0.75, 76),
                (1.5, 0.5, 72),
                (2.0, 1.0, 76),
                (3.0, 1.0, 74),
            ],
            &[
                (0.0, 0.75, 74),
                (0.75, 0.75, 71),
                (1.5, 0.5, 67),
                (2.0, 1.0, 71),
                (3.0, 0.5, 74),
                (3.5, 0.5, 76),
            ],
        ],
        _ => [
            &[
                (0.0, 0.5, 67),
                (0.5, 0.5, 72),
                (1.0, 1.0, 76),
                (2.0, 0.75, 79),
                (2.75, 0.25, 76),
                (3.0, 1.0, 72),
            ],
            &[
                (0.0, 0.5, 69),
                (0.5, 0.5, 72),
                (1.0, 1.0, 76),
                (2.0, 1.0, 81),
                (3.0, 1.0, 76),
            ],
            &[
                (0.0, 0.5, 77),
                (0.5, 0.5, 76),
                (1.0, 0.5, 74),
                (1.5, 0.5, 72),
                (2.0, 1.0, 69),
                (3.0, 1.0, 72),
            ],
            &[
                (0.0, 0.75, 74),
                (0.75, 0.25, 74),
                (1.0, 0.5, 71),
                (1.5, 0.5, 74),
                (2.0, 2.0, 79),
            ],
        ],
    }
}

struct Mix {
    core: Vec<f64>,
    band: Vec<f64>,
    hook: Vec<f64>,
}

impl Mix {
    fn new(length: f64) -> Self {
        let n = (length * SR) as usize;
        Mix {
            core: vec![0.0; n],
            band: vec![0.0; n],
            hook: vec![0.0; n],
        }
    }
}

/// One bar of the core's beat.
fn drums_bar(
    g: &mut G,
    s: &Song,
    style: &str,
    mix: &mut Mix,
    at: f64,
    kind: &str,
    i: usize,
    n: usize,
) {
    let b = s.beat;
    let c = &mut mix.core;
    if kind == "end" {
        return;
    }
    if style == "dance" {
        let four =
            kind != "break" && !(kind == "intro" && i < 2) && !(kind == "build" && i == n - 1);
        for q in 0..4 {
            let q = q as f64;
            if four {
                place(c, &g.kick("dance"), at + q * b, 0.9);
            }
            place(
                c,
                &g.hat(false),
                at + (q + 0.5) * b,
                if kind != "break" { 0.35 } else { 0.2 },
            );
            if ["drop", "finale", "call", "verse"].contains(&kind) {
                place(c, &g.hat(false), at + (q + 0.25) * b, 0.12);
                place(c, &g.hat(false), at + (q + 0.75) * b, 0.12);
            }
        }
        if ["verse", "call", "drop", "finale"].contains(&kind) {
            for q in [1.0, 3.0] {
                place(c, &g.snare("dance"), at + q * b, 0.55);
            }
        }
        if kind == "intro" && i == 1 {
            for q in 0..4 {
                place(c, &g.sticks(), at + q as f64 * b, 0.4);
            }
        }
    } else if style == "parade" {
        // The bass drum on the beat (strong on one and three), the snare
        // line's cadence on eighths with accents.
        if kind == "break" {
            for q in [0.0, 2.0] {
                place(c, &g.kick("parade"), at + q * b, 0.6);
            }
            for e in 0..8 {
                place(c, &g.snare("parade"), at + e as f64 * b / 2.0, 0.12);
            }
            return;
        }
        for q in 0..4 {
            place(
                c,
                &g.kick("parade"),
                at + q as f64 * b,
                if q % 2 == 0 { 0.85 } else { 0.5 },
            );
        }
        if kind == "intro" && i < 2 {
            for e in 0..8 {
                place(
                    c,
                    &g.snare("parade"),
                    at + e as f64 * b / 2.0,
                    if e % 2 == 0 { 0.35 } else { 0.2 },
                );
            }
            return;
        }
        for e in 0..8 {
            let accent = e == 2 || e == 6;
            place(
                c,
                &g.snare("parade"),
                at + e as f64 * b / 2.0,
                if accent { 0.55 } else { 0.25 },
            );
        }
        if ["drop", "finale", "verse"].contains(&kind) {
            for e in [5.0, 7.0] {
                place(c, &g.snare("parade"), at + e * b / 2.0 + b / 4.0, 0.18);
            }
        }
    } else {
        if kind == "intro" && i < 2 {
            for e in 0..16 {
                place(
                    c,
                    &g.hat(false),
                    at + e as f64 * b / 4.0,
                    if e % 2 == 0 { 0.3 } else { 0.15 },
                );
            }
            if i == 1 {
                for q in 0..4 {
                    place(c, &g.sticks(), at + q as f64 * b, 0.4);
                }
            }
            return;
        }
        if kind == "break" {
            for e in 0..8 {
                place(c, &g.hat(false), at + e as f64 * b / 2.0, 0.22);
            }
            place(c, &g.kick("funk"), at, 0.6);
            return;
        }
        for pos in [0.0, 0.75, 2.5] {
            place(c, &g.kick("funk"), at + pos * b, 0.85);
        }
        for q in [1.0, 3.0] {
            place(c, &g.snare("funk"), at + q * b, 0.6);
        }
        for pos in [1.75, 3.5] {
            place(c, &g.snare("funk"), at + pos * b, 0.12);
        }
        for e in 0..16 {
            let open = e == 14 && (kind == "drop" || kind == "finale");
            place(
                c,
                &g.hat(open),
                at + e as f64 * b / 4.0,
                if e % 2 == 0 { 0.32 } else { 0.14 },
            );
        }
    }
}

fn bass_bar(
    g: &mut G,
    s: &Song,
    style: &str,
    mix: &mut Mix,
    at: f64,
    kind: &str,
    chord: &str,
    i: usize,
) {
    let b = s.beat;
    let r = if style != "parade" {
        root(chord, 33)
    } else {
        root(chord, 34)
    };
    if kind == "end" || (kind == "intro" && i < 2) {
        return;
    }
    let c = &mut mix.core;
    if style == "dance" {
        if kind == "break" {
            place(c, &g.bass_note("dance", r, 4.0 * b * 0.95), at, 0.6);
            return;
        }
        for q in 0..4 {
            place(
                c,
                &g.bass_note("dance", r + 12, b * 0.4),
                at + (q as f64 + 0.5) * b,
                0.75,
            );
        }
        if kind == "drop" || kind == "finale" {
            place(c, &g.bass_note("dance", r, b * 0.3), at, 0.6);
        }
    } else if style == "parade" {
        let fifth = if r + 7 < 48 { r + 7 } else { r - 5 };
        if kind == "break" {
            place(c, &g.bass_note("parade", r, 2.0 * b * 0.9), at, 0.8);
            place(
                c,
                &g.bass_note("parade", fifth, 2.0 * b * 0.9),
                at + 2.0 * b,
                0.7,
            );
            return;
        }
        for (q, m) in [(0.0, r), (2.0, fifth)] {
            place(c, &g.bass_note("parade", m, b * 0.8), at + q * b, 0.85);
        }
        if kind == "drop" || kind == "finale" {
            let m = if r + 12 < 52 { r + 12 } else { r };
            place(c, &g.bass_note("parade", m, b * 0.4), at + 3.5 * b, 0.4);
        }
    } else {
        if kind == "break" {
            place(c, &g.bass_note("funk", r, 2.5 * b), at, 0.8);
            place(c, &g.bass_note("funk", r + 7, b * 0.5), at + 3.0 * b, 0.6);
            return;
        }
        let line = [
            (0.0, 0.5, r, 1.0),
            (0.75, 0.25, r + 12, 0.7),
            (1.0, 0.25, r, 0.7),
            (1.5, 0.25, r + 7, 0.75),
            (2.0, 0.5, r, 0.95),
            (2.75, 0.25, r + 12, 0.7),
            (3.0, 0.25, r + 7, 0.7),
            (3.5, 0.25, r + 12, 0.75),
        ];
        for (pos, ln, m, gn) in line {
            place(
                c,
                &g.bass_note("funk", m, ln * b * 0.9),
                at + pos * b,
                0.85 * gn,
            );
        }
    }
}

/// The core's chords and the band layer's extra rhythm section.
fn chords_bar(
    g: &mut G,
    s: &Song,
    style: &str,
    mix: &mut Mix,
    at: f64,
    kind: &str,
    chord: &str,
    i: usize,
) {
    let b = s.beat;
    if kind == "end" {
        return;
    }
    let full = ["drop", "finale", "verse", "call", "build"].contains(&kind);
    if style == "dance" {
        for m in chord_tones(chord, 57, 4) {
            let p = g.pad_note(m, 4.0 * b);
            place(&mut mix.core, &p, at, 0.11);
        }
        if full {
            for q in 0..4 {
                g.stab(
                    &mut mix.band,
                    pluck_saw,
                    &chord_tones(chord, 60, 4),
                    at + (q as f64 + 0.5) * b,
                    b * 0.35,
                    0.9,
                );
            }
            if kind == "drop" || kind == "finale" {
                for q in [1.0, 3.0] {
                    place(&mut mix.band, &g.clap(), at + q * b, 0.6);
                }
                for e in 0..16 {
                    place(
                        &mut mix.band,
                        &g.shaker(),
                        at + e as f64 * b / 4.0,
                        if e % 2 == 1 { 0.18 } else { 0.25 },
                    );
                }
            }
        }
        if kind == "break" {
            g.stab(
                &mut mix.band,
                pad_saw,
                &chord_tones(chord, 60, 4),
                at,
                4.0 * b * 0.95,
                0.28,
            );
        }
    } else if style == "parade" {
        // Oom-pah: brass chords on two and four (trombones, in the core).
        let notes = chord_tones(chord, 53, 3);
        if kind == "break" {
            g.stab(&mut mix.core, brass_soft, &notes, at, 4.0 * b * 0.9, 0.5);
        } else if !(kind == "intro" && i < 2) {
            for q in [1.0, 3.0] {
                g.stab(&mut mix.core, brass_mid, &notes, at + q * b, b * 0.55, 0.55);
            }
        }
        // The band: tenor drums, cymbal clashes, a glockenspiel, horn stabs.
        if full {
            for (e, f0) in [(0.0, 180), (1.5, 150), (2.5, 220), (3.25, 180), (3.5, 150)] {
                place(&mut mix.band, &g.tom(f0), at + e * b, 0.4);
            }
            if i % 2 == 0 {
                place(&mut mix.band, &g.crash(Some(1.6)), at, 0.35);
            }
            let arp = chord_tones(chord, 79, 4);
            for e in 0..8 {
                let idx = [0, 1, 2, 3, 2, 1, 2, 3][e];
                let gl = g.glock(arp[idx], b / 2.0);
                place(
                    &mut mix.band,
                    &gl,
                    at + e as f64 * b / 2.0,
                    if e % 2 == 0 { 0.28 } else { 0.18 },
                );
            }
            g.stab(
                &mut mix.band,
                brass_full,
                &chord_tones(chord, 60, 3),
                at + 3.5 * b,
                b * 0.4,
                0.45,
            );
        }
    } else {
        // Rhodes stabs on the off-beats (core); clav chops, congas and a
        // tambourine (band).
        let notes = chord_tones(chord, 57, 4);
        if kind == "break" {
            g.stab(&mut mix.core, rhodes_i, &notes, at, 4.0 * b * 0.9, 0.55);
        } else if !(kind == "intro" && i < 2) {
            for pos in [1.5, 3.5] {
                g.stab(&mut mix.core, rhodes_i, &notes, at + pos * b, b * 0.4, 0.45);
            }
        }
        if full {
            let cl = chord_tones(chord, 64, 3);
            for e in [0, 3, 6, 8, 10, 11, 14] {
                g.stab(
                    &mut mix.band,
                    clav_i,
                    &cl,
                    at + e as f64 * b / 4.0,
                    b * 0.2,
                    if e % 4 == 0 { 0.55 } else { 0.4 },
                );
            }
            for (pos, hi) in [
                (0.5, true),
                (1.5, false),
                (1.75, false),
                (2.5, true),
                (3.5, false),
                (3.75, true),
            ] {
                place(&mut mix.band, &g.conga(hi), at + pos * b, 0.35);
            }
            if kind == "drop" || kind == "finale" {
                for e in 0..8 {
                    place(
                        &mut mix.band,
                        &g.tambourine(),
                        at + e as f64 * b / 2.0,
                        if e % 2 == 1 { 0.22 } else { 0.12 },
                    );
                }
            }
        }
    }
}

fn caller(g: &mut G, style: &str, m: i32, dur: f64) -> Vec<f64> {
    match style {
        "dance" => g.lead_note(m, dur),
        "parade" => g.brass(m, dur, 1.3),
        _ => g.brass(m, dur, 1.2),
    }
}

/// A call bar: the band's phrase, in the core (always heard).
fn calls_bar(
    g: &mut G,
    s: &Song,
    style: &str,
    mix: &mut Mix,
    at: f64,
    bar_index: usize,
    chord: &str,
) {
    let Some((is_call, pattern)) = s.call_of(bar_index) else {
        return;
    };
    if !is_call {
        return;
    }
    let tones = anchor_notes(chord, if style != "parade" { 64 } else { 67 });
    for &(beat, rank) in pattern {
        let m = tones[rank];
        let pos = at + beat as f64 * s.beat;
        let x = caller(g, style, m, s.beat * 0.6);
        place(&mut mix.core, &x, pos, 0.5);
        if style == "funk" {
            let x = caller(g, style, third_below(m), s.beat * 0.6);
            place(&mut mix.core, &x, pos, 0.3);
        }
        if style == "parade" {
            let x = g.glock(m + 12, s.beat);
            place(&mut mix.core, &x, pos, 0.2);
        }
    }
}

fn hook_bar(
    g: &mut G,
    s: &Song,
    style: &str,
    mix: &mut Mix,
    at: f64,
    kind: &str,
    chord: &str,
    i: usize,
) {
    let b = s.beat;
    let h = &mut mix.hook;
    if kind == "drop" || kind == "finale" {
        for &(pos, ln, m) in hooks(style)[i % 4] {
            let d = ln * b * 0.88;
            let p = at + pos * b;
            if style == "dance" {
                place(h, &g.lead_note(m, d), p, 0.6);
                place(h, &g.supersaw(m + 12, d, true), p, 0.18);
            } else if style == "parade" {
                place(h, &g.brass(m, d, 1.3), p, 0.55);
                place(h, &g.brass(third_below(m), d, 1.1), p, 0.32);
                if kind == "finale" {
                    place(h, &g.glock(m + 12, ln * b), p, 0.22);
                }
            } else {
                place(h, &g.brass(m, d, 1.25), p, 0.55);
                place(h, &g.brass(third_below(m), d, 1.1), p, 0.35);
                place(h, &g.brass(m - 12, d, 1.0), p, 0.2);
            }
        }
    } else if kind == "verse" && i >= 4 {
        // A lighter line in the verse's second half.
        let tones = chord_tones(chord, 67, 4);
        for (pos, idx) in [(0.0, 0), (0.75, 1), (1.5, 2), (2.5, 3), (3.0, 2)] {
            let note = if style == "dance" {
                g.lead_note(tones[idx], b * 0.4)
            } else {
                g.brass(tones[idx], b * 0.4, 1.0)
            };
            place(h, &note, at + pos * b, 0.35);
        }
    } else if kind == "build" {
        // Rising notes into the drop: eighths, then sixteenths.
        let tones = chord_tones(chord, 60 + 5 * i as i32, 4);
        let per = if i < 2 { 8 } else { 16 };
        for e in 0..per {
            let m = tones[e % 4] + 12 * (e / 8) as i32;
            let note = match style {
                "dance" => g.supersaw(m, 4.0 * b / per as f64 * 0.8, true),
                "parade" => g.glock(m + 12, b),
                _ => g.clav(m, b * 0.2),
            };
            place(h, &note, at + (e * 4) as f64 * b / per as f64, 0.3);
        }
    } else if kind == "break" {
        let m = chord_tones(chord, 72, 1)[0];
        let note = if style == "dance" {
            g.lead_note(m, 3.5 * b)
        } else {
            g.brass(m, 3.5 * b, 0.8)
        };
        place(h, &note, at, 0.3);
    }
}

/// Builds: a snare roll that speeds up, and a riser.
fn build_fx(g: &mut G, s: &Song, style: &str, mix: &mut Mix, at: f64, i: usize, n: usize) {
    let b = s.beat;
    if i == 0 {
        let r = g.riser(n as f64 * s.bar);
        place(&mut mix.core, &r, at, 0.35);
    }
    let per = [4, 8, 16, 32][i.min(3)];
    let sn = g.snare(if style == "parade" { "parade" } else { "dance" });
    for e in 0..per {
        let gn = 0.15 + 0.35 * ((i * per + e) as f64 / (n * per) as f64);
        place(&mut mix.core, &sn, at + (e * 4) as f64 * b / per as f64, gn);
    }
}

/// The end: everyone on one big chord, ringing out.
fn final_hit(g: &mut G, style: &str, mix: &mut Mix, at: f64, chord: &str) {
    let fin = chord_tones(chord, 57, 5);
    let c = &mut mix.core;
    place(c, &g.impact(), at, 0.8);
    place(c, &g.kick(style), at, 1.0);
    place(c, &g.bass_note(style, root(chord, 33), 3.0), at, 0.9);
    if style == "dance" {
        g.stab(c, pad_saw, &fin, at, 3.0, 0.9);
    } else if style == "parade" {
        g.stab(c, brass_bright, &fin, at, 3.0, 0.9);
        let gl = g.glock(fin[fin.len() - 1] + 12, 1.0);
        place(c, &gl, at, 0.4);
    } else {
        g.stab(c, brass_bright, &fin, at, 2.5, 0.8);
        g.stab(c, rhodes_i, &fin, at, 3.0, 0.5);
    }
}

fn render(g: &mut G, song: &Song, style: &str) -> Mix {
    let mut m = Mix::new(song.length + 3.0);
    for (bi, &(kind, chord, i, n, _)) in song.bars.iter().enumerate() {
        let at = bi as f64 * song.bar;
        drums_bar(g, song, style, &mut m, at, kind, i, n);
        bass_bar(g, song, style, &mut m, at, kind, chord, i);
        chords_bar(g, song, style, &mut m, at, kind, chord, i);
        calls_bar(g, song, style, &mut m, at, bi, chord);
        hook_bar(g, song, style, &mut m, at, kind, chord, i);
        if kind == "build" {
            build_fx(g, song, style, &mut m, at, i, n);
        }
        if (kind == "drop" || kind == "finale") && i == 0 {
            place(&mut m.core, &g.impact(), at, 0.7);
        } else if (kind == "drop" && i % 4 == 0) || (kind == "finale" && i % 2 == 0) {
            place(&mut m.core, &g.crash(None), at, 0.4);
        }
        if kind == "finale" {
            // Bigger than the drop: claps on two and four for everyone.
            for q in [1.0, 3.0] {
                place(&mut m.core, &g.clap(), at + q * song.beat, 0.35);
            }
        }
        if ["verse", "call", "break"].contains(&kind) && i == 0 {
            place(&mut m.core, &g.crash(None), at, 0.35);
        }
        if kind == "end" && i == 0 {
            final_hit(g, style, &mut m, at, chord);
        }
    }
    if style == "dance" {
        // Sidechain pumping: the band ducks under every kick (not in the
        // breakdown or the build's last bar, which have no kick).
        let mut duck = vec![1.0f64; m.core.len()];
        let ln = (song.beat * SR) as usize;
        let shape: Vec<f64> = (0..ln)
            .map(|i| 1.0 - 0.7 * (-(i as f64 / SR) * 9.0).exp())
            .collect();
        for (bi, &(kind, _, i, n, _)) in song.bars.iter().enumerate() {
            if ["break", "end", "intro"].contains(&kind) || (kind == "build" && i == n - 1) {
                continue;
            }
            for q in 0..4 {
                let s0 = ((bi as f64 * song.bar + q as f64 * song.beat) * SR) as usize;
                let end = (s0 + ln).min(duck.len());
                for j in s0..end {
                    duck[j] = duck[j].min(shape[j - s0]);
                }
            }
        }
        for (v, d) in m.band.iter_mut().zip(&duck) {
            *v *= d;
        }
        for (v, d) in m.hook.iter_mut().zip(&duck) {
            *v *= 0.5 + 0.5 * d;
        }
    }
    m
}

/// Reverb, then level the body of the song to `target` RMS (where it
/// plays).
fn finish(g: &mut G, stem: &[f64], target: f64, wet: f64, song: &Song, secs: f64) -> Vec<f64> {
    let stem = if wet != 0.0 {
        g.reverb(stem, secs, wet)
    } else {
        stem.to_vec()
    };
    let a = (4.0 * song.bar * SR) as usize;
    let z = ((song.bars.len() - 2) as f64 * song.bar * SR) as usize;
    let body = &stem[a..z];
    let mut live: Vec<f64> = Vec::new();
    for blk in body[..body.len() / 2205 * 2205].chunks(2205) {
        let sq: Vec<f64> = blk.iter().map(|v| v * v).collect();
        if mean(&sq).sqrt() > 0.003 {
            live.extend_from_slice(blk);
        }
    }
    let level = if live.is_empty() { 1.0 } else { rms9(&live) };
    let mut stem = soft_limit(&scale(&stem, target / level), 0.85);
    stem.truncate(((song.length + 2.5) * SR) as usize);
    let n = (1.5 * SR) as usize;
    let len = stem.len();
    for (i, f) in linspace(1.0, 0.0, n).iter().enumerate() {
        stem[len - n + i] *= f;
    }
    fades(&stem, 0.003, 0.05)
}

fn make_song(g: &mut G, out: &Path, sid: &'static str) -> (Song, Vec<Vec<f64>>) {
    let song = Song::new(sid);
    fs::write(out.join(format!("song_{sid}.txt")), song.chart()).expect("cannot write the chart");
    let mut m = render(g, &song, sid);
    let core = std::mem::take(&mut m.core);
    let band = std::mem::take(&mut m.band);
    let hook = std::mem::take(&mut m.hook);
    let mut stems = vec![
        finish(g, &core, 0.14, 0.12, &song, 1.1),
        finish(g, &band, 0.07, 0.2, &song, 1.1),
        finish(g, &hook, 0.075, 0.25, &song, 1.3),
    ];
    // The game plays the three together: their sum stays under full scale.
    let sum3 = |s: &[Vec<f64>]| -> Vec<f64> {
        (0..s[0].len())
            .map(|i| s[0][i] + s[1][i] + s[2][i])
            .collect()
    };
    let pk = peak(&sum3(&stems));
    if pk > 0.9 {
        for st in stems.iter_mut() {
            *st = scale(st, 0.9 / pk);
        }
    }
    for (name, x) in ["core", "band", "hook"].iter().zip(&stems) {
        save_ogg(out, &format!("song_{sid}_{name}.ogg"), x, SR as u32);
    }
    let full = sum3(&stems);
    println!(
        "{sid}: {:.1} s, {} bars at {} bpm; full mix peak {:.2}, rms {:.3}",
        song.length,
        song.bars.len(),
        song.bpm,
        peak(&full),
        rms9(&full)
    );
    // The lobby loop: four bars of the verse's groove with the band, the
    // tails wrapped round so it loops without a seam.
    let verse: Vec<usize> = song
        .bars
        .iter()
        .enumerate()
        .filter(|(_, b)| b.0 == "verse")
        .map(|(i, _)| i)
        .take(4)
        .collect();
    let mut lp_mix = Mix::new(4.0 * song.bar + 3.0);
    for (j, &bi) in verse.iter().enumerate() {
        let chord = song.bars[bi].1;
        let at = j as f64 * song.bar;
        drums_bar(g, &song, sid, &mut lp_mix, at, "verse", 4, 8);
        bass_bar(g, &song, sid, &mut lp_mix, at, "verse", chord, 4);
        chords_bar(g, &song, sid, &mut lp_mix, at, "verse", chord, 4);
    }
    let rc = g.reverb(&lp_mix.core, 1.0, 0.1);
    let rb = g.reverb(&lp_mix.band, 1.0, 0.15);
    let x: Vec<f64> = (0..rc.len()).map(|i| rc[i] + rb[i] * 0.5).collect();
    let ln = (4.0 * song.bar * SR) as usize;
    let mut body = x[..ln].to_vec();
    for i in 0..x.len() - ln {
        body[i] += x[ln + i];
    }
    let r = rms9(&body);
    let body = scale(&body, 0.12 / r);
    save_ogg(
        out,
        &format!("song_{sid}_loop.ogg"),
        &soft_limit(&body, 0.85),
        SR as u32,
    );
    (song, stems)
}

// ---- the players' voices ----------------------------------------------------

fn v_marimba(g: &mut G, m: i32) -> Vec<f64> {
    let f = hzm(m);
    let k = t(0.9);
    let dec = 3.4 + m as f64 * 0.04;
    let r = g.randn(k.len());
    let mallet = lp(&r, 3000.0);
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let k = k[i];
            let mut x = (2.0 * PI * f * k).sin() * (-k * dec).exp();
            x += 0.4 * (2.0 * PI * f * 3.93 * k).sin() * (-k * dec * 3.5).exp();
            x += 0.15 * (2.0 * PI * f * 9.2 * k).sin() * (-k * dec * 7.0).exp();
            x + mallet[i] * (-k * 160.0).exp() * 0.35
        })
        .collect();
    fades(&x, 0.001, 0.06)
}

fn v_trumpet(g: &mut G, m: i32) -> Vec<f64> {
    // A bright brass stab: a quick bloom, a short sustain, a soft release.
    let f = hzm(m);
    let k = t(0.7);
    let n = k.len();
    let e = env(n, 0.018, 0.12, 0.6, 0.18, 0.22);
    let fv: Vec<f64> = k
        .iter()
        .map(|k| f * (1.0 + 0.004 * (2.0 * PI * 5.5 * k).sin() * clip((k - 0.2) * 4.0, 0.0, 1.0)))
        .collect();
    let x = saw(&fv, 0.0);
    let (lo, hi) = (lp(&x, 900.0), lp(&x, 3600.0));
    let r = g.randn(n);
    let br = bp(&r, 900.0, 2600.0);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let w = clip(e[i] * 1.3, 0.0, 1.0).powf(1.3);
            let x = lo[i] * (1.0 - w) + hi[i] * w;
            x * e[i] * 0.6 + br[i] * (-k[i] * 40.0).exp() * 0.06
        })
        .collect();
    fades(&x, 0.002, 0.04)
}

fn v_bass(m: i32) -> Vec<f64> {
    let f = hzm(m);
    let k = t(0.7);
    let n = k.len();
    let e = env(n, 0.004, 0.2, 0.5, 0.2, 0.25);
    let s = sawc(f, n, 0.0);
    let x: Vec<f64> = (0..n)
        .map(|i| 0.6 * s[i] + 0.8 * (2.0 * PI * f * k[i]).sin())
        .collect();
    let y = xfade(&lp(&x, 2200.0), &lp(&x, 320.0), &ex(&k, 10.0));
    fades(&mul(&y, &e), 0.001, 0.04)
}

fn v_lead(m: i32) -> Vec<f64> {
    let f = hzm(m);
    let k = t(0.7);
    let n = k.len();
    let e = env(n, 0.006, 0.15, 0.6, 0.22, 0.2);
    let a = sawc(f * 0.996, n, 0.0);
    let b = sawc(f * 1.004, n, 0.4);
    let s = squarec(f * 2.0, n, 0.5);
    let x: Vec<f64> = (0..n).map(|i| 0.5 * (a[i] + b[i]) + 0.25 * s[i]).collect();
    let y = xfade(&lp(&x, 5200.0), &lp(&x, 1800.0), &ex(&k, 8.0));
    let y: Vec<f64> = (0..n).map(|i| y[i] * e[i] * 0.5).collect();
    fades(&y, 0.002, 0.04)
}

fn v_laser(m: i32) -> Vec<f64> {
    let f = hzm(m);
    let k = t(0.55);
    let sweep: Vec<f64> = k
        .iter()
        .map(|k| f * (1.0 + 1.5 * (-k * 38.0).exp()))
        .collect();
    let ph: Vec<f64> = cumsum(&sweep).iter().map(|c| c / SR).collect();
    let x: Vec<f64> = (0..k.len())
        .map(|i| {
            let md = (2.0 * PI * ph[i] * 2.0).sin() * 0.8 * (-k[i] * 6.0).exp();
            (2.0 * PI * ph[i] + md).sin() + 0.25 * (2.0 * PI * ph[i] * 2.01).sin()
        })
        .collect();
    let l = lp(&x, 5000.0);
    let y: Vec<f64> = (0..k.len())
        .map(|i| l[i] * ((-k[i] * 5.0).exp() * clip(k[i] / 0.004, 0.0, 1.0)))
        .collect();
    fades(&y, 0.001, 0.05)
}

fn v_drum(g: &mut G, piece: &str) -> Vec<f64> {
    match piece {
        "kick" => g.kick("dance"),
        "tom_low" => g.tom(100),
        "tom_high" => g.tom(170),
        "snare" => {
            let s = g.snare("dance");
            let c = g.clap();
            (0..s.len())
                .map(|i| s[i] + c.get(i).copied().unwrap_or(0.0) * 0.4)
                .collect()
        }
        "hat" => {
            let k = t(0.25);
            let h = g.hat(true);
            (0..k.len()).map(|i| h[i] * (-k[i] * 6.0).exp()).collect()
        }
        _ => g.crash(Some(1.8)),
    }
}

fn melodic(g: &mut G, name: &str, m: i32) -> Vec<f64> {
    match name {
        "marimba" => v_marimba(g, m),
        "trumpet" => v_trumpet(g, m),
        "bass" => v_bass(m),
        "lead" => v_lead(m),
        _ => v_laser(m),
    }
}

fn target(name: &str) -> f64 {
    match name {
        "marimba" => 0.17,
        "trumpet" => 0.15,
        "bass" => 0.18,
        "lead" => 0.14,
        "laser" => 0.14,
        "kick" => 0.24,
        "tom_low" => 0.18,
        "tom_high" => 0.17,
        "snare" => 0.18,
        "hat" => 0.08,
        _ => 0.08,
    }
}

fn needed_notes(base: i32) -> Vec<i32> {
    let mut notes: Vec<i32> = CHORDS
        .iter()
        .flat_map(|(c, _)| anchor_notes(c, base))
        .collect();
    notes.sort();
    notes.dedup();
    notes
}

fn level(x: &[f64], target: f64) -> Vec<f64> {
    let x = scale(x, target / loudness(x));
    let pk = peak(&x);
    if pk > 0.95 { scale(&x, 0.95 / pk) } else { x }
}

fn make_voices(g: &mut G, out: &Path) {
    let mut total = 0;
    for (name, base) in VOICES {
        let notes = needed_notes(base);
        for &m in &notes {
            let x = melodic(g, name, m);
            save_ogg(
                out,
                &format!("{name}_{m}.ogg"),
                &level(&x, target(name)),
                SR as u32,
            );
            total += 1;
        }
        println!(
            "{name}: {} notes ({}..{})",
            notes.len(),
            notes[0],
            notes[notes.len() - 1]
        );
    }
    for piece in DRUMS {
        let x = v_drum(g, piece);
        save_ogg(
            out,
            &format!("drums_{piece}.ogg"),
            &level(&x, target(piece)),
            SR as u32,
        );
        total += 1;
    }
    println!("{total} voice files");
}

// ---- crowd and stage effects ------------------------------------------------

/// A crowd cheering: many voices, each a rising-then-falling "woo" or
/// "yeah" through its own vowel, over clapping.
fn crowd(g: &mut G, secs: f64, voices: usize, peak_at: f64, applause: f64) -> Vec<f64> {
    let k = t(secs);
    let n = k.len();
    let mut out = vec![0.0; n];
    let vowels = [
        (300.0, 870.0),
        (700.0, 1220.0),
        (500.0, 1000.0),
        (400.0, 2000.0),
        (650.0, 1700.0),
    ];
    for _ in 0..voices {
        let on = g.rng.uniform(0.0, peak_at * 0.8);
        let ln = g.rng.uniform(0.7, secs - on);
        let f0 = if g.rng.uniform(0.0, 1.0) < 0.5 {
            g.rng.uniform(140.0, 230.0)
        } else {
            g.rng.uniform(230.0, 420.0)
        };
        let rr = g.rng.uniform(0.2, 0.5);
        let f: Vec<f64> = k
            .iter()
            .map(|k| {
                let kk = (k - on).max(0.0);
                let rise = clip(kk / rr, 0.0, 1.0);
                f0 * (1.0 + 0.35 * rise - 0.3 * clip((kk - ln * 0.6) / (ln * 0.4), 0.0, 1.0))
                    * (1.0 + 0.01 * (2.0 * PI * 5.5 * kk).sin())
            })
            .collect();
        let ph = g.rng.uniform(0.0, 1.0);
        let src = saw(&f, ph);
        let (f1, f2) = vowels[g.rng.below(vowels.len())];
        let a = bp(&src, f1 * 0.8, f1 * 1.25);
        let b = bp(&src, f2 * 0.85, f2 * 1.2);
        let gain = g.rng.uniform(0.5, 1.0);
        for i in 0..n {
            let kk = (k[i] - on).max(0.0);
            let x = a[i] + 0.5 * b[i];
            let e = clip(kk / 0.08, 0.0, 1.0)
                * clip((on + ln - k[i]) / 0.4, 0.0, 1.0)
                * if k[i] >= on { 1.0 } else { 0.0 };
            out[i] += x * e * gain;
        }
    }
    let r = rms9(&out);
    let out: Vec<f64> = out.iter().map(|v| v / r).collect();
    let mut claps = vec![0.0; n];
    let bk = t(0.04);
    let mut bursts = Vec::new();
    for lo in [800.0, 1000.0, 1300.0, 1600.0] {
        let r = g.randn((0.04 * SR) as usize);
        let b = bp(&r, lo, lo * 2.2);
        bursts.push(
            (0..b.len())
                .map(|i| b[i] * (-bk[i] * 90.0).exp())
                .collect::<Vec<f64>>(),
        );
    }
    let count = (secs * applause) as usize;
    for _ in 0..count {
        let bi = g.rng.below(bursts.len());
        let at = g.rng.uniform(0.0, secs - 0.05);
        let gn = g.rng.uniform(0.3, 1.0);
        place(&mut claps, &bursts[bi], at, gn);
    }
    if count > 0 {
        let r = rms9(&claps);
        for v in claps.iter_mut() {
            *v /= r;
        }
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let shape = clip(k[i] / (peak_at * 0.6), 0.0, 1.0)
                * clip((secs - k[i]) / (secs - peak_at), 0.0, 1.0).powf(0.8);
            (out[i] * 0.8 + claps[i] * 0.5) * shape
        })
        .collect();
    let x = g.reverb(&hp(&x, 120.0), 1.4, 0.35);
    fades(&lp(&x, 6000.0), 0.01, 0.2)
}

fn pyro(g: &mut G) -> Vec<f64> {
    let k = t(1.6);
    let n = k.len();
    let r = g.randn(n);
    let sf = sweep_filter(&r, 2500.0, 300.0);
    let mut crackle = vec![0.0; n];
    let r60 = g.randn(60);
    let click = hp(&r60, 3000.0);
    for _ in 0..60 {
        let at = g.rng.uniform(0.1, 1.4);
        let gn = g.rng.uniform(0.1, 0.5);
        place(&mut crackle, &click, at, gn);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let k = k[i];
            let roar = sf[i] * clip(k / 0.04, 0.0, 1.0) * (-k * 2.2).exp();
            let thump = (2.0 * PI * (45.0 + 30.0 * (-k * 20.0).exp()) * k).sin() * (-k * 6.0).exp();
            roar * 0.7 + thump * 0.6 + crackle[i] * (-k * 1.5).exp() * 0.3
        })
        .collect();
    fades(&x, 0.002, 0.2)
}

fn pick_chime(g: &mut G) -> Vec<f64> {
    let k = t(1.0);
    let mut x = vec![0.0; k.len()];
    for (j, m) in [84, 88, 91, 96].iter().enumerate() {
        let gl = g.glock(*m, 0.5);
        place(&mut x, &gl, j as f64 * 0.06, 0.5);
    }
    let r = g.randn(k.len());
    let h = hp(&r, 6000.0);
    let y: Vec<f64> = (0..k.len())
        .map(|i| x[i] + h[i] * (-k[i] * 5.0).exp() * 0.08)
        .collect();
    let y = g.reverb(&y, 0.8, 0.2);
    fades(&y, 0.001, 0.1)
}

fn make_fx(g: &mut G, out: &Path) {
    let fx = [
        ("fx_cheer.ogg", crowd(g, 2.8, 26, 0.6, 50.0), 0.16),
        ("fx_roar.ogg", crowd(g, 5.0, 60, 1.2, 120.0), 0.2),
        ("fx_applause.ogg", crowd(g, 4.5, 14, 0.6, 160.0), 0.16),
        ("fx_pyro.ogg", pyro(g), 0.2),
        ("fx_pick.ogg", pick_chime(g), 0.12),
    ];
    for (name, x, tg) in fx {
        let mut x = scale(&x, tg / rms9(&x[..(0.8 * SR) as usize]));
        let pk = peak(&x);
        if pk > 0.95 {
            for v in x.iter_mut() {
                *v *= 0.95 / pk;
            }
        }
        save_ogg(out, name, &x, SR as u32);
    }
    println!("fx: cheer, roar, applause, pyro, pick");
}

// ---- a listening clip -------------------------------------------------------

/// The dance song from its first build to the end of the drop, then the
/// finale's last bars and the final hit, at full power, with a trumpet
/// player answering cues on the beat.
fn demo(g: &mut G, path: &Path, song: &Song, stems: &[Vec<f64>]) {
    let seg = |a: f64, b: f64| -> Vec<f64> {
        let (a, b) = ((a * SR) as usize, ((b * SR) as usize).min(stems[0].len()));
        (a..b)
            .map(|i| stems.iter().map(|s| s[i]).sum::<f64>())
            .collect()
    };
    let b0 = song.bars.iter().position(|b| b.0 == "build").unwrap();
    let (a, b) = (b0 as f64 * song.bar, (b0 + 4 + 8) as f64 * song.bar);
    let f0 = song.bars.iter().position(|b| b.0 == "finale").unwrap();
    let (c, d) = ((f0 + 4) as f64 * song.bar, song.length + 2.5);
    let mut x = seg(a, b);
    x.extend(seg(c, d));
    let mut hits = vec![0.0; x.len()];
    let base = 58;
    for (off, start, bars) in [(0.0, b0, 12), (b - a, f0 + 4, 4)] {
        for j in 0..bars * 4 {
            let (kind, chord, _, _, _) = song.bars[start + j / 4];
            if kind == "build" || j % 4 == 3 {
                continue;
            }
            let note = anchor_notes(chord, base)[[2, 3, 4, 5][j % 4]];
            let v = level(&v_trumpet(g, note), target("trumpet"));
            place(&mut hits, &v, off + j as f64 * song.beat, 0.7);
        }
    }
    let mix: Vec<f64> = (0..x.len()).map(|i| x[i] + hits[i] * 0.85).collect();
    let mix = soft_limit(&mix, 0.95);
    write_wav(path, &pcm16(&mix), SR as u32, 1).expect("cannot write the demo");
    println!("demo: {} ({:.0} s)", path.display(), mix.len() as f64 / SR);
}

fn main() {
    let out = out_dir("neon-knockout");
    for e in fs::read_dir(&out).expect("output folder").flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".ogg") || name == "backing_chart.txt" {
            fs::remove_file(e.path()).expect("cannot remove an old file");
        }
    }
    let mut g = G {
        rng: Rng::new(1971),
        cache: HashMap::new(),
    };
    make_voices(&mut g, &out);
    make_fx(&mut g, &out);
    let mut dance = None;
    for sid in SONG_IDS {
        let r = make_song(&mut g, &out, sid);
        if sid == "dance" {
            dance = Some(r);
        }
        g.cache.clear();
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--demo") {
        let (song, stems) = dance.expect("the dance song");
        demo(
            &mut g,
            Path::new(args.get(i + 1).expect("--demo needs a file")),
            &song,
            &stems,
        );
    }
}
