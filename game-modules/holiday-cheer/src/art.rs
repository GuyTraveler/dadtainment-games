//! Every prop in Holiday Cheer, built in code (no models, no textures):
//! cottages with snow on their roofs and warm windows, pines, the big
//! tree and its decorations, the snowmen's parts, the forts, Flurry the
//! penguin, the sleds and what lies along the run.
//!
//! Each builder returns kit meshes (mesh.rs: uvs and colours throughout),
//! so static pieces merge into one draw. Triangle counts are kept to the
//! phone's budget (quality.rs tests every set).

use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Vec2, mix, shade};

use crate::mesh::*;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---- the village ------------------------------------------------------

/// Plaster and timber colours for the cottages (warm, wintry).
pub const WALLS: [(f32, f32, f32); 6] = [
    (0.93, 0.86, 0.72),
    (0.72, 0.28, 0.22),
    (0.30, 0.52, 0.55),
    (0.86, 0.62, 0.55),
    (0.88, 0.76, 0.46),
    (0.52, 0.36, 0.26),
];
pub const DOORS: [(f32, f32, f32); 4] = [
    (0.55, 0.08, 0.1),
    (0.1, 0.32, 0.18),
    (0.12, 0.2, 0.42),
    (0.4, 0.22, 0.1),
];

/// One cottage: its body (one mesh) and its windows (uv 0..1 a pane,
/// colour alpha its seed), in the house's frame: the front faces +Z,
/// centred on x, standing on y = 0.
pub struct House {
    pub body: Mesh3,
    pub windows: Mesh3,
    /// Where fairy lights hang along the front eave (left and right ends).
    pub eave: (Vec3, Vec3),
    /// The front door's middle (lamps and wreath light).
    pub door: Vec3,
}

/// A window pane quad on a wall facing `n` (in the house frame).
fn pane(w: &mut Mesh3, c: Vec3, size: Vec2, n: Vec3, seed: f32, tint: Color) {
    let right = Vec3::Y.cross(n).normalize();
    let base = w.pos.len() as u32;
    let t = tint.to_linear_array();
    for (dx, dy, u, v) in [
        (-0.5, -0.5, 0.0, 1.0),
        (0.5, -0.5, 1.0, 1.0),
        (0.5, 0.5, 1.0, 0.0),
        (-0.5, 0.5, 0.0, 0.0),
    ] {
        let p = c + right * dx * size.x + Vec3::Y * dy * size.y + n * 0.02;
        w.pos.push(p.to_array());
        w.nrm.push(n.to_array());
        w.uv.push([u, v]);
        w.col.push([t[0], t[1], t[2], seed]);
    }
    w.idx
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// A window's frame, sill (with snow) and shutters on the body.
fn window_dress(
    b: &mut Mesh3,
    c: Vec3,
    size: Vec2,
    n: Vec3,
    frame: Color,
    shutters: Option<Color>,
) {
    let right = Vec3::Y.cross(n).normalize();
    let rot = Quat::from_rotation_arc(Vec3::Z, n);
    let t = 0.08;
    for (off, sz) in [
        (
            Vec3::Y * (size.y * 0.5 + t * 0.5),
            Vec3::new(size.x + t * 2.0, t, 0.1),
        ),
        (
            Vec3::Y * -(size.y * 0.5 + t * 0.5),
            Vec3::new(size.x + t * 2.0, t, 0.1),
        ),
        (right * (size.x * 0.5 + t * 0.5), Vec3::new(t, size.y, 0.1)),
        (right * -(size.x * 0.5 + t * 0.5), Vec3::new(t, size.y, 0.1)),
    ] {
        add(
            b,
            &cube(sz, frame),
            Tf3 {
                pos: c + off + n * 0.04,
                rot,
                scale: Vec3::ONE,
            },
        );
    }
    // The sill and its little ridge of snow.
    add(
        b,
        &cube(Vec3::new(size.x + 0.3, 0.07, 0.22), shade(frame, 0.8)),
        Tf3 {
            pos: c - Vec3::Y * (size.y * 0.5 + 0.12) + n * 0.1,
            rot,
            scale: Vec3::ONE,
        },
    );
    let ridge = ball(Vec3::new(size.x * 0.55 + 0.1, 0.06, 0.1), 6, 3, snow());
    add(
        b,
        &ridge,
        Tf3 {
            pos: c - Vec3::Y * (size.y * 0.5 + 0.08) + n * 0.12,
            rot,
            scale: Vec3::ONE,
        },
    );
    if let Some(sc) = shutters {
        for s in [-1.0f32, 1.0] {
            let sh = cube(Vec3::new(size.x * 0.48, size.y + 0.1, 0.05), sc);
            add(
                b,
                &sh,
                Tf3 {
                    pos: c + right * s * (size.x * 0.78 + 0.1) + n * 0.05,
                    rot,
                    scale: Vec3::ONE,
                },
            );
        }
    }
}

/// A wreath: an evergreen ring with red berries and a bow.
pub fn wreath(r: f32) -> Mesh3 {
    let green = lin(0.08, 0.26, 0.14);
    let mut m = torus(r, r * 0.32, 12, 4, &|a, b| {
        let k = vnoise(a * 4.0, b * 3.0);
        mix(green, lin(0.16, 0.42, 0.2), k * 0.6)
    });
    m = displace(m, |p| {
        (vnoise(p.x * 30.0 + 3.0, p.z * 30.0 + p.y * 20.0) - 0.5) * r * 0.25
    });
    let mut out = Mesh3::new();
    add(
        &mut out,
        &m,
        Tf3 {
            rot: Quat::from_rotation_x(FRAC_PI_2),
            ..Tf3::IDENTITY
        },
    );
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU + 0.4;
        add(
            &mut out,
            &bulb(r * 0.08).colored(lin(0.85, 0.06, 0.08)),
            at(a.cos() * r, a.sin() * r, r * 0.25),
        );
    }
    let bow = lin(0.85, 0.08, 0.1);
    for s in [-1.0f32, 1.0] {
        add(
            &mut out,
            &ball(Vec3::new(r * 0.32, r * 0.2, r * 0.1), 6, 3, bow),
            at(s * r * 0.28, -r, r * 0.3),
        );
        add(
            &mut out,
            &cube(Vec3::new(r * 0.08, r * 0.5, 0.02), bow),
            Tf3 {
                pos: Vec3::new(s * r * 0.12, -r * 1.35, r * 0.3),
                rot: Quat::from_rotation_z(s * 0.25),
                scale: Vec3::ONE,
            },
        );
    }
    out
}

