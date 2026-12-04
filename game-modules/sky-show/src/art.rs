//! The scene's meshes, all built in code on the title screen: the sky
//! dome, the shores (a fan of ground round the camera, fine near and
//! coarse far), the trees, each place's town and boats, the jetty, the
//! barges, and the fireworks' sprite meshes.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Tf3, Vec3};

use crate::place::{self, CAMERA, DECK, JETTY_BACK, JETTY_FRONT, JETTY_HALF, Place, Rand};

pub fn lin(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

fn rgba(c: Vec3, a: f32) -> [f32; 4] {
    [c.x, c.y, c.z, a]
}

/// The town shader's face classes (the vertex colour's alpha).
fn windows(seed: f32) -> f32 {
    0.3 * seed.clamp(0.0, 0.99)
}
fn plain(seed: f32) -> f32 {
    0.34 + 0.3 * seed.clamp(0.0, 0.99)
}
fn roof(seed: f32) -> f32 {
    0.7 + 0.29 * seed.clamp(0.0, 0.99)
}

/// A flat quad from four corners (counter-clockwise seen from its front),
/// uvs given, one colour.
fn quad(m: &mut Mesh3, p: [Vec3; 4], uv: [Vec2; 4], col: [f32; 4]) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
    let b = m.pos.len() as u32;
    for k in 0..4 {
        m.pos.push(p[k].to_array());
        m.nrm.push(n.to_array());
        m.uv.push(uv[k].to_array());
        m.col.push(col);
    }
    m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
}

fn tri(m: &mut Mesh3, p: [Vec3; 3], uv: [Vec2; 3], col: [f32; 4]) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
    let b = m.pos.len() as u32;
    for k in 0..3 {
        m.pos.push(p[k].to_array());
        m.nrm.push(n.to_array());
        m.uv.push(uv[k].to_array());
        m.col.push(col);
    }
    m.idx.extend([b, b + 1, b + 2]);
}

/// The sky: a big sphere round the camera (beyond the far mountains).
pub fn sky() -> Mesh3 {
    Mesh3::sphere(9000.0, 48, 24)
}

