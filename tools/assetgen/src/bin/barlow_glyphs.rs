//! Steel Showdown's HUD lettering: renders each glyph of Barlow Condensed
//! (SIL OFL 1.1, assets/BARLOW-OFL.txt) to a small white PNG with a soft
//! shadow, and writes src/glyphs.rs (advance widths and sizes at a 100 px
//! font), so the game sets any upper-case line in it (the SDK has only the
//! core's own display font).
//!
//! usage: cargo run --release --features fonts --bin barlow_glyphs -- \
//!            <dir with BarlowCondensed-*.ttf> <game-module dir>
//! (from tools/assetgen; the game module is game-modules/bot-arena)
//!
//! The fonts come from the Barlow project (github.com/jpt/barlow, also in
//! Google Fonts' ofl/barlowcondensed).

use std::fs;
use std::path::Path;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};

const CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?:.,'-/&+()%·";
const PX: f32 = 100.0;
const PAD: usize = 10;

/// Pillow's `(a * b + 127) / 255`, rounded as its `DIV255` does.
fn div255(x: u32) -> u32 {
    let t = x + 128;
    ((t >> 8) + t) >> 8
}

/// Pillow's box radius for a three-pass Gaussian of this radius.
fn gaussian_box_radius(radius: f32, passes: u32) -> f32 {
    let sigma2 = radius * radius / passes as f32;
    let l_len = (12.0 * sigma2 + 1.0).sqrt();
    let l = ((l_len - 1.0) / 2.0).floor();
    let mut a = (2.0 * l + 1.0) * (l * (l + 1.0) - 3.0 * sigma2);
    a /= 6.0 * (sigma2 - (l + 1.0) * (l + 1.0));
    l + a
}

/// Pillow's `ImagingLineBoxBlur` on one line of one channel.
fn box_blur_line(line: &[u8], out: &mut [u8], radius_f: f32) {
    let n = line.len();
    let lastx = n - 1;
    let radius = radius_f as usize;
    let ww = ((1u32 << 24) as f32 / (radius_f * 2.0 + 1.0)) as u32;
    let fw = ((1u32 << 24) - (radius as u32 * 2 + 1) * ww) / 2;
    let edge_a = (radius + 1).min(n);
    let edge_b = n.saturating_sub(radius + 1);
    let px = |i: isize| line[i.clamp(0, lastx as isize) as usize] as u32;
    let mut acc: u32 = px(0) * (radius as u32 + 1);
    for x in 0..edge_a.saturating_sub(1) {
        acc += line[x] as u32;
    }
    acc += line[lastx] as u32 * (radius + 1 - edge_a) as u32;
    let save = |bulk: u32| ((bulk + (1 << 23)) >> 24) as u8;
    if edge_a <= edge_b {
        for x in 0..edge_a {
            acc = acc - line[0] as u32 + line[x + radius] as u32;
            let bulk = acc * ww + (line[0] as u32 + line[x + radius + 1] as u32) * fw;
            out[x] = save(bulk);
        }
        for x in edge_a..edge_b {
            acc = acc - line[x - radius - 1] as u32 + line[x + radius] as u32;
            let bulk = acc * ww + (line[x - radius - 1] as u32 + line[x + radius + 1] as u32) * fw;
            out[x] = save(bulk);
        }
        for x in edge_b..=lastx {
            acc = acc - line[x - radius - 1] as u32 + line[lastx] as u32;
            let bulk = acc * ww + (line[x - radius - 1] as u32 + line[lastx] as u32) * fw;
            out[x] = save(bulk);
        }
    } else {
        for x in 0..edge_b {
            acc = acc - line[0] as u32 + line[x + radius] as u32;
            let bulk = acc * ww + (line[0] as u32 + line[x + radius + 1] as u32) * fw;
            out[x] = save(bulk);
        }
        for x in edge_b..edge_a {
            acc = acc - line[0] as u32 + line[lastx] as u32;
            let bulk = acc * ww + (line[0] as u32 + line[lastx] as u32) * fw;
            out[x] = save(bulk);
        }
        for x in edge_a..=lastx {
            acc = acc - line[x - radius - 1] as u32 + line[lastx] as u32;
            let bulk = acc * ww + (line[x - radius - 1] as u32 + line[lastx] as u32) * fw;
            out[x] = save(bulk);
        }
    }
}