/// A cottage: `w` wide, `d` deep, `floors` 1 or 2; `style` picks colours.
pub fn house(w: f32, d: f32, floors: u32, style: u32) -> House {
    let wall = {
        let (r, g, b) = WALLS[style as usize % WALLS.len()];
        lin(r, g, b)
    };
    let timber = lin(0.24, 0.15, 0.1);
    let stone = lin(0.42, 0.42, 0.45);
    let roof_c = if style % 2 == 0 {
        lin(0.36, 0.14, 0.12)
    } else {
        lin(0.22, 0.24, 0.3)
    };
    let door_c = {
        let (r, g, b) = DOORS[style as usize % DOORS.len()];
        lin(r, g, b)
    };
    let h = if floors > 1 { 5.4 } else { 3.2 };
    let mut b = Mesh3::new();
    let mut wins = Mesh3::new();
    // Walls on a stone plinth; corner posts.
    add(
        &mut b,
        &cube(Vec3::new(w, h, d), wall),
        at(0.0, h * 0.5, 0.0),
    );
    add(
        &mut b,
        &cube(Vec3::new(w + 0.12, 0.55, d + 0.12), stone),
        at(0.0, 0.27, 0.0),
    );
    for (sx, sz) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        add(
            &mut b,
            &cube(Vec3::new(0.22, h, 0.22), timber),
            at(sx * w * 0.5, h * 0.5, sz * d * 0.5),
        );
    }
    if floors > 1 {
        add(
            &mut b,
            &cube(Vec3::new(w + 0.1, 0.18, d + 0.1), timber),
            at(0.0, 2.8, 0.0),
        );
    }
    // The gable roof along x: two slabs, then snow on each, deep and
    // rounded at the edges, with a soft overhang of snow at the eaves.
    let rise = d * 0.42;
    let pitch = (rise / (d * 0.5)).atan();
    let slope_len = ((d * 0.5).powi(2) + rise * rise).sqrt() + 0.55;
    for s in [-1.0f32, 1.0] {
        let rot = Quat::from_rotation_x(s * pitch);
        let mid = Vec3::new(0.0, h + rise * 0.5, s * d * 0.25);
        let n = rot * Vec3::Y;
        add(
            &mut b,
            &cube(Vec3::new(w + 0.8, 0.16, slope_len), roof_c),
            Tf3 {
                pos: mid + n * 0.05 + Vec3::new(0.0, 0.0, s * 0.18),
                rot,
                scale: Vec3::ONE,
            },
        );
        let mut layer = cube(Vec3::new(w + 0.7, 0.3, slope_len - 0.05), snow());
        layer = paint(layer, |p, _, c| {
            shade(c, 1.0 - 0.06 * (vnoise(p.x * 2.0, p.z * 2.0)))
        });
        add(
            &mut b,
            &layer,
            Tf3 {
                pos: mid + n * 0.28 + Vec3::new(0.0, 0.0, s * 0.18),
                rot,
                scale: Vec3::ONE,
            },
        );
        // The eave's rounded lip of snow.
        let lip = ball(Vec3::new((w + 0.7) * 0.5, 0.17, 0.2), 10, 4, snow());
        let edge = Vec3::new(0.0, h - 0.05, s * (d * 0.5 + 0.45));
        add(&mut b, &lip, at(edge.x, edge.y + 0.1, edge.z));
    }
    // Ridge snow and the gables' triangles.
    add(
        &mut b,
        &ball(Vec3::new((w + 0.7) * 0.5, 0.2, 0.3), 10, 4, snow()),
        at(0.0, h + rise + 0.22, 0.0),
    );
    for sx in [-1.0f32, 1.0] {
        let mut g = Mesh3::new();
        let n = Vec3::X * sx;
        for p in [
            Vec3::new(sx * w * 0.5, h, -d * 0.5),
            Vec3::new(sx * w * 0.5, h, d * 0.5),
            Vec3::new(sx * w * 0.5, h + rise, 0.0),
        ] {
            g.vertex(p, n, Some(Vec2::ZERO), Some(wall));
        }
        if sx > 0.0 {
            g.idx.extend([0, 2, 1])
        } else {
            g.idx.extend([0, 1, 2])
        }
        add(&mut b, &g, Tf3::IDENTITY);
    }
    // A chimney with a snow cap.
    let cx = w * 0.28 * if style % 3 == 0 { -1.0 } else { 1.0 };
    add(
        &mut b,
        &cube(Vec3::new(0.6, 1.6, 0.6), lin(0.55, 0.3, 0.24)),
        at(cx, h + rise * 0.6 + 0.5, -d * 0.12),
    );
    add(
        &mut b,
        &ball(Vec3::new(0.38, 0.16, 0.38), 10, 4, snow()),
        at(cx, h + rise * 0.6 + 1.33, -d * 0.12),
    );
    // The door, its wreath and step.
    let door = Vec3::new(if floors > 1 { -w * 0.22 } else { 0.0 }, 1.05, d * 0.5);
    add(
        &mut b,
        &cube(Vec3::new(1.05, 2.1, 0.08), door_c),
        at(door.x, door.y, door.z + 0.04),
    );
    add(
        &mut b,
        &cube(Vec3::new(1.3, 2.25, 0.06), timber),
        at(door.x, 1.1, door.z + 0.01),
    );
    add(
        &mut b,
        &ball(Vec3::splat(0.05), 6, 4, lin(0.9, 0.7, 0.3)),
        at(door.x + 0.35, 1.0, door.z + 0.1),
    );
    add(&mut b, &wreath(0.3), at(door.x, 1.55, door.z + 0.1));
    add(
        &mut b,
        &cube(Vec3::new(1.6, 0.18, 0.6), stone),
        at(door.x, 0.09, door.z + 0.35),
    );
    // Windows: the front (one floor: either side of the door; two: a row
    // above too), and one on each side.
    let win = Vec2::new(0.95, 1.15);
    let tint = |k: u32| -> Color {
        match k % 4 {
            0 => lin(1.0, 0.86, 0.62),
            1 => lin(1.0, 0.78, 0.5),
            2 => lin(1.0, 0.9, 0.72),
            _ => lin(1.0, 0.72, 0.46),
        }
    };
    let mut fronts: Vec<Vec3> = Vec::new();
    if floors > 1 {
        fronts.push(Vec3::new(w * 0.22, 1.45, d * 0.5));
        for k in 0..3 {
            fronts.push(Vec3::new((k as f32 - 1.0) * w * 0.3, 4.1, d * 0.5));
        }
    } else {
        fronts.push(Vec3::new(-w * 0.3, 1.5, d * 0.5));
        fronts.push(Vec3::new(w * 0.3, 1.5, d * 0.5));
    }
    let shutters = if style % 2 == 1 {
        Some(shade(door_c, 1.2))
    } else {
        None
    };
    for (k, c) in fronts.iter().enumerate() {
        pane(
            &mut wins,
            *c,
            win,
            Vec3::Z,
            hash(style * 31 + k as u32),
            tint(style + k as u32),
        );
        window_dress(&mut b, *c, win, Vec3::Z, timber, shutters);
    }
    for sx in [-1.0f32, 1.0] {
        let c = Vec3::new(sx * w * 0.5, if floors > 1 { 4.1 } else { 1.5 }, 0.0);
        pane(
            &mut wins,
            c,
            win * 0.85,
            Vec3::X * sx,
            hash(style * 17 + 5 + sx as u32),
            tint(style + 2),
        );
        window_dress(&mut b, c, win * 0.85, Vec3::X * sx, timber, None);
        let c2 = Vec3::new(c.x, c.y, -d * 0.25);
        pane(
            &mut wins,
            c2 - Vec3::Z * 0.0,
            win * 0.7,
            Vec3::X * sx,
            hash(style * 7 + 9 + sx as u32),
            tint(style + 1),
        );
    }
    // The back has windows too (the sledders see the village from behind).
    for k in 0..2 {
        let c = Vec3::new(
            (k as f32 - 0.5) * w * 0.5,
            if floors > 1 { 4.1 } else { 1.5 },
            -d * 0.5,
        );
        pane(
            &mut wins,
            c,
            win,
            -Vec3::Z,
            hash(style * 13 + k),
            tint(style + k),
        );
    }
    // Icicles under the front eave, and a drift along the front wall.
    for k in 0..8 {
        let x = (k as f32 / 7.0 - 0.5) * (w + 0.4);
        let len = 0.15 + hash(style * 100 + k) * 0.35;
        let ic = lathe(
            &[(0.0, -len), (0.035, -len * 0.4), (0.05, 0.0)],
            4,
            |_, _| lin(0.8, 0.9, 1.0),
        );
        add(&mut b, &ic, at(x, h - 0.12, d * 0.5 + 0.55));
    }
    for k in 0..4 {
        let x = (k as f32 / 3.0 - 0.5) * (w - 0.6);
        if (x - door.x).abs() < 1.0 {
            continue;
        }
        let drift = displace(ball(Vec3::new(0.9, 0.38, 0.45), 8, 4, snow()), |p| {
            (vnoise(p.x * 3.0 + k as f32, p.z * 3.0) - 0.5) * 0.12
        });
        add(&mut b, &drift, at(x, 0.0, d * 0.5 + 0.2));
    }
    let b = ground_ao(b, 0.0, 1.2, 0.35);
    House {
        body: b,
        windows: wins,
        eave: (
            Vec3::new(-w * 0.5 - 0.3, h - 0.1, d * 0.5 + 0.6),
            Vec3::new(w * 0.5 + 0.3, h - 0.1, d * 0.5 + 0.6),
        ),
        door: door + Vec3::Z * 0.2,
    }
}

