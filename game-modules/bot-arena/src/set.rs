#![allow(dead_code)]
//! The steel pit (Pit Lights): the floor, kerb, polycarbonate walls,
//! lighting truss with haze shafts, the crowd as dark silhouettes in the
//! haze, and the lights. Built once; `apply_tier` switches the costly parts.

use crate::geo::*;
use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Quat, Vec3};

const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;

/// The pit's mesh builders: the lit set, the background (no shadow cast),
/// the glass, the haze shafts (by tier: the first `core` always shown).
#[derive(Default)]
pub struct Set {
    pub world: G,
    pub bg: G,
    pub glass: G,
    pub beams: Vec<(G, [f32; 4])>,
    pub rng_seed: u32,
}

impl Set {
    pub fn new() -> Set {
        Set {
            world: G::new(),
            bg: G::new(),
            glass: G::new(),
            beams: Vec::new(),
            rng_seed: 0x2545_f491,
        }
    }
}

/// A light shaft cone from a lamp at `apex` along `dir`.
pub fn beam(s: &mut Set, apex: Vec3, dir: Vec3, len: f32, r0: f32, r1: f32, col: [f32; 4]) {
    let mut g = G::new();
    let d = dir.normalize();
    let a = d.cross(Vec3::X).normalize_or(Vec3::Z);
    let b = d.cross(a);
    let seg = 16;
    let mut ring = Vec::new();
    for i in 0..=seg {
        let t = i as f32 / seg as f32 * std::f32::consts::TAU;
        let rd = a * t.cos() + b * t.sin();
        let i0 = g.vtx(apex + rd * r0, rd, Vec2::new(t, 0.0), [1.0; 4]);
        let i1 = g.vtx(apex + d * len + rd * r1, rd, Vec2::new(t, 1.0), [1.0; 4]);
        ring.push((i0, i1));
    }
    for i in 0..seg {
        let (a0, a1) = ring[i];
        let (b0, b1) = ring[i + 1];
        g.tri(a0, b0, b1);
        g.tri(a0, b1, a1);
    }
    s.beams.push((g, col));
}

/// A lamp can hanging from a rig, aimed at `target`, with an emissive lens.
pub fn lamp(g: &mut G, at: Vec3, target: Vec3, body: M, lens: M, r: f32) {
    let d = (target - at).normalize();
    let rot = Quat::from_rotation_arc(Vec3::X, d);
    g.at(at, rot, |g| {
        g.cyl_x(r, r * 2.2, 10, r * 0.15, body, body);
        g.at(V(r * 1.11, 0.0, 0.0), Quat::IDENTITY, |g| {
            g.cyl_x(r * 0.82, 0.01, 14, 0.002, lens, lens)
        });
    });
}

/// A box truss from a to b (four chords, zigzag lacing).
pub fn truss(g: &mut G, a: Vec3, b: Vec3, w: f32, mt: M) {
    let d = b - a;
    let len = d.length();
    let f = d / len;
    let s1 = if f.y.abs() > 0.9 {
        Vec3::X
    } else {
        f.cross(Vec3::Y).normalize()
    };
    let s2 = f.cross(s1).normalize();
    let hw = w * 0.5;
    let corners = [
        s1 * hw + s2 * hw,
        s1 * hw - s2 * hw,
        -s1 * hw - s2 * hw,
        -s1 * hw + s2 * hw,
    ];
    for c in corners {
        g.tube(a + c, b + c, w * 0.08, 5, mt);
    }
    let n = (len / w).ceil() as usize;
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        for k in 0..4 {
            let c0 = corners[k];
            let c1 = corners[(k + 1) % 4];
            let (p, q) = if i % 2 == 0 {
                (a + d * t0 + c0, a + d * t1 + c1)
            } else {
                (a + d * t0 + c1, a + d * t1 + c0)
            };
            g.tube(p, q, w * 0.04, 3, mt);
        }
    }
}

