//! The grey town square: the paintable surfaces, the merged static meshes
//! and the landmarks that wake up as the squad paints.
//!
//! The town hall faces the players across the plaza, a bakery and a café
//! flank it, a row of houses closes the square behind and to the sides.
//! Facades are built from parts: bevelled masonry, window architraves with
//! sills on corbels, louvred shutters and flower boxes, stacked cornices
//! with dentils, quoins, panelled doors, striped curved awnings, tiled
//! roofs with ridge caps and chimneys, a lathed fountain and lamps,
//! branching trees with noise-displaced foliage. Ambient occlusion is
//! baked per vertex when the town is built.
//!
//! The look is the Comic Graffiti direction (bold flat colour; the shader
//! inks and halftones it). Phone budget: see `tests::fits_the_phone_budget`.

use std::f32::consts::{FRAC_PI_2, PI};

use dadtainment_sdk::Color;
use dadtainment_sdk::scene3d::{Mat3, Quat, Vec3};

use crate::build::*;
use crate::greys::Part;
use crate::paint::{REGION_FOUNTAIN, REGION_PLAZA, Surface};

pub const LM_HALL: u32 = 1;
pub const LM_FOUNTAIN: u32 = 2;
pub const LM_BAKERY: u32 = 3;
pub const LM_CAFE: u32 = 4;
pub const LM_TREES: u32 = 5;
pub const LM_BUNTING: u32 = 6;
pub const LM_TOWN: u32 = 7;

pub const FOUNTAIN: Vec3 = Vec3::new(-7.0, 0.0, -1.8);
/// The plaza where the players stand (their feet), and the hall's front.
pub const PLAYER_Z: f32 = 4.0;
pub const HALL_FRONT_Z: f32 = -8.0;

/// sRGB hex -> linear rgb (vertex colours are linear).
pub fn hex(h: u32) -> Vec3 {
    let c = Color::srgb(
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
    )
    .0;
    Vec3::new(c[0], c[1], c[2])
}

/// The Comic Graffiti palette (the colours the town gets back).
pub struct Pal {
    pub hall: Vec3,
    pub trim: Vec3,
    pub roof: Vec3,
    pub bakery: Vec3,
    pub cafe: Vec3,
    pub houses: [Vec3; 5],
    pub shutter: [Vec3; 3],
    pub door: Vec3,
    pub stone: Vec3,
    pub ground: Vec3,
    pub leaf: Vec3,
    pub trunk: Vec3,
    pub flowers: [Vec3; 4],
    pub awning: [Vec3; 2],
    pub glass: Vec3,
    pub sky_top: Vec3,
    pub sky_horizon: Vec3,
    pub water: Vec3,
    pub metal: Vec3,
}

pub fn palette() -> Pal {
    Pal {
        hall: hex(0xFFD21F),
        trim: hex(0xFFFFFF),
        roof: hex(0xE8318A),
        bakery: hex(0x2EC4B6),
        cafe: hex(0xFF7B1C),
        houses: [
            hex(0x7B5CFF),
            hex(0x22D3EE),
            hex(0xA3E635),
            hex(0xFB7185),
            hex(0xFACC15),
        ],
        shutter: [hex(0x2563EB), hex(0x16A34A), hex(0xDC2626)],
        door: hex(0x1D4ED8),
        stone: hex(0xF1EDE4),
        ground: hex(0xE9E3D6),
        leaf: hex(0x22C55E),
        trunk: hex(0x92400E),
        flowers: [hex(0xFF1D58), hex(0xFFE600), hex(0xFFFFFF), hex(0x8B5CF6)],
        awning: [hex(0xEF4444), hex(0xFFFFFF)],
        glass: hex(0x60A5FA),
        sky_top: hex(0x38BDF8),
        sky_horizon: hex(0xBAE6FD),
        water: hex(0x67E8F9),
        metal: hex(0x334155),
    }
}

/// A part of the town that comes alive: when this share of its region(s)
/// has its colour back (or the whole town's meter reaches it).
pub struct Landmark {
    pub id: u32,
    /// Coverage regions (surface indices, or REGION_FOUNTAIN); empty: the meter.
    pub regions: Vec<u32>,
    pub threshold: f32,
    pub msg: &'static str,
}

/// How a moving part moves once its landmark wakes (still while asleep;
/// the motion grows with the wake).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Turns round `axis` through the pivot, `speed` radians a second.
    Spin { axis: Vec3, speed: f32 },
    /// Swings round `axis` through the pivot, `amp` radians, `freq` Hz.
    Swing {
        axis: Vec3,
        amp: f32,
        freq: f32,
        phase: f32,
    },
    /// Bobs up and down `amp` metres and rocks a little (a boat).
    Bob { amp: f32, freq: f32, phase: f32 },
    /// Rises by `lift` (a flag up its pole, a portcullis).
    Rise { lift: Vec3 },
}

/// A part of a level that moves when its landmark wakes: built in world
/// coordinates (so it can carry paint), drawn with the town's material.
pub struct Mover {
    pub lm: u32,
    pub b: Builder,
    pub pivot: Vec3,
    pub motion: Motion,
    /// Hidden while asleep, growing in from the pivot as it wakes (a
    /// lighthouse's beams).
    pub appear: bool,
}

/// The built town (any of the levels).
pub struct Town {
    pub pal: Pal,
    pub surfaces: Vec<Surface>,
    /// (name, builder): ground, hall, shops, houses, plaza, bunting. Every
    /// level uses these names: "hall" is its main building facing the
    /// players, "shops" the two either side, "houses" the background.
    pub chunks: Vec<(&'static str, Builder)>,
    /// The background, low detail (quality tiers).
    pub houses_lod: Builder,
    /// Flower clusters: (position, landmark, scale).
    pub flowers: Vec<(Vec3, u32, f32)>,
    pub landmarks: Vec<Landmark>,
    /// Coverage regions besides the whole surfaces: the reachable plaza
    /// (it counts for the meter) and the landmarks' patches.
    pub regions: Vec<Part>,
    /// The fountain (its middle) and its landmark, if the level has one.
    pub fountain: Option<(Vec3, u32)>,
    pub movers: Vec<Mover>,
}

impl Town {
    /// The reachable part of the ground: from a little in front of the
    /// players back to the main building, `half` metres either side.
    pub fn plaza_part(ground: &Surface, half: f32, front_z: f32) -> Part {
        let o = ground.origin;
        Part {
            region: REGION_PLAZA,
            surf: 0,
            rect: [-half - o.x, HALL_FRONT_Z - o.z, half - o.x, front_z - o.z],
            counts: true,
        }
    }

    /// A landmark's patch of ground round `c` (`r` metres), region `id`.
    pub fn patch(ground: &Surface, id: u32, c: Vec3, r: f32) -> Part {
        let f = c - ground.origin;
        Part {
            region: id,
            surf: 0,
            rect: [f.x - r, f.z - r, f.x + r, f.z + r],
            counts: false,
        }
    }
}

/// A frame on a wall: X along it, Y up, Z out of it.
#[derive(Clone, Copy)]
pub struct Wall {
    pub o: Vec3,
    pub rot: Quat,
}

impl Wall {
    pub fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.o + self.rot * Vec3::new(x, y, z)
    }
}

/// A bevelled block on a wall: centre (x, y), half size, `depth` out from `z0`.
#[allow(clippy::too_many_arguments)]
pub fn blk(
    b: &mut Builder,
    w: &Wall,
    x: f32,
    y: f32,
    hx: f32,
    hy: f32,
    depth: f32,
    z0: f32,
    ch: f32,
    m: Paint3,
) {
    b.bevel(
        w.p(x, y, z0 + depth * 0.5),
        Vec3::new(hx, hy, depth * 0.5),
        w.rot,
        ch,
        m,
    );
}

/// A horizontal moulding: stacked slabs, each standing out further.
pub fn moulding(
    b: &mut Builder,
    w: &Wall,
    x0: f32,
    x1: f32,
    y: f32,
    prof: &[(f32, f32)],
    m: Paint3,
) {
    let mut yy = y;
    for (depth, h) in prof {
        blk(
            b,
            w,
            (x0 + x1) * 0.5,
            yy + h * 0.5,
            (x1 - x0) * 0.5 + depth * 0.5,
            h * 0.5,
            *depth,
            0.0,
            (h * 0.35).min(0.04),
            m,
        );
        yy += h;
    }
}