/// A lamp post: a dark iron post and its lantern frame (the glass is
/// separate: `lamp_glass`, glowing). The lantern's middle is at y = 3.0.
pub fn lamp_post() -> Mesh3 {
    let iron = lin(0.08, 0.08, 0.1);
    let mut m = Mesh3::new();
    add(&mut m, &tube(0.07, 2.7, 8, iron), Tf3::IDENTITY);
    add(&mut m, &tube(0.16, 0.25, 8, iron), Tf3::IDENTITY);
    add(
        &mut m,
        &lathe(
            &[(0.0, 3.32), (0.3, 3.3), (0.06, 3.55), (0.0, 3.6)],
            8,
            |_, _| iron,
        ),
        Tf3::IDENTITY,
    );
    add(
        &mut m,
        &ball(Vec3::new(0.3, 0.07, 0.3), 8, 3, snow()),
        at(0.0, 3.42, 0.0),
    );
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + PI * 0.25;
        add(
            &mut m,
            &cube(Vec3::new(0.03, 0.6, 0.03), iron),
            at(a.cos() * 0.2, 3.0, a.sin() * 0.2),
        );
    }
    // A sprig of holly with a bow on the post.
    add(
        &mut m,
        &ball(Vec3::new(0.14, 0.1, 0.06), 8, 3, lin(0.1, 0.35, 0.15)),
        at(0.0, 2.3, 0.08),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.08, 0.06, 0.04), 6, 3, lin(0.85, 0.08, 0.1)),
        at(0.0, 2.25, 0.12),
    );
    m
}

pub fn lamp_glass() -> Mesh3 {
    lathe(
        &[
            (0.0, 2.7),
            (0.18, 2.72),
            (0.2, 3.0),
            (0.22, 3.28),
            (0.0, 3.3),
        ],
        8,
        |_, _| Color::WHITE,
    )
}

/// A pine: tiers of drooping, lobed boughs dusted with snow on top.
/// `detail` 0 far (fewer facets) .. 1 near; `seed` varies its shape.
pub fn pine(height: f32, detail: f32, seed: u32) -> Mesh3 {
    let tiers = if detail > 0.5 { 5 } else { 4 };
    let segs = if detail > 0.5 { 12 } else { 8 };
    let dark = lin(0.04, 0.16, 0.11);
    let light = lin(0.09, 0.28, 0.17);
    let mut m = Mesh3::new();
    add(
        &mut m,
        &tube(height * 0.035, height * 0.25, 6, lin(0.25, 0.16, 0.1)),
        Tf3::IDENTITY,
    );
    for k in 0..tiers {
        let t0 = k as f32 / tiers as f32;
        let y0 = height * (0.16 + t0 * 0.74);
        let r = height * 0.32 * (1.0 - t0 * 0.78);
        let hh = height * 0.3;
        let prof = [
            (0.0, y0 + hh),
            (r * 0.25, y0 + hh * 0.72),
            (r, y0 + hh * 0.05),
            (r * 0.82, y0),
            (r * 0.3, y0 + hh * 0.12),
        ];
        let ph = hash(seed * 7 + k) * TAU;
        let mut tier = lathe(&prof, segs, |t, a| {
            mix(
                dark,
                light,
                (0.5 + 0.5 * (a * 3.0 + ph).sin()) * (1.0 - t) * 0.7,
            )
        });
        // Lobes round the rim: boughs drooping between.
        for (p, _) in tier.pos.iter_mut().zip(0..) {
            let v = Vec3::from(*p);
            let a = v.z.atan2(v.x);
            let lobe = (a * 7.0 + ph).sin();
            let rr = (v.x * v.x + v.z * v.z).sqrt();
            let k2 = rr / r.max(1e-3);
            *p = [
                v.x * (1.0 + lobe * 0.12 * k2),
                v.y - (1.0 - lobe) * 0.08 * height * k2 * k2,
                v.z * (1.0 + lobe * 0.12 * k2),
            ];
        }
        tier.compute_normals();
        let tier = snowy(tier, 0.45, 1.0);
        add(&mut m, &tier, Tf3::IDENTITY);
    }
    m
}

