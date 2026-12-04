//! Synthesizes Zombie Party's sounds and music into
//! game-modules/zombie-party/assets/ (16-bit mono WAV; the loops Ogg
//! Vorbis). Like the other sound generators, everything is made from code
//! (no samples), so it is ours to ship.
//!
//! Friendly and goofy, never scary: the zombies groan like sleepy uncles and
//! cheer like a happy crowd; nothing sounds like a mistake.
//!
//! - thwap.wav: a high five landing, a bright satisfying slap.
//! - pop.wav: a party popper and its confetti rustling down.
//! - wake.wav: a zombie waking up, a rising magical chime.
//! - groan.wav: a sleepy, goofy "uhhh... hm?" (a zombie asking).
//! - cheer.wav: a zombie's "woo-hoo!" with a little crowd.
//! - hug.wav: a warm "awww" with a soft chord.
//! - dance.wav: a dance-off won, a brass "ta-da!".
//! - conga.wav: the conga line joining, "one, two, three, kick!" on congas.
//! - wander.wav: a zombie wandering off happy, a little hum.
//! - leader.wav: the band leader's tuba "oom-pah" fanfare, a cymbal.
//! - lights.wav: the lights coming on, a hum rising, clicks, a shimmer.
//! - whoosh.wav: the camera gliding on, soft air.
//! - launch.wav: a firework launching, a soft thump and a rising whistle.
//! - boom.wav, boom_big.wav: a firework bursting, and a big one with a
//!   rolling rumble.
//! - crackle.wav: crackling stars.
//! - together.wav: something done together, a warm chord with bells.
//! - gloom.ogg: the sleepy night (a misty breeze, drips, a few crickets,
//!   far-off sleepy groans) (loop).
//! - music.ogg: the block party's band (F major, 120 bpm, an oom-pah polka:
//!   tuba, off-beat squeezebox chords, a clarinet tune, drums) (loop).
//!
//! usage: cargo run --release --bin zombie_party_sounds [-- --out DIR]
//! (from tools/assetgen)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 44100.0;
const AR: f64 = 22050.0;
const MR: f64 = 22050.0;
const BPM: f64 = 120.0;
const BEAT: f64 = 60.0 / BPM;
const BARS: usize = 8;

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

fn add(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

fn tt(n: usize, rate: f64) -> Vec<f64> {
    arange_t(n, rate)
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

/// A sine gliding from f0 to f1 (shape > 1: slow start).
fn glide(secs: f64, f0: f64, f1: f64, rate: f64, shape: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = linspace(0.0, 1.0, n)
        .iter()
        .map(|t| f0 + (f1 - f0) * t.powf(shape))
        .collect();
    phase_sin(&f, rate)
}

/// A soft plucked or struck note: a few decaying partials.
fn pluck(m: f64, secs: f64, rate: f64, bright: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f = note(m);
    let parts = [
        (1.0, 1.0, 2.5),
        (2.0, 0.35 * bright, 4.0),
        (3.0, 0.12 * bright, 6.0),
        (4.2, 0.08 * bright, 9.0),
    ];
    (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let mut s = 0.0;
            for (k, a, d) in parts {
                s += (2.0 * PI * f * k * t).sin() * a * (-t * d).exp();
            }
            s * 1f64.min(t / 0.004)
        })
        .collect()
}

/// A sung or groaned vowel: a buzzy glottal pulse (f0 gliding to f1)
/// through formant band-passes [(lo, hi, gain), ...].
fn voice(
    secs: f64,
    f0: f64,
    f1: f64,
    formants: &[(f64, f64, f64)],
    rate: f64,
    vibrato: f64,
    depth: f64,
) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            (f0 + (f1 - f0) * t / secs) * (1.0 + depth * (2.0 * PI * vibrato * t).sin())
        })
        .collect();
    let saw: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| {
            let ph = c / rate;
            2.0 * (ph - ph.floor()) - 1.0
        })
        .collect();
    let mut out = vec![0.0; n];
    for &(lo, hi, g) in formants {
        for (o, v) in out.iter_mut().zip(bp(&saw, lo, hi, rate)) {
            *o += v * g;
        }
    }
    out
}

