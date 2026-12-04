//! The anchors' pictures, drawn once at start into one texture (an atlas):
//! every voice's six pads, so a pad's picture always shows the sound it
//! plays (the pads must be musically relevant in both imagery and
//! sound). The instrument cards reuse them: a card shows
//! one of its voice's pictures.
//!
//! - **Drum Kit:** each pad is its drum: the kick drum's front, a floor
//!   tom, the snare with its sticks, a rack tom, the hi-hat and a big
//!   crash cymbal.
//! - **Melodic voices:** the instrument's part, changing with the pad's
//!   pitch (low to high: the knees, the middle, the high pads):
//!   - **marimba:** its wooden bar, longer for lower notes, over its
//!     resonator tube;
//!   - **trumpet:** the horn, with that note's valves pressed;
//!   - **synth bass:** a deep sine wave, more cycles higher up;
//!   - **synth lead:** a saw wave;
//!   - **laser synth:** a zigzag beam.
//!
//!   The game also tints a melodic picture by pitch, from red (lowest) to
//!   violet (highest), as children's coloured bells are.
//! - **Which limb:** a small mark at the bottom, secondary: a dot for a
//!   hand, a bar for a foot.
//!
//! Each cell holds a mask per channel: R the pad's face, G the picture,
//! B the pad's rim, A its outline (cut out). The anchors' shader
//! (assets/shaders/anchors.wgsl) colours them: muted slate at rest, a glow
//! when lit. Plain data, tested below.

use dadtainment_sdk::Vec2;

/// A cell's size (pixels) and the atlas's grid.
pub const CELL: usize = 96;
pub const GRID: usize = 8;
pub const SIZE: usize = CELL * GRID;
/// Pads per voice (in pitch order) and the voices.
pub const PADS: usize = crate::music::ANCHORS;
pub const VOICES: usize = crate::music::VOICES.len();
/// The rim-only cells (a charging pad's closing ring): round, square.
pub const RING: usize = VOICES * PADS;

/// The pad's shape by its pitch rank: the knees square, the hands round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Round,
    Square,
}

pub fn shape(rank: usize) -> Shape {
    match rank {
        0 | 1 => Shape::Square,
        _ => Shape::Round,
    }
}

/// The cell for a voice's pad.
pub fn cell(voice: usize, rank: usize) -> usize {
    voice.min(VOICES - 1) * PADS + rank.min(PADS - 1)
}

/// The picture on a voice's instrument card: the snare for the kit, a
/// middle note for the others (both round).
pub fn card_cell(voice: usize) -> usize {
    cell(voice, if voice == 0 { 2 } else { 3 })
}

/// Every cell: the pictures, then the two rings.
pub const CELLS: usize = RING + 2;

/// The closing ring's cell for a shape.
pub fn ring_cell(s: Shape) -> usize {
    RING + s as usize
}

// ---- signed distances (negative inside) -------------------------------

fn circle(p: Vec2, c: Vec2, r: f32) -> f32 {
    p.distance(c) - r
}

fn rbox(p: Vec2, c: Vec2, half: Vec2, r: f32) -> f32 {
    let q = (p - c).abs() - half + Vec2::splat(r);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r
}

fn segment(p: Vec2, a: Vec2, b: Vec2, w: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t) - w
}

/// An ellipse (approximate distance), rotated by `rot`.
fn ellipse(p: Vec2, c: Vec2, r: Vec2, rot: f32) -> f32 {
    let d = Vec2::from_angle(-rot).rotate(p - c);
    ((d / r).length() - 1.0) * r.x.min(r.y)
}

fn ring(d: f32, w: f32) -> f32 {
    d.abs() - w
}

/// A wave across the pad: distance to y = f(x), for |x| < half.
fn wave(p: Vec2, half: f32, f: impl Fn(f32) -> f32, w: f32) -> f32 {
    if p.x.abs() > half {
        return segment(
            p,
            Vec2::new(half * p.x.signum(), f(half * p.x.signum())),
            Vec2::new(half * p.x.signum(), f(half * p.x.signum())),
            w,
        );
    }
    let e = 0.004;
    let slope = (f(p.x + e) - f(p.x - e)) / (2.0 * e);
    (p.y - f(p.x)).abs() / (1.0 + slope * slope).sqrt() - w
}