// ---- the big tree ----------------------------------------------------------

/// The big tree's size: tiers from TREE_BASE to TREE_TOP (m), the lowest
/// bough's reach TREE_R.
pub const TREE_BASE: f32 = 0.7;
pub const TREE_TOP: f32 = 7.9;
pub const TREE_R: f32 = 2.9;

/// The tree's outer radius at height `y` (where decorations sit).
pub fn tree_radius(y: f32) -> f32 {
    let t = ((y - TREE_BASE) / (TREE_TOP - TREE_BASE)).clamp(0.0, 1.0);
    TREE_R * (1.0 - t) * 0.92 + 0.12
}

/// The big Christmas tree (before decorating), standing on y = 0: a stout
/// trunk in a wrapped base, seven tiers of boughs with snow on them.
pub fn big_tree() -> Mesh3 {
    let mut m = Mesh3::new();
    add(
        &mut m,
        &tube(0.28, 1.4, 10, lin(0.3, 0.18, 0.1)),
        Tf3::IDENTITY,
    );
    // The base: a round wooden tub wrapped in red cloth, gold band.
    let tub = lathe(
        &[
            (0.0, 0.0),
            (0.75, 0.0),
            (0.85, 0.45),
            (0.8, 0.55),
            (0.0, 0.55),
        ],
        18,
        |t, _| {
            if (0.55..0.75).contains(&t) {
                lin(0.95, 0.72, 0.25)
            } else {
                lin(0.7, 0.07, 0.1)
            }
        },
    );
    add(&mut m, &tub, Tf3::IDENTITY);
    let dark = lin(0.02, 0.13, 0.08);
    let light = lin(0.09, 0.31, 0.16);
    let tip = lin(0.2, 0.42, 0.22);
    let tiers = 10;
    for k in 0..tiers {
        let t0 = k as f32 / tiers as f32;
        let y0 = TREE_BASE + t0 * (TREE_TOP - TREE_BASE) * 0.93;
        let r = tree_radius(y0) + 0.2;
        let hh = (TREE_TOP - TREE_BASE) / tiers as f32 * 2.0;
        let prof = [
            (0.0, y0 + hh),
            (r * 0.25, y0 + hh * 0.78),
            (r * 0.6, y0 + hh * 0.38),
            (r * 0.88, y0 + hh * 0.1),
            (r, y0 - 0.04),
            (r * 0.82, y0 - 0.16),
            (r * 0.3, y0 + 0.02),
        ];
        let ph = k as f32 * 1.7;
        let mut tier = lathe(&prof, 44, |t, a| {
            let shade_k = ((a * 5.0 + ph).sin() * 0.5 + 0.5) * (1.0 - t) * 0.8;
            mix(
                mix(dark, light, shade_k),
                tip,
                smoothstep(0.45, 0.62, t) * 0.5,
            )
        });
        for p in tier.pos.iter_mut() {
            let v = Vec3::from(*p);
            let a = v.z.atan2(v.x);
            let rr = (v.x * v.x + v.z * v.z).sqrt();
            let k2 = (rr / r).min(1.0);
            // Boughs: lobes that droop between their tips.
            let lobe = (a * 13.0 + ph).sin();
            let n = vnoise(a * 4.0 + k as f32 * 5.0, v.y * 2.0) - 0.5;
            let s = 1.0 + (lobe * 0.09 + n * 0.12) * k2;
            *p = [v.x * s, v.y - (1.0 - lobe) * 0.16 * k2 * k2, v.z * s];
        }
        tier.compute_normals();
        // Snow lies in patches on the upper boughs only.
        add(&mut m, &snowy(tier, 0.74, 2.2), Tf3::IDENTITY);
    }
    m
}

/// Where the tree's fairy lights hang: a spiral of `n` bulbs over its
/// surface, bottom to top (they light from the bottom up in stages).
pub fn tree_bulbs(n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let t = (i as f32 + 0.5) / n as f32;
            let y = TREE_BASE + 0.25 + t * (TREE_TOP - TREE_BASE - 0.6);
            let a = t * TAU * 9.0 + hash(i as u32) * 0.4;
            let r = tree_radius(y) + 0.05;
            Vec3::new(
                a.cos() * r,
                y + (hash(i as u32 + 99) - 0.5) * 0.2,
                a.sin() * r,
            )
        })
        .collect()
}

/// A small bulb: an octahedron (8 triangles) on a stretched diamond, which
/// at this size reads as a round light.
pub fn bulb(r: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let pts = [
        Vec3::Y * 1.3,
        Vec3::X,
        Vec3::Z,
        -Vec3::X,
        -Vec3::Z,
        -Vec3::Y,
    ];
    let faces = [
        (0, 1, 2),
        (0, 2, 3),
        (0, 3, 4),
        (0, 4, 1),
        (5, 2, 1),
        (5, 3, 2),
        (5, 4, 3),
        (5, 1, 4),
    ];
    for (a, b, c) in faces {
        let (pa, pb, pc) = (pts[a] * r, pts[b] * r, pts[c] * r);
        let n = (pb - pa).cross(pc - pa).normalize();
        let base = m.pos.len() as u32;
        for p in [pa, pb, pc] {
            m.vertex(p, p.normalize_or(n), Some(Vec2::ZERO), Some(Color::WHITE));
        }
        m.idx.extend([base, base + 1, base + 2]);
    }
    m
}

/// What hangs on the tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deco {
    /// A coil of fairy lights (when hung, a ring of bulbs lights round it).
    Lights,
    Bauble(u32),
    Bell,
    Cane,
    Tinsel,
    Star,
}