/// A brassy note: odd and even harmonics swelling in, a soft attack.
fn brass(m: f64, secs: f64, rate: f64, bright: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f = note(m);
    let s: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            let mut s = 0.0;
            for k in 1..9 {
                let k = k as f64;
                s += (2.0 * PI * f * k * t + k).sin() * (1.0 / k) * 1f64.min(bright * 1.5 / k);
            }
            s
        })
        .collect();
    mul(
        &lp(&s, 600.0 + 2600.0 * bright, rate),
        &env(n, rate, 0.03, secs * 0.6, 2.5),
    )
}

/// Makes a loop seamless: the end crossfades into the start.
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

fn mix_at(dst: &mut [f64], src: &[f64], at: f64) {
    add_at(dst, at as usize, src, 1.0);
}

/// `np.sin(np.pi * np.linspace(0, 1, n)) ** p`.
fn arch(n: usize, p: f64) -> Vec<f64> {
    linspace(0.0, 1.0, n)
        .iter()
        .map(|u| (PI * u).sin().powf(p))
        .collect()
}

fn chord_sines(t: &[f64], ms: &[f64]) -> Vec<f64> {
    t.iter()
        .map(|t| {
            let mut s = 0.0;
            for &m in ms {
                s += (2.0 * PI * note(m) * t).sin();
            }
            s
        })
        .collect()
}

fn woohoo(f0: f64, delay: f64) -> Vec<f64> {
    let woo = voice(
        0.32,
        f0,
        f0 * 1.6,
        &[(250.0, 700.0, 1.0), (700.0, 1100.0, 0.35)],
        SR,
        6.0,
        0.02,
    );
    let woo = mul(&woo, &arch(woo.len(), 0.7));
    let hoo = voice(
        0.38,
        f0 * 1.35,
        f0 * 1.9,
        &[
            (280.0, 750.0, 1.0),
            (750.0, 1200.0, 0.3),
            (2400.0, 3000.0, 0.08),
        ],
        SR,
        6.0,
        0.025,
    );
    let hoo = mul(&hoo, &arch(hoo.len(), 0.6));
    let mut out = vec![0.0; (1.1 * SR) as usize];
    mix_at(&mut out, &woo, delay * SR);
    mix_at(&mut out, &hoo, (delay + 0.3) * SR);
    out
}

/// A conga: "one, two, three, KICK!" on congas.
fn conga_hit(rng: &mut Rng, f: f64, secs: f64, slap: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let t = tt(n, SR);
    let smack = bp(&rng.standard_normal_n(n), 1500.0, 5000.0, SR);
    (0..n)
        .map(|i| {
            let t = t[i];
            let tone =
                (2.0 * PI * f * t * (1.0 + 0.2 * (-t * 40.0).exp())).sin() * (-t * 12.0).exp();
            tone + smack[i] * (-t * 80.0).exp() * slap
        })
        .collect()
}

/// A burst: a deep boom, the air thumping, a sparkle of crackles after.
fn boom(rng: &mut Rng, secs: f64, depth: f64, rumble: f64) -> Vec<f64> {
    let n = (secs * SR) as usize;
    let t = tt(n, SR);
    let low = lp(&rng.standard_normal_n(n), 180.0, SR);
    let roll = lp(&rng.standard_normal_n(n), 120.0, SR);
    let sp = hp(&rng.standard_normal_n(n), 4000.0, SR);
    let mask = Rng::new((secs * 100.0) as u64).random_n(n);
    (0..n)
        .map(|i| {
            let t = t[i];
            let low = low[i] * (-t * (5.0 / depth)).exp() * 3.0;
            let thud = (2.0 * PI * (55.0 + 30.0 * (-t * 8.0).exp()) * t).sin()
                * (-t * (6.0 / depth)).exp();
            let roll =
                roll[i] * (-t * 1.6).exp() * rumble * (1.0 + 0.5 * (2.0 * PI * 3.0 * t).sin());
            let m = if mask[i] < 0.01 { 1.0 } else { 0.0 };
            let sparkle = sp[i] * m * (-t * 2.0).exp() * 0.4;
            thud + low + roll + sparkle * 1f64.min(t / 0.2)
        })
        .collect()
}

fn reed(m: f64, secs: f64, rate: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f = note(m);
    let s: Vec<f64> = tt(n, rate)
        .iter()
        .map(|t| {
            sign((2.0 * PI * f * t).sin()) * 0.5 + sign((2.0 * PI * f * 1.004 * t).sin()) * 0.5
        })
        .collect();
    mul(&lp(&s, 2400.0, rate), &env(n, rate, 0.01, secs * 0.5, 2.0))
}