/// A line through points.
fn polyline(p: Vec2, pts: &[Vec2], w: f32) -> f32 {
    pts.windows(2)
        .map(|s| segment(p, s[0], s[1], w))
        .fold(f32::INFINITY, f32::min)
}

/// A wave of `cycles` across -half..half, one cycle's corners given in
/// 0..1 (x through the cycle, y -1..1), scaled to `amp`.
fn corners(half: f32, cycles: f32, amp: f32, shape: &[(f32, f32)]) -> Vec<Vec2> {
    let len = 2.0 * half / cycles;
    let mut pts = Vec::new();
    let mut c = 0.0;
    while c < cycles {
        for &(x, y) in shape {
            let px = -half + (c + x) * len;
            if px <= half + 1e-4 {
                pts.push(Vec2::new(px, y * amp));
            }
        }
        c += 1.0;
    }
    pts
}

/// Paints one pixel: shapes over shapes, each a tone (0..1), antialiased
/// over `px` (one pixel in pad units).
struct Ink {
    tone: f32,
    px: f32,
}

impl Ink {
    fn put(&mut self, d: f32, tone: f32) {
        let cov = (0.5 - d / self.px).clamp(0.0, 1.0);
        self.tone += (tone - self.tone) * cov;
    }
}

/// The pad's outline at a point (pad units: height -1..1).
fn pad_sdf(s: Shape, p: Vec2) -> f32 {
    match s {
        Shape::Round => circle(p, Vec2::ZERO, 0.95),
        Shape::Square => rbox(p, Vec2::ZERO, Vec2::splat(0.92), 0.3),
    }
}

/// The small limb mark at the bottom.
fn limb(ink: &mut Ink, s: Shape, p: Vec2) {
    let y = -0.76;
    match s {
        Shape::Round => ink.put(circle(p, Vec2::new(0.0, y), 0.06), 0.55),
        Shape::Square => ink.put(
            rbox(p, Vec2::new(0.0, y), Vec2::new(0.14, 0.045), 0.04),
            0.55,
        ),
    }
}

/// A drum seen from the side: shell, top head, lugs.
fn drum_side(ink: &mut Ink, p: Vec2, c: Vec2, half: Vec2) {
    ink.put(rbox(p, c, half, 0.05), 0.55);
    ink.put(ring(rbox(p, c, half, 0.05), 0.025), 1.0);
    ink.put(
        ellipse(
            p,
            c + Vec2::new(0.0, half.y),
            Vec2::new(half.x, half.y * 0.32),
            0.0,
        ),
        0.95,
    );
    for k in [-0.5, 0.0, 0.5] {
        ink.put(
            segment(
                p,
                c + Vec2::new(half.x * k, -half.y * 0.7),
                c + Vec2::new(half.x * k, half.y * 0.6),
                0.018,
            ),
            0.8,
        );
    }
}

/// A cymbal on its stand.
fn cymbal(ink: &mut Ink, p: Vec2, c: Vec2, r: f32, tilt: f32, stand_to: f32) {
    ink.put(segment(p, c, Vec2::new(c.x, stand_to), 0.025), 0.6);
    ink.put(ellipse(p, c, Vec2::new(r, r * 0.17), tilt), 0.95);
    ink.put(circle(p, c + Vec2::new(0.0, r * 0.12), r * 0.15), 1.0);
}