pub fn dentils(b: &mut Builder, w: &Wall, x0: f32, x1: f32, y: f32, m: Paint3) {
    let n = ((x1 - x0) / 0.36) as i32;
    for i in 0..n {
        let x = x0 + (i as f32 + 0.5) * (x1 - x0) / n as f32;
        blk(b, w, x, y, 0.08, 0.07, 0.16, 0.0, 0.0, m);
    }
}

#[derive(Clone, Copy)]
pub struct WinStyle {
    pub shutters: bool,
    pub louvres: bool,
    pub pediment: bool,
    pub flowers: bool,
}

/// A window: glass, architrave, casement bar and muntins, a sill on two
/// corbels; optional louvred (or panelled) shutters, a cornice cap and a
/// flower box.
#[allow(clippy::too_many_arguments)]
pub fn window(
    b: &mut Builder,
    w: &Wall,
    x: f32,
    y: f32,
    ww: f32,
    wh: f32,
    pal: &Pal,
    shutter: Vec3,
    lm: u32,
    surf: i32,
    st: WinStyle,
    flowers: &mut Vec<(Vec3, u32, f32)>,
) {
    let trim = p3(pal.trim, K_STONE, lm, surf);
    let glass = p3(pal.glass, K_GLASS, 0, surf);
    let dark = p3(pal.glass * 0.35, K_WOOD, 0, surf);
    blk(b, w, x, y, ww * 0.5, wh * 0.5, 0.03, 0.0, 0.0, glass);
    let fw = 0.11;
    blk(
        b,
        w,
        x - ww * 0.5 - fw * 0.5,
        y,
        fw * 0.5,
        wh * 0.5 + fw,
        0.16,
        0.0,
        0.025,
        trim,
    );
    blk(
        b,
        w,
        x + ww * 0.5 + fw * 0.5,
        y,
        fw * 0.5,
        wh * 0.5 + fw,
        0.16,
        0.0,
        0.025,
        trim,
    );
    blk(
        b,
        w,
        x,
        y + wh * 0.5 + fw * 0.5,
        ww * 0.5 + fw,
        fw * 0.5,
        0.16,
        0.0,
        0.025,
        trim,
    );
    blk(b, w, x, y, 0.025, wh * 0.5, 0.07, 0.0, 0.0, dark);
    blk(b, w, x, y + wh * 0.2, ww * 0.5, 0.018, 0.06, 0.0, 0.0, dark);
    sill(b, w, x, y, ww, wh, trim);
    if st.pediment {
        blk(
            b,
            w,
            x,
            y + wh * 0.5 + fw + 0.05,
            0.12,
            0.13,
            0.22,
            0.0,
            0.03,
            trim,
        );
        moulding(
            b,
            w,
            x - ww * 0.5 - 0.22,
            x + ww * 0.5 + 0.22,
            y + wh * 0.5 + fw * 2.0,
            &[(0.18, 0.06), (0.3, 0.08)],
            trim,
        );
    }
    if st.shutters {
        let sh = p3(shutter, K_WOOD, lm, surf);
        let sw = ww * 0.52;
        for s in [-1.0f32, 1.0] {
            let cx = x + s * (ww * 0.5 + fw + sw * 0.5 + 0.02);
            if st.louvres {
                // Stiles, rails, a dark back and the slats (plain boxes: budget).
                blk(
                    b,
                    w,
                    cx - sw * 0.5 + 0.03,
                    y,
                    0.03,
                    wh * 0.5,
                    0.06,
                    0.0,
                    0.0,
                    sh,
                );
                blk(
                    b,
                    w,
                    cx + sw * 0.5 - 0.03,
                    y,
                    0.03,
                    wh * 0.5,
                    0.06,
                    0.0,
                    0.0,
                    sh,
                );
                blk(
                    b,
                    w,
                    cx,
                    y + wh * 0.5 - 0.03,
                    sw * 0.5,
                    0.03,
                    0.06,
                    0.0,
                    0.0,
                    sh,
                );
                blk(
                    b,
                    w,
                    cx,
                    y - wh * 0.5 + 0.03,
                    sw * 0.5,
                    0.03,
                    0.06,
                    0.0,
                    0.0,
                    sh,
                );
                blk(
                    b,
                    w,
                    cx,
                    y,
                    sw * 0.5 - 0.04,
                    wh * 0.5 - 0.04,
                    0.02,
                    0.0,
                    0.0,
                    sh.tint(0.55),
                );
                let n = (wh / 0.16) as i32;
                let tilt = Quat::from_axis_angle(w.rot * Vec3::X, -0.6);
                for k in 1..n {
                    let yy = y - wh * 0.5 + k as f32 * wh / n as f32;
                    b.cuboid(
                        w.p(cx, yy, 0.04),
                        Vec3::new(sw * 0.5 - 0.05, 0.012, 0.035),
                        tilt * w.rot,
                        sh,
                    );
                }
            } else {
                blk(b, w, cx, y, sw * 0.5, wh * 0.5, 0.05, 0.0, 0.0, sh);
                for k in [-0.25f32, 0.25] {
                    blk(
                        b,
                        w,
                        cx,
                        y + wh * k,
                        sw * 0.5 - 0.06,
                        wh * 0.18,
                        0.025,
                        0.05,
                        0.0,
                        sh.tint(1.06),
                    );
                }
            }
        }
    }
    if st.flowers {
        let by = y - wh * 0.5 - 0.36;
        blk(
            b,
            w,
            x,
            by,
            ww * 0.5 + 0.12,
            0.17,
            0.32,
            0.06,
            0.03,
            p3(pal.door, K_WOOD, lm, surf),
        );
        for i in 0..3 {
            let fx = x + (i as f32 - 1.0) * (ww / 3.0) * 1.05;
            flowers.push((w.p(fx, by + 0.18, 0.22), lm, 0.8));
        }
        b.blob(
            w.p(x - ww * 0.3, by - 0.12, 0.3),
            Vec3::new(0.18, 0.22, 0.1),
            4,
            7,
            0.3,
            2.5,
            p3(pal.leaf * 0.9, K_LEAF, lm, -1),
        );
    }
}

/// A window sill on two corbels.
pub fn sill(b: &mut Builder, w: &Wall, x: f32, y: f32, ww: f32, wh: f32, trim: Paint3) {
    blk(
        b,
        w,
        x,
        y - wh * 0.5 - 0.06,
        ww * 0.5 + 0.2,
        0.06,
        0.26,
        0.0,
        0.025,
        trim,
    );
    for s in [-1.0f32, 1.0] {
        blk(
            b,
            w,
            x + s * (ww * 0.5 + 0.05),
            y - wh * 0.5 - 0.2,
            0.06,
            0.08,
            0.18,
            0.0,
            0.0,
            trim,
        );
    }
}

/// A panelled double door with an architrave and transom (grand: keystone
/// and cornice).
#[allow(clippy::too_many_arguments)]
pub fn door(
    b: &mut Builder,
    w: &Wall,
    x: f32,
    dw: f32,
    dh: f32,
    pal: &Pal,
    lm: u32,
    surf: i32,
    grand: bool,
) {
    let trim = p3(pal.trim, K_STONE, lm, surf);
    let wood = p3(pal.door, K_WOOD, lm, surf);
    blk(
        b,
        w,
        x,
        dh * 0.5,
        dw * 0.5,
        dh * 0.5,
        0.04,
        0.0,
        0.0,
        p3(pal.door * 0.4, K_WOOD, lm, surf),
    );
    for s in [-1.0f32, 1.0] {
        let lx = x + s * dw * 0.25;
        blk(
            b,
            w,
            lx,
            dh * 0.4,
            dw * 0.24,
            dh * 0.4,
            0.07,
            0.0,
            0.0,
            wood,
        );
        for (py, ph) in [(dh * 0.2, dh * 0.13), (dh * 0.55, dh * 0.18)] {
            blk(
                b,
                w,
                lx,
                py,
                dw * 0.17,
                ph,
                0.04,
                0.07,
                0.02,
                wood.tint(1.08),
            );
        }
    }
    blk(
        b,
        w,
        x,
        dh * 0.89,
        dw * 0.5,
        dh * 0.09,
        0.03,
        0.0,
        0.0,
        p3(pal.glass, K_GLASS, 0, surf),
    );
    let fw = if grand { 0.22 } else { 0.13 };
    blk(
        b,
        w,
        x - dw * 0.5 - fw * 0.5,
        dh * 0.5,
        fw * 0.5,
        dh * 0.5 + fw * 0.5,
        0.2,
        0.0,
        0.03,
        trim,
    );
    blk(
        b,
        w,
        x + dw * 0.5 + fw * 0.5,
        dh * 0.5,
        fw * 0.5,
        dh * 0.5 + fw * 0.5,
        0.2,
        0.0,
        0.03,
        trim,
    );
    blk(
        b,
        w,
        x,
        dh + fw * 0.5,
        dw * 0.5 + fw,
        fw * 0.5,
        0.2,
        0.0,
        0.03,
        trim,
    );
    if grand {
        blk(b, w, x, dh + fw + 0.12, 0.16, 0.16, 0.26, 0.0, 0.04, trim);
        moulding(
            b,
            w,
            x - dw * 0.5 - 0.4,
            x + dw * 0.5 + 0.4,
            dh + fw + 0.28,
            &[(0.2, 0.07), (0.3, 0.09), (0.4, 0.07)],
            trim,
        );
    }
}

