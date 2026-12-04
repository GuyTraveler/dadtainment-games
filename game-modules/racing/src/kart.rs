//! The kart: an open-wheel race car sized down (about 2.6 m), modelled in
//! code: a lofted monocoque and nose,
//! coke-bottle sidepods with intakes, an airbox, two-element front and rear
//! wings, a titanium halo, carbon wishbones and pushrods, a floor with a
//! diffuser, mirrors, slick tyres on spoked rims, and a rain light. About
//! 10k triangles with its wheels. Kart space: forward -Z, ground y = 0.
//!
//! Liveries are original: Red red/white, Blue blue/white, and the
//! challengers amber/black, silver/teal and graphite/gold. No marks.

use dadtainment_sdk::scene3d::{Alpha, MaterialId, Mesh3, Pbr, Quat, Tf3, Vec3};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::geom::*;

pub const FRONT_AXLE: f32 = -0.86;
pub const REAR_AXLE: f32 = 0.80;
/// Where a seated rider's hips go (kart space).
pub const SEAT: Vec3 = Vec3::new(0.0, 0.17, 0.04);
/// The steering wheel's grips (kart space), for the riders' hands.
pub const GRIPS: [Vec3; 2] = [Vec3::new(-0.17, 0.5, -0.36), Vec3::new(0.17, 0.5, -0.36)];

/// (main, second) sRGB: Red, Blue, Amber, Silver, Graphite, and Neutral
/// (carbon grey and white: no player's colour, for pictures both seats
/// share, such as the Play Card's ride cards).
pub const LIVERIES: [([f32; 3], [f32; 3]); 6] = [
    ([0.784, 0.078, 0.102], [0.949, 0.949, 0.941]),
    ([0.078, 0.314, 0.784], [0.949, 0.949, 0.941]),
    ([0.91, 0.584, 0.047], [0.082, 0.082, 0.082]),
    ([0.706, 0.722, 0.745], [0.075, 0.659, 0.596]),
    ([0.173, 0.18, 0.196], [0.91, 0.722, 0.094]),
    ([0.3, 0.31, 0.33], [0.94, 0.94, 0.93]),
];
pub const NEUTRAL: usize = 5;

pub fn livery_color(i: usize, second: bool) -> Color {
    let (a, b) = LIVERIES[i % LIVERIES.len()];
    let c = if second { b } else { a };
    Color::srgb(c[0], c[1], c[2])
}

/// The kart's meshes, by material.
pub struct Parts {
    pub livery: Mesh3,
    pub livery2: Mesh3,
    pub carbon: Mesh3,
    pub intake: Mesh3,
    pub halo: Mesh3,
    pub light: Mesh3,
    pub tyre_f: Mesh3,
    pub tyre_r: Mesh3,
    pub rim_f: Mesh3,
    pub rim_r: Mesh3,
    pub helmet: Mesh3,
    pub rider_suit: Mesh3,
    pub visor: Mesh3,
}

fn tyre(r: f32, w: f32, rin: f32) -> Mesh3 {
    let hw = w / 2.0;
    let c = 0.05;
    let mut prof = Vec::new();
    for i in 0..7 {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
        prof.push((-hw + c * (1.0 - a.cos()), r - c + c * a.sin()));
    }
    for i in 0..7 {
        let a = std::f32::consts::FRAC_PI_2 * (6 - i) as f32 / 6.0;
        prof.push((hw - c * (1.0 - a.cos()), r - c + c * a.sin()));
    }
    prof.extend([
        (hw, r - 2.0 * c),
        (hw - 0.01, rin),
        (-hw + 0.01, rin),
        (-hw, r - 2.0 * c),
    ]);
    let mut m = revolve_x(&prof, 30);
    fix_winding(&mut m, Vec3::ZERO);
    smooth(m)
}

fn rim(r: f32, w: f32) -> Mesh3 {
    let mut m = revolve_x(
        &[
            (-w / 2.0 + 0.02, r * 0.35),
            (w / 2.0 - 0.02, r * 0.35),
            (w / 2.0 - 0.02, r),
            (-w / 2.0 + 0.02, r),
        ],
        24,
    );
    fix_winding(&mut m, Vec3::ZERO);
    let mut m = flat(&m);
    // Five spokes on the outer face.
    for k in 0..5 {
        let a = std::f32::consts::TAU * k as f32 / 5.0;
        let spoke = placed(
            &Mesh3::cuboid(v3(0.02, r * 0.9, r * 0.16)),
            &Tf3::at(w / 2.0 - 0.03, 0.0, 0.0).rotated(Quat::from_rotation_x(a)),
        );
        let spoke = moved(
            spoke,
            Quat::from_rotation_x(a) * v3(0.0, r * 0.5, 0.0) - v3(0.0, 0.0, 0.0),
        );
        merge(&mut m, &spoke);
    }
    merge(
        &mut m,
        &placed(
            &Mesh3::cylinder(r * 0.22, 0.04, 12),
            &Tf3::at(w / 2.0 - 0.04, 0.0, 0.0)
                .rotated(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)),
        ),
    );
    m
}