/// The shores: a fan of ground in front of the camera, its rings spaced
/// further apart with distance (fine at the water's edge, coarse at the
/// mountains), heights from the place.
pub fn terrain(place: Place) -> Mesh3 {
    let (na, nr) = (150usize, 112usize);
    let mut m = Mesh3::new();
    for j in 0..nr {
        let r = 30.0 * (6500.0f32 / 30.0).powf(j as f32 / (nr - 1) as f32);
        for i in 0..na {
            let a = (-72.0 + 144.0 * i as f32 / (na - 1) as f32).to_radians();
            let x = CAMERA.x + r * a.sin();
            let z = CAMERA.z - r * a.cos();
            let y = place.height(x, z).max(-4.0);
            m.pos.push([x, y, z]);
            m.uv.push([x, z]);
        }
    }
    for j in 0..nr - 1 {
        for i in 0..na - 1 {
            let a = (j * na + i) as u32;
            let b = a + na as u32;
            // Counter-clockwise seen from above (the front face).
            m.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    // Normals from the grid itself (smooth at every distance: a point's
    // own slope would be noisy where the rings are far apart).
    m.compute_normals();
    for n in &mut m.nrm {
        if n[1] < 0.0 {
            *n = [-n[0], -n[1], -n[2]];
        }
    }
    m
}

/// Trees on the shores: dark pines (and rounder ones by the lake), more of
/// them near the water, none in the town. `share` thins them (the tier).
pub fn trees(place: Place, share: f32) -> Mesh3 {
    let mut r = Rand::new(place.seed() * 7 + 3);
    let target = (match place {
        Place::Lake => 1100.0,
        Place::Harbour => 650.0,
        Place::Mountains => 1600.0,
    } * share) as usize;
    let mut m = Mesh3::new();
    let mut placed = 0;
    let mut tries = 0;
    while placed < target && tries < target * 40 {
        tries += 1;
        // Mostly near the water: the distance inland is skewed small.
        let a = r.range(-68.0, 68.0).to_radians();
        let shore = place.shore_z(CAMERA.x + a.sin() * 300.0);
        let s = 4.0 + 1100.0 * r.f().powf(2.2);
        let reach = (CAMERA.z - shore + s) / a.cos().max(0.2);
        let x = CAMERA.x + reach * a.sin();
        let z = CAMERA.z - reach * a.cos();
        if place.inland(x, z) < 3.0 || place.town(x, z) > 0.2 {
            continue;
        }
        let y = place.height(x, z);
        if y < 0.6 || place.normal(x, z).y < 0.72 || y > 600.0 {
            continue;
        }
        // Clumps: a noise mask, denser in the mountains.
        let mask = place::fbm(x / 140.0, z / 140.0, 3, place.seed() + 9);
        if mask
            < if place == Place::Mountains {
                0.38
            } else {
                0.45
            }
        {
            continue;
        }
        let pine = place != Place::Lake || r.f() < 0.55;
        let h = r.range(11.0, 22.0) * if pine { 1.0 } else { 0.8 };
        let rad = h * if pine {
            r.range(0.2, 0.26)
        } else {
            r.range(0.32, 0.4)
        };
        let green = lin(0.6 + 0.4 * r.f(), 0.85 + 0.3 * r.f(), 0.7 + 0.3 * r.f());
        cone(
            &mut m,
            Vec3::new(x, y - 1.0, z),
            h,
            rad,
            if pine { 7 } else { 8 },
            green,
            if pine { 0.12 } else { 0.35 },
        );
        placed += 1;
    }
    m
}

/// One tree: a cone on a short trunk (`belly` lifts its widest part).
fn cone(m: &mut Mesh3, base: Vec3, h: f32, rad: f32, sides: u32, col: Vec3, belly: f32) {
    let b = m.pos.len() as u32;
    let apex = base + Vec3::Y * h;
    let ring_y = h * (0.12 + belly * 0.3);
    m.pos.push(apex.to_array());
    m.nrm.push([0.0, 1.0, 0.0]);
    m.uv.push([0.5, 0.0]);
    m.col.push(rgba(col, 1.0));
    for k in 0..sides {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let p = base + d * rad + Vec3::Y * ring_y;
        let n = (d * (h - ring_y) + Vec3::Y * rad).normalize();
        m.pos.push(p.to_array());
        m.nrm.push(n.to_array());
        m.uv.push([k as f32 / sides as f32, 1.0]);
        m.col.push(rgba(col * 0.8, 0.0));
    }
    for k in 0..sides {
        let (p, q) = (b + 1 + k, b + 1 + (k + 1) % sides);
        m.idx.extend([b, q, p]);
    }
}

/// A house: walls to `eave`, a gable roof `pitch` high with its ridge
/// along the front (or, `gable_front`, running back from it), turned to
/// face `yaw` (0: facing +Z, the jetty).
#[allow(clippy::too_many_arguments)]
fn house(
    m: &mut Mesh3,
    at: Vec3,
    yaw: f32,
    w: f32,
    d: f32,
    eave: f32,
    pitch: f32,
    wall: Vec3,
    roof_col: Vec3,
    seed: f32,
    gable_front: bool,
) {
    let q = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + q * Vec3::new(x, y, z);
    let (hw, hd) = (w * 0.5, d * 0.5);
    let wcol = rgba(wall, windows(seed));
    let pcol = rgba(wall * 0.9, plain(seed));
    let rcol = rgba(roof_col, roof(seed));
    let low = -3.0;
    // Walls (uv: metres along, up).
    let wall_face = |m: &mut Mesh3, a: Vec3, b: Vec3, len: f32, top: f32, col: [f32; 4]| {
        quad(
            m,
            [
                a + Vec3::Y * low,
                b + Vec3::Y * low,
                b + Vec3::Y * top,
                a + Vec3::Y * top,
            ],
            [
                Vec2::new(0.0, low),
                Vec2::new(len, low),
                Vec2::new(len, top),
                Vec2::new(0.0, top),
            ],
            col,
        );
    };
    let c = [
        p(-hw, 0.0, hd),
        p(hw, 0.0, hd),
        p(hw, 0.0, -hd),
        p(-hw, 0.0, -hd),
    ];
    let base = |v: Vec3| Vec3::new(v.x, at.y, v.z);
    wall_face(m, base(c[0]), base(c[1]), w, eave, wcol);
    wall_face(
        m,
        base(c[1]),
        base(c[2]),
        d,
        eave,
        if gable_front { pcol } else { wcol },
    );
    wall_face(m, base(c[2]), base(c[3]), w, eave, wcol);
    wall_face(
        m,
        base(c[3]),
        base(c[0]),
        d,
        eave,
        if gable_front { pcol } else { wcol },
    );
    let o = 0.4;
    if gable_front {
        // The ridge runs back from the front: gables front and back.
        let r0 = p(0.0, eave + pitch, hd + o);
        let r1 = p(0.0, eave + pitch, -hd - o);
        quad(
            m,
            [
                p(-hw - o, eave - 0.3, hd + o),
                r0,
                r1,
                p(-hw - o, eave - 0.3, -hd - o),
            ],
            [
                Vec2::ZERO,
                Vec2::new(0.0, 1.0),
                Vec2::ONE,
                Vec2::new(1.0, 0.0),
            ],
            rcol,
        );
        quad(
            m,
            [
                p(hw + o, eave - 0.3, -hd - o),
                r1,
                r0,
                p(hw + o, eave - 0.3, hd + o),
            ],
            [
                Vec2::ZERO,
                Vec2::new(0.0, 1.0),
                Vec2::ONE,
                Vec2::new(1.0, 0.0),
            ],
            rcol,
        );
        tri(
            m,
            [p(-hw, eave, hd), p(hw, eave, hd), p(0.0, eave + pitch, hd)],
            [
                Vec2::new(0.0, eave),
                Vec2::new(w, eave),
                Vec2::new(hw, eave + pitch),
            ],
            wcol,
        );
        tri(
            m,
            [
                p(hw, eave, -hd),
                p(-hw, eave, -hd),
                p(0.0, eave + pitch, -hd),
            ],
            [
                Vec2::new(0.0, eave),
                Vec2::new(w, eave),
                Vec2::new(hw, eave + pitch),
            ],
            pcol,
        );
    } else {
        let r0 = p(-hw - o, eave + pitch, 0.0);
        let r1 = p(hw + o, eave + pitch, 0.0);
        quad(
            m,
            [
                p(-hw - o, eave - 0.3, hd + o),
                p(hw + o, eave - 0.3, hd + o),
                r1,
                r0,
            ],
            [
                Vec2::ZERO,
                Vec2::new(1.0, 0.0),
                Vec2::ONE,
                Vec2::new(0.0, 1.0),
            ],
            rcol,
        );
        quad(
            m,
            [
                p(hw + o, eave - 0.3, -hd - o),
                p(-hw - o, eave - 0.3, -hd - o),
                r0,
                r1,
            ],
            [
                Vec2::ZERO,
                Vec2::new(1.0, 0.0),
                Vec2::ONE,
                Vec2::new(0.0, 1.0),
            ],
            rcol,
        );
        tri(
            m,
            [
                p(-hw, eave, -hd),
                p(-hw, eave, hd),
                p(-hw, eave + pitch, 0.0),
            ],
            [Vec2::ZERO; 3],
            pcol,
        );
        tri(
            m,
            [p(hw, eave, hd), p(hw, eave, -hd), p(hw, eave + pitch, 0.0)],
            [Vec2::ZERO; 3],
            pcol,
        );
    }
}

/// A pyramid spire on a square of side `w` at `at`.
fn spire(m: &mut Mesh3, at: Vec3, w: f32, h: f32, col: Vec3) {
    let hw = w * 0.5;
    let c = [
        at + Vec3::new(-hw, 0.0, hw),
        at + Vec3::new(hw, 0.0, hw),
        at + Vec3::new(hw, 0.0, -hw),
        at + Vec3::new(-hw, 0.0, -hw),
    ];
    let top = at + Vec3::Y * h;
    for k in 0..4 {
        tri(
            m,
            [c[k], c[(k + 1) % 4], top],
            [Vec2::ZERO; 3],
            rgba(col, roof(0.5)),
        );
    }
}

/// A box of one face class (quays, hulls, masts, breakwaters).
fn block(m: &mut Mesh3, at: Vec3, size: Vec3, yaw: f32, col: Vec3, class: f32) {
    let mut b = Mesh3::cuboid(size);
    b.col = vec![rgba(col, class); b.pos.len()];
    // Box faces' uvs are 0..1: give walls metres, so windows tile.
    for (k, uv) in b.uv.iter_mut().enumerate() {
        let n = Vec3::from(b.nrm[k]);
        let along = if n.x.abs() > 0.5 { size.z } else { size.x };
        *uv = [uv[0] * along, (1.0 - uv[1]) * size.y];
    }
    m.extend(
        &b,
        &Tf3 {
            pos: at + Vec3::Y * size.y * 0.5,
            rot: Quat::from_rotation_y(yaw),
            scale: Vec3::ONE,
        },
    );
}

/// A place's town, boats and lights.
pub struct Town {
    pub mesh: Mesh3,
    /// Warm street lamps and lit doorways.
    pub lamps: Vec<Vec3>,
    /// Small white lights (mast tops) and red ones (the harbour mouth).
    pub whites: Vec<Vec3>,
    pub reds: Vec<Vec3>,
    /// The lighthouse's lamp.
    pub beacon: Option<Vec3>,
}

const WALLS: [[f32; 3]; 8] = [
    [0.55, 0.16, 0.1],
    [0.75, 0.55, 0.22],
    [0.8, 0.78, 0.72],
    [0.35, 0.45, 0.55],
    [0.45, 0.52, 0.38],
    [0.7, 0.4, 0.3],
    [0.85, 0.7, 0.45],
    [0.5, 0.3, 0.35],
];

fn wall_colour(r: &mut Rand) -> Vec3 {
    let c = WALLS[r.pick(WALLS.len())];
    Vec3::from(c) * r.range(0.8, 1.05)
}

/// Facing the jetty from (x, z).
fn facing(x: f32, z: f32) -> f32 {
    (CAMERA.x - x).atan2(CAMERA.z - z)
}

pub fn town(place: Place) -> Town {
    let mut m = Mesh3::new();
    let mut r = Rand::new(place.seed() * 13 + 1);
    let mut lamps = Vec::new();
    let mut whites = Vec::new();
    let mut reds = Vec::new();
    let mut beacon = None;
    let ground = |x: f32, z: f32| place.height(x, z);
    match place {
        Place::Lake => {
            // A village along the shore, two rows deep, and its church.
            for row in 0..3 {
                let mut x = -265.0 + r.range(0.0, 10.0);
                while x < 55.0 {
                    let s = 14.0 + row as f32 * 26.0 + r.range(-4.0, 6.0);
                    let z = place.shore_z(x) - s;
                    if place.town(x, z) > 0.4 && !(row > 0 && (x + 110.0).abs() < 22.0) {
                        let (w, d) = (r.range(8.0, 12.0), r.range(7.0, 9.5));
                        let eave = r.range(4.5, 7.5);
                        let roof_col = if r.f() < 0.6 {
                            lin(0.12, 0.05, 0.04)
                        } else {
                            lin(0.06, 0.06, 0.07)
                        };
                        house(
                            &mut m,
                            Vec3::new(x, ground(x, z), z),
                            facing(x, z) + r.range(-0.15, 0.15),
                            w,
                            d,
                            eave,
                            r.range(2.8, 4.2),
                            wall_colour(&mut r),
                            roof_col,
                            r.f(),
                            false,
                        );
                        if row == 0 && r.f() < 0.5 {
                            lamps.push(Vec3::new(
                                x + r.range(-4.0, 4.0),
                                ground(x, z) + 4.2,
                                z + 9.0,
                            ));
                        }
                    }
                    x += r.range(15.0, 23.0);
                }
            }
            let (cx, cz) = (-110.0, place.shore_z(-110.0) - 48.0);
            let g = ground(cx, cz);
            let yaw = facing(cx, cz);
            house(
                &mut m,
                Vec3::new(cx, g, cz),
                yaw,
                12.0,
                24.0,
                10.0,
                6.0,
                lin(0.82, 0.8, 0.74),
                lin(0.1, 0.1, 0.12),
                0.31,
                true,
            );
            let fwd = Quat::from_rotation_y(yaw) * Vec3::Z;
            let tower = Vec3::new(cx, g, cz) + fwd * 14.0;
            block(
                &mut m,
                tower,
                Vec3::new(6.0, 24.0, 6.0),
                yaw,
                lin(0.82, 0.8, 0.74),
                windows(0.77),
            );
            spire(
                &mut m,
                tower + Vec3::Y * 24.0,
                6.6,
                15.0,
                lin(0.1, 0.18, 0.14),
            );
            lamps.push(tower + Vec3::Y * 20.0 + fwd * 3.2);
            // Along the shore promenade.
            let mut x = -250.0;
            while x < 50.0 {
                let z = place.shore_z(x) - 5.0;
                lamps.push(Vec3::new(x, ground(x, z) + 4.5, z));
                x += 21.0;
            }
            // Cabins along the other shores, and rowing boats.
            for (x, s) in [
                (-380.0, 18.0),
                (290.0, 22.0),
                (360.0, 12.0),
                (-470.0, 30.0),
                (200.0, 40.0),
            ] {
                let z = place.shore_z(x) - s;
                house(
                    &mut m,
                    Vec3::new(x, ground(x, z), z),
                    facing(x, z),
                    8.0,
                    7.0,
                    4.0,
                    3.0,
                    wall_colour(&mut r),
                    lin(0.1, 0.05, 0.04),
                    r.f(),
                    false,
                );
                lamps.push(Vec3::new(x, ground(x, z) + 3.0, z + 5.0));
            }
            for (x, s) in [(-160.0, -10.0), (-60.0, -14.0), (20.0, -9.0)] {
                let z = place.shore_z(x) - s;
                block(
                    &mut m,
                    Vec3::new(x, -0.2, z),
                    Vec3::new(4.5, 0.6, 1.6),
                    facing(x, z) + 1.4,
                    lin(0.35, 0.18, 0.1),
                    plain(0.2),
                );
            }
        }
        Place::Harbour => {
            // Tall coloured houses shoulder to shoulder along the quay,
            // then rows up the hill.
            let mut x = -255.0;
            while x < 255.0 {
                let w = r.range(6.0, 9.0);
                let z = place.shore_z(x) - 16.0;
                let eave = r.range(9.0, 15.0);
                house(
                    &mut m,
                    Vec3::new(x, ground(x, z), z),
                    facing(x, z),
                    w,
                    11.0,
                    eave,
                    r.range(4.0, 6.0),
                    wall_colour(&mut r) * 1.1,
                    lin(0.14, 0.06, 0.05),
                    r.f(),
                    true,
                );
                x += w + r.range(0.3, 1.5);
            }
            for row in 1..7 {
                let mut x = -300.0 + r.range(0.0, 20.0);
                while x < 300.0 {
                    let s = 16.0 + row as f32 * 38.0 + r.range(-8.0, 8.0);
                    let z = place.shore_z(x) - s;
                    if place.town(x, z) > 0.3 && r.f() < 0.85 {
                        let gf = r.f() < 0.4;
                        house(
                            &mut m,
                            Vec3::new(x, ground(x, z), z),
                            facing(x, z) + r.range(-0.1, 0.1),
                            r.range(8.0, 14.0),
                            r.range(8.0, 12.0),
                            r.range(7.0, 13.0),
                            r.range(3.0, 5.0),
                            wall_colour(&mut r),
                            if r.f() < 0.5 {
                                lin(0.15, 0.06, 0.04)
                            } else {
                                lin(0.07, 0.07, 0.08)
                            },
                            r.f(),
                            gf,
                        );
                    }
                    x += r.range(14.0, 22.0);
                }
            }
            // The church up the hill, its green copper spire.
            let (cx, cz) = (70.0, place.shore_z(70.0) - 190.0);
            let g = ground(cx, cz);
            block(
                &mut m,
                Vec3::new(cx, g, cz),
                Vec3::new(9.0, 32.0, 9.0),
                facing(cx, cz),
                lin(0.7, 0.62, 0.52),
                windows(0.4),
            );
            spire(
                &mut m,
                Vec3::new(cx, g + 32.0, cz),
                9.6,
                24.0,
                lin(0.2, 0.42, 0.34),
            );
            // The quay's edge and its lamps.
            let mut x = -300.0;
            while x < 300.0 {
                let z = place.shore_z(x) - 2.0;
                lamps.push(Vec3::new(x, 2.2 + 4.8, z));
                x += 15.0;
            }
            // Sailboats at their moorings, mast lights on.
            for k in 0..11 {
                let x = -230.0 + k as f32 * 44.0 + r.range(-8.0, 8.0);
                let z = place.shore_z(x) + r.range(10.0, 26.0);
                let yaw = r.range(-0.3, 0.3);
                block(
                    &mut m,
                    Vec3::new(x, -0.3, z),
                    Vec3::new(2.6, 1.3, 8.0),
                    yaw,
                    lin(0.85, 0.85, 0.82),
                    plain(0.1),
                );
                let mast = r.range(9.0, 14.0);
                block(
                    &mut m,
                    Vec3::new(x, 0.8, z),
                    Vec3::new(0.18, mast, 0.18),
                    yaw,
                    lin(0.7, 0.7, 0.7),
                    plain(0.3),
                );
                whites.push(Vec3::new(x, 0.8 + mast + 0.3, z));
            }
            // The breakwater and its lighthouse, the harbour mouth's red
            // light across.
            let (bx, bz) = (-300.0, place.shore_z(-300.0) + 10.0);
            let end = Vec3::new(-205.0, 0.0, place.shore_z(-205.0) + 34.0);
            let mid = (Vec3::new(bx, 0.0, bz) + end) * 0.5;
            let len = Vec3::new(bx, 0.0, bz).distance(end);
            let yaw = (end.x - bx).atan2(end.z - bz);
            block(
                &mut m,
                mid - Vec3::Y * 1.0,
                Vec3::new(6.0, 3.6, len),
                yaw,
                lin(0.25, 0.24, 0.23),
                plain(0.6),
            );
            let mut tower = Mesh3::cylinder(2.4, 15.0, 16);
            tower.col = tower
                .pos
                .iter()
                .map(|p| {
                    if p[1] > 10.0 || (p[1] > 4.0 && p[1] < 6.5) {
                        rgba(lin(0.75, 0.1, 0.08), plain(0.5))
                    } else {
                        rgba(lin(0.9, 0.9, 0.88), plain(0.6))
                    }
                })
                .collect();
            m.extend(&tower, &Tf3::at_v(end + Vec3::Y * 2.6));
            beacon = Some(end + Vec3::Y * 18.6);
            reds.push(Vec3::new(-160.0, 5.0, place.shore_z(-160.0) + 4.0));
        }
        Place::Mountains => {
            // Chalets along the shore and a lakeside hotel.
            let mut x = -10.0 + r.range(0.0, 8.0);
            while x < 215.0 {
                let s = r.range(12.0, 60.0);
                let z = place.shore_z(x) - s;
                if place.town(x, z) > 0.4 {
                    house(
                        &mut m,
                        Vec3::new(x, ground(x, z), z),
                        facing(x, z) + r.range(-0.2, 0.2),
                        r.range(9.0, 13.0),
                        r.range(8.0, 11.0),
                        r.range(4.5, 6.5),
                        r.range(4.0, 5.5),
                        lin(0.32, 0.2, 0.12) * r.range(0.8, 1.2),
                        lin(0.08, 0.07, 0.07),
                        r.f(),
                        true,
                    );
                    lamps.push(Vec3::new(x, ground(x, z) + 3.0, z + 6.5));
                }
                x += r.range(18.0, 30.0);
            }
            let (hx, hz) = (95.0, place.shore_z(95.0) - 34.0);
            house(
                &mut m,
                Vec3::new(hx, ground(hx, hz), hz),
                facing(hx, hz),
                38.0,
                16.0,
                16.0,
                7.0,
                lin(0.75, 0.7, 0.6),
                lin(0.1, 0.08, 0.08),
                0.62,
                false,
            );
            for k in 0..6 {
                let x = 0.0 + k as f32 * 38.0;
                let z = place.shore_z(x) - 4.0;
                lamps.push(Vec3::new(x, ground(x, z) + 4.0, z));
            }
            for (x, s) in [(-330.0, 25.0), (-420.0, 45.0), (330.0, 30.0)] {
                let z = place.shore_z(x) - s;
                house(
                    &mut m,
                    Vec3::new(x, ground(x, z), z),
                    facing(x, z),
                    8.0,
                    7.0,
                    4.0,
                    4.0,
                    lin(0.3, 0.2, 0.12),
                    lin(0.08, 0.07, 0.07),
                    r.f(),
                    true,
                );
                lamps.push(Vec3::new(x, ground(x, z) + 3.0, z + 5.0));
            }
            for (x, s) in [(40.0, -10.0), (140.0, -12.0)] {
                let z = place.shore_z(x) - s;
                block(
                    &mut m,
                    Vec3::new(x, -0.2, z),
                    Vec3::new(4.5, 0.6, 1.6),
                    1.2,
                    lin(0.4, 0.2, 0.1),
                    plain(0.2),
                );
            }
        }
    }
    Town {
        mesh: m,
        lamps,
        whites,
        reds,
        beacon,
    }
}

/// The jetty the family stands on: deck boards running across, posts into
/// the water, a low rail at the end, and two lantern posts.
pub fn jetty() -> (Mesh3, [Vec3; 2]) {
    let mut m = Mesh3::new();
    let mut r = Rand::new(5);
    let wood = |r: &mut Rand| lin(0.3, 0.2, 0.13) * r.range(0.7, 1.15);
    let mut z = JETTY_FRONT;
    while z < JETTY_BACK {
        let d = 0.2;
        let c = wood(&mut r);
        let mut b = Mesh3::cuboid(Vec3::new(
            JETTY_HALF * 2.0 + r.range(-0.1, 0.1),
            0.07,
            d - 0.025,
        ));
        b.col = vec![rgba(c, 1.0); b.pos.len()];
        m.extend(
            &b,
            &Tf3::at(r.range(-0.05, 0.05), DECK - 0.035, z + d * 0.5),
        );
        z += d;
    }
    // Posts down into the water, beams under the deck.
    let mut z = JETTY_FRONT + 0.2;
    while z < JETTY_BACK {
        for x in [-JETTY_HALF + 0.15, JETTY_HALF - 0.15] {
            let mut p = Mesh3::cuboid(Vec3::new(0.26, 2.4, 0.26));
            p.col = vec![rgba(wood(&mut r) * 0.7, 1.0); p.pos.len()];
            m.extend(&p, &Tf3::at(x, DECK - 1.25, z));
        }
        z += 3.0;
    }
    for x in [-JETTY_HALF + 0.15, JETTY_HALF - 0.15] {
        let mut beam = Mesh3::cuboid(Vec3::new(0.2, 0.3, JETTY_BACK - JETTY_FRONT));
        beam.col = vec![rgba(lin(0.18, 0.12, 0.08), 1.0); beam.pos.len()];
        m.extend(
            &beam,
            &Tf3::at(x, DECK - 0.22, (JETTY_BACK + JETTY_FRONT) * 0.5),
        );
    }
    // The rail along the end (low: the family sees over it).
    let rail_y = DECK + 0.75;
    for k in 0..7 {
        let x = -JETTY_HALF + 0.15 + k as f32 * (JETTY_HALF * 2.0 - 0.3) / 6.0;
        let mut p = Mesh3::cuboid(Vec3::new(0.12, 0.8, 0.12));
        p.col = vec![rgba(wood(&mut r) * 0.8, 1.0); p.pos.len()];
        m.extend(&p, &Tf3::at(x, DECK + 0.4, JETTY_FRONT + 0.15));
    }
    let mut top = Mesh3::cuboid(Vec3::new(JETTY_HALF * 2.0, 0.09, 0.16));
    top.col = vec![rgba(lin(0.34, 0.23, 0.15), 1.0); top.pos.len()];
    m.extend(&top, &Tf3::at(0.0, rail_y, JETTY_FRONT + 0.15));
    // Lantern posts at the end's corners, the lanterns on them.
    let mut lanterns = [Vec3::ZERO; 2];
    for (k, x) in [-JETTY_HALF + 0.2, JETTY_HALF - 0.2]
        .into_iter()
        .enumerate()
    {
        let mut p = Mesh3::cuboid(Vec3::new(0.16, 2.2, 0.16));
        p.col = vec![rgba(lin(0.12, 0.1, 0.09), 1.0); p.pos.len()];
        m.extend(&p, &Tf3::at(x, DECK + 1.1, JETTY_FRONT + 0.15));
        let mut l = Mesh3::cuboid(Vec3::new(0.3, 0.38, 0.3));
        l.col = vec![rgba(lin(0.08, 0.07, 0.06), 1.0); l.pos.len()];
        m.extend(&l, &Tf3::at(x, DECK + 2.35, JETTY_FRONT + 0.15));
        lanterns[k] = Vec3::new(x, DECK + 2.35, JETTY_FRONT + 0.15);
    }
    (m, lanterns)
}

/// A launch barge: a dark low hull with mortar racks on it.
pub fn barge() -> Mesh3 {
    let mut m = Mesh3::new();
    let mut hull = Mesh3::cuboid(Vec3::new(9.0, 1.2, 4.0));
    hull.col = vec![rgba(lin(0.08, 0.08, 0.09), 1.0); hull.pos.len()];
    m.extend(&hull, &Tf3::at(0.0, 0.2, 0.0));
    for k in 0..4 {
        let mut rack = Mesh3::cuboid(Vec3::new(1.4, 1.0, 1.4));
        rack.col = vec![rgba(lin(0.12, 0.1, 0.08), 1.0); rack.pos.len()];
        m.extend(&rack, &Tf3::at(-3.0 + k as f32 * 2.0, 1.3, 0.0));
    }
    m
}

/// A shell's sprite quads: the flash, the climb's 28 sparks, `smoke`
/// puffs and `stars` stars. Each quad's role and place among its kind are
/// in uv1.x (role + fraction), five random numbers in uv1.y and the colour
/// (shaders.rs `SHELL`).
pub fn shell(stars: u32, smoke: u32, seed: u32) -> Mesh3 {
    let mut m = Mesh3::new();
    let mut r = Rand::new(seed);
    let mut push = |m: &mut Mesh3, role: f32, frac: f32, r: &mut Rand| {
        let rnd = [r.f(), r.f(), r.f(), r.f()];
        let a = r.f();
        let b = m.pos.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            m.pos.push([0.0, 0.0, 0.0]);
            m.nrm.push([0.0, 0.0, 1.0]);
            m.uv.push([u, v]);
            m.uv1.push([role + frac.min(0.999), a]);
            m.col.push(rnd);
        }
        m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    push(&mut m, 0.0, 0.0, &mut r);
    for j in 0..28 {
        push(&mut m, 1.0, j as f32 / 28.0, &mut r);
    }
    for k in 0..smoke {
        push(&mut m, 2.0, k as f32 / smoke.max(1) as f32, &mut r);
    }
    for i in 0..stars {
        push(&mut m, 3.0, i as f32 / stars as f32, &mut r);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_builds_within_its_budget() {
        for p in Place::ALL {
            let t = terrain(p);
            assert!(t.pos.len() < 18_000);
            let tr = trees(p, 1.0);
            assert!(tr.idx.len() / 3 < 30_000, "{p:?}: {}", tr.idx.len() / 3);
            assert!(tr.pos.len() > 2000, "{p:?}: trees {}", tr.pos.len());
            let town = town(p);
            assert!(
                town.mesh.idx.len() / 3 < 20_000,
                "{p:?}: {}",
                town.mesh.idx.len() / 3
            );
            assert!(town.lamps.len() >= 8, "{p:?}: lamps {}", town.lamps.len());
            // Every stream is complete (the town shader reads them all).
            assert_eq!(town.mesh.col.len(), town.mesh.pos.len());
            assert_eq!(town.mesh.uv.len(), town.mesh.pos.len());
        }
        assert!(town(Place::Harbour).beacon.is_some());
    }

    #[test]
    fn a_shell_mesh_has_every_part() {
        let m = shell(150, 4, 1);
        assert_eq!(m.pos.len(), (1 + 28 + 4 + 150) * 4);
        let roles: Vec<u32> = m.uv1.iter().step_by(4).map(|u| u[0] as u32).collect();
        assert_eq!(roles.iter().filter(|&&r| r == 3).count(), 150);
        assert_eq!(roles.iter().filter(|&&r| r == 2).count(), 4);
        assert!(m.uv1.iter().all(|u| u[0] - u[0].floor() < 1.0));
    }

    #[test]
    fn the_jetty_holds_the_players_above_the_water() {
        let (m, lanterns) = jetty();
        let top = m
            .pos
            .iter()
            .filter(|p| p[2] > 2.0 && p[2] < 6.0)
            .map(|p| p[1])
            .fold(f32::MIN, f32::max);
        assert!((top - DECK).abs() < 0.05, "{top}");
        assert!(lanterns.iter().all(|l| l.y > DECK + 1.5));
    }
}