/// Quoins: alternating long and short stones up a corner.
pub fn quoins(b: &mut Builder, w: &Wall, x: f32, h: f32, side: f32, m: Paint3) {
    let n = (h / 0.42) as i32;
    for k in 0..n {
        let hw = if k % 2 == 0 { 0.32 } else { 0.2 };
        let y = 0.6 + k as f32 * 0.42 + 0.19;
        if y > h - 0.2 {
            break;
        }
        blk(b, w, x - side * hw, y, hw, 0.18, 0.06, 0.0, 0.025, m);
    }
}

/// A curved striped awning with a scalloped valance and iron brackets.
#[allow(clippy::too_many_arguments)]
pub fn awning(
    b: &mut Builder,
    w: &Wall,
    x0: f32,
    x1: f32,
    y: f32,
    depth: f32,
    drop: f32,
    pal: &Pal,
    lm: u32,
    surf: i32,
) {
    let stripes = (((x1 - x0) / 0.36) as i32).max(4);
    let prof = |t: f32| (depth * t, drop * (t * 0.55 + t * t * 0.45));
    let segs = 4;
    for i in 0..stripes {
        let sx0 = x0 + (x1 - x0) * i as f32 / stripes as f32;
        let sx1 = x0 + (x1 - x0) * (i + 1) as f32 / stripes as f32;
        let m = p3(pal.awning[(i % 2) as usize], K_PLASTER, lm, surf);
        for s in 0..segs {
            let (za, ya) = prof(s as f32 / segs as f32);
            let (zb, yb) = prof((s + 1) as f32 / segs as f32);
            let q = [
                w.p(sx0, y - yb, zb + 0.04),
                w.p(sx1, y - yb, zb + 0.04),
                w.p(sx1, y - ya, za + 0.04),
                w.p(sx0, y - ya, za + 0.04),
            ];
            b.poly(&q, m);
            b.poly(&[q[3], q[2], q[1], q[0]], m.tint(0.75));
        }
        // The valance's scallop.
        let (ze, ye) = prof(1.0);
        let top = y - ye;
        let mid = (sx0 + sx1) * 0.5;
        let c = w.p(mid, top, ze + 0.04);
        let mut pts = vec![w.p(sx0, top, ze + 0.04)];
        for k in 0..=4 {
            let a = PI * k as f32 / 4.0;
            pts.push(w.p(
                mid - a.cos() * (sx1 - sx0) * 0.5,
                top - 0.12 - a.sin() * 0.12,
                ze + 0.04,
            ));
        }
        pts.push(w.p(sx1, top, ze + 0.04));
        for k in 0..pts.len() - 1 {
            b.poly(&[c, pts[k + 1], pts[k]], m);
            b.poly(&[c, pts[k], pts[k + 1]], m.tint(0.75));
        }
    }
    let iron = p3(pal.metal, K_METAL, lm, surf);
    blk(
        b,
        w,
        (x0 + x1) * 0.5,
        y + 0.04,
        (x1 - x0) * 0.5 + 0.05,
        0.05,
        0.08,
        0.0,
        0.0,
        iron,
    );
    let (ze, ye) = prof(1.0);
    for xx in [x0 + 0.1, x1 - 0.1] {
        let a = w.p(xx, y - 0.45, 0.02);
        let c = w.p(xx, y - ye, ze);
        b.cylinder_axis(
            a,
            (c - a).normalize(),
            0.02,
            0.02,
            a.distance(c),
            5,
            iron,
            false,
        );
    }
}

/// A tiled gable roof: the base prism, stepped tile courses on both
/// slopes, a ridge cap, fascias and barge boards. Ridge along local X.
#[allow(clippy::too_many_arguments)]
pub fn tiled_roof(
    b: &mut Builder,
    c: Vec3,
    hx: f32,
    hz: f32,
    rise: f32,
    rot: Quat,
    tile: Paint3,
    gable: Paint3,
    course: f32,
    trim: Paint3,
    surfs: [i32; 2],
) {
    let (ta, tb) = (tile.on(surfs[0]), tile.on(surfs[1]));
    b.ink = true;
    b.gable_roof(c, hx, hz, rise, rot, ta.tint(0.7), tb.tint(0.7), gable);
    b.ink = false;
    let along = rot * Vec3::X;
    for s in [1.0f32, -1.0] {
        let tile = if s > 0.0 { ta } else { tb };
        let eave = c + rot * Vec3::new(0.0, 0.0, s * hz);
        let ridge = c + rot * Vec3::new(0.0, rise, 0.0);
        b.tile_courses(eave, along, ridge - eave, hx * 2.0 + 0.1, course, tile);
        b.bevel(
            eave + rot * Vec3::new(0.0, -0.08, s * 0.02),
            Vec3::new(hx + 0.05, 0.09, 0.04),
            rot,
            0.0,
            trim,
        );
    }
    b.bevel(
        c + rot * Vec3::new(0.0, rise + 0.08, 0.0),
        Vec3::new(hx + 0.08, 0.1, 0.16),
        rot,
        0.05,
        tile.tint(0.85),
    );
    for sx in [1.0f32, -1.0] {
        for sz in [1.0f32, -1.0] {
            let a = c + rot * Vec3::new(sx * (hx + 0.04), 0.0, sz * hz);
            let t = c + rot * Vec3::new(sx * (hx + 0.04), rise, 0.0);
            let fwd = (t - a).normalize();
            let right = rot * Vec3::X;
            let up = fwd.cross(right).normalize();
            b.cuboid(
                (a + t) * 0.5,
                Vec3::new(0.05, 0.1, a.distance(t) * 0.5 + 0.1),
                Quat::from_mat3(&Mat3::from_cols(right, up, fwd)),
                trim,
            );
        }
    }
}

pub fn chimney(b: &mut Builder, c: Vec3, h: f32, pal: &Pal, lm: u32) {
    let m = p3(pal.stone * 0.95, K_STONE, lm, -1);
    b.bevel(
        c + Vec3::Y * h * 0.5,
        Vec3::new(0.32, h * 0.5, 0.32),
        Quat::IDENTITY,
        0.03,
        m,
    );
    b.bevel(
        c + Vec3::Y * (h + 0.06),
        Vec3::new(0.4, 0.07, 0.4),
        Quat::IDENTITY,
        0.025,
        m.tint(1.08),
    );
    for dx in [-0.12f32, 0.12] {
        b.cylinder(
            c + Vec3::new(dx, h + 0.12, 0.0),
            0.08,
            0.25,
            6,
            p3(pal.roof * 0.8, K_ROOF, lm, -1),
        );
    }
}