/// The arena's walls: posts, kerb, top rail and polycarbonate panels.
pub fn walls(s: &mut Set, half: f32, height: f32, post: M, kerb: M, rail: M) {
    let n = ((half * 2.0) / 2.2).round() as usize;
    for side in 0..4 {
        let rot = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        for i in 0..=n {
            let x = -half + i as f32 * (half * 2.0 / n as f32);
            let p = rot * V(x, height * 0.5, half + 0.12);
            s.world.cbox_r(p, rot, V(0.14, height, 0.14), 0.01, post);
        }
        s.world.cbox_r(
            rot * V(0.0, 0.18, half + 0.1),
            rot,
            V(half * 2.0 + 0.3, 0.36, 0.16),
            0.02,
            kerb,
        );
        s.world.cbox_r(
            rot * V(0.0, height, half + 0.12),
            rot,
            V(half * 2.0 + 0.3, 0.1, 0.18),
            0.015,
            rail,
        );
        // Panels between posts.
        let c = rot * V(0.0, (height + 0.36) * 0.5, half + 0.12);
        let u = rot * V(half + 0.1, 0.0, 0.0);
        let v = V(0.0, (height - 0.36) * 0.5, 0.0);
        s.glass.panel(
            c,
            u,
            v,
            rot * V(0.0, 0.0, -1.0),
            m(0.0, srgb(1.0, 1.0, 1.0)),
        );
    }
}