pub fn build() -> Parts {
    // ---- monocoque, nose and engine cover
    let body = loft(
        &[
            (-1.62, 0.0, 0.215, 0.08, 0.06, 2.2),
            (-1.50, 0.0, 0.225, 0.15, 0.10, 2.4),
            (-1.25, 0.0, 0.245, 0.24, 0.15, 2.6),
            (-0.95, 0.0, 0.27, 0.32, 0.20, 2.8),
            (-0.62, 0.0, 0.29, 0.42, 0.25, 3.0),
            (-0.35, 0.0, 0.30, 0.52, 0.29, 3.2),
            (-0.05, 0.0, 0.30, 0.56, 0.30, 3.4),
            (0.22, 0.0, 0.30, 0.56, 0.30, 3.4),
            (0.36, 0.0, 0.36, 0.44, 0.42, 3.0),
            (0.52, 0.0, 0.40, 0.34, 0.50, 2.8),
            (0.75, 0.0, 0.36, 0.28, 0.42, 2.6),
            (1.00, 0.0, 0.30, 0.22, 0.28, 2.4),
            (1.22, 0.0, 0.26, 0.15, 0.16, 2.2),
            (1.32, 0.0, 0.25, 0.08, 0.08, 2.0),
        ],
        28,
        true,
        true,
    );
    let mut livery = body;
    // ---- sidepods, coke-bottle taper
    let pod = loft(
        &[
            (-0.22, 0.43, 0.22, 0.30, 0.26, 3.2),
            (-0.12, 0.44, 0.23, 0.31, 0.27, 3.2),
            (0.20, 0.42, 0.22, 0.29, 0.25, 3.0),
            (0.50, 0.36, 0.20, 0.22, 0.20, 2.8),
            (0.78, 0.26, 0.18, 0.12, 0.13, 2.4),
            (0.92, 0.20, 0.17, 0.05, 0.06, 2.0),
        ],
        20,
        false,
        true,
    );
    let pod = smooth(pod);
    merge(&mut livery, &pod);
    merge(&mut livery, &mirror_x(&pod));
    let mut intake = Mesh3::new();
    for sx in [-1.0, 1.0] {
        merge(
            &mut intake,
            &cube(v3(sx * 0.43, 0.23, -0.215), v3(0.26, 0.2, 0.02)),
        );
    }
    // ---- floor, plank, diffuser, cockpit rim, mirrors, pylon (carbon)
    let mut carbon = Mesh3::new();
    merge(
        &mut carbon,
        &cube(v3(0.0, 0.075, 0.22), v3(1.06, 0.03, 1.5)),
    );
    merge(
        &mut carbon,
        &cube(v3(0.0, 0.06, -0.62), v3(0.34, 0.03, 0.5)),
    );
    for sx in [-0.3, 0.0, 0.3] {
        merge(&mut carbon, &cube(v3(sx, 0.14, 1.05), v3(0.02, 0.14, 0.32)));
    }
    let mut diff = extrude_x(
        &[(0.0, 0.0), (0.34, 0.12), (0.34, 0.14), (0.0, 0.02)],
        -0.45,
        0.45,
        |_, z, y| (z + 0.95, y + 0.07),
    );
    fix_winding(&mut diff, v3(0.0, 0.15, 1.12));
    merge(&mut carbon, &flat(&diff));
    let rim_path: Vec<Vec3> = [
        (-0.24, 0.47, -0.32),
        (-0.26, 0.47, 0.0),
        (-0.24, 0.47, 0.22),
        (0.0, 0.5, 0.3),
        (0.24, 0.47, 0.22),
        (0.26, 0.47, 0.0),
        (0.24, 0.47, -0.32),
        (0.0, 0.46, -0.38),
        (-0.24, 0.47, -0.32),
    ]
    .iter()
    .map(|&(x, y, z)| v3(x, y, z))
    .collect();
    merge(&mut carbon, &tube(&rim_path, 0.025, 8, false));
    for sx in [-1.0, 1.0] {
        merge(
            &mut carbon,
            &tube(
                &[v3(sx * 0.27, 0.42, -0.42), v3(sx * 0.4, 0.55, -0.45)],
                0.012,
                6,
                true,
            ),
        );
        merge(
            &mut carbon,
            &cube(v3(sx * 0.43, 0.56, -0.45), v3(0.12, 0.06, 0.04)),
        );
    }
    merge(
        &mut carbon,
        &tube(
            &[v3(0.0, 0.42, 0.95), v3(0.0, 0.6, 1.08), v3(0.0, 0.78, 1.12)],
            0.02,
            6,
            true,
        ),
    );
    // The steering wheel.
    merge(
        &mut carbon,
        &cube(v3(0.0, 0.5, -0.36), v3(0.38, 0.09, 0.03)),
    );
    for sx in [-1.0, 1.0] {
        merge(
            &mut carbon,
            &cube(v3(sx * 0.17, 0.5, -0.36), v3(0.04, 0.14, 0.04)),
        );
    }
    // End plates.
    for sx in [-1.0, 1.0] {
        merge(
            &mut carbon,
            &cube(v3(sx * 0.71, 0.11, -1.47), v3(0.018, 0.16, 0.40)),
        );
        merge(
            &mut carbon,
            &cube(v3(sx * 0.56, 0.86, 1.12), v3(0.018, 0.40, 0.42)),
        );
    }
    // ---- suspension
    for sx in [-1.0f32, 1.0] {
        for (z, wx, y0) in [(FRONT_AXLE, 0.53, 0.23), (REAR_AXLE, 0.53, 0.27)] {
            let hub = v3(sx * wx, y0, z);
            for (dy, dz) in [(0.05, -0.12), (0.05, 0.12), (-0.04, -0.12), (-0.04, 0.12)] {
                merge(
                    &mut carbon,
                    &tube(
                        &[
                            v3(sx * 0.22, y0 + dy, z + dz),
                            v3(hub.x, hub.y + dy * 0.8, hub.z),
                        ],
                        0.011,
                        5,
                        false,
                    ),
                );
            }
            merge(
                &mut carbon,
                &tube(
                    &[
                        v3(sx * 0.18, y0 + 0.17, z + 0.05),
                        v3(hub.x, hub.y - 0.03, hub.z),
                    ],
                    0.012,
                    5,
                    false,
                ),
            );
        }
    }
    // ---- wings
    let mut livery2 = Mesh3::new();
    let mut fw = extrude_x(&airfoil(0.30, 0.10, 0.06, 12), -0.70, 0.70, |x, z, y| {
        (z - 1.62, y + 0.07 - 0.0 * x)
    });
    fix_winding(&mut fw, v3(0.0, 0.085, -1.47));
    merge(&mut livery2, &smooth(fw));
    for (x0, x1) in [(-0.70, -0.16), (0.16, 0.70)] {
        let mut f = extrude_x(&airfoil(0.17, 0.09, 0.10, 10), x0, x1, |x, z, y| {
            (
                z - 1.44 + 0.04 * (x.abs() - 0.16),
                y + 0.12 + 0.03 * (x.abs() - 0.16),
            )
        });
        fix_winding(&mut f, v3((x0 + x1) / 2.0, 0.14, -1.37));
        merge(&mut livery, &smooth(f));
    }
    let mut rw = extrude_x(&airfoil(0.26, 0.12, 0.08, 12), -0.55, 0.55, |_, z, y| {
        (z + 0.98, y + 0.80)
    });
    fix_winding(&mut rw, v3(0.0, 0.82, 1.1));
    merge(&mut livery2, &smooth(rw));
    let mut rf = extrude_x(&airfoil(0.15, 0.10, 0.10, 10), -0.55, 0.55, |_, z, y| {
        (1.18 + z * 0.8 - y * 0.6, 0.93 + y * 0.8 + z * 0.55)
    });
    fix_winding(&mut rf, v3(0.0, 0.98, 1.24));
    merge(&mut livery, &smooth(rf));
    // A stripe of the second colour along the nose.
    merge(
        &mut livery2,
        &smooth(loft(
            &[
                (-1.5, 0.0, 0.275, 0.05, 0.02, 2.0),
                (-0.95, 0.0, 0.372, 0.09, 0.02, 2.0),
                (-0.45, 0.0, 0.44, 0.12, 0.02, 2.0),
            ],
            8,
            true,
            true,
        )),
    );
    // ---- halo
    let mut hp = vec![v3(0.26, 0.47, 0.22)];
    for i in (0..25).rev() {
        let a = std::f32::consts::PI * i as f32 / 24.0;
        hp.push(v3(
            0.25 * a.cos(),
            0.66 - 0.03 * a.sin().powi(4),
            0.14 - 0.5 * a.sin(),
        ));
    }
    hp.push(v3(-0.26, 0.47, 0.22));
    let mut halo = tube(&hp, 0.03, 8, true);
    merge(
        &mut halo,
        &tube(
            &[
                v3(0.0, 0.64, -0.36),
                v3(0.0, 0.5, -0.5),
                v3(0.0, 0.42, -0.55),
            ],
            0.026,
            8,
            true,
        ),
    );
    // ---- rain light
    let light = cube(v3(0.0, 0.27, 1.34), v3(0.1, 0.05, 0.03));
    // ---- the challengers' riders: suit, helmet, visor
    let mut suit = placed(
        &Mesh3::sphere(0.19, 10, 8),
        &Tf3::at(0.0, 0.42, 0.14).scaled_xyz(v3(1.15, 1.35, 0.95)),
    );
    merge(
        &mut suit,
        &placed(&Mesh3::sphere(0.075, 8, 6), &Tf3::at(0.0, 0.66, 0.08)),
    );
    for sx in [-1.0, 1.0] {
        merge(
            &mut suit,
            &tube(
                &[
                    v3(sx * 0.2, 0.55, 0.12),
                    v3(sx * 0.24, 0.45, -0.12),
                    v3(sx * 0.17, 0.5, -0.33),
                ],
                0.045,
                6,
                true,
            ),
        );
    }
    let helmet = open_helmet();
    let visor = placed(
        &Mesh3::sphere(0.172, 14, 8),
        &Tf3::at(0.0, 0.0, -0.012).scaled_xyz(v3(0.92, 0.6, 1.0)),
    );
    Parts {
        livery,
        livery2,
        carbon,
        intake,
        halo,
        light,
        tyre_f: tyre(0.245, 0.24, 0.15),
        tyre_r: tyre(0.27, 0.32, 0.165),
        rim_f: rim(0.15, 0.24),
        rim_r: rim(0.165, 0.32),
        helmet,
        rider_suit: suit,
        visor,
    }
}