/// A two-storey shop facing the plaza (a paint surface on its front).
#[allow(clippy::too_many_arguments)]
pub fn shop(
    b: &mut Builder,
    surfaces: &mut Vec<Surface>,
    name: &'static str,
    c: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    h: f32,
    wall: Vec3,
    pal: &Pal,
    lm: u32,
    flowers: &mut Vec<(Vec3, u32, f32)>,
    umbrellas: Option<&mut Vec<Vec3>>,
) {
    let rot = Quat::from_rotation_y(yaw);
    let n = rot * Vec3::Z;
    surfaces.push(Surface::new(
        name,
        c + rot * Vec3::new(-w * 0.5, h, d * 0.5),
        rot * Vec3::X,
        -Vec3::Y,
        n,
        w,
        h,
        36.0,
        true,
    ));
    let surf = surfaces.len() as i32 - 1;
    let wallp = p3(wall, K_PLASTER, lm, -1);
    b.ink = true;
    b.cuboid_faces(
        c + Vec3::Y * h * 0.5,
        Vec3::new(w * 0.5, h * 0.5, d * 0.5),
        rot,
        [wallp, wallp, wallp, wallp, wallp.on(surf), wallp],
    );
    b.ink = false;
    let fw = Wall {
        o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
        rot,
    };
    let trim = p3(pal.trim, K_STONE, lm, surf);
    let stone = p3(pal.stone, K_STONE, lm, surf);
    blk(b, &fw, 0.0, 0.3, w * 0.5 + 0.06, 0.3, 0.1, 0.0, 0.03, stone);
    moulding(
        b,
        &fw,
        -w * 0.5,
        w * 0.5,
        3.6,
        &[(0.1, 0.08), (0.16, 0.1)],
        trim,
    );
    moulding(
        b,
        &fw,
        -w * 0.5,
        w * 0.5,
        h - 0.45,
        &[(0.12, 0.1), (0.22, 0.12), (0.34, 0.14), (0.42, 0.1)],
        trim,
    );
    dentils(b, &fw, -w * 0.5 + 0.2, w * 0.5 - 0.2, h - 0.52, trim);
    quoins(b, &fw, -w * 0.5, h - 0.5, -1.0, stone);
    quoins(b, &fw, w * 0.5, h - 0.5, 1.0, stone);
    // Shopfront: stall riser, big window with mullions, pilasters, fascia sign, door.
    let sf = p3(pal.shutter[(lm as usize) % 3], K_WOOD, lm, surf);
    blk(b, &fw, -w * 0.18, 0.5, w * 0.22, 0.32, 0.14, 0.0, 0.02, sf);
    blk(
        b,
        &fw,
        -w * 0.18,
        1.72,
        w * 0.22,
        0.88,
        0.03,
        0.0,
        0.0,
        p3(pal.glass, K_GLASS, 0, surf),
    );
    for k in [-1.0f32, 0.0, 1.0] {
        blk(
            b,
            &fw,
            -w * 0.18 + k * w * 0.22,
            1.72,
            0.04,
            0.88,
            0.1,
            0.0,
            0.0,
            sf,
        );
    }
    blk(
        b,
        &fw,
        -w * 0.18,
        2.62,
        w * 0.22 + 0.05,
        0.05,
        0.1,
        0.0,
        0.0,
        sf,
    );
    for x in [-w * 0.44, w * 0.08, w * 0.44] {
        blk(b, &fw, x, 1.6, 0.13, 1.6, 0.2, 0.0, 0.03, sf.tint(0.92));
    }
    blk(b, &fw, 0.0, 3.25, w * 0.47, 0.28, 0.16, 0.0, 0.03, sf);
    blk(
        b,
        &fw,
        0.0,
        3.25,
        w * 0.4,
        0.18,
        0.04,
        0.16,
        0.02,
        p3(pal.trim, K_WOOD, lm, surf),
    );
    door(b, &fw, w * 0.27, 1.1, 2.45, pal, lm, surf, false);
    for i in 0..3 {
        let x = (i as f32 - 1.0) * w * 0.3;
        let st = WinStyle {
            shutters: true,
            louvres: true,
            pediment: false,
            flowers: true,
        };
        window(
            b,
            &fw,
            x,
            5.1,
            0.95,
            1.5,
            pal,
            pal.shutter[(i + lm as usize) % 3],
            lm,
            surf,
            st,
            flowers,
        );
    }
    awning(b, &fw, -w * 0.43, w * 0.07, 3.0, 1.35, 0.55, pal, lm, surf);
    tiled_roof(
        b,
        c + Vec3::Y * h,
        w * 0.5 + 0.35,
        d * 0.5 + 0.5,
        2.6,
        rot,
        p3(pal.roof, K_ROOF, lm, -1),
        wallp,
        0.4,
        trim,
        [-1, -1],
    );
    chimney(b, c + rot * Vec3::new(w * 0.3, h + 1.2, -0.6), 1.9, pal, lm);
    // A hanging blade sign.
    b.cylinder_axis(
        fw.p(-w * 0.47, 4.1, 0.0),
        fw.rot * Vec3::Z,
        0.025,
        0.025,
        0.85,
        5,
        p3(pal.metal, K_METAL, lm, surf),
        true,
    );
    blk(
        b,
        &fw,
        -w * 0.47,
        3.75,
        0.03,
        0.26,
        0.6,
        0.2,
        0.0,
        p3(pal.awning[0], K_WOOD, lm, surf),
    );
    if let Some(u) = umbrellas {
        for (x, z) in [(-1.8, 2.6), (1.6, 3.0)] {
            u.push(c + rot * Vec3::new(x, 0.0, d * 0.5 + z));
        }
    }
}

/// The low-detail house (quality tiers Medium and Low): the shell, flat
/// window panes with their shutters as flat panels, and a plain roof;
/// no mouldings, doors, slats, tile courses or chimney. Same silhouette
/// and colours as `house`, about a fifth of the triangles.
#[allow(clippy::too_many_arguments)]
pub fn house_lod(
    b: &mut Builder,
    c: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    h: f32,
    wall: Vec3,
    pal: &Pal,
    k: usize,
) {
    let rot = Quat::from_rotation_y(yaw);
    let m = p3(wall, K_PLASTER, LM_TOWN, -1);
    b.ink = true;
    b.cuboid(
        c + Vec3::Y * h * 0.5,
        Vec3::new(w * 0.5, h * 0.5, d * 0.5),
        rot,
        m,
    );
    b.gable_roof(
        c + Vec3::Y * h,
        w * 0.5 + 0.3,
        d * 0.5 + 0.4,
        2.2,
        rot,
        p3(pal.roof, K_ROOF, LM_TOWN, -1),
        p3(pal.roof, K_ROOF, LM_TOWN, -1),
        m,
    );
    b.ink = false;
    let fw = Wall {
        o: c + rot * Vec3::new(0.0, 0.0, d * 0.5 + 0.02),
        rot,
    };
    let floors = (h / 3.0).floor() as i32;
    let cols = (w / 2.2).floor().max(1.0) as i32;
    for f in 0..floors {
        for i in 0..cols {
            let x = (i as f32 - (cols - 1) as f32 * 0.5) * 2.2;
            let y = 1.7 + f as f32 * 3.0;
            let pane = |x0: f32, y0: f32, hw: f32, hh: f32| {
                [
                    fw.p(x0 - hw, y0 - hh, 0.0),
                    fw.p(x0 + hw, y0 - hh, 0.0),
                    fw.p(x0 + hw, y0 + hh, 0.0),
                    fw.p(x0 - hw, y0 + hh, 0.0),
                ]
            };
            if f == 0 && i == cols / 2 {
                b.poly(&pane(x, 1.15, 0.5, 1.15), p3(pal.door, K_WOOD, LM_TOWN, -1));
                continue;
            }
            b.poly(&pane(x, y, 0.55, 0.8), p3(pal.trim, K_STONE, LM_TOWN, -1));
            let glass = p3(pal.glass, K_GLASS, 0, -1);
            b.poly(
                &[
                    fw.p(x - 0.45, y - 0.7, 0.01),
                    fw.p(x + 0.45, y - 0.7, 0.01),
                    fw.p(x + 0.45, y + 0.7, 0.01),
                    fw.p(x - 0.45, y + 0.7, 0.01),
                ],
                glass,
            );
            if f > 0 {
                let sh = p3(
                    pal.shutter[(f as usize + i as usize + k) % 3],
                    K_WOOD,
                    LM_TOWN,
                    -1,
                );
                for s in [-1.0f32, 1.0] {
                    b.poly(&pane(x + s * 0.82, y, 0.24, 0.7), sh);
                }
            }
        }
    }
}