fn clarinet(m: f64, secs: f64, rate: f64) -> Vec<f64> {
    let n = (secs * rate) as usize;
    let f: Vec<f64> = tt(n, rate)
        .iter()
        .map(|t| note(m) * (1.0 + 0.004 * (2.0 * PI * 5.5 * t).sin()))
        .collect();
    let s: Vec<f64> = cumsum(&f)
        .iter()
        .map(|c| {
            let ph = 2.0 * PI * c / rate;
            ph.sin() + 0.35 * (3.0 * ph).sin() + 0.15 * (5.0 * ph).sin()
        })
        .collect();
    mul(&lp(&s, 3500.0, rate), &env(n, rate, 0.02, secs * 0.7, 2.0))
}

fn drum(rng: &mut Rng, kind: &str) -> Vec<f64> {
    let n = (0.25 * MR) as usize;
    let t = tt(n, MR);
    match kind {
        "kick" => t
            .iter()
            .map(|t| (2.0 * PI * (50.0 + 80.0 * (-t * 30.0).exp()) * t).sin() * (-t * 14.0).exp())
            .collect(),
        "snare" => {
            let s = bp(&rng.standard_normal_n(n), 1200.0, 6000.0, MR);
            (0..n)
                .map(|i| {
                    s[i] * (-t[i] * 22.0).exp()
                        + (2.0 * PI * 190.0 * t[i]).sin() * (-t[i] * 30.0).exp() * 0.4
                })
                .collect()
        }
        _ => {
            let s = hp(&rng.standard_normal_n(n), 6000.0, MR);
            s.iter()
                .zip(&t)
                .map(|(v, t)| v * (-t * 60.0).exp())
                .collect()
        }
    }
}