pub fn deco_mesh(d: Deco) -> Mesh3 {
    match d {
        Deco::Bauble(k) => {
            let c = match k % 5 {
                0 => lin(0.85, 0.06, 0.1),
                1 => lin(0.95, 0.72, 0.2),
                2 => lin(0.15, 0.35, 0.85),
                3 => lin(0.6, 0.15, 0.7),
                _ => lin(0.85, 0.85, 0.9),
            };
            let mut m = ball(Vec3::splat(0.17), 10, 6, c);
            m = paint(m, |p, _, col| {
                if (p.y - 0.02).abs() < 0.025 {
                    lin(1.0, 0.9, 0.6)
                } else {
                    col
                }
            });
            add(
                &mut m,
                &tube(0.04, 0.07, 6, lin(0.9, 0.75, 0.35)),
                at(0.0, 0.15, 0.0),
            );
            m
        }
        Deco::Bell => {
            let gold = lin(1.0, 0.75, 0.25);
            let mut m = lathe(
                &[
                    (0.0, 0.2),
                    (0.07, 0.19),
                    (0.1, 0.1),
                    (0.13, 0.0),
                    (0.18, -0.08),
                    (0.16, -0.1),
                    (0.0, -0.06),
                ],
                12,
                |_, _| gold,
            );
            add(
                &mut m,
                &ball(Vec3::splat(0.045), 6, 4, lin(0.7, 0.5, 0.2)),
                at(0.0, -0.11, 0.0),
            );
            add(
                &mut m,
                &ball(Vec3::new(0.09, 0.05, 0.03), 6, 3, lin(0.85, 0.08, 0.1)),
                at(0.0, 0.2, 0.05),
            );
            m
        }
        Deco::Cane => {
            let mut path = Vec::new();
            for k in 0..=10 {
                let t = k as f32 / 10.0;
                path.push(Vec3::new(0.0, -0.32 + t * 0.4, 0.0));
            }
            for k in 1..=8 {
                let a = k as f32 / 8.0 * PI;
                path.push(Vec3::new(0.08 - a.cos() * 0.08, 0.08 + a.sin() * 0.08, 0.0));
            }
            let n = path.len() as f32;
            sweep(&path, &|_| 0.035, 8, &|t, a| {
                if ((t * n * 0.9 + a / TAU) * 2.0).fract() < 0.5 {
                    lin(0.9, 0.05, 0.08)
                } else {
                    lin(1.0, 0.97, 0.95)
                }
            })
        }
        Deco::Tinsel => {
            // A swag of gold tinsel (shimmering in its glossy material).
            let path: Vec<Vec3> = (0..=14)
                .map(|k| {
                    let t = k as f32 / 14.0;
                    Vec3::new((t - 0.5) * 1.2, -(t * PI).sin() * 0.25, 0.0)
                })
                .collect();
            let m = sweep(&path, &|t| 0.06 + 0.01 * (t * 40.0).sin(), 6, &|t, a| {
                mix(
                    lin(1.0, 0.78, 0.25),
                    lin(1.0, 0.95, 0.7),
                    (t * 60.0 + a * 3.0).sin() * 0.5 + 0.5,
                )
            });
            displace(m, |p| {
                (vnoise(p.x * 40.0, p.y * 40.0 + p.z * 30.0) - 0.5) * 0.04
            })
        }
        Deco::Lights => {
            // A coil of green flex with a few bulbs on it (the bulbs on
            // the tree light where it's hung).
            let path: Vec<Vec3> = (0..=24)
                .map(|k| {
                    let t = k as f32 / 24.0;
                    let a = t * TAU * 2.5;
                    Vec3::new(a.cos() * 0.18, t * 0.12 - 0.06, a.sin() * 0.18)
                })
                .collect();
            let mut m = sweep(&path, &|_| 0.015, 5, &|_, _| lin(0.05, 0.25, 0.1));
            for k in 0..8 {
                let a = k as f32 / 8.0 * TAU * 2.5;
                let c = match k % 4 {
                    0 => lin(1.0, 0.2, 0.15),
                    1 => lin(0.2, 1.0, 0.3),
                    2 => lin(1.0, 0.8, 0.2),
                    _ => lin(0.3, 0.5, 1.0),
                };
                add(
                    &mut m,
                    &ball(Vec3::new(0.035, 0.05, 0.035), 6, 4, c),
                    at(a.cos() * 0.2, k as f32 * 0.015 - 0.05, a.sin() * 0.2),
                );
            }
            m
        }
        Deco::Star => star(0.55, 0.14, lin(1.0, 0.8, 0.3)),
    }
}

// ---- snowmen -----------------------------------------------------------------

/// A lumpy ball of packed snow, radius 1 (scaled by its node).
pub fn snowball_big(seed: u32) -> Mesh3 {
    let m = ball(Vec3::ONE, 20, 14, snow());
    let s = seed as f32 * 3.7;
    let m = displace(m, |p| {
        (vnoise(p.x * 2.6 + s, p.y * 2.6 + p.z * 1.9) - 0.5) * 0.09
            + (vnoise(p.x * 9.0 + s, p.z * 9.0 + p.y * 7.0) - 0.5) * 0.025
    });
    paint(m, |p, n, c| {
        shade(c, 0.86 + 0.14 * smoothstep(-0.9, 0.4, p.y) + 0.03 * n.y)
    })
}

/// A thrown snowball (radius 0.1).
pub fn snowball_small() -> Mesh3 {
    let m = ball(Vec3::splat(0.1), 10, 7, snow());
    displace(m, |p| {
        (vnoise(p.x * 60.0, p.y * 60.0 + p.z * 40.0) - 0.5) * 0.015
    })
}

/// The face: two coal eyes and a coal smile, on a head of radius 1 facing
/// +Z (scaled by the head).
pub fn snowman_face() -> Mesh3 {
    let coal = lin(0.05, 0.05, 0.06);
    let mut m = Mesh3::new();
    for s in [-1.0f32, 1.0] {
        let d = Vec3::new(s * 0.33, 0.28, 0.9).normalize();
        add(
            &mut m,
            &ball(Vec3::splat(0.12), 8, 6, coal),
            Tf3::at_v(d * 0.98),
        );
    }
    for k in 0..5 {
        let a = (k as f32 / 4.0 - 0.5) * 1.3;
        let d = Vec3::new(a.sin() * 0.55, -0.32 - a.cos() * 0.08 + 0.08, 0.86).normalize();
        add(
            &mut m,
            &ball(Vec3::splat(0.075), 6, 4, coal),
            Tf3::at_v(d * 0.98),
        );
    }
    m
}

/// The carrot nose (points along +Z from its base).
pub fn carrot() -> Mesh3 {
    let c = lin(0.98, 0.45, 0.08);
    let m = lathe(
        &[
            (0.0, 0.0),
            (0.09, 0.0),
            (0.075, 0.12),
            (0.04, 0.28),
            (0.0, 0.36),
        ],
        8,
        |t, a| shade(c, 0.85 + 0.15 * ((t * 30.0).sin() * 0.5 + 0.5) + 0.0 * a),
    );
    let mut out = Mesh3::new();
    add(
        &mut out,
        &m,
        Tf3 {
            rot: Quat::from_rotation_x(FRAC_PI_2),
            ..Tf3::IDENTITY
        },
    );
    out
}