/// A house closing the square: plainer (no paint surface; it takes its
/// colour from the whole town's meter).
#[allow(clippy::too_many_arguments)]
pub fn house(
    b: &mut Builder,
    c: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    h: f32,
    wall: Vec3,
    pal: &Pal,
    k: usize,
) {
    let rot = Quat::from_rotation_y(yaw);
    let m = p3(wall, K_PLASTER, LM_TOWN, -1);
    b.ink = true;
    b.cuboid(
        c + Vec3::Y * h * 0.5,
        Vec3::new(w * 0.5, h * 0.5, d * 0.5),
        rot,
        m,
    );
    b.ink = false;
    let fw = Wall {
        o: c + rot * Vec3::new(0.0, 0.0, d * 0.5),
        rot,
    };
    let trim = p3(pal.trim, K_STONE, LM_TOWN, -1);
    blk(
        b,
        &fw,
        0.0,
        0.3,
        w * 0.5 + 0.05,
        0.3,
        0.08,
        0.0,
        0.0,
        p3(pal.stone, K_STONE, LM_TOWN, -1),
    );
    moulding(
        b,
        &fw,
        -w * 0.5,
        w * 0.5,
        h - 0.35,
        &[(0.1, 0.1), (0.2, 0.12)],
        trim,
    );
    let floors = (h / 3.0).floor() as i32;
    let cols = (w / 2.2).floor().max(1.0) as i32;
    let mut none = Vec::new();
    for f in 0..floors {
        for i in 0..cols {
            let x = (i as f32 - (cols - 1) as f32 * 0.5) * 2.2;
            if f == 0 && i == cols / 2 {
                door(b, &fw, x, 1.0, 2.3, pal, LM_TOWN, -1, false);
                continue;
            }
            // Panelled shutters only (louvres are for the buildings up close).
            let st = WinStyle {
                shutters: f > 0,
                louvres: false,
                pediment: f == 1,
                flowers: false,
            };
            window(
                b,
                &fw,
                x,
                1.7 + f as f32 * 3.0,
                0.9,
                1.4,
                pal,
                pal.shutter[(f as usize + i as usize + k) % 3],
                LM_TOWN,
                -1,
                st,
                &mut none,
            );
        }
    }
    tiled_roof(
        b,
        c + Vec3::Y * h,
        w * 0.5 + 0.3,
        d * 0.5 + 0.4,
        2.2,
        rot,
        p3(pal.roof, K_ROOF, LM_TOWN, -1),
        m,
        0.55,
        trim,
        [-1, -1],
    );
    chimney(
        b,
        c + rot * Vec3::new(-w * 0.25, h + 1.0, -0.4),
        1.6,
        pal,
        LM_TOWN,
    );
}

/// A branching tree in a stone planter: lathed trunk, three boughs,
/// displaced foliage clumps.
pub fn tree(b: &mut Builder, c: Vec3, s: f32, pal: &Pal, seed: f32, lm: u32) {
    let bark = p3(pal.trunk, K_WOOD, lm, -1);
    let stone = p3(pal.stone, K_STONE, lm, -1);
    b.lathe(
        c,
        &[
            (0.0, 0.0),
            (1.0, 0.0),
            (1.02, 0.08),
            (1.0, 0.4),
            (0.92, 0.46),
            (0.82, 0.46),
            (0.0, 0.44),
        ],
        16,
        stone,
    );
    b.ink = true;
    b.lathe(
        c,
        &[
            (0.3 * s, 0.4),
            (0.2 * s, 0.9),
            (0.16 * s, 2.0 * s),
            (0.13 * s, 2.8 * s),
            (0.0, 2.9 * s),
        ],
        8,
        bark,
    );
    let leaf = p3(pal.leaf, K_LEAF, lm, -1);
    let top = c + Vec3::Y * 2.6 * s;
    let mut clumps = vec![(top + Vec3::Y * 1.3 * s, 1.35 * s)];
    for k in 0..3 {
        let a = seed + k as f32 * 2.1;
        let dir = Vec3::new(a.cos(), 0.75, a.sin()).normalize();
        b.cylinder_axis(
            top - Vec3::Y * 0.3 * s,
            dir,
            0.1 * s,
            0.05 * s,
            1.5 * s,
            5,
            bark,
            false,
        );
        clumps.push((top + dir * 1.3 * s + Vec3::Y * 0.2 * s, 1.0 * s));
    }
    for k in 0..3 {
        let a = seed * 1.7 + k as f32 * 2.1;
        clumps.push((
            top + Vec3::new(a.cos() * 0.9, 0.7 + 0.25 * (k % 2) as f32, a.sin() * 0.9) * s,
            0.85 * s,
        ));
    }
    for (i, (p, r)) in clumps.iter().enumerate() {
        let tint = 0.85 + 0.25 * ((i * 37 % 7) as f32 / 7.0);
        b.blob(
            *p,
            Vec3::new(*r, *r * 0.85, *r),
            7,
            11,
            0.28,
            1.8,
            leaf.tint(tint),
        );
    }
    b.ink = false;
}

pub fn lamp(b: &mut Builder, c: Vec3, pal: &Pal, lm: u32) {
    let m = p3(pal.metal, K_METAL, lm, -1);
    b.ink = true;
    b.lathe(
        c,
        &[
            (0.0, 0.0),
            (0.24, 0.0),
            (0.24, 0.12),
            (0.17, 0.2),
            (0.15, 0.45),
            (0.07, 0.62),
            (0.06, 2.9),
            (0.09, 2.95),
            (0.09, 3.05),
            (0.05, 3.55),
            (0.12, 3.62),
            (0.0, 3.66),
        ],
        10,
        m,
    );
    b.ink = false;
    let lc = c + Vec3::Y * 3.95;
    b.cuboid(
        lc - Vec3::Y * 0.3,
        Vec3::new(0.2, 0.03, 0.2),
        Quat::IDENTITY,
        m,
    );
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        b.cuboid(
            lc + Vec3::new(sx * 0.17, 0.0, sz * 0.17),
            Vec3::new(0.02, 0.3, 0.02),
            Quat::IDENTITY,
            m,
        );
    }
    b.cuboid(
        lc,
        Vec3::new(0.16, 0.28, 0.16),
        Quat::IDENTITY,
        p3(pal.trim, K_GLASS, lm, -1),
    );
    b.lathe(
        lc + Vec3::Y * 0.28,
        &[
            (0.0, 0.0),
            (0.27, 0.0),
            (0.27, 0.03),
            (0.08, 0.22),
            (0.05, 0.3),
            (0.0, 0.4),
        ],
        8,
        m,
    );
}

pub fn bench(b: &mut Builder, c: Vec3, yaw: f32, pal: &Pal, lm: u32) {
    let rot = Quat::from_rotation_y(yaw);
    let wood = p3(pal.door, K_WOOD, lm, -1);
    let iron = p3(pal.metal, K_METAL, lm, -1);
    for k in 0..3 {
        b.cuboid(
            c + rot * Vec3::new(0.0, 0.45, -0.18 + k as f32 * 0.18),
            Vec3::new(0.9, 0.025, 0.07),
            rot,
            wood,
        );
    }
    for k in 0..2 {
        b.cuboid(
            c + rot * Vec3::new(0.0, 0.62 + k as f32 * 0.16, -0.3),
            Vec3::new(0.9, 0.05, 0.02),
            rot,
            wood,
        );
    }
    for sx in [-0.75f32, 0.75] {
        b.cuboid(
            c + rot * Vec3::new(sx, 0.22, 0.0),
            Vec3::new(0.03, 0.22, 0.25),
            rot,
            iron,
        );
    }
}

/// Every level's ground: 28 x 22 m round the players (surface 0). Only the
/// part in front of them counts for the meter (`Town::plaza_part`).
pub fn ground_surface() -> Surface {
    Surface::new(
        "ground",
        Vec3::new(-14.0, 0.0, -12.0),
        Vec3::X,
        Vec3::Z,
        Vec3::Y,
        28.0,
        22.0,
        20.0,
        false,
    )
}

/// The reachable plaza: 13 m either side, up to 1 m in front of the
/// players' feet (a soft lob lands about 4 m out; the colour spreads back).
pub const PLAZA_HALF: f32 = 13.0;
pub const PLAZA_FRONT: f32 = PLAYER_Z - 1.0;

/// A level's fountain: a lathed basin, an upper bowl and a finial.
pub fn fountain(b: &mut Builder, c: Vec3, stone: Vec3, trim: Vec3, lm: u32) {
    let fs = p3(stone, K_STONE, lm, -1);
    b.ink = true;
    b.lathe(
        c,
        &[
            (0.0, 0.02),
            (2.2, 0.02),
            (2.3, 0.1),
            (2.5, 0.12),
            (2.55, 0.2),
            (2.48, 0.5),
            (2.62, 0.56),
            (2.68, 0.64),
            (2.62, 0.72),
            (2.4, 0.74),
            (2.32, 0.66),
            (2.3, 0.6),
        ],
        32,
        fs,
    );
    b.lathe(
        c,
        &[
            (0.5, 0.55),
            (0.48, 0.7),
            (0.32, 0.85),
            (0.42, 1.05),
            (0.28, 1.3),
            (0.22, 1.5),
            (0.3, 1.58),
            (0.55, 1.62),
            (1.0, 1.75),
            (1.18, 1.88),
            (1.12, 1.96),
            (0.95, 1.92),
            (0.3, 1.86),
        ],
        24,
        fs,
    );
    b.ink = false;
    b.lathe(
        c + Vec3::Y * 1.9,
        &[
            (0.14, 0.0),
            (0.12, 0.25),
            (0.2, 0.32),
            (0.08, 0.5),
            (0.18, 0.62),
            (0.12, 0.74),
            (0.0, 0.8),
        ],
        12,
        p3(trim, K_STONE, lm, -1),
    );
}