/// The open-face helmet (head space: y up, the face toward -Z).
pub fn open_helmet() -> Mesh3 {
    let (n, rings) = (24usize, 14usize);
    let r = 0.172;
    let mut m = Mesh3::new();
    let mut vid = Vec::new();
    for j in 0..=rings {
        let th = std::f32::consts::PI * j as f32 / rings as f32;
        let row: Vec<u32> = (0..=n)
            .map(|i| {
                let ph = std::f32::consts::TAU * i as f32 / n as f32;
                let p = v3(
                    r * th.sin() * ph.sin(),
                    r * th.cos() * 1.05,
                    r * th.sin() * ph.cos() * 1.1,
                );
                add(
                    &mut m,
                    p,
                    Vec2::new(i as f32 / n as f32, j as f32 / rings as f32),
                )
            })
            .collect();
        vid.push(row);
    }
    let open = |j: f32, i: f32| {
        let th = std::f32::consts::PI * j / rings as f32;
        let ph = std::f32::consts::TAU * i / n as f32;
        let d = ((ph - std::f32::consts::PI + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI)
            .abs();
        d < 0.95 && 0.42 * std::f32::consts::PI < th && th < 0.80 * std::f32::consts::PI
    };
    for j in 0..rings {
        if std::f32::consts::PI * j as f32 / rings as f32 > 0.86 * std::f32::consts::PI {
            continue;
        }
        for i in 0..n {
            if open(j as f32 + 0.5, i as f32 + 0.5) {
                continue;
            }
            quad(
                &mut m,
                vid[j][i],
                vid[j + 1][i],
                vid[j + 1][i + 1],
                vid[j][i + 1],
            );
        }
    }
    fix_winding(&mut m, Vec3::ZERO);
    let mut m = smooth(m);
    // The face opening is toward -Z: the kart's front, and the way the
    // avatar's head looks (checked in a front render of the grid). Double
    // sided by the material.
    m.compute_normals();
    m
}

/// The uploaded kart meshes (shared by every kart).
#[derive(Clone, Copy)]
pub struct Meshes {
    /// The whole body in each livery: one draw (the parts' colours are
    /// in the vertices).
    pub body: [MeshId; 6],
    pub light: MeshId,
    /// A tyre and its rim: one draw.
    pub wheel_f: MeshId,
    pub wheel_r: MeshId,
    pub helmet: MeshId,
    pub suit: MeshId,
    pub visor: MeshId,
    pub tris: usize,
}

#[derive(Clone, Copy)]
pub struct Mats {
    pub body: MaterialId,
    pub light: MaterialId,
    pub wheel: MaterialId,
    pub suit: MaterialId,
    pub visor: MaterialId,
    pub helmet: [MaterialId; 6],
}

/// The body's parts merged, each in its colour (vertex colours).
fn body_mesh(p: &Parts, livery: usize) -> Mesh3 {
    let mut m = p.livery.clone().colored(livery_color(livery, false));
    for (part, c) in [
        (&p.livery2, livery_color(livery, true)),
        (&p.carbon, Color::srgb(0.085, 0.09, 0.1)),
        (&p.intake, Color::srgb(0.02, 0.02, 0.02)),
        (&p.halo, Color::srgb(0.5, 0.51, 0.54)),
    ] {
        merge(&mut m, &part.clone().colored(c));
    }
    m
}

fn wheel_mesh(tyre: &Mesh3, rim: &Mesh3) -> Mesh3 {
    let mut m = tyre.clone().colored(Color::srgb(0.07, 0.07, 0.075));
    merge(&mut m, &rim.clone().colored(Color::srgb(0.2, 0.205, 0.22)));
    m
}

pub fn upload(ctx: &mut Ctx, wet: bool) -> (Meshes, Mats) {
    let p = build();
    let bodies: Vec<Mesh3> = (0..LIVERIES.len()).map(|l| body_mesh(&p, l)).collect();
    let (wf, wr) = (
        wheel_mesh(&p.tyre_f, &p.rim_f),
        wheel_mesh(&p.tyre_r, &p.rim_r),
    );
    let tris = tris(&bodies[0]) + tris(&p.light) + 2 * (tris(&wf) + tris(&wr));
    let meshes = Meshes {
        body: [0, 1, 2, 3, 4, 5].map(|l| ctx.mesh3d(&bodies[l])),
        light: ctx.mesh3d(&p.light),
        wheel_f: ctx.mesh3d(&wf),
        wheel_r: ctx.mesh3d(&wr),
        helmet: ctx.mesh3d(&p.helmet),
        suit: ctx.mesh3d(&p.rider_suit),
        visor: ctx.mesh3d(&p.visor),
        tris,
    };
    let helmet = [0, 1, 2, 3, 4, 5].map(|i| {
        ctx.material3d(&Pbr {
            base: livery_color(i, false),
            roughness: 0.14,
            metallic: 0.3,
            reflectance: 0.8,
            double_sided: true,
            ..Pbr::default()
        })
    });
    let mats = Mats {
        // Glossy paint over carbon: one material, the colours per vertex.
        body: ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: 0.24,
            metallic: 0.35,
            reflectance: 0.75,
            ..Pbr::default()
        }),
        light: ctx.material3d(&Pbr::glow(
            Color::srgb(1.0, 0.12, 0.1),
            if wet { 6.0 } else { 2.5 },
        )),
        wheel: ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: if wet { 0.45 } else { 0.7 },
            metallic: 0.2,
            ..Pbr::default()
        }),
        suit: ctx.material3d(&Pbr {
            base: Color::srgb(0.17, 0.17, 0.19),
            roughness: 0.65,
            ..Pbr::default()
        }),
        visor: ctx.material3d(&Pbr {
            base: Color::srgb(0.03, 0.035, 0.045),
            roughness: 0.06,
            metallic: 0.9,
            ..Pbr::default()
        }),
        helmet,
    };
    (meshes, mats)
}

