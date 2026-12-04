//! Shared pieces of the asset generators: NumPy's random stream ([`rng`]),
//! SciPy's Butterworth filters ([`filter`]), WAV/Ogg Vorbis files and the
//! array helpers the generators share. Each generator is a binary in
//! `src/bin/`; see this crate's README.md.

pub mod filter;
pub mod rng;

use std::f64::consts::PI;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::num::{NonZeroU8, NonZeroU32};
use std::path::{Path, PathBuf};

pub use filter::{Band, butter, butter_sos, lfilter, sosfilt};
pub use rng::Rng;

pub const TAU: f64 = 2.0 * PI;

/// The games repository (two folders above this crate).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Where a generator writes: `--out DIR` on the command line, else the
/// game's `assets/` folder (`game-modules/<game>/assets`).
pub fn out_dir(game: &str) -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    let dir = match args.iter().position(|a| a == "--out") {
        Some(i) => PathBuf::from(args.get(i + 1).expect("--out needs a folder")),
        None => repo_root().join("game-modules").join(game).join("assets"),
    };
    fs::create_dir_all(&dir).expect("cannot create the output folder");
    dir
}

// ---- arrays ---------------------------------------------------------------

/// `np.arange(n) / sr`.
pub fn arange_t(n: usize, sr: f64) -> Vec<f64> {
    (0..n).map(|i| i as f64 / sr).collect()
}

/// `np.arange(int(secs * sr)) / sr`.
pub fn t(secs: f64, sr: f64) -> Vec<f64> {
    arange_t((secs * sr) as usize, sr)
}

/// `np.linspace(a, b, n)`.
pub fn linspace(a: f64, b: f64, n: usize) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![a];
    }
    let step = (b - a) / (n - 1) as f64;
    let mut v: Vec<f64> = (0..n).map(|i| i as f64 * step + a).collect();
    v[n - 1] = b;
    v
}

/// `np.cumsum(x)`.
pub fn cumsum(x: &[f64]) -> Vec<f64> {
    let mut s = 0.0;
    x.iter()
        .map(|v| {
            s += v;
            s
        })
        .collect()
}

/// NumPy's pairwise summation (`np.sum` of a contiguous float64 array).
pub fn sum(x: &[f64]) -> f64 {
    let n = x.len();
    if n < 8 {
        let mut r = -0.0;
        for &v in x {
            r += v;
        }
        r
    } else if n <= 128 {
        let mut r = [0.0; 8];
        r.copy_from_slice(&x[..8]);
        let mut i = 8;
        while i < n - n % 8 {
            for j in 0..8 {
                r[j] += x[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        while i < n {
            res += x[i];
            i += 1;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        sum(&x[..n2]) + sum(&x[n2..])
    }
}

/// `np.mean(x)`.
pub fn mean(x: &[f64]) -> f64 {
    sum(x) / x.len() as f64
}

/// `np.max(np.abs(x))` (0 for an empty array).
pub fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0f64, |m, v| m.max(v.abs()))
}

/// `np.sqrt(np.mean(x ** 2))`.
pub fn rms(x: &[f64]) -> f64 {
    let sq: Vec<f64> = x.iter().map(|v| v * v).collect();
    mean(&sq).sqrt()
}

/// `out[at:at+len(x)] += x * gain`, clipped to `out`'s end.
pub fn add_at(out: &mut [f64], at: usize, x: &[f64], gain: f64) {
    if at >= out.len() {
        return;
    }
    for (o, v) in out[at..].iter_mut().zip(x) {
        *o += v * gain;
    }
}

/// `a * b`, element by element.
pub fn mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x * y).collect()
}

/// `np.sin(2 * np.pi * np.cumsum(freq) / rate)`: a sine following a
/// per-sample frequency.
pub fn phase_sin(freq: &[f64], rate: f64) -> Vec<f64> {
    cumsum(freq)
        .iter()
        .map(|c| (2.0 * PI * c / rate).sin())
        .collect()
}

/// The generators' common attack/exponential-release envelope:
/// a linear rise over `attack` seconds, then `exp(-curve * i / release)`.
pub fn env_ar(n: usize, rate: f64, attack: f64, release: f64, curve: f64) -> Vec<f64> {
    let a = 1.max(n.min((attack * rate) as usize));
    let r = 1.max((release * rate) as usize) as f64;
    let mut e = linspace(0.0, 1.0, a);
    e.extend((0..n.saturating_sub(a)).map(|i| (-curve * i as f64 / r).exp()));
    e.truncate(n);
    e
}