/// Builds the town square (surfaces unpacked: pack them, then `finish` the chunks).
pub fn square() -> Town {
    let pal = palette();
    let pal = &pal;
    let mut surfaces = Vec::new();
    let mut flowers = Vec::new();
    let mut umbrellas = Vec::new();
    let mut landmarks = Vec::new();

    // ---- the plaza
    let mut ground = Builder::default();
    surfaces.push(ground_surface());
    let g_surf = 0;
    ground.poly(
        &[
            Vec3::new(-14.0, 0.0, 10.0),
            Vec3::new(14.0, 0.0, 10.0),
            Vec3::new(14.0, 0.0, -12.0),
            Vec3::new(-14.0, 0.0, -12.0),
        ],
        p3(pal.ground, K_STONE, 0, g_surf),
    );
    let outer = p3(pal.ground * 0.92, K_STONE, LM_TOWN, -1);
    for (x0, x1, z0, z1) in [
        (-80.0, 80.0, 10.0, 40.0),
        (-80.0, 80.0, -90.0, -12.0),
        (-80.0, -14.0, -12.0, 10.0),
        (14.0, 80.0, -12.0, 10.0),
    ] {
        ground.poly(
            &[
                Vec3::new(x0, -0.005, z1),
                Vec3::new(x1, -0.005, z1),
                Vec3::new(x1, -0.005, z0),
                Vec3::new(x0, -0.005, z0),
            ],
            outer,
        );
    }

    // ---- the town hall
    let mut hall = Builder::default();
    let s = |surfaces: &mut Vec<Surface>, sf: Surface| {
        surfaces.push(sf);
        surfaces.len() as i32 - 1
    };
    let h_front = s(
        &mut surfaces,
        Surface::new(
            "hall",
            Vec3::new(-6.0, 13.0, HALL_FRONT_Z),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            12.0,
            13.0,
            56.0,
            true,
        )
        .gabled(4.0),
    );
    // (The hall's sides face away from the players: they take paint that
    // spills round a corner, but don't count for the meter.)
    let h_e = s(
        &mut surfaces,
        Surface::new(
            "hall_e",
            Vec3::new(6.0, 9.0, -8.0),
            -Vec3::Z,
            -Vec3::Y,
            Vec3::X,
            8.0,
            9.0,
            20.0,
            false,
        ),
    );
    let h_w = s(
        &mut surfaces,
        Surface::new(
            "hall_w",
            Vec3::new(-6.0, 9.0, -16.0),
            Vec3::Z,
            -Vec3::Y,
            -Vec3::X,
            8.0,
            9.0,
            20.0,
            false,
        ),
    );
    let r_e = s(
        &mut surfaces,
        Surface::new(
            "roof_e",
            Vec3::new(0.0, 13.0, -7.6),
            -Vec3::Z,
            Vec3::new(6.4, -4.0, 0.0),
            Vec3::new(4.0, 6.4, 0.0),
            8.8,
            7.55,
            14.0,
            false,
        ),
    );
    let r_w = s(
        &mut surfaces,
        Surface::new(
            "roof_w",
            Vec3::new(0.0, 13.0, -16.4),
            Vec3::Z,
            Vec3::new(-6.4, -4.0, 0.0),
            Vec3::new(-4.0, 6.4, 0.0),
            8.8,
            7.55,
            14.0,
            false,
        ),
    );
    let tower = s(
        &mut surfaces,
        Surface::new(
            "tower",
            Vec3::new(-1.4, 17.0, -11.6),
            Vec3::X,
            -Vec3::Y,
            Vec3::Z,
            2.8,
            7.0,
            28.0,
            false,
        ),
    );
    let hw = p3(pal.hall, K_PLASTER, LM_HALL, -1);
    hall.ink = true;
    hall.cuboid_faces(
        Vec3::new(0.0, 4.5, -12.0),
        Vec3::new(6.0, 4.5, 4.0),
        Quat::IDENTITY,
        [hw.on(h_e), hw.on(h_w), hw, hw, hw.on(h_front), hw],
    );
    hall.ink = false;
    let trim = p3(pal.trim, K_STONE, LM_HALL, h_front);
    tiled_roof(
        &mut hall,
        Vec3::new(0.0, 9.0, -12.0),
        4.1,
        6.4,
        4.0,
        Quat::from_rotation_y(FRAC_PI_2),
        p3(pal.roof, K_ROOF, LM_HALL, -1),
        hw.on(h_front),
        0.4,
        trim,
        [r_e, r_w],
    );
    // The pediment's raking cornices.
    for sx in [1.0f32, -1.0] {
        let a = Vec3::new(sx * 6.5, 9.15, -7.75);
        let t = Vec3::new(0.0, 13.25, -7.75);
        let dir = (t - a).normalize();
        let up = Vec3::Z.cross(dir).normalize();
        let up = if up.y < 0.0 { -up } else { up };
        let r = Quat::from_mat3(&Mat3::from_cols(dir, up, dir.cross(up)));
        hall.bevel(
            (a + t) * 0.5,
            Vec3::new(a.distance(t) * 0.5 + 0.2, 0.16, 0.34),
            r,
            0.05,
            trim,
        );
    }
    let fw = Wall {
        o: Vec3::new(0.0, 0.0, HALL_FRONT_Z),
        rot: Quat::IDENTITY,
    };
    // Rusticated ground floor, plinth, pilasters with capitals, cornices.
    for k in 0..9 {
        moulding(
            &mut hall,
            &fw,
            -6.0,
            6.0,
            0.7 + k as f32 * 0.42,
            &[(0.05, 0.36)],
            hw.on(h_front).tint(1.02),
        );
    }
    moulding(
        &mut hall,
        &fw,
        -6.1,
        6.1,
        0.0,
        &[(0.18, 0.5), (0.24, 0.12)],
        p3(pal.stone, K_STONE, LM_HALL, h_front),
    );
    for x in [-5.75f32, -1.75, 1.75, 5.75] {
        blk(&mut hall, &fw, x, 6.6, 0.3, 2.3, 0.18, 0.0, 0.04, trim);
        blk(&mut hall, &fw, x, 8.75, 0.4, 0.15, 0.26, 0.0, 0.04, trim);
        blk(&mut hall, &fw, x, 4.55, 0.38, 0.12, 0.24, 0.0, 0.04, trim);
    }
    moulding(
        &mut hall,
        &fw,
        -6.15,
        6.15,
        4.15,
        &[(0.14, 0.12), (0.24, 0.12), (0.3, 0.08)],
        trim,
    );
    dentils(&mut hall, &fw, -6.2, 6.2, 8.88, trim);
    moulding(
        &mut hall,
        &fw,
        -6.4,
        6.4,
        8.95,
        &[(0.18, 0.1), (0.3, 0.12), (0.42, 0.14), (0.52, 0.12)],
        trim,
    );
    quoins(&mut hall, &fw, -6.0, 9.0, -1.0, trim);
    quoins(&mut hall, &fw, 6.0, 9.0, 1.0, trim);
    door(&mut hall, &fw, 0.0, 2.0, 3.3, pal, LM_HALL, h_front, true);
    let steps = p3(pal.stone, K_STONE, LM_HALL, g_surf);
    hall.bevel(
        Vec3::new(0.0, 0.12, -7.1),
        Vec3::new(2.5, 0.12, 0.85),
        Quat::IDENTITY,
        0.04,
        steps,
    );
    hall.bevel(
        Vec3::new(0.0, 0.34, -7.5),
        Vec3::new(2.1, 0.11, 0.45),
        Quat::IDENTITY,
        0.04,
        steps,
    );
    let mut none = Vec::new();
    for x in [-4.0f32, -2.75, 2.75, 4.0] {
        let st = WinStyle {
            shutters: false,
            louvres: false,
            pediment: true,
            flowers: false,
        };
        window(
            &mut hall,
            &fw,
            x,
            2.2,
            0.82,
            1.9,
            pal,
            pal.shutter[0],
            LM_HALL,
            h_front,
            st,
            &mut none,
        );
    }
    for (i, x) in [-4.1f32, -2.4, 0.0, 2.4, 4.1].iter().enumerate() {
        let st = WinStyle {
            shutters: i != 2,
            louvres: true,
            pediment: i == 2,
            flowers: i != 2,
        };
        window(
            &mut hall,
            &fw,
            *x,
            6.6,
            if i == 2 { 1.2 } else { 0.95 },
            2.1,
            pal,
            pal.shutter[i % 3],
            LM_HALL,
            h_front,
            st,
            &mut flowers,
        );
    }
    // The balcony and its balusters.
    hall.bevel(
        Vec3::new(0.0, 5.32, -7.45),
        Vec3::new(1.55, 0.1, 0.62),
        Quat::IDENTITY,
        0.04,
        trim,
    );
    for i in 0..9 {
        let x = -1.4 + i as f32 * 0.35;
        hall.lathe(
            Vec3::new(x, 5.42, -6.95),
            &[
                (0.0, 0.0),
                (0.05, 0.0),
                (0.035, 0.1),
                (0.06, 0.25),
                (0.03, 0.42),
                (0.045, 0.48),
                (0.0, 0.5),
            ],
            6,
            trim,
        );
    }
    hall.bevel(
        Vec3::new(0.0, 5.97, -6.95),
        Vec3::new(1.55, 0.05, 0.08),
        Quat::IDENTITY,
        0.02,
        trim,
    );
    // The oculus in the gable, with its glazing bars.
    hall.cylinder_axis(
        Vec3::new(0.0, 10.9, -7.95),
        Vec3::Z,
        1.05,
        1.0,
        0.16,
        24,
        trim,
        true,
    );
    hall.cylinder_axis(
        Vec3::new(0.0, 10.9, -7.85),
        Vec3::Z,
        0.8,
        0.8,
        0.1,
        24,
        p3(pal.glass, K_GLASS, 0, h_front),
        true,
    );
    for k in 0..4 {
        hall.cuboid(
            Vec3::new(0.0, 10.9, -7.72),
            Vec3::new(0.8, 0.025, 0.03),
            Quat::from_rotation_z(k as f32 * PI / 4.0),
            trim,
        );
    }
    // The clock tower.
    let tw = p3(pal.trim, K_PLASTER, LM_HALL, -1);
    hall.ink = true;
    hall.cuboid_faces(
        Vec3::new(0.0, 13.5, -13.0),
        Vec3::new(1.4, 3.5, 1.4),
        Quat::IDENTITY,
        [tw, tw, tw, tw, tw.on(tower), tw],
    );
    hall.pyramid(
        Vec3::new(0.0, 17.15, -13.0),
        1.6,
        1.6,
        2.6,
        p3(pal.roof, K_ROOF, LM_HALL, -1),
    );
    hall.ink = false;
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        hall.bevel(
            Vec3::new(sx * 1.38, 13.5, -13.0 + sz * 1.38),
            Vec3::new(0.14, 3.5, 0.14),
            Quat::IDENTITY,
            0.03,
            p3(pal.hall, K_STONE, LM_HALL, tower),
        );
    }
    hall.bevel(
        Vec3::new(0.0, 17.0, -13.0),
        Vec3::new(1.65, 0.16, 1.65),
        Quat::IDENTITY,
        0.05,
        p3(pal.hall, K_STONE, LM_HALL, tower),
    );
    hall.cylinder_axis(
        Vec3::new(0.0, 15.3, -11.62),
        Vec3::Z,
        0.98,
        0.95,
        0.12,
        24,
        p3(pal.hall, K_STONE, LM_HALL, tower),
        true,
    );
    hall.cylinder_axis(
        Vec3::new(0.0, 15.3, -11.55),
        Vec3::Z,
        0.82,
        0.82,
        0.08,
        24,
        p3(Vec3::splat(0.95), K_PLASTER, LM_HALL, tower),
        true,
    );
    let ink = p3(Vec3::splat(0.05), K_METAL, 0, tower);
    for k in 0..12 {
        let a = k as f32 * PI / 6.0;
        hall.cuboid(
            Vec3::new(a.cos() * 0.7, 15.3 + a.sin() * 0.7, -11.45),
            Vec3::new(0.03, 0.08, 0.01),
            Quat::from_rotation_z(a + FRAC_PI_2),
            ink,
        );
    }
    hall.cuboid(
        Vec3::new(0.0, 15.55, -11.43),
        Vec3::new(0.04, 0.3, 0.02),
        Quat::IDENTITY,
        ink,
    );
    hall.cuboid(
        Vec3::new(0.2, 15.3, -11.43),
        Vec3::new(0.22, 0.035, 0.02),
        Quat::IDENTITY,
        ink,
    );
    hall.cylinder(
        Vec3::new(0.0, 19.6, -13.0),
        0.03,
        1.2,
        5,
        p3(pal.metal, K_METAL, 0, -1),
    );
    landmarks.push(Landmark {
        id: LM_HALL,
        regions: vec![h_front as u32],
        threshold: 0.42,
        msg: "The town hall is blooming!",
    });

    // ---- the shops
    let mut shops = Builder::default();
    shop(
        &mut shops,
        &mut surfaces,
        "bakery",
        Vec3::new(-12.6, 0.0, -2.0),
        0.93,
        8.0,
        6.0,
        7.0,
        pal.bakery,
        pal,
        LM_BAKERY,
        &mut flowers,
        None,
    );
    let bakery = surfaces.len() as u32 - 1;
    shop(
        &mut shops,
        &mut surfaces,
        "cafe",
        Vec3::new(12.6, 0.0, -2.0),
        -0.93,
        8.0,
        6.0,
        7.0,
        pal.cafe,
        pal,
        LM_CAFE,
        &mut flowers,
        Some(&mut umbrellas),
    );
    let cafe = surfaces.len() as u32 - 1;
    landmarks.push(Landmark {
        id: LM_BAKERY,
        regions: vec![bakery],
        threshold: 0.55,
        msg: "The bakery is open!",
    });
    landmarks.push(Landmark {
        id: LM_CAFE,
        regions: vec![cafe],
        threshold: 0.55,
        msg: "The cafe is open!",
    });

    // ---- the houses around the square
    let mut houses = Builder::default();
    let spots = [
        (Vec3::new(-11.5, 0.0, -14.5), 0.25, 7.0, 7.0, 9.5),
        (Vec3::new(11.5, 0.0, -14.5), -0.25, 7.0, 7.0, 8.5),
        (Vec3::new(-19.0, 0.0, -8.0), 0.75, 6.0, 6.0, 7.5),
        (Vec3::new(19.0, 0.0, -8.0), -0.75, 6.0, 6.0, 9.0),
        (Vec3::new(-5.5, 0.0, -24.0), 0.0, 7.0, 6.0, 13.0),
        (Vec3::new(6.5, 0.0, -25.0), 0.0, 8.0, 6.0, 11.0),
        (Vec3::new(-17.5, 0.0, -20.0), 0.4, 7.0, 6.0, 10.0),
        (Vec3::new(18.0, 0.0, -20.0), -0.4, 7.0, 6.0, 12.0),
    ];
    // (And their low-detail version, for the cheaper quality tiers.)
    let mut houses_lod = Builder::default();
    for (k, (c, yaw, w, d, h)) in spots.iter().enumerate() {
        house(&mut houses, *c, *yaw, *w, *d, *h, pal.houses[k % 5], pal, k);
        house_lod(
            &mut houses_lod,
            *c,
            *yaw,
            *w,
            *d,
            *h,
            pal.houses[k % 5],
            pal,
            k,
        );
    }
    for (x, z, r) in [
        (-40.0, -70.0, 22.0),
        (0.0, -85.0, 30.0),
        (45.0, -72.0, 25.0),
    ] {
        houses.blob(
            Vec3::new(x, -r * 0.55, z),
            Vec3::new(r * 1.6, r, r),
            8,
            16,
            0.08,
            2.0,
            p3(pal.leaf * 0.8, K_LEAF, LM_TOWN, -1),
        );
        houses_lod.blob(
            Vec3::new(x, -r * 0.55, z),
            Vec3::new(r * 1.6, r, r),
            6,
            12,
            0.08,
            2.0,
            p3(pal.leaf * 0.8, K_LEAF, LM_TOWN, -1),
        );
    }

    // ---- the plaza's props
    let mut plaza = Builder::default();
    fountain(&mut plaza, FOUNTAIN, pal.stone, pal.trim, LM_FOUNTAIN);
    for i in 0..10 {
        let a = i as f32 / 10.0 * PI * 2.0 + 0.3;
        flowers.push((
            FOUNTAIN + Vec3::new(a.cos() * 3.05, 0.05, a.sin() * 3.05),
            LM_FOUNTAIN,
            1.0,
        ));
    }
    landmarks.push(Landmark {
        id: LM_FOUNTAIN,
        regions: vec![REGION_FOUNTAIN],
        threshold: 0.4,
        msg: "The fountain is flowing!",
    });
    for (k, (x, z, sc)) in [
        (-7.6f32, -6.8f32, 1.0f32),
        (7.6, -6.8, 1.05),
        (-10.5, 4.5, 0.9),
        (8.8, 3.2, 0.95),
    ]
    .iter()
    .enumerate()
    {
        tree(
            &mut plaza,
            Vec3::new(*x, 0.0, *z),
            *sc,
            pal,
            k as f32 * 1.9 + 0.4,
            LM_TREES,
        );
    }
    // (Landmarks with no region wake with the meter: their threshold is a
    // share of the way to the round's goal.)
    landmarks.push(Landmark {
        id: LM_BUNTING,
        regions: vec![],
        threshold: 0.3,
        msg: "Party flags are up!",
    });
    landmarks.push(Landmark {
        id: LM_TREES,
        regions: vec![],
        threshold: 0.55,
        msg: "The trees are green again!",
    });
    for x in [-3.4f32, 3.4] {
        lamp(&mut plaza, Vec3::new(x, 0.0, -5.2), pal, LM_FOUNTAIN);
    }
    bench(
        &mut plaza,
        Vec3::new(-9.6, 0.0, -6.2),
        0.6,
        pal,
        LM_FOUNTAIN,
    );
    bench(
        &mut plaza,
        Vec3::new(9.8, 0.0, -6.0),
        -0.6,
        pal,
        LM_FOUNTAIN,
    );
    for c in &umbrellas {
        let m = p3(pal.awning[0], K_PLASTER, LM_CAFE, -1);
        let iron = p3(pal.metal, K_METAL, LM_CAFE, -1);
        plaza.lathe(
            *c,
            &[
                (0.0, 0.0),
                (0.22, 0.0),
                (0.22, 0.04),
                (0.04, 0.08),
                (0.03, 2.5),
                (0.0, 2.55),
            ],
            8,
            iron,
        );
        plaza.ink = true;
        plaza.lathe(
            *c + Vec3::Y * 1.95,
            &[
                (0.0, 0.62),
                (0.4, 0.5),
                (0.9, 0.3),
                (1.35, 0.06),
                (1.42, -0.02),
                (1.42, -0.1),
            ],
            12,
            m,
        );
        plaza.ink = false;
        plaza.lathe(
            *c + Vec3::Y * 1.95,
            &[
                (1.42, -0.1),
                (1.42, -0.02),
                (1.35, 0.06),
                (0.9, 0.3),
                (0.4, 0.5),
                (0.0, 0.6),
            ],
            12,
            m.tint(0.7),
        );
        plaza.lathe(
            *c,
            &[
                (0.0, 0.72),
                (0.5, 0.72),
                (0.52, 0.76),
                (0.5, 0.78),
                (0.0, 0.78),
            ],
            12,
            p3(pal.trim, K_WOOD, LM_CAFE, -1),
        );
    }
    for x in [-6.2f32, 6.2] {
        let c = Vec3::new(x, 0.0, 4.6);
        plaza.bevel(
            c + Vec3::Y * 0.3,
            Vec3::new(0.9, 0.3, 0.45),
            Quat::IDENTITY,
            0.06,
            p3(pal.stone, K_STONE, LM_FOUNTAIN, g_surf),
        );
        plaza.blob(
            c + Vec3::Y * 0.66,
            Vec3::new(0.8, 0.12, 0.38),
            3,
            10,
            0.2,
            3.0,
            p3(pal.leaf * 0.6, K_LEAF, LM_FOUNTAIN, -1),
        );
        flowers.push((c + Vec3::Y * 0.62, LM_FOUNTAIN, 1.0));
    }

    // ---- bunting: double-sided flags on a string (no outline)
    let mut bunting = Builder::default();
    let lines = [
        (Vec3::new(-6.0, 8.3, -7.6), Vec3::new(-9.5, 6.6, 1.2)),
        (Vec3::new(6.0, 8.3, -7.6), Vec3::new(9.5, 6.6, 1.2)),
        (Vec3::new(-9.5, 8.2, 1.5), Vec3::new(9.5, 8.2, 1.5)),
    ];
    flags(&mut bunting, &lines, &pal.flowers, 1.1, LM_BUNTING);

    // ---- the AO occluders: everything big enough to shade (the trims'
    // own little shadows aren't worth the start-up time). The game bakes
    // the AO a slice a frame (`ao_grid`, Builder::bake_range).
    let chunks = vec![
        ("ground", ground),
        ("hall", hall),
        ("shops", shops),
        ("houses", houses),
        ("plaza", plaza),
        ("bunting", bunting),
    ];
    let regions = vec![
        Town::plaza_part(&surfaces[0], PLAZA_HALF, PLAZA_FRONT),
        Town::patch(&surfaces[0], REGION_FOUNTAIN, FOUNTAIN, 4.5),
    ];
    Town {
        pal: palette(),
        surfaces,
        chunks,
        houses_lod,
        flowers,
        landmarks,
        regions,
        fountain: Some((FOUNTAIN, LM_FOUNTAIN)),
        movers: Vec::new(),
    }
}