/// Pillow's `GaussianBlur(radius)` (three box passes each way) on one
/// channel (`w` x `h`, row-major).
fn gaussian_blur(ch: &mut [u8], w: usize, h: usize, radius: f32) {
    let r = gaussian_box_radius(radius, 3);
    let mut tmp = vec![0u8; w.max(h)];
    for _ in 0..3 {
        for y in 0..h {
            let row = &mut ch[y * w..(y + 1) * w];
            box_blur_line(row, &mut tmp[..w], r);
            row.copy_from_slice(&tmp[..w]);
        }
    }
    let mut col = vec![0u8; h];
    for _ in 0..3 {
        for x in 0..w {
            for y in 0..h {
                col[y] = ch[y * w + x];
            }
            box_blur_line(&col, &mut tmp[..h], r);
            for y in 0..h {
                ch[y * w + x] = tmp[y];
            }
        }
    }
}

/// Pillow's integer `alpha_composite(dst, src)` of one RGBA pixel.
fn composite(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    if src[3] == 0 {
        return dst;
    }
    const PREC: u32 = 7;
    let shift = |a: u32| ((a >> 8) + a) >> 8;
    let (sa, da) = (src[3] as u32, dst[3] as u32);
    let blend = da * (255 - sa);
    let outa255 = sa * 255 + blend;
    let coef1 = sa * 255 * 255 * (1 << PREC) / outa255;
    let coef2 = 255 * (1 << PREC) - coef1;
    let mut out = [0u8; 4];
    for i in 0..3 {
        let tmp = src[i] as u32 * coef1 + dst[i] as u32 * coef2;
        out[i] = (shift(tmp + (0x80 << PREC)) >> PREC) as u8;
    }
    out[3] = shift(outa255 + 0x80) as u8;
    out
}

/// One glyph's coverage (0..255) in a `w` x `h` image, drawn as Pillow's
/// `ImageDraw.text((x, y), ch)` does (top-left at the ascender line).
fn coverage(
    font: &FontVec,
    scale: PxScale,
    ch: char,
    x: f32,
    y: f32,
    asc: f32,
    w: usize,
    h: usize,
) -> Vec<u8> {
    let mut m = vec![0u8; w * h];
    let glyph = font
        .glyph_id(ch)
        .with_scale_and_position(scale, point(x, y + asc));
    if let Some(o) = font.outline_glyph(glyph) {
        let b = o.px_bounds();
        o.draw(|gx, gy, c| {
            let px = b.min.x as i32 + gx as i32;
            let py = b.min.y as i32 + gy as i32;
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let v = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                let i = py as usize * w + px as usize;
                m[i] = m[i].max(v);
            }
        });
    }
    m
}

fn write_png(path: &Path, w: usize, h: usize, rgba: &[u8]) {
    let file = fs::File::create(path).expect("cannot write a PNG");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgba).unwrap();
}

fn read_png(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let dec = png::Decoder::new(fs::File::open(path).ok()?);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some((info.width as usize, info.height as usize, buf))
}