/// Three coal buttons down a ball of radius 1 (facing +Z).
pub fn buttons() -> Mesh3 {
    let coal = lin(0.05, 0.05, 0.06);
    let mut m = Mesh3::new();
    for k in 0..3 {
        let d = Vec3::new(0.0, 0.5 - k as f32 * 0.42, 0.9).normalize();
        add(
            &mut m,
            &ball(Vec3::splat(0.11), 8, 5, coal),
            Tf3::at_v(d * 0.99),
        );
    }
    m
}

/// A top hat (sits on y = 0), black with a red band and a sprig of holly.
pub fn top_hat() -> Mesh3 {
    let black = lin(0.06, 0.06, 0.08);
    let mut m = lathe(
        &[
            (0.0, 0.0),
            (0.42, 0.0),
            (0.44, 0.03),
            (0.3, 0.04),
            (0.27, 0.06),
            (0.28, 0.45),
            (0.3, 0.47),
            (0.0, 0.47),
        ],
        18,
        |t, _| {
            if (0.42..0.55).contains(&t) {
                lin(0.8, 0.07, 0.1)
            } else {
                black
            }
        },
    );
    add(
        &mut m,
        &ball(Vec3::new(0.09, 0.06, 0.03), 6, 3, lin(0.1, 0.4, 0.15)),
        at(0.15, 0.1, 0.24),
    );
    add(
        &mut m,
        &ball(Vec3::splat(0.035), 6, 3, lin(0.9, 0.05, 0.08)),
        at(0.12, 0.1, 0.27),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.32, 0.05, 0.32), 10, 3, snow()),
        at(0.0, 0.47, 0.0),
    );
    m
}

/// A knitted scarf: a ring round the neck and two tails, striped in the
/// given colours.
pub fn scarf(a: Color, b: Color) -> Mesh3 {
    let stripes = move |t: f32| if (t * 7.0).fract() < 0.5 { a } else { b };
    let mut m = torus(0.36, 0.09, 18, 6, &|ang, _| stripes(ang / TAU));
    m = displace(m, |p| (vnoise(p.x * 25.0, p.z * 25.0) - 0.5) * 0.02);
    for (k, s) in [(0, 1.0f32), (1, 0.6)] {
        let path: Vec<Vec3> = (0..=6)
            .map(|i| {
                Vec3::new(
                    0.22 * s + i as f32 * 0.015,
                    -0.02 - i as f32 * 0.08,
                    0.3 - i as f32 * 0.01 + k as f32 * 0.02,
                )
            })
            .collect();
        let tail = sweep(&path, &|_| 0.075, 6, &|t, _| stripes(t * 1.2));
        add(&mut m, &tail, Tf3::IDENTITY);
    }
    m
}

/// A stick arm: a branch along +X with two twigs (from the shoulder).
pub fn stick_arm() -> Mesh3 {
    let wood = lin(0.35, 0.22, 0.12);
    let path: Vec<Vec3> = (0..=6)
        .map(|i| {
            Vec3::new(
                i as f32 * 0.1,
                (i as f32 * 0.6).sin() * 0.03 + i as f32 * 0.03,
                0.0,
            )
        })
        .collect();
    let mut m = sweep(&path, &|t| 0.028 * (1.0 - t * 0.6), 5, &|_, _| wood);
    for (x, a) in [(0.42, 0.7f32), (0.5, -0.6)] {
        let twig: Vec<Vec3> = (0..=3)
            .map(|i| {
                Vec3::new(
                    x + i as f32 * 0.05 * a.cos().abs(),
                    0.12 + i as f32 * 0.05 * a.sin(),
                    0.0,
                )
            })
            .collect();
        add(
            &mut m,
            &sweep(&twig, &|_| 0.014, 4, &|_, _| wood),
            Tf3::IDENTITY,
        );
    }
    m
}

// ---- the snowball fight -------------------------------------------------------

/// A fort: a curved wall of packed snow bricks, `w` wide and about 0.65 m
/// tall (below a small child's chest, so everyone shows over it), its
/// ends curving back towards its own side (+Z).
pub fn fort(w: f32, seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let rows = 2;
    for r in 0..rows {
        let n = 7 - r;
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32 - 0.5;
            let x = t * (w - r as f32 * 0.25);
            let z = (t * t) * 1.2;
            let y = 0.16 + r as f32 * 0.27;
            let s = seed * 100 + r as u32 * 10 + k as u32;
            let brick = displace(
                ball(Vec3::new(w / n as f32 * 0.62, 0.21, 0.36), 10, 6, snow()),
                |p| (vnoise(p.x * 7.0 + s as f32, p.y * 7.0 + p.z * 5.0) - 0.5) * 0.06,
            );
            let yaw_a = (t * 2.4).atan() * 0.6;
            add(
                &mut m,
                &brick,
                Tf3 {
                    pos: Vec3::new(x, y, z),
                    rot: Quat::from_rotation_y(yaw_a),
                    scale: Vec3::ONE,
                },
            );
        }
    }
    // A pile of ready snowballs on the inside.
    for k in 0..5 {
        let p = Vec3::new(
            w * 0.32 + (k % 3) as f32 * 0.16,
            0.1 + (k / 3) as f32 * 0.14,
            0.45 + (k % 2) as f32 * 0.1,
        );
        add(
            &mut m,
            &snowball_small(),
            Tf3 {
                pos: p,
                rot: Quat::IDENTITY,
                scale: Vec3::splat(1.1),
            },
        );
    }
    ground_ao(m, 0.0, 0.5, 0.25)
}

/// Flurry the penguin's parts (Flurry is our own: a round little penguin
/// in a red bobble hat and a green scarf), in its frame facing +Z, feet on
/// y = 0, about 1.15 m tall.
pub struct PenguinParts {
    pub body: Mesh3,
    pub flipper: Mesh3,
    /// The eyes open (and a happy squint, for cheering).
    pub eyes: Mesh3,
    pub squint: Mesh3,
}

