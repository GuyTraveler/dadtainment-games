//! Compares a generated sound with the shipped one: byte identity, then
//! (decoding WAV or Ogg Vorbis) length, peak, level, the RMS of the
//! difference and how closely the loudness envelopes follow each other.
//!
//! usage: cargo run --release --bin compare -- <shipped> <candidate> [...pairs]
//!        cargo run --release --bin compare -- --dirs <shipped dir> <candidate dir>

use std::fs;
use std::path::{Path, PathBuf};

use assetgen::read_audio;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

fn envelope(x: &[f32], win: usize) -> Vec<f64> {
    x.chunks(win)
        .map(|c| (c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64).sqrt())
        .collect()
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 1.0;
    }
    let (ma, mb) = (
        a[..n].iter().sum::<f64>() / n as f64,
        b[..n].iter().sum::<f64>() / n as f64,
    );
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (x, y) = (a[i] - ma, b[i] - mb);
        sab += x * y;
        saa += x * x;
        sbb += y * y;
    }
    if saa == 0.0 || sbb == 0.0 {
        return if saa == sbb { 1.0 } else { 0.0 };
    }
    sab / (saa * sbb).sqrt()
}

fn compare(a: &Path, b: &Path) {
    let name = b.file_name().unwrap().to_string_lossy();
    let (ba, bb) = match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => (x, y),
        _ => {
            println!("{name}: MISSING ({} / {})", a.exists(), b.exists());
            return;
        }
    };
    if ba == bb {
        println!("{name}: IDENTICAL ({} bytes)", ba.len());
        return;
    }
    let (x, y) = match (read_audio(a), read_audio(b)) {
        (Ok(x), Ok(y)) => (x, y),
        (e1, e2) => {
            println!(
                "{name}: DIFFERENT, not comparable as audio ({:?} / {:?})",
                e1.err(),
                e2.err()
            );
            return;
        }
    };
    let mut worst_lsb = 0.0f64;
    let mut out = Vec::new();
    for (ch, (p, q)) in x.channels.iter().zip(&y.channels).enumerate() {
        let n = p.len().min(q.len());
        let rms = |s: &[f32]| {
            (s.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / s.len().max(1) as f64).sqrt()
        };
        let peak = |s: &[f32]| s.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64));
        let diff: Vec<f32> = (0..n).map(|i| p[i] - q[i]).collect();
        let maxd = peak(&diff);
        worst_lsb = worst_lsb.max(maxd * 32768.0);
        let differing = diff.iter().filter(|d| **d != 0.0).count();
        let win = (x.rate / 20).max(1) as usize;
        let corr = correlation(&envelope(&p[..n], win), &envelope(&q[..n], win));
        out.push(format!(
            "ch{ch}: len {} / {}, peak {:.4} / {:.4}, rms {:.1} / {:.1} dB, diff rms {:.1} dB ({:.1} dB below), max |diff| {:.5} ({:.0} LSB), {} of {} samples differ, envelope corr {:.4}",
            p.len(),
            q.len(),
            peak(p),
            peak(q),
            db(rms(p)),
            db(rms(q)),
            db(rms(&diff)),
            db(rms(p)) - db(rms(&diff)),
            maxd,
            maxd * 32768.0,
            differing,
            n,
            corr
        ));
    }
    let rates = if x.rate == y.rate {
        format!("{} Hz", x.rate)
    } else {
        format!("RATE {} vs {}", x.rate, y.rate)
    };
    println!(
        "{name}: DIFFERENT ({rates}, max {worst_lsb:.0} LSB) {}",
        out.join("; ")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--dirs") {
        let (shipped, cand) = (PathBuf::from(&args[1]), PathBuf::from(&args[2]));
        let mut names: Vec<_> = fs::read_dir(&cand)
            .expect("candidate dir")
            .flatten()
            .map(|e| e.file_name())
            .collect();
        names.sort();
        for n in names {
            let s = n.to_string_lossy();
            // `X.ogg.wav` (ASSETGEN_WAV_TOO): the signal before encoding,
            // checked against the shipped X.ogg.
            match s.strip_suffix(".ogg.wav") {
                Some(stem) => compare(&shipped.join(format!("{stem}.ogg")), &cand.join(&n)),
                None => compare(&shipped.join(&n), &cand.join(&n)),
            }
        }
    } else {
        for pair in args.chunks(2) {
            compare(Path::new(&pair[0]), Path::new(&pair[1]));
        }
    }
}