/// A seamless loop being mixed: anything placed past the end wraps round
/// to the start.
pub struct Loop {
    pub buf: Vec<f64>,
}

impl Loop {
    pub fn new(len: usize) -> Self {
        Loop {
            buf: vec![0.0; len],
        }
    }

    /// Adds `sig * gain` from sample `at` (taken modulo the length).
    pub fn place(&mut self, sig: &[f64], at: usize, gain: f64) {
        let total = self.buf.len();
        let mut i = at % total;
        let mut rest: &[f64] = sig;
        let scaled: Vec<f64> = rest.iter().map(|v| v * gain).collect();
        rest = &scaled;
        while !rest.is_empty() {
            let end = total.min(i + rest.len());
            for (o, v) in self.buf[i..end].iter_mut().zip(rest) {
                *o += v;
            }
            rest = &rest[end - i..];
            i = 0;
        }
    }

    /// The loop twice through `filter`, keeping the second pass, so the
    /// filter's state wraps round seamlessly.
    pub fn wrapped(&self, filter: impl Fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
        let mut twice = self.buf.clone();
        twice.extend_from_slice(&self.buf);
        filter(&twice)[self.buf.len()..].to_vec()
    }
}

/// Divides by the peak (unless silent), scales by `gain` and clips, as the
/// generators' `save` did before writing.
pub fn normalize(x: &[f64], gain: f64) -> Vec<f64> {
    let p = peak(x);
    let p = if p == 0.0 { 1.0 } else { p };
    x.iter().map(|v| clip(v / p * gain, -1.0, 1.0)).collect()
}

/// `np.clip(v, lo, hi)`.
pub fn clip(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// `440 * 2 ** ((midi - 69) / 12)`.
pub fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// A Butterworth low-pass (`lfilter(*butter(order, fc / (sr / 2)), x)`).
pub fn lowpass(x: &[f64], fc: f64, sr: f64, order: usize) -> Vec<f64> {
    let (b, a) = butter(order, Band::Low(fc / (sr / 2.0)));
    lfilter(&b, &a, x)
}

/// A Butterworth high-pass (`lfilter(*butter(order, fc / (sr / 2), "high"), x)`).
pub fn highpass(x: &[f64], fc: f64, sr: f64, order: usize) -> Vec<f64> {
    let (b, a) = butter(order, Band::High(fc / (sr / 2.0)));
    lfilter(&b, &a, x)
}

/// A Butterworth band-pass (`lfilter(*butter(order, [lo, hi] / (sr / 2), "band"), x)`).
pub fn bandpass(x: &[f64], lo: f64, hi: f64, sr: f64, order: usize) -> Vec<f64> {
    let (b, a) = butter(order, Band::Pass(lo / (sr / 2.0), hi / (sr / 2.0)));
    lfilter(&b, &a, x)
}

/// `scipy.signal.oaconvolve(x, h)` / `fftconvolve`: the full linear
/// convolution, by FFT.
pub fn fftconvolve(x: &[f64], h: &[f64]) -> Vec<f64> {
    use rustfft::{FftPlanner, num_complex::Complex};
    if x.is_empty() || h.is_empty() {
        return Vec::new();
    }
    let n_out = x.len() + h.len() - 1;
    // Overlap-add in blocks so a long song and a long impulse stay cheap.
    let block = (h.len().next_power_of_two() * 2).max(4096);
    let seg = block - h.len() + 1;
    let mut planner = FftPlanner::<f64>::new();
    let fwd = planner.plan_fft_forward(block);
    let inv = planner.plan_fft_inverse(block);
    let mut hf: Vec<Complex<f64>> = (0..block)
        .map(|i| Complex::new(*h.get(i).unwrap_or(&0.0), 0.0))
        .collect();
    fwd.process(&mut hf);
    let mut out = vec![0.0; n_out];
    let mut buf = vec![Complex::new(0.0, 0.0); block];
    for start in (0..x.len()).step_by(seg) {
        let end = (start + seg).min(x.len());
        for (i, b) in buf.iter_mut().enumerate() {
            *b = Complex::new(if start + i < end { x[start + i] } else { 0.0 }, 0.0);
        }
        fwd.process(&mut buf);
        for (b, hv) in buf.iter_mut().zip(&hf) {
            *b *= hv;
        }
        inv.process(&mut buf);
        for (i, b) in buf.iter().enumerate() {
            if start + i < n_out {
                out[start + i] += b.re / block as f64;
            }
        }
    }
    out
}

// ---- files ----------------------------------------------------------------

/// `(np.clip(x, -1, 1) * 32767).astype("<i2")` (truncates toward zero).
pub fn pcm16(x: &[f64]) -> Vec<i16> {
    x.iter()
        .map(|v| (clip(*v, -1.0, 1.0) * 32767.0) as i16)
        .collect()
}

/// A 16-bit PCM WAV, header as Python's `wave` writes it. `samples` are
/// interleaved when `channels` > 1.
pub fn write_wav(path: &Path, samples: &[i16], rate: u32, channels: u16) -> io::Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut w = BufWriter::new(fs::File::create(path)?);
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_len).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * channels as u32 * 2).to_le_bytes())?;
    w.write_all(&(channels * 2).to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;
    for s in samples {
        w.write_all(&s.to_le_bytes())?;
    }
    w.flush()
}