fn drums(ink: &mut Ink, rank: usize, p: Vec2) {
    match rank {
        // Kick: the big drum's front, its logo, the beater.
        0 => {
            ink.put(circle(p, Vec2::new(0.0, 0.08), 0.56), 0.5);
            ink.put(ring(circle(p, Vec2::new(0.0, 0.08), 0.56), 0.05), 1.0);
            ink.put(circle(p, Vec2::new(0.0, 0.08), 0.2), 0.9);
            ink.put(
                segment(p, Vec2::new(0.0, -0.62), Vec2::new(0.0, -0.3), 0.04),
                0.85,
            );
        }
        // Floor tom: deep.
        1 => drum_side(ink, p, Vec2::new(0.0, -0.02), Vec2::new(0.5, 0.36)),
        // Snare: shallow, with crossed sticks.
        2 => {
            drum_side(ink, p, Vec2::new(0.0, -0.18), Vec2::new(0.55, 0.18));
            ink.put(
                segment(p, Vec2::new(-0.45, 0.55), Vec2::new(0.15, 0.08), 0.035),
                1.0,
            );
            ink.put(
                segment(p, Vec2::new(0.45, 0.55), Vec2::new(-0.15, 0.08), 0.035),
                1.0,
            );
        }
        // Rack tom: small.
        3 => drum_side(ink, p, Vec2::new(0.0, 0.0), Vec2::new(0.36, 0.26)),
        // Hi-hat: two cymbals closed together.
        4 => {
            cymbal(ink, p, Vec2::new(0.0, 0.18), 0.55, 0.0, -0.62);
            ink.put(
                ellipse(p, Vec2::new(0.0, 0.3), Vec2::new(0.55, 0.08), 0.0),
                0.8,
            );
        }
        // Crash: a big tilted cymbal with a shimmer.
        _ => {
            cymbal(ink, p, Vec2::new(0.0, 0.1), 0.6, -0.15, -0.62);
            for (a, b) in [
                (Vec2::new(-0.66, 0.42), Vec2::new(-0.52, 0.34)),
                (Vec2::new(0.66, 0.36), Vec2::new(0.52, 0.28)),
                (Vec2::new(0.0, 0.52), Vec2::new(0.0, 0.38)),
            ] {
                ink.put(segment(p, a, b, 0.03), 0.9);
            }
        }
    }
}

/// Trumpet fingerings, low to high (valves 1, 2, 3 down).
const VALVES: [[bool; 3]; PADS] = [
    [true, true, true],
    [true, false, true],
    [true, true, false],
    [true, false, false],
    [false, true, false],
    [false, false, false],
];