pub fn penguin() -> PenguinParts {
    // (A mid navy, not black: it reads in the dusk across the square.)
    let navy = lin(0.12, 0.18, 0.34);
    let belly = lin(0.96, 0.96, 0.98);
    let orange = lin(1.0, 0.55, 0.1);
    let mut body = ball(Vec3::new(0.36, 0.48, 0.33), 18, 12, navy);
    // A white belly patch on the front only, the navy coat all round it
    // (a clear penguin, never a white snowman).
    body = paint(body, |p, _, c| {
        if p.z > 0.14 && p.y < 0.24 && (p.x / 0.36).powi(2) + ((p.y + 0.1) / 0.38).powi(2) < 0.4 {
            belly
        } else {
            c
        }
    });
    let mut m = Mesh3::new();
    add(&mut m, &body, at(0.0, 0.5, 0.0));
    let mut head = ball(Vec3::new(0.27, 0.25, 0.26), 16, 10, navy);
    head = paint(head, |p, _, c| {
        if p.z > 0.1 && p.y < 0.08 && p.x.abs() < 0.17 {
            belly
        } else {
            c
        }
    });
    add(&mut m, &head, at(0.0, 0.98, 0.02));
    // Rosy cheeks, the beak.
    for s in [-1.0f32, 1.0] {
        add(
            &mut m,
            &ball(Vec3::new(0.05, 0.035, 0.02), 6, 4, lin(1.0, 0.5, 0.55)),
            at(s * 0.15, 0.93, 0.22),
        );
        add(
            &mut m,
            &ball(Vec3::new(0.1, 0.05, 0.14), 8, 5, orange),
            at(s * 0.12, 0.03, 0.08),
        );
    }
    let beak = lathe(
        &[(0.0, 0.0), (0.06, 0.0), (0.04, 0.06), (0.0, 0.12)],
        8,
        |_, _| orange,
    );
    add(
        &mut m,
        &beak,
        Tf3 {
            pos: Vec3::new(0.0, 0.95, 0.24),
            rot: Quat::from_rotation_x(FRAC_PI_2),
            scale: Vec3::new(1.0, 1.0, 0.7),
        },
    );
    // The bobble hat and the scarf.
    let red = lin(0.85, 0.08, 0.12);
    let hat = lathe(
        &[
            (0.0, 0.0),
            (0.27, 0.0),
            (0.28, 0.06),
            (0.25, 0.1),
            (0.18, 0.24),
            (0.08, 0.34),
            (0.0, 0.36),
        ],
        16,
        |t, _| if t < 0.3 { lin(1.0, 0.98, 0.95) } else { red },
    );
    add(&mut m, &hat, at(0.0, 1.1, 0.0));
    add(
        &mut m,
        &ball(Vec3::splat(0.09), 8, 6, lin(1.0, 0.98, 0.95)),
        at(0.0, 1.47, 0.0),
    );
    let sc = scarf(lin(0.1, 0.55, 0.25), lin(0.95, 0.95, 0.9));
    add(
        &mut m,
        &sc,
        Tf3 {
            pos: Vec3::new(0.0, 0.8, 0.0),
            rot: Quat::IDENTITY,
            scale: Vec3::new(0.75, 0.9, 0.75),
        },
    );
    let flipper = ball(Vec3::new(0.07, 0.26, 0.13), 10, 6, navy);
    let mut eyes = Mesh3::new();
    let mut squint = Mesh3::new();
    for s in [-1.0f32, 1.0] {
        add(
            &mut eyes,
            &ball(Vec3::new(0.06, 0.07, 0.03), 8, 6, Color::WHITE),
            at(s * 0.09, 1.02, 0.235),
        );
        add(
            &mut eyes,
            &ball(Vec3::new(0.033, 0.04, 0.02), 8, 5, lin(0.02, 0.02, 0.03)),
            at(s * 0.085, 1.015, 0.26),
        );
        add(
            &mut eyes,
            &ball(Vec3::splat(0.01), 4, 3, Color::WHITE),
            at(s * 0.08 + 0.01, 1.03, 0.275),
        );
        let arc: Vec<Vec3> = (0..=6)
            .map(|k| {
                let a = k as f32 / 6.0 * PI;
                Vec3::new(s * 0.09 + a.cos() * 0.045, 1.0 + a.sin() * 0.03, 0.25)
            })
            .collect();
        add(
            &mut squint,
            &sweep(&arc, &|_| 0.012, 4, &|_, _| lin(0.02, 0.02, 0.03)),
            Tf3::IDENTITY,
        );
    }
    PenguinParts {
        body: m,
        flipper,
        eyes: fix(eyes, Color::WHITE),
        squint: fix(squint, Color::BLACK),
    }
}

// ---- sledding ----------------------------------------------------------------

/// A wooden sled with red runners curling up at the front (+Z is forward
/// here, rotated to the course by its node).
pub fn sled(trim: Color) -> Mesh3 {
    let wood = lin(0.6, 0.38, 0.2);
    let mut m = Mesh3::new();
    // Slats.
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.13;
        add(
            &mut m,
            &cube(Vec3::new(0.11, 0.04, 1.3), shade(wood, 0.9 + 0.1 * hash(k))),
            at(x, 0.2, -0.05),
        );
    }
    add(
        &mut m,
        &cube(Vec3::new(0.7, 0.05, 0.08), shade(wood, 0.8)),
        at(0.0, 0.17, 0.5),
    );
    add(
        &mut m,
        &cube(Vec3::new(0.7, 0.05, 0.08), shade(wood, 0.8)),
        at(0.0, 0.17, -0.6),
    );
    // Runners: a curl at the front.
    for s in [-1.0f32, 1.0] {
        let mut path = Vec::new();
        for k in 0..=8 {
            path.push(Vec3::new(s * 0.3, 0.03, -0.75 + k as f32 * 0.16));
        }
        for k in 1..=6 {
            let a = k as f32 / 6.0 * PI * 0.85;
            path.push(Vec3::new(
                s * 0.3,
                0.17 - a.cos() * 0.14,
                0.53 + a.sin() * 0.16,
            ));
        }
        add(
            &mut m,
            &sweep(&path, &|_| 0.03, 6, &|_, _| trim),
            Tf3::IDENTITY,
        );
        for z in [-0.45f32, 0.3] {
            add(
                &mut m,
                &cube(Vec3::new(0.04, 0.16, 0.04), shade(trim, 0.7)),
                at(s * 0.3, 0.11, z),
            );
        }
    }
    // The pull rope.
    let rope: Vec<Vec3> = (0..=8)
        .map(|k| {
            let t = k as f32 / 8.0;
            Vec3::new(
                (t - 0.5) * 0.6,
                0.32 - (t * PI).sin() * 0.1,
                0.66 + (t * PI).sin() * 0.12,
            )
        })
        .collect();
    add(
        &mut m,
        &sweep(&rope, &|_| 0.012, 4, &|_, _| lin(0.85, 0.75, 0.55)),
        Tf3::IDENTITY,
    );
    m
}

