//! Synthesises the Game Room's sounds (original, no samples): for bowling,
//! roll.wav (the ball's low rumble down the lane), crash.wav (the ball into a
//! full rack: a dull wooden clatter), knock.wav (a few pins), sweep.wav (the
//! pinsetter); for table tennis, paddle.wav and bounce.wav; for hoops and
//! mini golf, swish.wav, toss.wav, rim.wav, dribble.wav, putt.wav, rail.wav
//! and cup.wav. Everything is kept low and damped: no hiss, no ringing.
//!
//! usage: cargo run --release --bin game_room_sounds [-- --out DIR]
//! (from tools/assetgen; default: game-modules/game-room/assets)

use std::f64::consts::PI;
use std::path::Path;

use assetgen::*;

const SR: f64 = 22050.0;

/// Repeated one-pole low-passes.
fn lp(x: &[f64], fc: f64, poles: usize) -> Vec<f64> {
    let a = 1.0 - (-2.0 * PI * fc / SR).exp();
    let mut x = x.to_vec();
    for _ in 0..poles {
        let mut acc = 0.0;
        for v in x.iter_mut() {
            acc += a * (*v - acc);
            *v = acc;
        }
    }
    x
}

fn save(dir: &Path, name: &str, x: &[f64], gain: f64) {
    let m = 1e-6f64.max(peak(x));
    let mut x: Vec<f64> = x.iter().map(|v| v / m * gain).collect();
    let fade = (0.01 * SR) as usize;
    let n = x.len();
    for (i, f) in linspace(0.0, 1.0, fade).iter().enumerate() {
        x[i] *= f;
    }
    for (i, f) in linspace(1.0, 0.0, fade).iter().enumerate() {
        x[n - fade + i] *= f;
    }
    let data: Vec<i16> = x.iter().map(|v| (v * 32767.0) as i16).collect();
    write_wav(&dir.join(name), &data, SR as u32, 1).expect("cannot write the WAV");
}

/// A damped knock: a low sine that dies fast, with a little dull noise.
fn thud(rng: &mut Rng, x: &mut [f64], at: f64, freq: f64, decay: f64, level: f64, noise_fc: f64) {
    let s = (at * SR) as usize;
    if s >= x.len() {
        return;
    }
    let k = arange_t(((0.25 * SR) as usize).min(x.len() - s), SR);
    let grit = lp(&rng.normal_n(0.0, 1.0, k.len()), noise_fc, 2);
    for (i, k) in k.iter().enumerate() {
        let body = (2.0 * PI * freq * k * (1.0 - 0.15 * k)).sin() * (-k * decay).exp();
        let g = grit[i] * (-k * decay * 1.6).exp() * 4.0;
        x[s + i] += level * (body + 0.6 * g);
    }
}