/// `--compare <shipped module> <new module>`: glyphs.rs and every glyph
/// image, pixel by pixel.
fn compare(shipped: &Path, new: &Path) {
    let same =
        fs::read(shipped.join("src/glyphs.rs")).ok() == fs::read(new.join("src/glyphs.rs")).ok();
    println!(
        "glyphs.rs: {}",
        if same { "IDENTICAL" } else { "DIFFERENT" }
    );
    let (mut worst, mut sum_a, mut sum_rgb, mut px, mut files, mut bad) =
        (0u8, 0u64, 0u64, 0u64, 0, 0);
    let mut names: Vec<_> = fs::read_dir(new.join("assets"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    names.sort();
    for n in names {
        let s = n.to_string_lossy();
        if !(s.starts_with('g') && s.ends_with(".png")) {
            continue;
        }
        files += 1;
        match (
            read_png(&shipped.join("assets").join(&n)),
            read_png(&new.join("assets").join(&n)),
        ) {
            (Some((w0, h0, a)), Some((w1, h1, b))) if (w0, h0) == (w1, h1) => {
                let (mut fa, mut frgb, mut fw) = (0u64, 0u64, 0u8);
                for (p, q) in a.chunks(4).zip(b.chunks(4)) {
                    for c in 0..4 {
                        let d = p[c].abs_diff(q[c]);
                        fw = fw.max(d);
                        if c == 3 {
                            fa += d as u64
                        } else {
                            frgb += d as u64
                        }
                    }
                }
                let n_px = (w0 * h0) as u64;
                worst = worst.max(fw);
                sum_a += fa;
                sum_rgb += frgb;
                px += n_px;
                if std::env::args().any(|a| a == "-v") {
                    println!(
                        "{s}: max {fw}, mean |dA| {:.2}, mean |dRGB| {:.2}",
                        fa as f64 / n_px as f64,
                        frgb as f64 / (3 * n_px) as f64
                    );
                }
            }
            _ => {
                bad += 1;
                println!("{s}: missing or a different size");
            }
        }
    }
    println!(
        "{files} glyph images, {bad} missing/resized; max channel diff {worst}, mean |dA| {:.3}, mean |dRGB| {:.3} (0..255)",
        sum_a as f64 / px.max(1) as f64,
        sum_rgb as f64 / (3 * px).max(1) as f64
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--compare") {
        compare(Path::new(&args[1]), Path::new(&args[2]));
        return;
    }
    if args.len() < 2 {
        eprintln!("usage: barlow_glyphs <dir with BarlowCondensed-*.ttf> <game-module dir>");
        std::process::exit(2);
    }
    let (fontdir, module) = (Path::new(&args[0]), Path::new(&args[1]));
    let out = module.join("assets");
    fs::create_dir_all(&out).unwrap();
    let mut lines = vec![
        "//! Generated by tools/assetgen (cargo run --features fonts --bin barlow_glyphs): Barlow Condensed".to_string(),
        "//! (SIL OFL) glyphs at a 100 px font: (char, advance, png w, png h).".to_string(),
        String::new(),
    ];
    for (weight, tag) in [("Bold", "b"), ("Medium", "m")] {
        let data =
            fs::read(fontdir.join(format!("BarlowCondensed-{weight}.ttf"))).expect("font file");
        let font = FontVec::try_from_vec(data).expect("not a font");
        let upem = font.units_per_em().expect("units per em");
        // A 100 px em, as Pillow's `truetype(path, 100)`.
        let scale = PxScale::from(PX * font.height_unscaled() / upem);
        let sf = font.as_scaled(scale);
        let asc = sf.ascent().ceil();
        let desc = (-sf.descent()).ceil();
        let adv_of = |c: char| sf.h_advance(font.glyph_id(c)).round();
        let mut rows = Vec::new();
        for ch in CHARS.chars() {
            let adv = adv_of(ch);
            let (w, h) = (adv as usize + PAD * 2, (asc + desc) as usize + PAD * 2);
            let mut shadow: Vec<u8> =
                coverage(&font, scale, ch, PAD as f32, PAD as f32 + 3.0, asc, w, h)
                    .iter()
                    .map(|m| div255(190 * *m as u32) as u8)
                    .collect();
            gaussian_blur(&mut shadow, w, h, 3.0);
            let text = coverage(&font, scale, ch, PAD as f32, PAD as f32, asc, w, h);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for i in 0..w * h {
                // White ink pasted through the mask on a clear image.
                let m = text[i];
                // Pillow's fill through a mask onto a clear RGBA image keeps
                // the ink's full colour and puts the coverage in alpha.
                let ink = if m > 0 { 255 } else { 0 };
                let top = [ink, ink, ink, m];
                rgba.extend_from_slice(&composite([0, 0, 0, shadow[i]], top));
            }
            write_png(
                &out.join(format!("g{tag}{:04x}.png", ch as u32)),
                w,
                h,
                &rgba,
            );
            let lit = if ch == '\'' {
                "'\\''".to_string()
            } else {
                format!("'{ch}'")
            };
            rows.push(format!("    ({lit}, {adv:.1}, {w}.0, {h}.0),"));
        }
        lines.push(format!(
            "pub const GLYPHS_{}: &[(char, f32, f32, f32)] = &[",
            tag.to_uppercase()
        ));
        lines.extend(rows);
        lines.push("];".to_string());
        lines.push(format!(
            "pub const SPACE_{}: f32 = {:.1};",
            tag.to_uppercase(),
            adv_of(' ')
        ));
        if tag == "b" {
            lines.push(format!("pub const PAD: f32 = {PAD}.0;"));
        }
    }
    fs::write(
        module.join("src").join("glyphs.rs"),
        lines.join("\n") + "\n",
    )
    .expect("cannot write glyphs.rs");
    println!("glyphs {}", CHARS.chars().count() * 2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_a_flat_field() {
        let mut ch = vec![120u8; 30 * 20];
        gaussian_blur(&mut ch, 30, 20, 3.0);
        assert!(ch.iter().all(|v| (*v as i32 - 120).abs() <= 1));
    }

    #[test]
    fn composite_over_clear_is_the_top() {
        assert_eq!(
            composite([0, 0, 0, 0], [255, 255, 255, 255]),
            [255, 255, 255, 255]
        );
        assert_eq!(composite([0, 0, 0, 90], [0, 0, 0, 0]), [0, 0, 0, 90]);
    }
}