/// Writes mono `x` as a 16-bit WAV (`pcm16`) and prints its length.
pub fn save_wav(dir: &Path, name: &str, x: &[f64], rate: u32) {
    write_wav(&dir.join(name), &pcm16(x), rate, 1).expect("cannot write the WAV");
    println!("{name}: {:.2} s", x.len() as f64 / rate as f64);
}

/// The Vorbis quality libsndfile uses by default (what the original
/// generators' `soundfile` wrote).
pub const OGG_QUALITY: f32 = 0.4;

/// Writes `channels` (each one channel's samples, all the same length) as
/// Ogg Vorbis at [`OGG_QUALITY`]. The stream serial comes from the file
/// name, so a re-run writes the same bytes.
pub fn write_ogg(path: &Path, channels: &[Vec<f32>], rate: u32) -> io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let serial = name.bytes().fold(0x2545_f491u32, |h, b| {
        h.wrapping_mul(31).wrapping_add(b as u32)
    });
    let file = BufWriter::new(fs::File::create(path)?);
    encode_vorbis(
        file,
        channels,
        rate,
        OGG_QUALITY,
        (serial & 0x7fff_ffff) as i32,
    )?
    .flush()
}

/// Encodes `channels` as Ogg Vorbis at `quality` (VBR) into `sink`, in
/// 8192-frame blocks, with the stream serial `serial`. aoTuV, the encoder
/// the files were first made with, ported to pure Rust (`vorbis-enc`).
pub fn encode_vorbis<W: Write>(
    sink: W,
    channels: &[Vec<f32>],
    rate: u32,
    quality: f32,
    serial: i32,
) -> io::Result<W> {
    use vorbis_enc::{BitrateManagementStrategy, EncoderBuilder};
    let err = |e: vorbis_enc::Error| io::Error::other(e.to_string());
    let mut enc = EncoderBuilder::new(
        NonZeroU32::new(rate).expect("rate"),
        NonZeroU8::new(channels.len() as u8).expect("channels"),
        sink,
    )
    .stream_serial(serial)
    .bitrate_management_strategy(BitrateManagementStrategy::QualityVbr {
        target_quality: quality,
    })
    .build()
    .map_err(err)?;
    let n = channels.first().map_or(0, |c| c.len());
    for start in (0..n).step_by(8192) {
        let end = (start + 8192).min(n);
        enc.encode_audio_block(channels.iter().map(|c| &c[start..end]))
            .map_err(err)?;
    }
    enc.finish().map_err(err)
}