/// One kart in the scene.
pub struct KartNode {
    pub root: Node,
    pub wheels: [Node; 4],
    /// The challengers' rider (players ride as their own avatar).
    pub rider: Option<Node>,
    pub helmet: Option<Node>,
    pub blob: Node,
}

/// A blob shadow under the kart (the phones draw no shadow maps).
pub fn blob_material(ctx: &mut Ctx) -> (MeshId, MaterialId) {
    let n = 64u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let d = (u * u + v * v).sqrt();
            let a = ((1.0 - d) / 0.55).clamp(0.0, 1.0);
            px.extend([0, 0, 0, (a * a * 200.0) as u8]);
        }
    }
    let tex = ctx.texture_rgba(n, n, &px, dadtainment_sdk::protocol::op::TEXF_SRGB);
    let mat = ctx.material3d(&Pbr {
        base: Color::WHITE,
        base_tex: tex,
        alpha: Alpha::Blend,
        unlit: true,
        ..Pbr::default()
    });
    let mesh = ctx.mesh3d(&Mesh3::plane(1.7, 3.2));
    (mesh, mat)
}

pub fn spawn(
    ctx: &mut Ctx,
    m: &Meshes,
    mats: &Mats,
    livery: usize,
    rider: bool,
    blob: (MeshId, MaterialId),
) -> KartNode {
    let root = ctx.spawn3d(None, None, None, Tf3::at(0.0, -50.0, 0.0));
    let l = livery % LIVERIES.len();
    ctx.spawn3d(Some(m.body[l]), Some(mats.body), Some(root), Tf3::IDENTITY);
    ctx.spawn3d(Some(m.light), Some(mats.light), Some(root), Tf3::IDENTITY);
    let wheels = [0, 1, 2, 3].map(|k| {
        ctx.spawn3d(
            Some(if k < 2 { m.wheel_f } else { m.wheel_r }),
            Some(mats.wheel),
            Some(root),
            Tf3::IDENTITY,
        )
    });
    let (rider_n, helmet_n) = if rider {
        let r = ctx.spawn3d(Some(m.suit), Some(mats.suit), Some(root), Tf3::IDENTITY);
        let h = ctx.spawn3d(
            Some(m.helmet),
            Some(mats.helmet[l]),
            Some(r),
            Tf3::at(0.0, 0.79, 0.02).scaled(1.02),
        );
        ctx.spawn3d(Some(m.visor), Some(mats.visor), Some(h), Tf3::IDENTITY);
        (Some(r), Some(h))
    } else {
        (None, None)
    };
    let b = ctx.spawn3d_with(
        Some(blob.0),
        Some(blob.1),
        Some(root),
        Tf3::at(0.0, 0.02, 0.0),
        dadtainment_sdk::protocol::op::NODEF_VISIBLE,
        1,
    );
    KartNode {
        root,
        wheels,
        rider: rider_n,
        helmet: helmet_n,
        blob: b,
    }
}