/// Bunting: double-sided flags on strings that sag `sag` metres (no
/// outline), in turn in `cols`.
pub fn flags(b: &mut Builder, lines: &[(Vec3, Vec3)], cols: &[Vec3], sag: f32, lm: u32) {
    for (li, (a, e)) in lines.iter().enumerate() {
        let n = (a.distance(*e) / 0.55) as i32;
        let dip = |t: f32| -sag * 4.0 * t * (1.0 - t);
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i as f32 + 0.75) / n as f32);
            let p0 = a.lerp(*e, t0) + Vec3::Y * dip(t0);
            let p1 = a.lerp(*e, t1) + Vec3::Y * dip(t1);
            let tip = (p0 + p1) * 0.5 - Vec3::Y * 0.45;
            let m = p3(cols[(i as usize + li) % cols.len()], K_PLASTER, lm, -1);
            b.poly(&[p0, tip, p1], m);
            b.poly(&[p1, tip, p0], m);
        }
    }
}

/// The town's AO occluders, ready for baking.
pub fn ao_grid(town: &Town) -> AoGrid {
    AoGrid::new(
        town.chunks
            .iter()
            .flat_map(|(_, b)| b.occ.iter().copied().filter(|o| o.r > 0.35))
            .collect(),
        1.3,
    )
}