/// Writes mono `x` as Ogg Vorbis (clipped to -1..1, as `soundfile` did).
pub fn save_ogg(dir: &Path, name: &str, x: &[f64], rate: u32) {
    let ch: Vec<f32> = x.iter().map(|v| clip(*v, -1.0, 1.0) as f32).collect();
    write_ogg(&dir.join(name), &[ch], rate).expect("cannot write the Ogg");
    if std::env::var_os("ASSETGEN_WAV_TOO").is_some() {
        // The signal before encoding, for checking against a shipped Ogg.
        let pcm: Vec<i16> = x
            .iter()
            .map(|v| (clip(*v, -1.0, 1.0) * 32767.0).round() as i16)
            .collect();
        write_wav(&dir.join(format!("{name}.wav")), &pcm, rate, 1).expect("cannot write the WAV");
    }
    println!("{name}: {:.2} s", x.len() as f64 / rate as f64);
}

/// Decoded audio: per-channel samples in -1..1 and the rate.
pub struct Audio {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

/// Reads a 16-bit PCM WAV or an Ogg Vorbis file.
pub fn read_audio(path: &Path) -> io::Result<Audio> {
    let bytes = fs::read(path)?;
    if bytes.starts_with(b"OggS") {
        // lewton (pure Rust). It trims the end to the last page's granule
        // position only from the second audio page on, so a stream that
        // fits on one page comes out padded to a block end: cut it to the
        // final granule position, as libvorbis does (our streams start at 0).
        let err = |e: lewton::VorbisError| io::Error::other(e.to_string());
        let mut dec =
            lewton::inside_ogg::OggStreamReader::new(io::Cursor::new(bytes)).map_err(err)?;
        let rate = dec.ident_hdr.audio_sample_rate;
        let mut channels: Vec<Vec<f32>> = vec![Vec::new(); dec.ident_hdr.audio_channels as usize];
        while let Some(block) = dec
            .read_dec_packet_generic::<Vec<Vec<f32>>>()
            .map_err(err)?
        {
            for (c, s) in channels.iter_mut().zip(block) {
                c.extend_from_slice(&s);
            }
        }
        if let Some(end) = dec.get_last_absgp() {
            for c in &mut channels {
                c.truncate(end as usize);
            }
        }
        return Ok(Audio { rate, channels });
    }
    if !bytes.starts_with(b"RIFF") || bytes.len() < 12 {
        return Err(io::Error::other("not a WAV or Ogg file"));
    }
    let (mut i, mut rate, mut nch, mut bits) = (12, 0u32, 1usize, 16u16);
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = &bytes[i + 8..(i + 8 + len).min(bytes.len())];
        if id == b"fmt " {
            nch = u16::from_le_bytes([body[2], body[3]]) as usize;
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            if bits != 16 {
                return Err(io::Error::other("only 16-bit WAV"));
            }
            let mut channels = vec![Vec::new(); nch];
            for (k, s) in body.chunks_exact(2).enumerate() {
                channels[k % nch].push(i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0);
            }
            return Ok(Audio { rate, channels });
        }
        i += 8 + len + (len & 1);
    }
    Err(io::Error::other("WAV without data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linspace_ends() {
        let v = linspace(0.0, 1.0, 5);
        assert_eq!(v, vec![0.0, 0.25, 0.5, 0.75, 1.0]);
    }

    #[test]
    fn pairwise_sum_matches_plain_sum() {
        let x: Vec<f64> = (0..1000).map(|i| i as f64).collect();
        assert_eq!(sum(&x), 499_500.0);
    }

    #[test]
    fn wav_round_trip() {
        let dir = std::env::temp_dir().join("assetgen-test");
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.wav");
        write_wav(&p, &[0, 16384, -32768], 22050, 1).unwrap();
        let bytes = fs::read(&p).unwrap();
        assert_eq!(bytes.len(), 44 + 6);
        let a = read_audio(&p).unwrap();
        assert_eq!(a.rate, 22050);
        assert_eq!(a.channels[0], vec![0.0, 0.5, -1.0]);
    }

    #[test]
    fn convolution_matches_direct() {
        let x: Vec<f64> = (0..5000).map(|i| ((i * 7919) % 13) as f64 - 6.0).collect();
        let h = [0.5, -0.25, 0.125];
        let y = fftconvolve(&x, &h);
        assert_eq!(y.len(), x.len() + 2);
        for k in 0..y.len() {
            let mut d = 0.0;
            for (j, hv) in h.iter().enumerate() {
                if k >= j && k - j < x.len() {
                    d += hv * x[k - j];
                }
            }
            assert!((d - y[k]).abs() < 1e-9);
        }
    }
}
