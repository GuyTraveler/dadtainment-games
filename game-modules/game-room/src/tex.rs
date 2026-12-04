//! The lounge's textures, made in code at start-up (RGBA8, sRGB,
//! tiling): maple lane boards, walnut panelling, the teal dotted carpet,
//! the masking unit's retro stripes. Small (256 px) so they cost nothing
//! on the phones; the detail that matters at TV distance is the boards'
//! lines and the carpet's dots.

use dadtainment_sdk::Ctx;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::TexId;

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Tiling value noise (period `p` cells).
fn vnoise(x: f32, y: f32, p: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let w = |a: i32, b: i32| hash(a.rem_euclid(p), b.rem_euclid(p), seed);
    let a = w(xi, yi) + (w(xi + 1, yi) - w(xi, yi)) * s(fx);
    let b = w(xi, yi + 1) + (w(xi + 1, yi + 1) - w(xi, yi + 1)) * s(fx);
    a + (b - a) * s(fy)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn hex(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    ]
}

fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> [f32; 3]) -> Vec<u8> {
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = f(x, y);
            px.extend([c[0], c[1], c[2]].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            px.push(255);
        }
    }
    px
}

const FLAGS: u8 = op::TEXF_SRGB | op::TEXF_REPEAT;

/// Maple lane boards: `boards` across the texture's width (u: across the
/// lane, one tile its width), a grain running along v. The lane maps one
/// tile across and about 2 m along.
pub fn lane_boards(ctx: &mut Ctx, light: u32, dark: u32, boards: usize) -> TexId {
    let (w, h) = (256, 256);
    let (a, b) = (hex(light), hex(dark));
    let px = image(w, h, |x, y| {
        let u = x as f32 / w as f32 * boards as f32;
        let k = u.floor() as i32;
        let within = u - k as f32;
        let tone = hash(k, 0, 7);
        let grain = vnoise(u * 3.0, y as f32 / h as f32 * 24.0, 24 * 3, 3) * 0.5
            + vnoise(u * 9.0, y as f32 / h as f32 * 60.0, 9 * 60, 5) * 0.25;
        let mut c = lerp3(a, b, (tone * 0.7 + grain * 0.5).min(1.0));
        // The seams between boards.
        if !(0.06..=0.94).contains(&within) {
            c = c.map(|v| v * 0.72);
        }
        c
    });
    ctx.texture_rgba(w as u32, h as u32, &px, FLAGS)
}

/// Walnut panelling: vertical planks (u across), dark grooves between.
pub fn walnut(ctx: &mut Ctx) -> TexId {
    let (w, h) = (256, 256);
    let (a, b) = (hex(0x6e4630), hex(0x543424));
    let px = image(w, h, |x, y| {
        let u = x as f32 / w as f32 * 4.0;
        let k = u.floor() as i32;
        let within = u - k as f32;
        let v = y as f32 / h as f32;
        let grain = vnoise(u * 2.0 + hash(k, 1, 3) * 7.0, v * 30.0, 8 * 30, 11);
        let figure =
            ((u * 6.0 + vnoise(u * 2.0, v * 4.0, 32, 2) * 3.0) * std::f32::consts::TAU).sin() * 0.5
                + 0.5;
        let mut c = lerp3(a, b, grain * 0.6 + figure * 0.25 + hash(k, 2, 9) * 0.2);
        if !(0.03..=0.97).contains(&within) {
            c = c.map(|v| v * 0.45);
        }
        c
    });
    ctx.texture_rgba(w as u32, h as u32, &px, FLAGS)
}

/// The rec room's carpet: teal with darker dots in a half-drop grid and a
/// little pile noise.
pub fn carpet(ctx: &mut Ctx, base: u32, dot: u32, r: f32) -> TexId {
    let (w, h) = (256, 256);
    let (a, b) = (hex(base), hex(dot));
    let px = image(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32 * 4.0, y as f32 / h as f32 * 4.0);
        let row = v.floor();
        let du = (u + if row as i32 % 2 == 0 { 0.0 } else { 0.5 }).fract() - 0.5;
        let dv = v.fract() - 0.5;
        let d = (du * du + dv * dv).sqrt();
        let pile = vnoise(x as f32 / 4.0, y as f32 / 4.0, 64, 21) * 0.12 - 0.06;
        let c = if d < r { b } else { a };
        c.map(|v| v + pile)
    });
    ctx.texture_rgba(w as u32, h as u32, &px, FLAGS)
}

/// The masking unit over the pins: retro stripes (teal, cream, orange)
/// with a soft fade, under the starbursts.
pub fn stripes(ctx: &mut Ctx) -> TexId {
    stripes_of(ctx, [0x18a3a0, 0xf2e2c0, 0xf39a2b, 0xf2e2c0])
}

/// The night's stripes: the Cosmic palette (cyan, violet, magenta,
/// violet), never anything that reads as a flag.
pub fn stripes_night(ctx: &mut Ctx) -> TexId {
    stripes_of(ctx, [0x22e6ff, 0x5a2db0, 0xff2fd0, 0x5a2db0])
}

fn stripes_of(ctx: &mut Ctx, cols: [u32; 4]) -> TexId {
    let (w, h) = (256, 64);
    let cols = cols.map(hex);
    let px = image(w, h, |x, y| {
        let u = x as f32 / w as f32 * 8.0;
        let c = cols[(u.floor() as usize) % 4];
        let v = y as f32 / h as f32;
        c.map(|k| k * (0.85 + 0.15 * (1.0 - (v - 0.5).abs() * 2.0)))
    });
    ctx.texture_rgba(w as u32, h as u32, &px, FLAGS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_tiles() {
        for y in 0..8 {
            let a = vnoise(0.0, y as f32 + 0.3, 8, 1);
            let b = vnoise(8.0, y as f32 + 0.3, 8, 1);
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn images_are_whole() {
        let px = image(4, 3, |_, _| [0.5, 1.5, -1.0]);
        assert_eq!(px.len(), 4 * 3 * 4);
        assert_eq!(&px[..4], &[128, 255, 0, 255]);
    }
}
