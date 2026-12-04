//! The camp's props, modelled in code in the Northern Pine look of the
//! accepted reference: faceted pines and boulders (crisp low-poly planes,
//! soft realistic light), canvas tents, a stone fire ring and its fire
//! lay, logs, the chopping blocks, the dock, the ranger hat and the
//! kingfisher. The reference's own modelled props (canoe, paddle, axe, log
//! halves, rod) come from objs.rs.

use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Vec2, mix};

use crate::mesh::*;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Pine greens (the reference's): the shade and the sunlit side.
pub fn pine_dark() -> Color {
    lin(0.11, 0.25, 0.15)
}
pub fn pine_light() -> Color {
    lin(0.24, 0.42, 0.22)
}
pub fn bark_brown() -> Color {
    lin(0.36, 0.22, 0.13)
}
pub fn rock_grey() -> Color {
    lin(0.42, 0.42, 0.4)
}
pub fn grass() -> Color {
    lin(0.42, 0.55, 0.26)
}

/// A pine `height` m tall (base at y = 0): a trunk and 3 or 4 tiers of
/// seven-sided cones, faceted, each tier darker underneath.
pub fn pine(height: f32, seed: u32) -> Mesh3 {
    let tiers = 3 + (seed % 2);
    let mut m = Mesh3::new();
    add(
        &mut m,
        &tube(height * 0.04, height * 0.3, 6, bark_brown()),
        Tf3::IDENTITY,
    );
    let tint = 0.85 + hash(seed * 3 + 1) * 0.3;
    for k in 0..tiers {
        let t0 = k as f32 / tiers as f32;
        let y0 = height * (0.2 + t0 * 0.58);
        let r = height * 0.3 * (1.0 - t0 * 0.62);
        let hh = height * (0.42 - t0 * 0.08);
        let segs = 7;
        let ph = hash(seed * 7 + k) * TAU;
        let mut tier = Mesh3::new();
        let tip = tier.vertex(
            Vec3::new(0.0, y0 + hh, 0.0),
            Vec3::Y,
            None,
            Some(pine_light()),
        );
        for i in 0..segs {
            let a = i as f32 / segs as f32 * TAU + ph;
            let rr = r * (0.9 + hash(seed * 31 + k * 7 + i) * 0.22);
            let c = mix(
                pine_dark(),
                pine_light(),
                0.35 + 0.4 * (0.5 + 0.5 * (a * 2.0).sin()),
            );
            tier.vertex(
                Vec3::new(a.cos() * rr, y0 - hh * 0.05 * hash(i + k), a.sin() * rr),
                Vec3::Y,
                None,
                Some(shade(c, tint)),
            );
        }
        let under = tier.vertex(
            Vec3::new(0.0, y0 + hh * 0.12, 0.0),
            Vec3::NEG_Y,
            None,
            Some(shade(pine_dark(), 0.6)),
        );
        for i in 0..segs {
            let (a, b) = (1 + i, 1 + (i + 1) % segs);
            tier.tri(tip, b, a);
            tier.tri(under, a, b);
        }
        add(&mut m, &tier, Tf3::IDENTITY);
    }
    facet(&m)
}

fn shade(c: Color, k: f32) -> Color {
    dadtainment_sdk::shade(c, k)
}

/// A boulder about `r` m across its middle, sitting in the water or on the
/// ground (flattened underneath), faceted grey with a mossy top.
pub fn boulder(r: f32, seed: u32) -> Mesh3 {
    let mut m = ball(Vec3::new(r, r * 0.72, r * 0.9), 8, 5, rock_grey());
    for p in m.pos.iter_mut() {
        let v = Vec3::from(*p);
        let n = vnoise(
            v.x * 2.3 / r + seed as f32 * 3.1,
            v.z * 2.3 / r + v.y * 1.7 / r,
        ) - 0.5;
        let k = 1.0 + n * 0.35;
        let y = if v.y < -r * 0.15 {
            -r * 0.15 + (v.y + r * 0.15) * 0.3
        } else {
            v.y
        };
        *p = [v.x * k, y * (1.0 + n * 0.2), v.z * k];
    }
    m.compute_normals();
    let m = paint(m, |p, n, _| {
        let moss = smoothstep(0.55, 0.9, n.y) * (0.4 + 0.6 * vnoise(p.x * 3.0, p.z * 3.0));
        let g = 0.85 + 0.25 * vnoise(p.x * 5.0 + 7.0, p.y * 5.0);
        mix(shade(rock_grey(), g), lin(0.36, 0.43, 0.24), moss * 0.6)
    });
    facet(&m)
}

/// A canvas A-frame tent (door towards +Z), `c` its canvas, on y = 0.
pub fn tent(c: Color, fly: Color) -> Mesh3 {
    let (w, d, h) = (2.2f32, 2.6f32, 1.55f32);
    let mut m = Mesh3::new();
    // Two roof slopes (the fly), slightly bowed, as quads.
    for side in [-1.0f32, 1.0] {
        let a = Vec3::new(0.0, h, -d * 0.5);
        let b = Vec3::new(0.0, h, d * 0.5);
        let cc = Vec3::new(side * w * 0.5, 0.0, d * 0.55);
        let dd = Vec3::new(side * w * 0.5, 0.0, -d * 0.55);
        let n = (b - a).cross(cc - a).normalize() * -side;
        let col = if side > 0.0 { fly } else { shade(fly, 0.88) };
        let i = m.vertex(a, n, Some(Vec2::new(0.0, 0.0)), Some(col));
        m.vertex(b, n, Some(Vec2::new(1.0, 0.0)), Some(col));
        m.vertex(cc, n, Some(Vec2::new(1.0, 1.0)), Some(col));
        m.vertex(dd, n, Some(Vec2::new(0.0, 1.0)), Some(col));
        if side > 0.0 {
            m.idx.extend([i, i + 2, i + 1, i, i + 3, i + 2]);
        } else {
            m.idx.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
    }
    // The back wall and the front with its door (a dark opening).
    for (z, front) in [(-d * 0.5, false), (d * 0.5, true)] {
        let n = if front { Vec3::Z } else { Vec3::NEG_Z };
        let col = shade(c, 0.95);
        let a = m.vertex(Vec3::new(-w * 0.47, 0.0, z), n, None, Some(col));
        let b = m.vertex(Vec3::new(w * 0.47, 0.0, z), n, None, Some(col));
        let t = m.vertex(Vec3::new(0.0, h * 0.98, z), n, None, Some(col));
        if front {
            m.tri(a, b, t)
        } else {
            m.tri(a, t, b)
        }
        if front {
            let dk = lin(0.08, 0.07, 0.06);
            let a = m.vertex(Vec3::new(-w * 0.2, 0.0, z + 0.01), n, None, Some(dk));
            let b = m.vertex(Vec3::new(w * 0.2, 0.0, z + 0.01), n, None, Some(dk));
            let t = m.vertex(Vec3::new(0.0, h * 0.7, z + 0.01), n, None, Some(dk));
            m.tri(a, b, t);
        }
    }
    // A ridge pole sticking out, guy lines' pegs.
    add(
        &mut m,
        &tube(0.025, d + 0.5, 6, lin(0.45, 0.32, 0.2)),
        Tf3 {
            pos: Vec3::new(0.0, h + 0.02, -(d + 0.5) * 0.5),
            rot: Quat::from_rotation_x(FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    for (x, z) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        add(
            &mut m,
            &tube(0.02, 0.15, 4, lin(0.5, 0.4, 0.3)),
            Tf3::at(x * (w * 0.5 + 0.35), 0.0, z * (d * 0.5 + 0.2)),
        );
    }
    m
}

/// The stone ring round the fire (centre at the origin), with ash inside.
pub fn fire_ring() -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..10u32 {
        let a = i as f32 / 10.0 * TAU + hash(i) * 0.2;
        let r = 0.72 + hash(i + 40) * 0.06;
        let s = boulder(0.19 + hash(i + 9) * 0.06, i + 3);
        add(
            &mut m,
            &s,
            Tf3 {
                pos: Vec3::new(a.cos() * r, 0.04, a.sin() * r),
                rot: Quat::from_rotation_y(a),
                scale: Vec3::ONE,
            },
        );
    }
    let ash = paint(
        fix(
            lathe(&[(0.0, 0.03), (0.66, 0.01)], 18, |_, _| {
                lin(0.2, 0.19, 0.18)
            }),
            Color::WHITE,
        ),
        |p, _, c| shade(c, 0.7 + 0.5 * vnoise(p.x * 6.0, p.z * 6.0)),
    );
    add(&mut m, &ash, Tf3::IDENTITY);
    m
}

/// The fire lay: a teepee of sticks over a tinder nest (the tinder in its
/// own mesh, which glows when it catches).
pub fn teepee(n: u32, lean: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + 0.3;
        let foot = Vec3::new(a.cos() * 0.34, 0.0, a.sin() * 0.34);
        let top = Vec3::new(a.cos() * 0.03, 0.62 * lean, a.sin() * 0.03);
        let s = sweep(
            &[foot, foot.lerp(top, 0.5) + Vec3::new(0.0, 0.0, 0.01), top],
            &|t| 0.026 * (1.0 - t * 0.35),
            5,
            &|t, _| mix(lin(0.42, 0.3, 0.2), lin(0.55, 0.42, 0.3), t),
        );
        add(&mut m, &s, Tf3::IDENTITY);
    }
    m
}

/// The tinder nest (dry grass), in the fire lay's middle.
pub fn tinder() -> Mesh3 {
    let m = ball(Vec3::new(0.14, 0.07, 0.14), 8, 4, lin(0.8, 0.68, 0.42));
    let m = paint(m, |p, _, c| {
        shade(c, 0.8 + 0.4 * vnoise(p.x * 30.0, p.z * 30.0))
    });
    facet(&m)
}

/// A kindling stick (along +Y from its foot), placed one at a time.
pub fn kindling() -> Mesh3 {
    sweep(
        &[
            Vec3::ZERO,
            Vec3::new(0.0, 0.3, 0.01),
            Vec3::new(0.0, 0.55, 0.0),
        ],
        &|t| 0.018 * (1.0 - t * 0.3),
        5,
        &|t, _| mix(lin(0.5, 0.36, 0.24), lin(0.62, 0.48, 0.34), t),
    )
}

/// A log lying along X (`len` long, radius `r`), bark brown with pale ends.
pub fn log(len: f32, r: f32, seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let body = lathe(
        &[
            (0.0, 0.0),
            (r, 0.0),
            (r * 1.02, len * 0.5),
            (r, len),
            (0.0, len),
        ],
        12,
        |t, a| {
            if !(0.02..=0.98).contains(&t) {
                lin(0.78, 0.62, 0.42)
            } else {
                shade(
                    bark_brown(),
                    0.8 + 0.35 * vnoise(a * 3.0 + seed as f32, t * 9.0),
                )
            }
        },
    );
    add(
        &mut m,
        &body,
        Tf3 {
            pos: Vec3::new(-len * 0.5, r, 0.0),
            rot: Quat::from_rotation_z(-FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    m
}

/// The woodpile: logs stacked three, two, one, along X.
pub fn woodpile() -> Mesh3 {
    let mut m = Mesh3::new();
    let r = 0.14;
    let mut k = 0;
    for (row, n) in [(0, 4), (1, 3), (2, 2)] {
        for i in 0..n {
            k += 1;
            let z = (i as f32 - (n as f32 - 1.0) * 0.5) * r * 2.05;
            add(
                &mut m,
                &log(1.1 + hash(k) * 0.15, r, k),
                Tf3 {
                    pos: Vec3::new(hash(k + 5) * 0.08, row as f32 * r * 1.75, z),
                    rot: Quat::from_rotation_y(FRAC_PI_2),
                    scale: Vec3::ONE,
                },
            );
        }
    }
    m
}

/// A short round (a log end) standing up: bark round its side (uv for the
/// bark texture), its top a disc (uv for the end grain). (side, top).
pub fn round(r: f32, h: f32) -> (Mesh3, Mesh3) {
    let segs = 18;
    let mut side = Mesh3::new();
    for j in 0..2 {
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let rr = r * (1.0 + 0.03 * (a * 5.0).sin());
            side.vertex(
                Vec3::new(a.cos() * rr, h * j as f32, a.sin() * rr),
                Vec3::new(a.cos(), 0.0, a.sin()),
                Some(Vec2::new(i as f32 / segs as f32 * 2.0, 1.0 - j as f32)),
                Some(Color::WHITE),
            );
        }
    }
    let w = segs + 1;
    for i in 0..segs {
        side.idx.extend([i, w + i + 1, i + 1, i, w + i, w + i + 1]);
    }
    let mut top = Mesh3::new();
    let c = top.vertex(
        Vec3::new(0.0, h, 0.0),
        Vec3::Y,
        Some(Vec2::splat(0.5)),
        Some(Color::WHITE),
    );
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * TAU;
        let rr = r * (1.0 + 0.03 * (a * 5.0).sin());
        top.vertex(
            Vec3::new(a.cos() * rr, h, a.sin() * rr),
            Vec3::Y,
            Some(Vec2::new(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())),
            Some(Color::WHITE),
        );
    }
    for i in 0..segs {
        top.tri(c, 2 + i, 1 + i);
    }
    (side, top)
}

/// The dock: a plank deck on posts, from the shore (z = 0) out along -Z.
pub fn dock(len: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = (len / 0.22) as u32;
    for i in 0..n {
        let z = -(i as f32 + 0.5) * 0.22;
        let c = shade(lin(0.55, 0.4, 0.27), 0.85 + 0.3 * hash(i));
        add(
            &mut m,
            &cube(Vec3::new(1.6, 0.06, 0.2), c),
            Tf3::at(0.0, 0.5, z),
        );
    }
    for i in 0..=(len / 1.8) as u32 {
        for x in [-0.72f32, 0.72] {
            add(
                &mut m,
                &tube(0.07, 1.6, 6, lin(0.32, 0.23, 0.16)),
                Tf3::at(x, -1.1, -(i as f32) * 1.8 - 0.2),
            );
        }
    }
    m
}

/// A lookout flag on a pole (the flag along +X).
pub fn flag(c: Color) -> Mesh3 {
    let mut m = tube(0.04, 3.2, 6, lin(0.5, 0.42, 0.34));
    let a = m.vertex(Vec3::new(0.0, 3.1, 0.0), Vec3::Z, None, Some(c));
    let b = m.vertex(Vec3::new(0.9, 2.85, 0.0), Vec3::Z, None, Some(c));
    let d = m.vertex(Vec3::new(0.0, 2.6, 0.0), Vec3::Z, None, Some(c));
    m.tri(a, d, b);
    m.tri(a, b, d);
    m
}

/// The ranger hat: a tan felt crown with a pinched top and a wide flat
/// brim, a band in the player's colour. Its origin is the head's centre;
/// it sits on the crown of the head.
pub fn ranger_hat(band: Color) -> Mesh3 {
    let felt = lin(0.78, 0.62, 0.4);
    let mut m = Mesh3::new();
    let brim = lathe(
        &[(0.0, 0.0), (0.2, 0.0), (0.205, 0.012), (0.0, 0.016)],
        20,
        |_, _| shade(felt, 0.92),
    );
    add(&mut m, &brim, Tf3::IDENTITY);
    let crown = lathe(
        &[
            (0.115, 0.0),
            (0.112, 0.06),
            (0.098, 0.105),
            (0.05, 0.13),
            (0.0, 0.122),
        ],
        16,
        |t, _| shade(felt, 1.0 - t * 0.08),
    );
    // The pinch: four dents round the top (the "Montana peak").
    let crown = displace(crown, |p| {
        let a = p.z.atan2(p.x);
        -((a * 2.0).cos().abs() * 0.012) * smoothstep(0.06, 0.12, p.y)
    });
    add(&mut m, &crown, Tf3::at(0.0, 0.004, 0.0));
    let ring = lathe(&[(0.117, 0.0), (0.116, 0.032)], 16, |_, _| band);
    add(&mut m, &ring, Tf3::at(0.0, 0.01, 0.0));
    m
}

/// The kingfisher that flies ahead (beak along -Z): blue back, orange
/// breast. Its wings come separately (they flap).
pub fn kingfisher() -> (Mesh3, Mesh3) {
    let blue = lin(0.1, 0.45, 0.85);
    let mut body = ball(Vec3::new(0.06, 0.06, 0.12), 8, 5, blue);
    body = paint(
        body,
        |p, _, c| if p.y < -0.01 { lin(0.95, 0.5, 0.15) } else { c },
    );
    let mut m = Mesh3::new();
    add(&mut m, &body, Tf3::IDENTITY);
    add(
        &mut m,
        &ball(Vec3::splat(0.05), 8, 5, blue),
        Tf3::at(0.0, 0.04, -0.11),
    );
    add(
        &mut m,
        &lathe(&[(0.012, 0.0), (0.0, 0.09)], 5, |_, _| lin(0.1, 0.08, 0.08)),
        Tf3 {
            pos: Vec3::new(0.0, 0.04, -0.15),
            rot: Quat::from_rotation_x(-FRAC_PI_2),
            scale: Vec3::ONE,
        },
    );
    add(
        &mut m,
        &ball(Vec3::new(0.03, 0.015, 0.08), 5, 3, blue),
        Tf3::at(0.0, 0.0, 0.14),
    );
    let mut wing = Mesh3::new();
    let a = wing.vertex(
        Vec3::new(0.0, 0.0, -0.05),
        Vec3::Y,
        None,
        Some(lin(0.05, 0.35, 0.75)),
    );
    let b = wing.vertex(
        Vec3::new(0.2, 0.0, 0.02),
        Vec3::Y,
        None,
        Some(lin(0.05, 0.35, 0.75)),
    );
    let c = wing.vertex(
        Vec3::new(0.0, 0.0, 0.07),
        Vec3::Y,
        None,
        Some(lin(0.05, 0.35, 0.75)),
    );
    wing.tri(a, c, b);
    wing.tri(a, b, c);
    (facet(&m), wing)
}

/// A marshmallow (axis along +Y, centred): uv.x round it, uv.y along it.
pub fn marshmallow() -> Mesh3 {
    let (r, h) = (0.042f32, 0.07f32);
    let segs = 16;
    let prof = [
        (0.0, -h * 0.5),
        (r * 0.8, -h * 0.5),
        (r, -h * 0.4),
        (r, h * 0.4),
        (r * 0.8, h * 0.5),
        (0.0, h * 0.5),
    ];
    let mut m = Mesh3::new();
    for (j, &(rr, y)) in prof.iter().enumerate() {
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            m.vertex(
                Vec3::new(a.cos() * rr, y, a.sin() * rr),
                Vec3::Y,
                Some(Vec2::new(
                    i as f32 / segs as f32,
                    j as f32 / (prof.len() - 1) as f32,
                )),
                Some(Color::WHITE),
            );
        }
    }
    let w = segs + 1;
    for j in 0..(prof.len() as u32 - 1) {
        for i in 0..segs {
            let (a, b) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m.compute_normals();
    m
}

/// A thin stick 1 m long along +Y from its foot (scaled to length).
pub fn stick(r: f32, c: Color) -> Mesh3 {
    tube(r, 1.0, 6, c)
}

/// A glowing guide dot (flat disc on the water).
pub fn dot(r: f32) -> Mesh3 {
    lathe(&[(0.0, 0.01), (r, 0.0)], 12, |_, _| Color::WHITE)
}

/// A flat quad on the ground (XZ), uv 0..1 (v along +Z).
pub fn flat_quad() -> Mesh3 {
    let mut m = Mesh3::new();
    for (x, z) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        m.vertex(
            Vec3::new(x, 0.0, z),
            Vec3::Y,
            Some(Vec2::new(x + 0.5, z + 0.5)),
            Some(Color::WHITE),
        );
    }
    m.idx.extend([0, 2, 1, 0, 3, 2]);
    m
}

/// A camera-facing card's quad (uv 0..1, v down), for halos and flames.
pub fn card() -> Mesh3 {
    fix(Mesh3::quad(1.0, 1.0), Color::WHITE)
}

/// The rainbow: a half ring in the XY plane (radius `r`, band `w`), uv.x
/// along it, uv.y across (0 inside).
pub fn rainbow(r: f32, w: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = 40;
    for i in 0..=n {
        let a = i as f32 / n as f32 * PI;
        for (j, rr) in [(0.0, r), (1.0, r + w)] {
            m.vertex(
                Vec3::new(-a.cos() * rr, a.sin() * rr, 0.0),
                Vec3::Z,
                Some(Vec2::new(i as f32 / n as f32, j)),
                Some(Color::WHITE),
            );
        }
    }
    for i in 0..n as u32 {
        let a = i * 2;
        m.idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    m
}

/// A deer (standing, facing -Z), low-poly, for the riverbank.
pub fn deer() -> Mesh3 {
    let fur = lin(0.55, 0.36, 0.2);
    let pale = lin(0.85, 0.75, 0.6);
    let mut m = Mesh3::new();
    add(
        &mut m,
        &ball(Vec3::new(0.22, 0.24, 0.55), 8, 5, fur),
        Tf3::at(0.0, 0.95, 0.0),
    );
    add(
        &mut m,
        &ball(Vec3::new(0.17, 0.12, 0.2), 6, 4, pale),
        Tf3::at(0.0, 0.83, 0.1),
    );
    // The neck down to the water, the head drinking.
    add(
        &mut m,
        &sweep(
            &[
                Vec3::new(0.0, 1.05, -0.45),
                Vec3::new(0.0, 0.9, -0.7),
                Vec3::new(0.0, 0.55, -0.85),
            ],
            &|t| 0.1 - t * 0.03,
            6,
            &|_, _| fur,
        ),
        Tf3::IDENTITY,
    );
    add(
        &mut m,
        &ball(Vec3::new(0.08, 0.08, 0.15), 6, 4, fur),
        Tf3::at(0.0, 0.5, -0.92),
    );
    for (x, z) in [
        (-0.13f32, -0.38f32),
        (0.13, -0.38),
        (-0.13, 0.4),
        (0.13, 0.4),
    ] {
        add(
            &mut m,
            &tube(0.035, 0.85, 5, shade(fur, 0.8)),
            Tf3::at(x, 0.0, z),
        );
    }
    add(
        &mut m,
        &ball(Vec3::new(0.06, 0.08, 0.04), 5, 3, pale),
        Tf3::at(0.0, 1.05, 0.55),
    );
    facet(&m)
}

/// A stand of reeds and grass tufts round a point (for banks and shores).
pub fn reeds(seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    for i in 0..9u32 {
        let a = hash(seed * 13 + i) * TAU;
        let r = hash(seed * 7 + i) * 0.5;
        let h = 0.5 + hash(seed + i * 3) * 0.6;
        let foot = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let lean = Vec3::new(hash(i + 50) - 0.5, 0.0, hash(i + 80) - 0.5) * 0.25;
        let s = sweep(
            &[
                foot,
                foot + Vec3::Y * h * 0.5 + lean * 0.3,
                foot + Vec3::Y * h + lean,
            ],
            &|t| 0.018 * (1.0 - t),
            3,
            &|t, _| mix(lin(0.3, 0.42, 0.18), lin(0.62, 0.62, 0.32), t),
        );
        add(&mut m, &s, Tf3::IDENTITY);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_are_whole_meshes() {
        let mut all = vec![
            pine(8.0, 3),
            boulder(0.7, 2),
            tent(lin(0.8, 0.5, 0.2), lin(0.3, 0.5, 0.3)),
            fire_ring(),
            teepee(6, 1.0),
            tinder(),
            kindling(),
            log(1.2, 0.15, 1),
            woodpile(),
            dock(8.0),
            flag(lin(1.0, 0.5, 0.2)),
            ranger_hat(lin(1.0, 0.1, 0.1)),
            marshmallow(),
            stick(0.01, Color::WHITE),
            dot(0.2),
            flat_quad(),
            card(),
            rainbow(3.0, 0.6),
            deer(),
            reeds(1),
        ];
        let (a, b) = round(0.3, 0.45);
        all.push(a);
        all.push(b);
        let (k, w) = kingfisher();
        all.push(k);
        all.push(w);
        for m in all {
            let m = fix(m, Color::WHITE);
            assert!(!m.idx.is_empty());
            assert_eq!(m.col.len(), m.pos.len());
            assert_eq!(m.uv.len(), m.pos.len());
            assert_eq!(m.nrm.len(), m.pos.len());
            assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
            assert!(
                m.pos
                    .iter()
                    .chain(m.nrm.iter())
                    .all(|p| p.iter().all(|v| v.is_finite()))
            );
        }
    }
}