fn melodic(ink: &mut Ink, voice: usize, rank: usize, p: Vec2, half_w: f32) {
    let k = rank as f32 / (PADS - 1) as f32;
    let span = (half_w - 0.3).max(0.5);
    match voice {
        // Marimba: the bar (longer is lower), its nodes, the tube below.
        1 => {
            let len = span * (1.0 - 0.6 * k);
            let tube = 0.5 - 0.25 * k;
            ink.put(
                rbox(
                    p,
                    Vec2::new(0.0, -0.1 - tube * 0.5),
                    Vec2::new(0.08, tube * 0.5),
                    0.04,
                ),
                0.45,
            );
            ink.put(
                rbox(p, Vec2::new(0.0, 0.12), Vec2::new(len, 0.13), 0.06),
                0.95,
            );
            for s in [-0.55, 0.55] {
                ink.put(circle(p, Vec2::new(len * s, 0.12), 0.035), 0.5);
            }
            ink.put(
                segment(p, Vec2::new(0.25, 0.62), Vec2::new(0.55, 0.32), 0.025),
                0.7,
            );
            ink.put(circle(p, Vec2::new(0.22, 0.65), 0.07), 0.9);
        }
        // Trumpet: lead pipe, bell, three valves (pressed ones short).
        2 => {
            ink.put(
                segment(p, Vec2::new(-0.62, -0.05), Vec2::new(0.25, -0.05), 0.04),
                0.9,
            );
            ink.put(
                segment(p, Vec2::new(-0.62, -0.05), Vec2::new(-0.7, -0.05), 0.07),
                1.0,
            );
            // The bell: a flare widening to the right.
            for i in 0..6 {
                let x = 0.25 + i as f32 * 0.07;
                let h = 0.05 + 0.04 * (i as f32).powf(1.6);
                ink.put(
                    segment(p, Vec2::new(x, -0.05 - h), Vec2::new(x, -0.05 + h), 0.04),
                    0.95,
                );
            }
            for (v, x) in [-0.32, -0.15, 0.02].into_iter().enumerate() {
                let down = VALVES[rank][v];
                let top = if down { 0.12 } else { 0.32 };
                ink.put(
                    rbox(
                        p,
                        Vec2::new(x, (top - 0.05) * 0.5),
                        Vec2::new(0.05, (top + 0.05) * 0.5),
                        0.03,
                    ),
                    if down { 1.0 } else { 0.6 },
                );
                ink.put(circle(p, Vec2::new(x, top + 0.04), 0.065), 1.0);
            }
        }
        // Synth bass: a sine.
        3 => {
            let cycles = 1.0 + 0.5 * rank as f32;
            ink.put(
                wave(
                    p,
                    span,
                    |x| 0.3 * (x / span * cycles * std::f32::consts::PI).sin(),
                    0.045,
                ),
                1.0,
            );
        }
        // Synth lead: a saw.
        4 => {
            let cycles = 1.0 + 0.5 * rank as f32;
            ink.put(
                polyline(
                    p,
                    &corners(span, cycles, 0.27, &[(0.0, -1.0), (1.0, 1.0), (1.0, -1.0)]),
                    0.04,
                ),
                1.0,
            );
        }
        // Laser synth: a zigzag beam with a spark at its end.
        _ => {
            let zig = 2.0 + rank as f32 * 0.5;
            ink.put(
                polyline(
                    p,
                    &corners(
                        span * 0.85,
                        zig,
                        0.2,
                        &[(0.0, 0.0), (0.25, 1.0), (0.75, -1.0), (1.0, 0.0)],
                    ),
                    0.04,
                ),
                1.0,
            );
            let end = Vec2::new(span * 0.85 + 0.12, 0.0);
            ink.put(circle(p, end, 0.09), 1.0);
            for a in [0.0f32, 0.5, 1.0, 1.5].map(|q| q * std::f32::consts::PI) {
                ink.put(
                    segment(
                        p,
                        end + Vec2::from_angle(a + 0.78) * 0.12,
                        end + Vec2::from_angle(a + 0.78) * 0.22,
                        0.02,
                    ),
                    0.8,
                );
            }
        }
    }
}

/// One pixel of one cell: (face, picture, rim, outline), each 0..1.
fn texel(cell: usize, p: Vec2, px: f32) -> [f32; 4] {
    let (voice, rank, ring_only) = if cell >= RING {
        (0, 0, true)
    } else {
        (cell / PADS, cell % PADS, false)
    };
    let s = if ring_only {
        [Shape::Round, Shape::Square][(cell - RING).min(1)]
    } else {
        shape(rank)
    };
    let d = pad_sdf(s, p);
    let cov = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
    let face = cov(d);
    let rim = cov(ring(d + 0.05, 0.05));
    if ring_only {
        return [0.0, 0.0, rim, rim];
    }
    // The picture fills most of the pad (drawn larger than its own units),
    // so it reads from the sofa.
    let art = 1.3;
    let mut ink = Ink {
        tone: 0.0,
        px: px / art,
    };
    if voice == 0 {
        drums(&mut ink, rank, p / art);
    } else {
        melodic(&mut ink, voice, rank, p / art, 0.95);
    }
    ink.px = px;
    limb(&mut ink, s, p);
    // The picture stays inside the rim.
    let pic = ink.tone * cov(d + 0.1);
    [face, pic, rim, face]
}