/// A present: a box with a ribbon and a bow.
pub fn present(k: u32) -> Mesh3 {
    let papers = [
        lin(0.85, 0.1, 0.12),
        lin(0.1, 0.45, 0.25),
        lin(0.15, 0.3, 0.8),
        lin(0.95, 0.75, 0.2),
        lin(0.6, 0.2, 0.7),
    ];
    let ribbons = [
        lin(1.0, 0.85, 0.3),
        lin(0.95, 0.1, 0.12),
        lin(1.0, 0.95, 0.9),
        lin(0.1, 0.5, 0.3),
        lin(1.0, 0.85, 0.3),
    ];
    let (p, r) = (papers[k as usize % 5], ribbons[k as usize % 5]);
    let s = 0.42;
    let mut m = cube(Vec3::splat(s), p);
    add(
        &mut m,
        &cube(Vec3::new(s + 0.01, s + 0.01, 0.07), r),
        Tf3::IDENTITY,
    );
    add(
        &mut m,
        &cube(Vec3::new(0.07, s + 0.01, s + 0.01), r),
        Tf3::IDENTITY,
    );
    for a in [0.6f32, -0.6] {
        let bow = torus(0.07, 0.025, 10, 4, &|_, _| r);
        add(
            &mut m,
            &bow,
            Tf3 {
                pos: Vec3::new(a * 0.1, s * 0.5 + 0.05, 0.0),
                rot: Quat::from_rotation_z(FRAC_PI_2 + a * 0.6) * Quat::from_rotation_x(FRAC_PI_2),
                scale: Vec3::ONE,
            },
        );
    }
    m
}

/// A ramp of packed snow, `w` wide, `len` long, rising to `h` (+Z is
/// downhill: the lip at the front).
pub fn ramp(w: f32, len: f32, h: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let (nx, nz) = (8u32, 8u32);
    for j in 0..=nz {
        let t = j as f32 / nz as f32;
        for i in 0..=nx {
            let u = i as f32 / nx as f32 - 0.5;
            let edge = 1.0 - (u * 2.0).powi(4);
            let y = h * t.powf(1.4) * edge.max(0.0) - 0.05;
            m.vertex(
                Vec3::new(u * w, y, (t - 0.5) * len),
                Vec3::Y,
                Some(Vec2::new(u + 0.5, t)),
                Some(snow()),
            );
        }
    }
    let wr = nx + 1;
    for j in 0..nz {
        for i in 0..nx {
            let (a, b) = (j * wr + i, (j + 1) * wr + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    // The lip: a soft fall back down to the snow.
    let base = m.pos.len() as u32;
    for i in 0..=nx {
        let u = i as f32 / nx as f32 - 0.5;
        let edge = (1.0 - (u * 2.0).powi(4)).max(0.0);
        m.vertex(
            Vec3::new(u * w, h * edge - 0.05, len * 0.5),
            Vec3::Z,
            Some(Vec2::ZERO),
            Some(snow()),
        );
        m.vertex(
            Vec3::new(u * w, -0.05, len * 0.5 + h * 1.2),
            Vec3::Z,
            Some(Vec2::ZERO),
            Some(snow()),
        );
    }
    for i in 0..nx {
        let a = base + i * 2;
        m.idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    m.compute_normals();
    m
}

/// A soft heap of snow (an obstacle on the run: bumping it is a puff).
pub fn snow_heap(seed: u32) -> Mesh3 {
    let m = ball(Vec3::new(0.75, 0.55, 0.65), 12, 7, snow());
    displace(m, |p| {
        (vnoise(p.x * 3.0 + seed as f32, p.z * 3.0 + p.y * 2.0) - 0.5) * 0.25
    })
}

/// The collectible star (faces +Z; it turns).
pub fn gold_star() -> Mesh3 {
    star(0.46, 0.14, lin(1.0, 0.82, 0.3))
}

/// The same star in another colour (two players' own lines).
pub fn tinted_star(c: Color) -> Mesh3 {
    star(0.46, 0.14, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finite(m: &Mesh3) -> bool {
        m.pos
            .iter()
            .chain(m.nrm.iter())
            .all(|p| p.iter().all(|v| v.is_finite()))
            && m.idx.iter().all(|&i| (i as usize) < m.pos.len())
    }

    fn streams(m: &Mesh3) -> bool {
        m.col.len() == m.pos.len() && m.uv.len() == m.pos.len()
    }

    #[test]
    fn every_prop_is_finite_with_full_streams_and_within_its_budget() {
        let p = penguin();
        let pieces: Vec<(&str, Mesh3, usize)> = vec![
            ("house 1", house(7.0, 6.0, 1, 0).body, 2200),
            ("house 2", house(7.5, 6.0, 2, 1).body, 2600),
            ("windows", house(7.5, 6.0, 2, 1).windows, 60),
            ("lamp", lamp_post(), 600),
            ("pine near", pine(6.0, 1.0, 1), 900),
            ("pine far", pine(6.0, 0.0, 1), 450),
            ("big tree", big_tree(), 8000),
            ("bulb", bulb(0.05), 8),
            ("bauble", deco_mesh(Deco::Bauble(0)), 350),
            ("bell", deco_mesh(Deco::Bell), 250),
            ("cane", deco_mesh(Deco::Cane), 400),
            ("tinsel", deco_mesh(Deco::Tinsel), 250),
            ("lights", deco_mesh(Deco::Lights), 700),
            ("star", deco_mesh(Deco::Star), 80),
            ("big snowball", snowball_big(1), 600),
            ("face", snowman_face(), 600),
            ("carrot", carrot(), 80),
            ("buttons", buttons(), 300),
            ("hat", top_hat(), 400),
            ("scarf", scarf(Color::WHITE, Color::BLACK), 400),
            ("arm", stick_arm(), 200),
            ("fort", fort(3.2, 1), 3000),
            ("penguin", p.body, 3500),
            ("flipper", p.flipper, 150),
            ("eyes", p.eyes, 400),
            ("sled", sled(Color::WHITE), 700),
            ("present", present(0), 300),
            ("ramp", ramp(4.0, 3.0, 0.6), 200),
            ("heap", snow_heap(0), 200),
            ("gold star", gold_star(), 80),
            ("wreath", wreath(0.3), 260),
        ];
        for (name, m, max) in pieces {
            assert!(finite(&m), "{name}");
            assert!(streams(&m), "{name}: uv and colour for every vertex");
            assert!(
                tris(&m) <= max,
                "{name}: {} triangles (max {max})",
                tris(&m)
            );
        }
    }

    #[test]
    fn the_tree_narrows_to_its_top() {
        assert!(tree_radius(TREE_BASE) > tree_radius(4.0));
        assert!(tree_radius(4.0) > tree_radius(TREE_TOP));
        let b = tree_bulbs(150);
        assert!(b.windows(2).all(|w| w[1].y + 0.25 >= w[0].y));
        assert!(b.iter().all(|p| p.y > TREE_BASE && p.y < TREE_TOP));
    }
}
