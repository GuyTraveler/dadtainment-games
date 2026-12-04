//! Builds Francci's bundled music from public-domain recordings on Wikimedia
//! Commons: downloads each source (cached, SHA-1 checked against Commons),
//! cuts the playable excerpt with short fades, evens out loudness, and writes
//! game-modules/francci-redux/assets/music_<id>.ogg plus MUSIC-CREDITS.txt there.
//!
//! Every composition and every recording is in the public domain: US military
//! band recordings are works of the US government; Musopen's Kickstarter
//! recordings and the Skidmore College Orchestra's were released to the public
//! domain; one rendering was released by its own author. Commons' licence
//! summary can be wrong, so read the file page's wikitext (source, author and
//! the licence template for the performance itself) before adding a piece:
//! both the composition and the recording must be free. Audited 2026-11-28.
//!
//! usage: cargo run --release --features music --bin prepare_music -- [--cache DIR] [--only ID,ID] [--out DIR]
//!        (from tools/assetgen)
//!        --only rebuilds just those songs' .ogg files (the others are left
//!        byte-for-byte alone) but still writes the full MUSIC-CREDITS.txt.
//!        --out writes there instead of the game's assets folder.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha1::{Digest, Sha1};

const UA: &str = "DadTainment/0.1 (music bundle builder)";

struct Song {
    id: &'static str,
    file: &'static str,
    start: u32,
    end: Option<u32>,
    title: &'static str,
    /// (performer, licence) when Commons' own summary leaves the performer
    /// out or misstates the recording's licence.
    extra: Option<(&'static str, &'static str)>,
}

const MANIFEST: &[Song] = &[
    Song {
        id: "mountain_king",
        file: "Musopen - In the Hall Of The Mountain King.ogg",
        start: 0,
        end: None,
        title: "Grieg: In the Hall of the Mountain King",
        extra: Some((
            "Czech National Symphony Orchestra as the Musopen Symphony Orchestra, \
             Musopen Kickstarter project (2012); released to the public domain (PD-author)",
            "Public domain",
        )),
    },
    Song {
        id: "radetzky",
        file: "Radetzky March.ogg",
        start: 0,
        end: None,
        title: "Strauss I: Radetzky March",
        extra: Some((
            "\"The President's Own\" United States Marine Band, Col. John R. Bourgeois; \
             Sound Off! (1992), track 15, band version (no arranger credited); \
             US government work",
            "Public domain",
        )),
    },
    // Replaced 2026-11-28: the earlier piano file's performance is CC BY-SA 3.0
    // (its own page), not public domain as Commons' summary says.
    Song {
        id: "can_can",
        file: "Offenbach - Orphée aux Enfers (cancan) trascrizione per pianoforte a quattro mani.ogg",
        start: 0,
        end: None,
        title: "Offenbach: Can-Can (Galop Infernal)",
        extra: Some((
            "Piano four hands, rendered by the Commons user Pracchia-78 on a Gigasampler \
             piano (Yamaha CF3 samples), released by them into the public domain (PD-self)",
            "Public domain",
        )),
    },
    Song {
        id: "hungarian_dance",
        file: "Hungarian Dance No. 1 Brahms US Air Force Bands.ogg",
        start: 0,
        end: None,
        title: "Brahms: Hungarian Dance No. 1",
        extra: Some((
            "Strolling Strings of the United States Air Force Band, William Slusser; \
             arrangement by Charles Granovsky; On Wings of Song (1989), track 8; \
             US government work, from the Air Force Band's public-domain music page",
            "Public domain",
        )),
    },
    // Replaced 2026-11-28 (was Eine kleine Nachtmusik, a "European Archive" LP
    // transfer not clearly free in the US; no public-domain recording of that
    // movement exists in usable quality).
    Song {
        id: "gran_partita",
        file: "Mozart's Serenade No. 10 \"Grand Partita\" - VII. Finale. Molto Allegro - United States Marine Band.mp3",
        start: 0,
        end: Some(160),
        title: "Mozart: Serenade No. 10 \"Gran Partita\", Finale",
        extra: Some((
            "\"The President's Own\" United States Marine Band; broadcast 2021-05-20 from \
             the Rachel M. Schlesinger Concert Hall, Alexandria, Virginia (2021 Virtual \
             Showcase); US government work",
            "Public domain",
        )),
    },
    // Replaced 2026-11-28: the earlier 1909 cylinder transfer had no stated source.
    Song {
        id: "stars_stripes",
        file: "Sousa's \"The Stars and Stripes Forever\" - United States Marine Band (2017).mp3",
        start: 0,
        end: Some(170),
        title: "Sousa: The Stars and Stripes Forever",
        extra: Some((
            "\"The President's Own\" United States Marine Band, Lt. Col. Jason K. Fettig; \
             The Complete Marches of John Philip Sousa, Vol. 3 (2017), track 53; \
             US government work",
            "Public domain",
        )),
    },
    Song {
        id: "beethoven5",
        file: "Ludwig van Beethoven - symphony no. 5 in c minor, op. 67 - i. allegro con brio.ogg",
        start: 0,
        end: Some(150),
        title: "Beethoven: Symphony No. 5, Allegro con brio",
        extra: Some((
            "Skidmore College Orchestra, via Musopen; released to the public domain by \
             the orchestra (PD-author)",
            "Public domain",
        )),
    },
    Song {
        id: "william_tell",
        file: "Gioachino Rossini, William Tell Overture (military band version, 2000).ogg",
        start: 477,
        end: None,
        title: "Rossini: William Tell Overture, Finale",
        extra: Some((
            "United States Marine Band, Col. Timothy W. Foley; transcription by Wenzel \
             Sedlak (1776-1851); Grand Scenes (2000); US government work",
            "Public domain",
        )),
    },
];