/// The whole atlas, RGBA8 (no colour space: masks).
pub fn build() -> Vec<u8> {
    let mut out = vec![0u8; SIZE * SIZE * 4];
    for c in 0..CELLS {
        let (cx, cy) = (c % GRID, c / GRID);
        // Pad units across the cell: -1..1 (a margin of a few pixels).
        let scale = 2.08 / CELL as f32;
        for y in 0..CELL {
            for x in 0..CELL {
                let u = (x as f32 + 0.5) * scale - 1.04;
                let v = 1.04 - (y as f32 + 0.5) * scale;
                let t = texel(c, Vec2::new(u, v), scale * 1.2);
                let i = ((cy * CELL + y) * SIZE + cx * CELL + x) * 4;
                for k in 0..4 {
                    out[i + k] = (t[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell_px(atlas: &[u8], c: usize) -> impl Iterator<Item = [u8; 4]> + '_ {
        let (cx, cy) = (c % GRID, c / GRID);
        (0..CELL * CELL).map(move |k| {
            let (x, y) = (k % CELL, k / CELL);
            let i = ((cy * CELL + y) * SIZE + cx * CELL + x) * 4;
            [atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]]
        })
    }

    #[test]
    fn every_pad_has_a_picture_inside_its_outline_and_cells_dont_bleed() {
        let atlas = build();
        assert_eq!(atlas.len(), SIZE * SIZE * 4);
        assert!(CELLS <= GRID * GRID);
        for c in 0..CELLS {
            let px: Vec<[u8; 4]> = cell_px(&atlas, c).collect();
            let rim = px.iter().filter(|p| p[2] > 128).count();
            assert!(rim > 200, "cell {c}: rim {rim}");
            if c < RING {
                let pic = px.iter().filter(|p| p[1] > 128).count();
                assert!(
                    pic > 150,
                    "cell {c} (voice {}, pad {}): picture {pic}",
                    c / PADS,
                    c % PADS
                );
                assert!(
                    px.iter().all(|p| p[1] <= p[3].saturating_add(2)),
                    "cell {c}: picture outside the pad"
                );
            }
            // A clear border, so filtering never picks up a neighbour.
            for k in 0..CELL {
                for (x, y) in [(k, 0), (k, CELL - 1), (0, k), (CELL - 1, k)] {
                    assert_eq!(px[y * CELL + x][3], 0, "cell {c} edge at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn pictures_change_with_pitch_and_voice() {
        let atlas = build();
        let pic = |c: usize| {
            cell_px(&atlas, c)
                .map(|p| p[1] as u32)
                .collect::<Vec<u32>>()
        };
        // Within a melodic voice, neighbouring pads look different.
        for voice in 1..VOICES {
            for rank in 2..5 {
                assert_ne!(
                    pic(cell(voice, rank)),
                    pic(cell(voice, rank + 1)),
                    "voice {voice} pad {rank}"
                );
            }
        }
        // And the same pad differs between voices.
        for rank in 0..PADS {
            for a in 0..VOICES {
                for b in a + 1..VOICES {
                    assert_ne!(
                        pic(cell(a, rank)),
                        pic(cell(b, rank)),
                        "pad {rank}: voices {a} and {b}"
                    );
                }
            }
        }
    }

    /// `DAD_ATLAS_PPM=<file> cargo test -p neon-knockout atlas` writes the
    /// atlas out to look at (picture white, rim grey, face dark).
    #[test]
    fn atlas_preview() {
        let Ok(path) = std::env::var("DAD_ATLAS_PPM") else {
            return;
        };
        let atlas = build();
        let mut out = format!("P6 {SIZE} {SIZE} 255\n").into_bytes();
        for px in atlas.chunks(4) {
            let v = (px[3] as f32 * 0.15 + px[2] as f32 * 0.45 + px[1] as f32).min(255.0) as u8;
            out.extend([v, v, v]);
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn shapes_follow_the_limbs() {
        use crate::music::PITCH_ORDER;
        use crate::strike::Limb;
        for (rank, pad) in PITCH_ORDER.iter().enumerate() {
            let want = match pad.limb() {
                Limb::Foot => Shape::Square,
                Limb::Hand => Shape::Round,
            };
            assert_eq!(shape(rank), want, "{pad:?}");
        }
        // Every voice's card shows a round picture of its own.
        for v in 0..VOICES {
            assert_eq!(shape(card_cell(v) % PADS), Shape::Round);
            assert_eq!(card_cell(v) / PADS, v);
        }
    }
}