/// The wheels' local transforms: steer (radians, + right) and spin.
pub fn wheel_tf(k: usize, steer: f32, spin: f32) -> Tf3 {
    let front = k < 2;
    let sx = if k % 2 == 0 { -1.0 } else { 1.0 };
    let pos = if front {
        v3(sx * 0.665, 0.245, FRONT_AXLE)
    } else {
        v3(sx * 0.70, 0.27, REAR_AXLE)
    };
    // (The left wheels turned round so their spokes face out.)
    let face = if sx < 0.0 {
        Quat::from_rotation_y(std::f32::consts::PI)
    } else {
        Quat::IDENTITY
    };
    let roll = Quat::from_rotation_x(-spin * sx);
    let yaw = if front {
        Quat::from_rotation_y(-steer)
    } else {
        Quat::IDENTITY
    };
    Tf3::at_v(pos).rotated(yaw * face * roll)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kart_is_about_ten_thousand_triangles_and_about_two_and_a_half_metres() {
        let p = build();
        let total: usize = [
            &p.livery, &p.livery2, &p.carbon, &p.intake, &p.halo, &p.light,
        ]
        .iter()
        .map(|m| tris(m))
        .sum::<usize>()
            + 2 * (tris(&p.tyre_f) + tris(&p.tyre_r) + tris(&p.rim_f) + tris(&p.rim_r));
        println!("kart: {total} triangles");
        assert!((4000..14000).contains(&total), "{total}");
        let zs: Vec<f32> = p
            .livery
            .pos
            .iter()
            .chain(&p.livery2.pos)
            .map(|q| q[2])
            .collect();
        let len = zs.iter().cloned().fold(f32::MIN, f32::max)
            - zs.iter().cloned().fold(f32::MAX, f32::min);
        assert!((2.4..3.2).contains(&len), "{len}");
        for m in [&p.livery, &p.carbon, &p.helmet] {
            assert_eq!(m.uv.len(), m.pos.len());
            assert_eq!(m.nrm.len(), m.pos.len());
        }
    }
}