/// One flower cluster at the origin: a leaf rosette, stems and round
/// blooms (instanced; blooms with its landmark).
pub fn flower_cluster(pal: &Pal, lm: u32, seed: u32) -> Builder {
    let mut b = Builder::default();
    b.blob(
        Vec3::new(0.0, 0.02, 0.0),
        Vec3::new(0.3, 0.07, 0.2),
        2,
        8,
        0.3,
        4.0,
        p3(pal.leaf * 0.9, K_LEAF, lm, -1),
    );
    for i in 0..3u32 {
        let h = |k: u32| {
            ((((seed * 31 + i * 7 + k) as f32) * 12.9898).sin() * 43758.545)
                .fract()
                .abs()
        };
        let p = Vec3::new((h(1) - 0.5) * 0.5, 0.0, (h(2) - 0.5) * 0.3);
        let tall = 0.12 + 0.18 * h(3);
        b.cylinder_axis(
            p,
            Vec3::Y,
            0.02,
            0.015,
            tall,
            4,
            p3(pal.leaf, K_LEAF, lm, -1),
            false,
        );
        // A flat round bloom (the shader's noise gives it petals' tones).
        let col = pal.flowers[((seed + i) % 4) as usize];
        b.sphere(
            p + Vec3::Y * tall,
            Vec3::new(0.1, 0.035, 0.1),
            3,
            6,
            p3(col, K_PLASTER, lm, -1),
        );
    }
    b
}