const FADE_IN: f64 = 0.5;
const FADE_OUT: f64 = 3.0;
const TARGET_RMS_DB: f64 = -18.0;
const PEAK_LIMIT: f64 = 0.89; // -1 dBFS
/// Licences a recording may carry (Commons' short names, lower case).
const ACCEPTED: [&str; 2] = ["public domain", "cc0"];

fn die(msg: String) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .user_agent(UA)
        .build()
}

/// Commons' URL, page, SHA-1 and licence metadata for each file.
fn commons_info(files: &[&str]) -> HashMap<String, HashMap<String, String>> {
    let titles: Vec<String> = files.iter().map(|f| format!("File:{f}")).collect();
    let body = agent()
        .get("https://commons.wikimedia.org/w/api.php")
        .query("action", "query")
        .query("titles", &titles.join("|"))
        .query("prop", "imageinfo")
        .query("iiprop", "url|sha1|extmetadata")
        .query("iiextmetadatafilter", "LicenseShortName|Artist|Credit")
        .query("format", "json")
        .call()
        .unwrap_or_else(|e| die(format!("Commons API: {e}")))
        .into_string()
        .unwrap_or_else(|e| die(format!("Commons API: {e}")));
    let data: serde_json::Value =
        serde_json::from_str(&body).unwrap_or_else(|e| die(format!("Commons API JSON: {e}")));
    let q = &data["query"];
    let mut norm = HashMap::new();
    for n in q["normalized"].as_array().into_iter().flatten() {
        norm.insert(
            n["to"].as_str().unwrap_or("").to_string(),
            n["from"].as_str().unwrap_or("").to_string(),
        );
    }
    let mut out = HashMap::new();
    for page in q["pages"].as_object().into_iter().flat_map(|o| o.values()) {
        let t = page["title"].as_str().unwrap_or("").to_string();
        let title = norm.get(&t).cloned().unwrap_or(t);
        let title = title.strip_prefix("File:").unwrap_or(&title).to_string();
        let ii = &page["imageinfo"][0];
        let mut m = HashMap::new();
        for (k, v) in ii["extmetadata"].as_object().into_iter().flatten() {
            m.insert(k.clone(), v["value"].as_str().unwrap_or("").to_string());
        }
        for k in ["url", "sha1"] {
            m.insert(k.to_string(), ii[k].as_str().unwrap_or("").to_string());
        }
        m.insert(
            "page".to_string(),
            ii["descriptionurl"].as_str().unwrap_or("").to_string(),
        );
        out.insert(title, m);
    }
    out
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn fetch(info: &HashMap<String, String>, path: &Path) {
    let agent = agent();
    // The file itself, without the tracking query Commons appends.
    let url = info["url"].split('?').next().unwrap_or_default();
    for attempt in 0..=6u64 {
        if let Ok(b) = fs::read(path)
            && sha1_hex(&b) == info["sha1"]
        {
            return;
        }
        if attempt == 6 {
            break;
        }
        match agent.get(url).call() {
            Ok(resp) => {
                let mut buf = Vec::new();
                if resp.into_reader().read_to_end(&mut buf).is_ok() {
                    fs::write(path, &buf)
                        .unwrap_or_else(|e| die(format!("{}: {e}", path.display())));
                }
            }
            // Commons rate-limits bursts (429).
            Err(ureq::Error::Status(code, resp)) => {
                // Wikimedia's error page: keep its text, not its markup.
                let page = resp.into_string().unwrap_or_default();
                let body = page.split("</script>").last().unwrap_or_default();
                let text = strip_html(body);
                let text = text.find("Error").map_or(text.as_str(), |i| &text[i..]);
                println!("  HTTP {code} ({}), retrying", truncate(text, 200));
                // Its upload servers keep refusing for minutes once a
                // client has fetched a few large files in a row.
                std::thread::sleep(Duration::from_secs(60 * (attempt + 1)));
            }
            Err(e) => println!("  {e}, retrying"),
        }
    }
    die(format!(
        "could not download {} (or SHA-1 mismatch)",
        info["url"]
    ));
}

fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Decodes an Ogg Vorbis (lewton) or MP3 (gapless) file to interleaved
/// frames: (samples, rate, channels).
fn decode(path: &Path) -> (Vec<f32>, u32, usize) {
    if path.extension().and_then(|e| e.to_str()) == Some("ogg") {
        let a =
            assetgen::read_audio(path).unwrap_or_else(|e| die(format!("{}: {e}", path.display())));
        let ch = a.channels.len();
        let n = a.channels[0].len();
        let mut x = Vec::with_capacity(n * ch);
        for i in 0..n {
            for c in &a.channels {
                x.push(c[i]);
            }
        }
        return (x, a.rate, ch);
    }
    // nanomp3: pure Rust (a port of minimp3); skips the tags and trims the
    // encoder delay and padding from the LAME/Lavc header (gapless).
    let bytes = fs::read(path).unwrap_or_else(|e| die(format!("{}: {e}", path.display())));
    let d = nanomp3::decode_all::<f32>(&bytes);
    let Some(ch) = d.channels else {
        die(format!("{}: no MP3 audio", path.display()))
    };
    if d.format_changed {
        die(format!(
            "{}: the MP3's format changes midway",
            path.display()
        ));
    }
    (d.samples, d.sample_rate, ch.num() as usize)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).map(|i| {
        args.get(i + 1)
            .cloned()
            .unwrap_or_else(|| die(format!("{name} needs a value")))
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = assetgen::repo_root();
    let assets = arg(&args, "--out").map(PathBuf::from).unwrap_or_else(|| {
        root.join("game-modules")
            .join("francci-redux")
            .join("assets")
    });
    fs::create_dir_all(&assets).expect("cannot create the output folder");
    let cache = arg(&args, "--cache")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target").join("music_src"));
    fs::create_dir_all(&cache).expect("cannot create the cache folder");
    let only: Option<Vec<String>> =
        arg(&args, "--only").map(|s| s.split(',').map(str::to_string).collect());
    if let Some(o) = &only {
        let mut unknown: Vec<&String> = o
            .iter()
            .filter(|id| !MANIFEST.iter().any(|m| m.id == id.as_str()))
            .collect();
        unknown.sort();
        if !unknown.is_empty() {
            die(format!("--only: unknown song ids {unknown:?}"));
        }
    }
    let infos = commons_info(&MANIFEST.iter().map(|m| m.file).collect::<Vec<_>>());
    let mut credits: Vec<String> = vec![
        "Francci's music: public-domain recordings from Wikimedia Commons, excerpted and".into(),
        "loudness-matched by tools/assetgen's prepare_music. The compositions and the".into(),
        "recordings are all in the public domain.".into(),
        String::new(),
    ];
    for song in MANIFEST {
        let info = infos
            .get(song.file)
            .unwrap_or_else(|| die(format!("{}: not on Commons", song.file)));
        let get = |k: &str| info.get(k).cloned().unwrap_or_default();
        let (performer, licence) = match song.extra {
            Some((p, l)) => (p.to_string(), l.to_string()),
            None => (
                truncate(&strip_html(&get("Artist")), 200),
                get("LicenseShortName"),
            ),
        };
        let summary = get("LicenseShortName");
        let sl = summary.to_lowercase();
        if !ACCEPTED.iter().any(|ok| sl.contains(ok)) || !licence.to_lowercase().contains(&sl) {
            die(format!(
                "{}: Commons says {summary:?}, the manifest says {licence:?}",
                song.file
            ));
        }
        let end = song.end.map_or("end".to_string(), |e| e.to_string());
        credits.extend([
            format!("{}  (music_{}.ogg)", song.title, song.id),
            format!("  Source: {}", get("page")),
            format!("  Licence: {licence}"),
            format!("  Performer/credit: {performer}"),
            format!("  Notes: {}", truncate(&strip_html(&get("Credit")), 200)),
            format!("  Excerpt: {}-{end} s", song.start),
            String::new(),
        ]);
        if let Some(o) = &only
            && !o.iter().any(|id| id == song.id)
        {
            continue;
        }
        let ext = Path::new(song.file)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let src = cache.join(format!("{}.{ext}", &sha1_hex(song.file.as_bytes())[..12]));
        fetch(info, &src);
        let (audio, rate, nch) = decode(&src);
        let frames = audio.len() / nch;
        let a = (song.start as f64 * rate as f64) as usize;
        let b = song
            .end
            .map_or(frames, |e| frames.min((e as f64 * rate as f64) as usize));
        let mut x: Vec<f32> = audio[a * nch..b * nch].to_vec();
        let n = b - a;
        let (fi, fo) = (
            (FADE_IN * rate as f64) as usize,
            (FADE_OUT * rate as f64) as usize,
        );
        for i in 0..fi.min(n) {
            let g = (i as f64 / (fi - 1).max(1) as f64) as f32;
            for c in 0..nch {
                x[i * nch + c] *= g;
            }
        }
        if song.end.is_some() {
            for i in 0..fo.min(n) {
                let g = (1.0 - i as f64 / (fo - 1).max(1) as f64) as f32;
                for c in 0..nch {
                    x[(n - fo + i) * nch + c] *= g;
                }
            }
        }
        let sq: Vec<f64> = x.iter().map(|v| (*v as f64) * (*v as f64)).collect();
        let rms = assetgen::mean(&sq).sqrt() + 1e-9;
        let pk = x.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64));
        let gain = (10f64.powf(TARGET_RMS_DB / 20.0) / rms).min(PEAK_LIMIT / (pk + 1e-9));
        let chans: Vec<Vec<f32>> = (0..nch)
            .map(|c| {
                (0..n)
                    .map(|i| (x[i * nch + c] * gain as f32).clamp(-1.0, 1.0))
                    .collect()
            })
            .collect();
        let out = assets.join(format!("music_{}.ogg", song.id));
        assetgen::write_ogg(&out, &chans, rate)
            .unwrap_or_else(|e| die(format!("{}: {e}", out.display())));
        let kb = fs::metadata(&out).map(|m| m.len() / 1024).unwrap_or(0);
        println!(
            "music_{}.ogg: {:.0} s, gain {:+.1} dB, {kb} KB",
            song.id,
            n as f64 / rate as f64,
            20.0 * gain.log10()
        );
    }
    // CRLF line ends, as the shipped file has always had.
    fs::write(assets.join("MUSIC-CREDITS.txt"), credits.join("\r\n"))
        .expect("cannot write MUSIC-CREDITS.txt");
}