fn main() {
    let dir = out_dir("zombie-party");
    let mut rng = Rng::new(73);
    let r = &mut rng;

    // A high five: a bright crack of skin on skin, a little body under it.
    let n = (0.3 * SR) as usize;
    let t = tt(n, SR);
    let crack = bp(&r.standard_normal_n(n), 900.0, 6500.0, SR);
    let ring = bp(&r.standard_normal_n(n), 2500.0, 4000.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let crack = crack[i] * (-t * 55.0).exp() * 1f64.min(t / 0.0008);
            let body = (2.0 * PI * 150.0 * t).sin() * (-t * 28.0).exp() * 0.6;
            let ring = ring[i] * (-t * 18.0).exp() * 0.12;
            crack + body + ring
        })
        .collect();
    save(&dir, "thwap.wav", &x, SR, 0.8);

    // A party popper: the pop, then paper rustling down.
    let n = (0.9 * SR) as usize;
    let t = tt(n, SR);
    let pn = bp(&r.standard_normal_n(n), 400.0, 3000.0, SR);
    let rn = hp(&r.standard_normal_n(n), 3500.0, SR);
    let mask = Rng::new(5).random_n(n);
    let rustle: Vec<f64> = (0..n)
        .map(|i| {
            let m = if mask[i] < 0.04 { 1.0 } else { 0.0 };
            rn[i] * m * (-t[i] * 3.5).exp() * 1f64.min(t[i] / 0.05) * 0.6
        })
        .collect();
    let rl = lp(&rustle, 9000.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let pop =
                pn[i] * (-t * 70.0).exp() + (2.0 * PI * 220.0 * t).sin() * (-t * 40.0).exp() * 0.5;
            pop + rl[i]
        })
        .collect();
    save(&dir, "pop.wav", &x, SR, 0.6);

    // Waking up: a rising C major arpeggio of soft bells, a shimmer above.
    let n = (1.2 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, m) in [72.0, 76.0, 79.0, 84.0, 88.0].iter().enumerate() {
        let at = (i as f64 * 0.06 * SR) as usize;
        let p = sc(
            &pluck(*m, (n - at) as f64 / SR, SR, 0.6),
            0.6 + 0.1 * i as f64,
        );
        mix_at(&mut s, &p, at as f64);
    }
    let t = tt(n, SR);
    let ch = chord_sines(&t, &[96.0, 100.0, 103.0]);
    let x: Vec<f64> = (0..n)
        .map(|i| s[i] + ch[i] * (-t[i] * 3.0).exp() * 1f64.min(t[i] / 0.15) * 0.07)
        .collect();
    save(&dir, "wake.wav", &lp(&x, 8000.0, SR), SR, 0.5);

    // A sleepy groan: "uhhh..." sliding down, then a hopeful "hm?" up.
    let uh = voice(
        0.75,
        125.0,
        102.0,
        &[
            (450.0, 900.0, 1.0),
            (950.0, 1300.0, 0.45),
            (2300.0, 2800.0, 0.12),
        ],
        SR,
        4.0,
        0.03,
    );
    let uh = mul(&uh, &env(uh.len(), SR, 0.08, 0.5, 2.0));
    let hm = voice(
        0.28,
        115.0,
        165.0,
        &[(200.0, 500.0, 1.0), (900.0, 1200.0, 0.15)],
        SR,
        0.0,
        0.0,
    );
    let hm = mul(&hm, &arch(hm.len(), 1.5));
    let groan = [uh, vec![0.0; (0.05 * SR) as usize], sc(&hm, 0.7)].concat();
    save(&dir, "groan.wav", &lp(&groan, 2600.0, SR), SR, 0.55);

    // A cheer: "woo-hoo!", one happy voice and a few more round it.
    let w1 = woohoo(230.0, 0.0);
    let w2 = woohoo(260.0, 0.04);
    let w3 = woohoo(200.0, 0.07);
    let w4 = woohoo(300.0, 0.1);
    let cheer: Vec<f64> = (0..w1.len())
        .map(|i| w1[i] + 0.45 * w2[i] + 0.35 * w3[i] + 0.3 * w4[i])
        .collect();
    save(&dir, "cheer.wav", &lp(&cheer, 5000.0, SR), SR, 0.6);

    // A hug: "awww", warm, over an F major chord swelling.
    let aw = voice(
        0.85,
        200.0,
        170.0,
        &[
            (600.0, 1100.0, 1.0),
            (1100.0, 1500.0, 0.4),
            (2400.0, 2900.0, 0.1),
        ],
        SR,
        5.0,
        0.025,
    );
    let aw = mul(&aw, &env(aw.len(), SR, 0.12, 0.55, 2.0));
    let n = aw.len();
    let t = tt(n, SR);
    let ch = chord_sines(&t, &[65.0, 69.0, 72.0, 77.0]);
    let x: Vec<f64> = (0..n)
        .map(|i| aw[i] + ch[i] * 1f64.min(t[i] / 0.25) * (-t[i] * 1.6).exp() * 0.18)
        .collect();
    save(&dir, "hug.wav", &lp(&x, 5000.0, SR), SR, 0.55);

    // A dance-off won: a brass "ta-da!".
    let n = (0.9 * SR) as usize;
    let mut s = vec![0.0; n];
    for m in [65.0, 69.0, 72.0] {
        let b = sc(&brass(m, 0.14, SR, 1.2), 0.5);
        add_at(&mut s, 0, &b, 1.0);
        let m2 = if m == 65.0 { m + 12.0 } else { m + 5.0 };
        mix_at(&mut s, &sc(&brass(m2, 0.7, SR, 1.0), 0.5), 0.18 * SR);
    }
    save(&dir, "dance.wav", &s, SR, 0.6);

    // A conga: "one, two, three, KICK!" on congas, a brass stab on the kick.
    let n = (1.3 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, f) in [330.0, 330.0, 330.0].iter().enumerate() {
        let h = conga_hit(r, *f, 0.3, 0.3);
        mix_at(&mut s, &h, i as f64 * 0.2 * SR);
    }
    let h = sc(&conga_hit(r, 220.0, 0.5, 0.6), 1.3);
    mix_at(&mut s, &h, 0.62 * SR);
    let mut st = vec![0.0; (0.5 * SR) as usize];
    for m in [65.0, 69.0, 72.0] {
        st = add(&st, &brass(m, 0.5, SR, 1.3));
    }
    mix_at(&mut s, &sc(&st, 0.35), 0.62 * SR);
    save(&dir, "conga.wav", &s, SR, 0.6);

    // Wandering off: a happy little hum, "mm-mm~".
    let hum = [
        voice(0.22, 180.0, 200.0, &[(180.0, 420.0, 1.0)], SR, 0.0, 0.0),
        vec![0.0; (0.06 * SR) as usize],
        voice(0.35, 220.0, 260.0, &[(180.0, 420.0, 1.0)], SR, 6.0, 0.02),
    ]
    .concat();
    let shape = [
        arch((0.22 * SR) as usize, 0.6),
        vec![0.0; (0.06 * SR) as usize],
        arch((0.35 * SR) as usize, 0.6),
    ]
    .concat();
    save(
        &dir,
        "wander.wav",
        &lp(&mul(&hum, &shape), 2000.0, SR),
        SR,
        0.45,
    );

    // The band leader: a tuba "oom-pah, oom-pah, OOM!", a cymbal.
    let n = (2.2 * SR) as usize;
    let mut s = vec![0.0; n];
    for (i, (m, d)) in [
        (41.0, 0.22),
        (48.0, 0.18),
        (41.0, 0.22),
        (48.0, 0.18),
        (41.0, 0.9),
    ]
    .iter()
    .enumerate()
    {
        let b = sc(&brass(*m, d + 0.1, SR, 0.5), if i == 4 { 1.3 } else { 1.0 });
        mix_at(&mut s, &b, i as f64 * 0.26 * SR);
    }
    let mut st = vec![0.0; (0.9 * SR) as usize];
    for m in [65.0, 69.0, 72.0, 77.0] {
        st = add(&st, &brass(m, 0.9, SR, 1.1));
    }
    mix_at(&mut s, &sc(&st, 0.3), 1.04 * SR);
    let t = tt((1.2 * SR) as usize, SR);
    let cym: Vec<f64> = hp(&r.standard_normal_n(t.len()), 4000.0, SR)
        .iter()
        .zip(&t)
        .map(|(v, t)| v * (-t * 3.0).exp() * 0.25)
        .collect();
    mix_at(&mut s, &cym, 1.04 * SR);
    save(&dir, "leader.wav", &s, SR, 0.65);

    // The lights coming on: a hum rising, little clicks, a bright shimmer.
    let n = (1.4 * SR) as usize;
    let t = tt(n, SR);
    let mut clicks = vec![0.0; n];
    for k in 0..9 {
        let at = ((0.08 + k as f64 * 0.07 + r.uniform(0.0, 0.03)) * SR) as usize;
        let m = (0.02 * SR) as usize;
        let c: Vec<f64> = bp(&r.standard_normal_n(m), 2000.0, 7000.0, SR)
            .iter()
            .enumerate()
            .map(|(i, v)| v * ((-(i as f64)) / SR * 300.0).exp() * 0.6)
            .collect();
        add_at(&mut clicks, at, &c, 1.0);
    }
    let sh = chord_sines(&t, &[84.0, 88.0, 91.0, 96.0]);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let hum = ((2.0 * PI * 100.0 * t).sin() + 0.5 * (2.0 * PI * 200.0 * t).sin())
                * 1f64.min(t / 0.6)
                * (-0f64.max(t - 0.7) * 3.0).exp()
                * 0.15;
            let shimmer = sh[i] * 1f64.min(t / 0.5) * (-0f64.max(t - 0.5) * 2.5).exp() * 0.07;
            hum + clicks[i] + shimmer
        })
        .collect();
    save(&dir, "lights.wav", &x, SR, 0.5);

    // The glide: soft air.
    let n = (1.6 * SR) as usize;
    let t = tt(n, SR);
    let air: Vec<f64> = bp(&r.standard_normal_n(n), 300.0, 2500.0, SR)
        .iter()
        .zip(&t)
        .map(|(v, t)| {
            let s = (PI * t / 1.6).sin();
            v * (s * s)
        })
        .collect();
    save(&dir, "whoosh.wav", &lp(&air, 3000.0, SR), SR, 0.4);

    // A launch: a soft mortar thump, then a rising whistle that fades.
    let n = (1.3 * SR) as usize;
    let t = tt(n, SR);
    let tn = lp(&r.standard_normal_n(n), 500.0, SR);
    let wh = glide(1.3, 900.0, 2200.0, SR, 0.8);
    let fz = hp(&r.standard_normal_n(n), 3000.0, SR);
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let thump =
                (2.0 * PI * 70.0 * t).sin() * (-t * 25.0).exp() + tn[i] * (-t * 30.0).exp() * 0.5;
            let whistle = wh[i] * 1f64.min(t / 0.15) * (-0f64.max(t - 0.6) * 4.0).exp() * 0.12;
            let fizz = fz[i] * (-t * 2.5).exp() * 0.06;
            thump + whistle + fizz
        })
        .collect();
    save(&dir, "launch.wav", &x, SR, 0.55);

    let b = boom(r, 1.8, 1.0, 0.6);
    save(&dir, "boom.wav", &b, SR, 0.8);
    let b = boom(r, 3.0, 1.6, 1.4);
    save(&dir, "boom_big.wav", &b, SR, 0.85);

    // Crackle: many tiny pops scattered over a second.
    let n = (1.4 * SR) as usize;
    let t = tt(n, SR);
    let mut cr = vec![0.0; n];
    for _ in 0..140 {
        let at = (r.uniform(0.0, 1.2).powf(0.8) * SR) as usize;
        let m = (0.012 * SR) as usize;
        if at + m < n {
            let c = bp(&r.standard_normal_n(m), 1500.0, 8000.0, SR);
            let g = r.uniform(0.3, 1.0);
            for (i, v) in c.iter().enumerate() {
                cr[at + i] += v * ((-(i as f64)) / SR * 400.0).exp() * g;
            }
        }
    }
    let x: Vec<f64> = cr
        .iter()
        .zip(&t)
        .map(|(v, t)| v * (-t * 1.2).exp())
        .collect();
    save(&dir, "crackle.wav", &x, SR, 0.55);

    // Together: a warm F major swell, with bells.
    let n = (1.8 * SR) as usize;
    let t = tt(n, SR);
    let mut bells = vec![0.0; n];
    for (i, m) in [84.0, 89.0, 93.0, 96.0].iter().enumerate() {
        let at = ((0.15 + i as f64 * 0.12) * SR) as usize;
        let p = sc(&pluck(*m, (n - at) as f64 / SR, SR, 0.6), 0.35);
        mix_at(&mut bells, &p, at as f64);
    }
    let x: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let swell = 1f64.min(t / 0.3) * (-0f64.max(t - 0.6) * 1.8).exp();
            let mut chord = 0.0;
            for m in [65.0, 69.0, 72.0, 77.0] {
                chord += (2.0 * PI * note(m) * t).sin() + 0.25 * (4.0 * PI * note(m) * t).sin();
            }
            chord * swell * 0.5 + bells[i]
        })
        .collect();
    save(&dir, "together.wav", &lp(&x, 7000.0, SR), SR, 0.55);

    // --- The sleepy night (22.05 kHz, a seamless loop) ------------------------
    let secs = 14.0;
    let n = ((secs + 0.6) * AR) as usize;
    let t = tt(n, AR);
    let br = bp(&r.standard_normal_n(n), 200.0, 1200.0, AR);
    let mut drips = vec![0.0; n];
    for _ in 0..16 {
        let at = (r.uniform(0.3, secs - 0.3) * AR) as usize;
        let m = (0.06 * AR) as usize;
        let f0 = r.uniform(900.0, 1700.0);
        let g = glide(0.06, f0, f0 * 1.6, AR, 1.0);
        let e = env(m, AR, 0.001, 0.02, 4.0);
        let gain = r.uniform(0.15, 0.3);
        for i in 0..m {
            drips[at + i] += g[i] * e[i] * gain;
        }
    }
    let cr: Vec<f64> = t
        .iter()
        .map(|t| {
            let carrier = (2.0 * PI * 4500.0 * t).sin();
            let trill = if (2.0 * PI * 26.0 * t).sin() > 0.2 {
                1.0
            } else {
                0.0
            };
            let chirp = if (2.0 * PI * 0.9 * t + 1.0).sin() > 0.6 {
                1.0
            } else {
                0.0
            };
            carrier * trill * chirp
        })
        .collect();
    let crick = sc(&lp(&cr, 6000.0, AR), 0.05);
    let mut far = vec![0.0; n];
    for (at_s, f0) in [(3.0, 105.0), (9.5, 95.0)] {
        let g = voice(
            1.1,
            f0,
            f0 * 0.85,
            &[(400.0, 800.0, 1.0), (900.0, 1200.0, 0.3)],
            AR,
            3.0,
            0.03,
        );
        let g = mul(&g, &env(g.len(), AR, 0.2, 0.7, 2.0));
        mix_at(&mut far, &sc(&lp(&g, 900.0, AR), 0.18), at_s * AR);
    }
    let night: Vec<f64> = (0..n)
        .map(|i| {
            let t = t[i];
            let breeze = br[i]
                * (0.35 + 0.25 * (2.0 * PI * 0.06 * t).sin() * (2.0 * PI * 0.11 * t + 1.3).sin());
            let drone = ((2.0 * PI * 55.0 * t).sin() + (2.0 * PI * 82.4 * t).sin())
                * (0.5 + 0.2 * (2.0 * PI * 0.05 * t).sin())
                * 0.06;
            breeze + drips[i] + crick[i] + far[i] + drone
        })
        .collect();
    save(&dir, "gloom.ogg", &fade_loop(&night, AR, 0.6), AR, 0.45);

    // --- The party band (22.05 kHz) -------------------------------------------
    let total = (BARS as f64 * 4.0 * BEAT * MR) as usize;
    let mut band = Loop::new(total);
    let at_of = |beats: f64| (beats * BEAT * MR) as usize;
    // F - C7 - F - Bb, F - C7 - C7 - F: an oom-pah polka.
    let chords: [&[f64]; 8] = [
        &[53.0, 57.0, 60.0],
        &[48.0, 52.0, 55.0, 58.0],
        &[53.0, 57.0, 60.0],
        &[46.0, 50.0, 53.0],
        &[53.0, 57.0, 60.0],
        &[48.0, 52.0, 55.0, 58.0],
        &[48.0, 52.0, 55.0, 58.0],
        &[53.0, 57.0, 60.0],
    ];
    let roots = [
        (41.0, 36.0),
        (36.0, 43.0),
        (41.0, 36.0),
        (46.0, 41.0),
        (41.0, 36.0),
        (36.0, 43.0),
        (36.0, 43.0),
        (41.0, 36.0),
    ];
    let tune: [&[(f64, f64)]; 8] = [
        &[
            (0.0, 72.0),
            (1.0, 74.0),
            (1.5, 72.0),
            (2.0, 69.0),
            (3.0, 72.0),
        ],
        &[(0.0, 70.0), (1.0, 67.0), (2.0, 64.0), (3.0, 67.0)],
        &[
            (0.0, 69.0),
            (0.5, 72.0),
            (1.0, 77.0),
            (2.0, 76.0),
            (3.0, 74.0),
        ],
        &[
            (0.0, 74.0),
            (1.0, 72.0),
            (1.5, 70.0),
            (2.0, 69.0),
            (3.0, 70.0),
        ],
        &[
            (0.0, 72.0),
            (1.0, 74.0),
            (1.5, 72.0),
            (2.0, 69.0),
            (3.0, 72.0),
        ],
        &[(0.0, 70.0), (1.0, 74.0), (2.0, 79.0), (3.0, 76.0)],
        &[(0.0, 74.0), (1.0, 72.0), (2.0, 70.0), (3.0, 67.0)],
        &[(0.0, 65.0), (1.0, 69.0), (2.0, 72.0), (3.0, 77.0)],
    ];
    for bar in 0..BARS {
        let chord = chords[bar];
        let (a, b) = roots[bar];
        for beat in 0..4 {
            let at = (bar * 4 + beat) as f64;
            // The tuba on 1 and 3 (root, then fifth), the squeezebox on 2 and 4.
            if beat % 2 == 0 {
                let tuba = lp(
                    &brass(if beat == 0 { a } else { b }, BEAT * 0.8, MR, 0.4),
                    900.0,
                    MR,
                );
                band.place(&tuba, at_of(at), 0.55);
                band.place(&drum(r, "kick"), at_of(at), 0.5);
            } else {
                let mut s = vec![0.0; (BEAT * 0.45 * MR) as usize];
                for m in chord {
                    s = add(&s, &reed(m + 12.0, BEAT * 0.45, MR));
                }
                band.place(&s, at_of(at), 0.12);
                let sn = drum(r, "snare");
                band.place(&sn, at_of(at), 0.3);
            }
            let h = drum(r, "hat");
            band.place(&h, at_of(at + 0.5), 0.12);
        }
        for &(at, m) in tune[bar] {
            let length = if at % 1.0 != 0.0 { 0.5 } else { 0.9 };
            band.place(
                &clarinet(m, BEAT * length, MR),
                at_of((bar * 4) as f64 + at),
                0.3,
            );
        }
    }
    save(&dir, "music.ogg", &band.buf, MR, 0.6);
}