/// Tiered stands with a crowd kept as atmosphere: dark, varied
/// silhouettes set back in the haze (heights, builds, hats and hoods, some
/// arms up, gaps and empty seats), scattered phone lights, and a few
/// team-colour scarves and flags. Faces are never lit or detailed.
#[allow(clippy::too_many_arguments)]
pub fn crowd(
    g: &mut G,
    rng: &mut Rng,
    half: f32,
    rows: usize,
    sides: &[usize],
    seat: M,
    clothes: &[M],
    skin: &[M],
    glow: M,
    team: &[M],
    lite: bool,
) {
    let seg = if lite { 5 } else { 6 };
    let bev = if lite { 0.0 } else { 1.0 };
    use std::f32::consts::{FRAC_PI_2, PI};
    for &side in sides {
        let rot = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        for r in 0..rows {
            let d = half + 2.6 + r as f32 * 0.9;
            let y = 0.55 + r as f32 * 0.52;
            g.cbox_r(
                rot * V(0.0, y * 0.5, d + 0.1),
                rot,
                V(half * 2.0 + 9.0, y, 0.9),
                0.02,
                seat,
            );
            g.cbox_r(
                rot * V(0.0, y + 0.02, d - 0.35),
                rot,
                V(half * 2.0 + 9.0, 0.04, 0.05),
                0.01,
                m(STEEL, srgb(0.18, 0.18, 0.19)),
            );
            // A dim amber step light along each row: the stands read as
            // tiers of people in the dark, without lighting any face.
            g.cbox_r(
                rot * V(0.0, y - 0.03, d - 0.38),
                rot,
                V(half * 2.0 + 9.0, 0.012, 0.01),
                0.0,
                m(LED, srgb(0.17, 0.11, 0.045)),
            );
            let mut x = -half - 4.2 + rng.r(0.0, 0.5);
            while x < half + 4.2 {
                let rr = &mut *rng;
                x += rr.r(0.36, 0.95);
                // Gaps: empty seats and clumps.
                if rr.f() < 0.22 {
                    x += rr.r(0.0, 0.8);
                    continue;
                }
                let k = rr.r(0.82, 1.15);
                let wide = rr.r(0.85, 1.25);
                let cm = clothes[(rr.f() * clothes.len() as f32) as usize % clothes.len()];
                let sm = skin[(rr.f() * skin.len() as f32) as usize % skin.len()];
                let lean = Quat::from_rotation_y(PI + rr.r(-0.5, 0.5))
                    * Quat::from_rotation_x(rr.r(-0.15, 0.08))
                    * Quat::from_rotation_z(rr.r(-0.08, 0.08));
                let stand = rr.f() < 0.35;
                let up = rr.f() < 0.14;
                let phone = rr.f() < 0.12;
                let hat = rr.f();
                let scarf = rr.f() < 0.06;
                let flag = rr.f() < 0.025;
                let tm = team[(rr.f() * team.len() as f32) as usize % team.len()];
                let dz = rr.r(-0.12, 0.12);
                let lift = if stand {
                    rr.r(0.05, 0.18)
                } else {
                    rr.r(-0.12, 0.0)
                };
                let base = rot * V(x, y + lift, d + 0.05 + dz);
                let o = rot * lean;
                g.at(base, o, |g| {
                    let (tw, th) = (0.12 * k * wide, 0.5 * k);
                    let torso = [
                        Vec2::new(-tw * 0.85, 0.0),
                        Vec2::new(tw * 0.85, 0.0),
                        Vec2::new(tw, th),
                        Vec2::new(-tw, th),
                    ];
                    g.at(Vec3::ZERO, Quat::from_rotation_y(FRAC_PI_2), |g| {
                        g.prism(&torso, 0.34 * k * wide, 0.05 * bev, cm)
                    });
                    let hy = th + 0.16 * k;
                    if hat < 0.2 {
                        // A hood: the head in the coat's colour, a bit bigger.
                        let hood = [
                            Vec2::new(0.001, -0.12),
                            Vec2::new(0.11, -0.03),
                            Vec2::new(0.1, 0.08),
                            Vec2::new(0.001, 0.13),
                        ];
                        g.at(V(0.0, hy, 0.0), Quat::IDENTITY, |g| {
                            g.lathe(&hood, seg, cm, &[])
                        });
                    } else {
                        let head = [
                            Vec2::new(0.001, -0.1),
                            Vec2::new(0.085, -0.04),
                            Vec2::new(0.08, 0.06),
                            Vec2::new(0.001, 0.105),
                        ];
                        g.at(V(0.0, hy, 0.0), Quat::IDENTITY, |g| {
                            g.lathe(&head, seg, sm, &[])
                        });
                        if hat < 0.4 {
                            // A cap or beanie.
                            let cap = [
                                Vec2::new(0.095, 0.0),
                                Vec2::new(0.06, 0.09),
                                Vec2::new(0.001, 0.11),
                            ];
                            g.at(V(0.0, hy + 0.01, 0.0), Quat::IDENTITY, |g| {
                                g.lathe(&cap, seg, cm, &[])
                            });
                        }
                    }
                    for sx in [-1.0f32, 1.0] {
                        if up {
                            g.cbox_r(
                                V(sx * (tw + 0.06), th + 0.2 * k, 0.0),
                                Quat::from_rotation_z(-sx * 0.3),
                                V(0.075, 0.42 * k, 0.075),
                                0.03 * bev,
                                cm,
                            );
                        } else {
                            g.cbox_r(
                                V(sx * (tw + 0.03), th * 0.55, 0.05),
                                Quat::from_rotation_x(0.45) * Quat::from_rotation_z(sx * 0.1),
                                V(0.075, 0.34 * k, 0.075),
                                0.03 * bev,
                                cm,
                            );
                        }
                    }
                    if up && scarf {
                        // A scarf held up between the hands.
                        g.cbox(
                            V(0.0, th + 0.42 * k, 0.0),
                            V(2.0 * tw + 0.25, 0.09, 0.01),
                            0.0,
                            tm,
                        );
                    } else if scarf {
                        g.cbox(V(0.0, th - 0.02, 0.06), V(0.16, 0.06, 0.04), 0.01, tm);
                    }
                    if flag {
                        g.rod(
                            V(tw + 0.05, th * 0.5, 0.05),
                            V(tw + 0.15, th + 0.75, 0.05),
                            0.008,
                            4,
                            m(STEEL, srgb(0.3, 0.3, 0.3)),
                        );
                        g.cbox_r(
                            V(tw + 0.32, th + 0.62, 0.05),
                            Quat::from_rotation_z(-0.12),
                            V(0.34, 0.22, 0.008),
                            0.0,
                            tm,
                        );
                    }
                    if phone {
                        g.cbox(
                            V(rr_side(hat), th * 0.85, 0.2),
                            V(0.05, 0.09, 0.01),
                            0.0,
                            glow,
                        );
                    }
                });
            }
        }
    }
}

fn rr_side(h: f32) -> f32 {
    if h > 0.6 { 0.06 } else { -0.06 }
}