fn main() {
    let dir = out_dir("game-room");
    let mut rng = Rng::new(7);
    let r = &mut rng;

    // The roll: a deep rumble (lane boards under a heavy ball), a soft thump
    // as it lands, a slow periodic lurch as it turns, swelling with speed and
    // fading as it reaches the pins. All below ~150 Hz.
    let tt = t(2.6, SR);
    let rumble: Vec<f64> = lp(&r.normal_n(0.0, 1.0, tt.len()), 110.0, 3)
        .iter()
        .map(|v| v * 18.0)
        .collect();
    let mut roll: Vec<f64> = rumble
        .iter()
        .zip(&tt)
        .map(|(v, t)| {
            let v =
                v + (0.35 * (2.0 * PI * 48.0 * t).sin() + 0.25 * (2.0 * PI * 71.0 * t + 1.3).sin());
            let turn = 1.0 + 0.35 * 0f64.max((2.0 * PI * 3.2 * t).sin()).powf(4.0);
            let env = 1f64.min(t / 0.25)
                * (0.75 + 0.25 * 1f64.min(t / 1.2))
                * clip((2.6 - t) / 0.5, 0.0, 1.0);
            v * turn * env
        })
        .collect();
    thud(r, &mut roll, 0.0, 70.0, 18.0, 2.2, 250.0);
    save(&dir, "roll.wav", &roll, 0.85);

    // The crash: the ball's heavy thump, then a cluster of dull wooden knocks
    // (pins on pins and on the deck) that thin out.
    let mut crash = vec![0.0; t(1.3, SR).len()];
    thud(r, &mut crash, 0.0, 95.0, 22.0, 2.5, 400.0);
    for _ in 0..24 {
        let at = 0.02 + r.exponential(0.14);
        let f = r.uniform(160.0, 300.0);
        let d = r.uniform(35.0, 55.0);
        let l = r.uniform(0.5, 1.0) * (-at * 2.0).exp();
        let fc = r.uniform(600.0, 1000.0);
        thud(r, &mut crash, at, f, d, l, fc);
    }
    save(&dir, "crash.wav", &lp(&crash, 1600.0, 1), 0.9);

    // A few pins.
    let mut knock = vec![0.0; t(0.6, SR).len()];
    for _ in 0..4 {
        let at = r.uniform(0.0, 0.22);
        let f = r.uniform(170.0, 280.0);
        let d = r.uniform(40.0, 55.0);
        let l = r.uniform(0.6, 1.0);
        thud(r, &mut knock, at, f, d, l, 800.0);
    }
    save(&dir, "knock.wav", &lp(&knock, 1600.0, 1), 0.7);

    // The pinsetter: a low motor whir, a thunk down and a thunk up.
    let tt = t(1.6, SR);
    let noise = lp(&r.normal_n(0.0, 1.0, tt.len()), 300.0, 2);
    let mut whir: Vec<f64> = tt
        .iter()
        .zip(&noise)
        .map(|(t, n)| {
            let w =
                (2.0 * PI * (80.0 + 20.0 * (2.0 * PI * 1.2 * t).sin()) * t).sin() * 0.3 + n * 2.0;
            w * (1f64.min(t / 0.2) * clip((1.6 - t) / 0.3, 0.0, 1.0))
        })
        .collect();
    for at in [0.3, 1.3] {
        thud(r, &mut whir, at, 65.0, 25.0, 1.2, 300.0);
    }
    save(&dir, "sweep.wav", &whir, 0.55);

    // Table tennis. The paddle: a soft woody "tock" (a short low-mid knock of
    // a wooden blade under rubber, no click on top).
    let mut tock = vec![0.0; t(0.25, SR).len()];
    thud(r, &mut tock, 0.0, 420.0, 70.0, 1.0, 900.0);
    thud(r, &mut tock, 0.0, 190.0, 55.0, 0.6, 500.0);
    save(&dir, "paddle.wav", &lp(&tock, 1800.0, 2), 0.75);

    // The ball on the table: a muted "tick-tock" (the bounce and the top's
    // small answer), kept low.
    let mut tick = vec![0.0; t(0.22, SR).len()];
    thud(r, &mut tick, 0.0, 560.0, 95.0, 1.0, 1000.0);
    thud(r, &mut tick, 0.028, 300.0, 80.0, 0.45, 600.0);
    save(&dir, "bounce.wav", &lp(&tick, 1700.0, 2), 0.6);
    println!("ok");

    // ---- Hoops and Mini Golf (2026-11-29) --------------------------------

    // The swish: the ball through the net, a soft rush of filtered noise
    // that swells and falls (cord on cord), no ring.
    let tt = t(0.45, SR);
    let swish: Vec<f64> = lp(&r.normal_n(0.0, 1.0, tt.len()), 2400.0, 2)
        .iter()
        .map(|v| v * 6.0)
        .collect();
    let low = lp(&swish, 500.0, 1);
    let swish: Vec<f64> = (0..tt.len())
        .map(|i| {
            let t = tt[i];
            (swish[i] - low[i]) * (1f64.min(t / 0.06) * (-0f64.max(t - 0.06) * 9.0).exp())
        })
        .collect();
    save(&dir, "swish.wav", &swish, 0.6);

    // The shot leaving the hands: a short soft air push.
    let tt = t(0.3, SR);
    let toss: Vec<f64> = lp(&r.normal_n(0.0, 1.0, tt.len()), 900.0, 2)
        .iter()
        .zip(&tt)
        .map(|(v, t)| v * 6.0 * (1f64.min(t / 0.08) * (-0f64.max(t - 0.08) * 14.0).exp()))
        .collect();
    save(&dir, "toss.wav", &toss, 0.4);

    // The ball off the rim: a dull, short metal "donk" (damped quickly).
    let mut donk = vec![0.0; t(0.35, SR).len()];
    thud(r, &mut donk, 0.0, 330.0, 30.0, 1.0, 1200.0);
    thud(r, &mut donk, 0.0, 495.0, 45.0, 0.4, 1200.0);
    save(&dir, "rim.wav", &lp(&donk, 2200.0, 1), 0.5);

    // A basketball bouncing on the gym's boards: a round low thump.
    let mut dribble = vec![0.0; t(0.3, SR).len()];
    thud(r, &mut dribble, 0.0, 110.0, 26.0, 1.6, 350.0);
    save(&dir, "dribble.wav", &dribble, 0.7);

    // The putt: a light "tock" of the brass mallet on the ball.
    let mut putt = vec![0.0; t(0.2, SR).len()];
    thud(r, &mut putt, 0.0, 880.0, 110.0, 1.0, 1800.0);
    thud(r, &mut putt, 0.0, 420.0, 80.0, 0.5, 900.0);
    save(&dir, "putt.wav", &lp(&putt, 3000.0, 1), 0.6);

    // The ball off a rail: a soft wooden knock.
    let mut rail = vec![0.0; t(0.2, SR).len()];
    thud(r, &mut rail, 0.0, 300.0, 70.0, 1.0, 700.0);
    save(&dir, "rail.wav", &lp(&rail, 1800.0, 1), 0.5);

    // In the cup: a little rattle round the brass lip, then a plop.
    let mut cup = vec![0.0; t(0.6, SR).len()];
    for (i, at) in [0.0, 0.07, 0.13, 0.18].iter().enumerate() {
        let i = i as f64;
        thud(
            r,
            &mut cup,
            *at,
            1200.0 - 120.0 * i,
            90.0,
            0.5 * (1.0 - 0.15 * i),
            2000.0,
        );
    }
    thud(r, &mut cup, 0.24, 180.0, 30.0, 1.4, 400.0);
    save(&dir, "cup.wav", &lp(&cup, 3200.0, 1), 0.7);
    println!("ok 2");
}
