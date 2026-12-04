//! The stage in 3D: the camera close on the animals, a soft studio light
//! (a warm key from the window, a cool fill, a warm back light for a rim
//! of light round the fur), and the three places drawn simply and softly
//! so the animals stand out: the vet's mint clinic and exam table with
//! its scale pad, the lilac grooming salon (a grooming mat, the puppy's
//! shallow tub), the garden (a picnic blanket on the lawn, a splash pool
//! for the duckling).
//!
//! That is the Fluffy look; the Cosy look's pastel sets are cosyset.rs
//! (no lights, flat and toon materials, no bloom, a neutral grade), the
//! same places, cameras and lanes.
//!
//! One player: their animal in the middle, filling most of the screen.
//! Two: one each, in their own half. Everything is built once a scene;
//! per frame only the animals move.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d, Tf3, Vec3,
};
use dadtainment_sdk::{Color, Ctx, Node, Vec2};

use crate::cosyset::{self, Kit};
use crate::mesh::{Part, bare};
use crate::plans::{Place, Set};
use crate::quality::Tier;
use crate::style::Style;

/// Where each player's animal sits (x), for `n` players.
pub fn lane_x(n: usize, i: usize) -> f32 {
    if n <= 1 {
        0.0
    } else {
        (i as f32 - (n as f32 - 1.0) * 0.5) * 0.84
    }
}

/// The camera for `n` players: close for one, back a little for two.
pub fn camera(n: usize) -> Camera3 {
    let (pos, at) = if n <= 1 {
        (Vec3::new(0.0, 0.27, 1.02), Vec3::new(0.0, 0.205, 0.0))
    } else {
        (Vec3::new(0.0, 0.3, 1.6), Vec3::new(0.0, 0.205, 0.0))
    };
    Camera3 {
        fov_y_deg: 34.0,
        near: 0.05,
        far: 30.0,
        ..Camera3::looking_at(pos, at)
    }
}

/// The title's and the end's camera: the animals along the bottom.
pub fn wide_camera() -> Camera3 {
    Camera3 {
        fov_y_deg: 34.0,
        near: 0.05,
        far: 30.0,
        ..Camera3::looking_at(Vec3::new(0.0, 0.5, 2.4), Vec3::new(0.0, 0.52, 0.0))
    }
}

fn lin(c: Color) -> [f32; 4] {
    c.to_linear_array()
}

fn c3(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// A flat grid facing the camera (+z), w by h, coloured by `f(u, v)`
/// (0..1 across, 0..1 up).
fn wall(w: f32, h: f32, nx: u32, ny: u32, f: impl Fn(f32, f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            m.pos.push([(u - 0.5) * w, v * h, 0.0]);
            m.nrm.push([0.0, 0.0, 1.0]);
            m.col.push(lin(f(u, v)));
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            m.idx
                .extend([a, a + 1, a + nx + 1, a + 1, a + nx + 2, a + nx + 1]);
        }
    }
    m
}

/// A flat grid lying down (y up), w wide, d deep, coloured by `f(x, z)`.
fn floor(w: f32, d: f32, nx: u32, nz: u32, f: impl Fn(f32, f32) -> Color) -> Mesh3 {
    let mut m = Mesh3::new();
    for j in 0..=nz {
        for i in 0..=nx {
            let (x, z) = (
                (i as f32 / nx as f32 - 0.5) * w,
                (j as f32 / nz as f32 - 0.5) * d,
            );
            m.pos.push([x, 0.0, z]);
            m.nrm.push([0.0, 1.0, 0.0]);
            m.col.push(lin(f(x, z)));
        }
    }
    for j in 0..nz {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            m.idx
                .extend([a, a + nx + 1, a + 1, a + 1, a + nx + 1, a + nx + 2]);
        }
    }
    m
}

/// A flat round disc lying down (water in a tub or a pool).
fn disc(r: Vec2, c: Color) -> Mesh3 {
    let mut m = Mesh3::new();
    let seg = 32;
    m.pos.push([0.0, 0.0, 0.0]);
    m.nrm.push([0.0, 1.0, 0.0]);
    m.col.push(lin(c));
    for i in 0..seg {
        let a = i as f32 / seg as f32 * std::f32::consts::TAU;
        m.pos.push([a.cos() * r.x, 0.0, a.sin() * r.y]);
        m.nrm.push([0.0, 1.0, 0.0]);
        m.col.push(lin(c));
    }
    for i in 0..seg {
        m.idx.extend([0, 1 + (i + 1) % seg, 1 + i]);
    }
    m
}

/// A soft round shadow on the floor (alpha falling off from the middle).
fn shadow(r: Vec2) -> Mesh3 {
    let mut m = Mesh3::new();
    let rings = 6;
    let seg = 28;
    for j in 0..=rings {
        let t = j as f32 / rings as f32;
        for i in 0..seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            m.pos.push([a.cos() * r.x * t, 0.0, a.sin() * r.y * t]);
            m.nrm.push([0.0, 1.0, 0.0]);
            let k = (1.0 - t * t).powi(2);
            m.col.push([0.0, 0.0, 0.0, 0.42 * k]);
        }
    }
    for j in 0..rings {
        for i in 0..seg {
            let (a, b) = (j * seg + i, j * seg + (i + 1) % seg);
            m.idx.extend([a, b, a + seg, b, b + seg, a + seg]);
        }
    }
    m
}

fn hash(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    h = (h ^ (h >> 15)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// The materials the sets share.
pub struct Mats {
    pub plain: MaterialId,
    pub satin: MaterialId,
    pub shadow: MaterialId,
    pub water: MaterialId,
    pub glow: MaterialId,
    /// Cosy: the props' toon (a softer highlight than the animals').
    pub toon: MaterialId,
}

impl Mats {
    pub fn new(ctx: &mut Ctx) -> Mats {
        Mats {
            plain: ctx.material3d(&Pbr {
                roughness: 0.85,
                reflectance: 0.3,
                ..Pbr::default()
            }),
            satin: ctx.material3d(&Pbr {
                roughness: 0.35,
                reflectance: 0.5,
                ..Pbr::default()
            }),
            shadow: ctx.material3d(&Pbr {
                base: Color::WHITE,
                unlit: true,
                alpha: Alpha::Blend,
                fog: false,
                ..Pbr::default()
            }),
            water: ctx.material3d(&Pbr {
                base: Color::srgba(0.55, 0.82, 1.0, 0.7),
                roughness: 0.05,
                reflectance: 0.8,
                alpha: Alpha::Blend,
                ..Pbr::default()
            }),
            glow: ctx.material3d(&Pbr {
                unlit: true,
                ..Pbr::default()
            }),
            toon: crate::cosy::toon_material_with(ctx, 0.3),
        }
    }
}

/// A built scene: its nodes (removed together), its camera.
pub struct Stage {
    pub nodes: Vec<Node>,
    pub cam: Camera3,
    pub place: Option<Place>,
    pub style: Style,
    /// Each lane's furniture (swapped as the animals change).
    lanes: Vec<Vec<Node>>,
}

/// Sends a Cosy kit's meshes (flat, toon, see-through), returning the
/// nodes.
fn send_kit(ctx: &mut Ctx, mats: &Mats, k: &Kit) -> Vec<Node> {
    let mut out = Vec::new();
    for (p, mat) in [
        (&k.flat, mats.glow),
        (&k.toon, mats.toon),
        (&k.blend, mats.shadow),
    ] {
        if p.m.idx.is_empty() {
            continue;
        }
        let id = ctx.mesh3d(&p.mesh());
        out.push(ctx.spawn3d_with(
            Some(id),
            Some(mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        ));
    }
    out
}

impl Stage {
    fn add(&mut self, ctx: &mut Ctx, m: &Mesh3, mat: MaterialId, tf: Tf3) -> Node {
        let id = ctx.mesh3d(m);
        let n = ctx.spawn3d_with(
            Some(id),
            Some(mat),
            None,
            tf,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
        self.nodes.push(n);
        n
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for n in self.nodes.drain(..) {
            ctx.despawn(n);
        }
        for l in self.lanes.drain(..) {
            for n in l {
                ctx.despawn(n);
            }
        }
    }

    /// The scene's light and look (`tier`: render scale, bloom).
    pub fn look(ctx: &mut Ctx, tier: &Tier, place: Option<Place>, style: Style) {
        if style == Style::Cosy {
            // Pastel and flat: no tone curve (the colours are the
            // concept's), no bloom, the gentlest vignette. Cheap enough
            // to draw a little sharper than the fur's tier.
            let clear = match place {
                Some(Place::Vet) => c3(1.0, 0.9, 0.86),
                Some(Place::Salon) => c3(0.96, 0.93, 0.99),
                _ => c3(0.85, 0.92, 1.0),
            };
            ctx.scene3d(&Scene3d {
                msaa: tier.cosy_msaa,
                render_scale: tier.cosy_scale,
                sharpen: 0.25,
                clear,
            });
            ctx.ambient3d(c3(1.0, 1.0, 1.0), 300.0);
            ctx.fog3d(&Fog::Off, None);
            ctx.post3d(&Post {
                tonemap: op::TONEMAP_NONE,
                exposure_ev: 0.0,
                bloom: 0.0,
                ..Post::default()
            });
            ctx.grade3d(&Grade {
                contrast: 1.0,
                saturation: 1.0,
                vignette: 0.08,
                vignette_softness: 0.8,
                tint: Vec3::new(1.0, 0.99, 0.99),
                ..Grade::default()
            });
            return;
        }
        let clear = match place {
            Some(Place::Vet) => c3(0.8, 0.92, 0.88),
            Some(Place::Salon) => c3(0.9, 0.85, 0.96),
            _ => c3(0.8, 0.9, 1.0),
        };
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.35,
            clear,
        });
        ctx.ambient3d(c3(0.85, 0.9, 1.0), 520.0);
        ctx.fog3d(&Fog::Off, None);
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: -0.35,
            bloom: tier.bloom,
            ..Post::default()
        });
        ctx.grade3d(&Grade {
            contrast: 1.1,
            saturation: 1.1,
            vignette: 0.22,
            vignette_softness: 0.7,
            tint: Vec3::new(1.02, 1.0, 0.98),
            ..Grade::default()
        });
    }

    /// A place's room for `n` players.
    pub fn new(ctx: &mut Ctx, mats: &Mats, place: Place, n: usize, style: Style) -> Stage {
        let mut s = Stage {
            nodes: Vec::new(),
            cam: camera(n),
            place: Some(place),
            style,
            lanes: Vec::new(),
        };
        if style == Style::Cosy {
            let mut k = Kit::default();
            cosyset::room(&mut k, place, n);
            s.nodes.extend(send_kit(ctx, mats, &k));
            return s;
        }
        s.lights(ctx);
        match place {
            Place::Vet => s.clinic(ctx, mats),
            Place::Salon => s.salon(ctx, mats),
            Place::Play => s.garden(ctx, mats),
        }
        s
    }

    /// The garden for the title and the end, seen wider.
    pub fn lawn(ctx: &mut Ctx, mats: &Mats, style: Style) -> Stage {
        let mut s = Stage {
            nodes: Vec::new(),
            cam: wide_camera(),
            place: None,
            style,
            lanes: Vec::new(),
        };
        if style == Style::Cosy {
            let mut k = Kit::default();
            cosyset::garden(&mut k);
            s.nodes.extend(send_kit(ctx, mats, &k));
            return s;
        }
        s.lights(ctx);
        s.garden(ctx, mats);
        s
    }

    fn lights(&mut self, ctx: &mut Ctx) {
        // The window's warm key, from above left and in front.
        let key = ctx.light3d(
            &Light::sun(c3(1.0, 0.95, 0.86), 6_500.0, 0),
            None,
            Tf3::looking_dir(Vec3::new(0.55, -0.62, -0.56)),
        );
        // A warm back light above and behind: a rim of light on the fur.
        let back = ctx.light3d(
            &Light::point(c3(1.0, 0.9, 0.75), 1.2e4, 3.0),
            None,
            Tf3::at(0.2, 0.62, -0.3),
        );
        // A cool soft fill from the right.
        let fill = ctx.light3d(
            &Light::point(c3(0.8, 0.88, 1.0), 1.4e4, 4.0),
            None,
            Tf3::at(0.9, 0.35, 0.9),
        );
        self.nodes.extend([key, back, fill]);
    }

    fn table(&mut self, ctx: &mut Ctx, mats: &Mats, top: Color, edge: Color) {
        let m = Mesh3::cuboid(Vec3::new(6.0, 0.06, 3.2)).colored(edge);
        self.add(ctx, &m, mats.satin, Tf3::at(0.0, -0.031, 0.85));
        let t = floor(6.0, 3.2, 48, 24, |x, z| {
            dadtainment_sdk::mix(
                top,
                dadtainment_sdk::shade(top, 0.94),
                ((x * 3.0).sin() * (z * 5.0).cos() * 0.5 + 0.5) * 0.4,
            )
        });
        self.add(ctx, &t, mats.plain, Tf3::at(0.0, 0.0005, 0.85));
    }

    fn clinic(&mut self, ctx: &mut Ctx, mats: &Mats) {
        let mint = c3(0.58, 0.8, 0.74);
        let w = wall(6.0, 2.4, 30, 12, |u, v| {
            let base = dadtainment_sdk::mix(c3(0.7, 0.88, 0.82), mint, v);
            // White panelling low on the wall.
            if v < 0.2 {
                c3(0.9, 0.92, 0.9)
            } else {
                dadtainment_sdk::mix(
                    base,
                    c3(0.85, 0.95, 0.9),
                    (1.0 - (u - 0.3).abs() * 2.0).max(0.0) * 0.3,
                )
            }
        });
        self.add(ctx, &w, mats.plain, Tf3::at(0.0, -0.3, -0.75));
        self.table(ctx, mats, c3(0.86, 0.93, 0.97), c3(0.75, 0.78, 0.82));
    }

    fn salon(&mut self, ctx: &mut Ctx, mats: &Mats) {
        // A lilac wall with soft pastel stripes, a white rail low down.
        let lilac = c3(0.68, 0.58, 0.9);
        let w = wall(6.0, 2.4, 96, 8, |u, v| {
            let stripe = ((u * 48.0).fract() - 0.5).abs() < 0.25;
            let c = if stripe { lilac } else { c3(0.78, 0.7, 0.94) };
            if (0.22..0.25).contains(&v) {
                c3(0.96, 0.95, 0.98)
            } else {
                c
            }
        });
        self.add(ctx, &w, mats.satin, Tf3::at(0.0, -0.3, -0.75));
        self.table(ctx, mats, c3(0.98, 0.8, 0.86), c3(0.8, 0.8, 0.85));
    }

    fn garden(&mut self, ctx: &mut Ctx, mats: &Mats) {
        let sky = wall(14.0, 5.0, 10, 10, |_, v| {
            dadtainment_sdk::mix(c3(0.95, 0.97, 0.98), c3(0.62, 0.82, 1.0), v)
        });
        self.add(ctx, &sky, mats.glow, Tf3::at(0.0, -0.5, -4.0));
        // Soft round hedges and a few flowers, far behind.
        let mut hedge = Part::new();
        for i in 0..16 {
            let x = -4.0 + i as f32 * 0.55 + hash(i) * 0.2;
            let r = 0.36 + hash(i + 40) * 0.2;
            let g = dadtainment_sdk::mix(c3(0.42, 0.66, 0.36), c3(0.58, 0.78, 0.42), hash(i + 7));
            hedge.ellipsoid(
                Vec3::new(x, 0.05, -2.9 - hash(i + 3) * 0.4),
                Vec3::new(r, r * 0.75, r * 0.6),
                Quat::IDENTITY,
                24,
                12,
                |d, p| {
                    // Leafy: light and shade dappled over it.
                    let leaf =
                        ((p.x * 23.0).sin() * (p.y * 29.0).sin() * (p.z * 19.0).cos()) * 0.5 + 0.5;
                    bare(dadtainment_sdk::shade(g, 0.8 + 0.25 * d.y + 0.12 * leaf))
                },
            );
        }
        // Little daisies in the grass.
        for i in 0..40 {
            let x = -2.4 + hash(i + 90) * 4.8;
            let z = -1.9 + hash(i + 120) * 1.3;
            let petal =
                [c3(1.0, 1.0, 1.0), c3(1.0, 0.78, 0.86), c3(0.86, 0.8, 1.0)][i as usize % 3];
            hedge.ellipsoid(
                Vec3::new(x, 0.012, z),
                Vec3::new(0.018, 0.005, 0.018),
                Quat::IDENTITY,
                10,
                4,
                |_, _| bare(petal),
            );
            hedge.ellipsoid(
                Vec3::new(x, 0.016, z),
                Vec3::new(0.007, 0.004, 0.007),
                Quat::IDENTITY,
                6,
                4,
                |_, _| bare(c3(1.0, 0.85, 0.3)),
            );
        }
        let hm = hedge.mesh();
        self.add(ctx, &hm, mats.plain, Tf3::IDENTITY);
        let grass = floor(10.0, 6.0, 50, 30, |x, z| {
            let n =
                ((x * 2.7).sin() * (z * 3.1).cos() + (x * 7.3 + z * 5.1).sin() * 0.5) * 0.5 + 0.5;
            dadtainment_sdk::mix(c3(0.55, 0.78, 0.42), c3(0.66, 0.86, 0.48), n)
        });
        self.add(ctx, &grass, mats.plain, Tf3::at(0.0, 0.0, -1.5));
    }

    /// The furniture for each lane's animal (the scale pad, the mat, the
    /// tub, the pool, the blanket), with a soft shadow; replaced when the
    /// next animal comes.
    pub fn furnish(&mut self, ctx: &mut Ctx, mats: &Mats, lane: usize, x: f32, set: Set) {
        while self.lanes.len() <= lane {
            self.lanes.push(Vec::new());
        }
        for n in self.lanes[lane].drain(..) {
            ctx.despawn(n);
        }
        if self.style == Style::Cosy {
            // (Two players' lanes sit either side of the middle.)
            let mut k = Kit::default();
            cosyset::furnish(&mut k, x, set, x.abs() > 0.01);
            let nodes = send_kit(ctx, mats, &k);
            self.lanes[lane].extend(nodes);
            return;
        }
        let mut add = |ctx: &mut Ctx, m: &Mesh3, mat: MaterialId, tf: Tf3| {
            let id = ctx.mesh3d(m);
            let n = ctx.spawn3d_with(Some(id), Some(mat), None, tf, op::NODEF_VISIBLE, 1);
            self.lanes[lane].push(n);
        };
        let at = Vec3::new(x, 0.0, 0.0);
        match set {
            Set::Scale => {
                let pad = Mesh3::cuboid(Vec3::new(0.4, 0.016, 0.3)).colored(c3(0.72, 0.84, 0.92));
                add(
                    ctx,
                    &pad,
                    mats.satin,
                    Tf3::at_v(at + Vec3::new(0.0, 0.01, 0.0)),
                );
                let screen =
                    Mesh3::cuboid(Vec3::new(0.07, 0.022, 0.008)).colored(c3(0.55, 0.85, 0.8));
                add(
                    ctx,
                    &screen,
                    mats.satin,
                    Tf3::at_v(at + Vec3::new(0.14, 0.012, 0.152)),
                );
            }
            Set::Mat => {
                let mat = floor(0.5, 0.4, 10, 8, |x, z| {
                    if ((x * 30.0).floor() + (z * 30.0).floor()) as i32 % 2 == 0 {
                        c3(0.72, 0.86, 0.96)
                    } else {
                        c3(0.78, 0.9, 0.98)
                    }
                });
                add(
                    ctx,
                    &mat,
                    mats.plain,
                    Tf3::at_v(at + Vec3::new(0.0, 0.002, 0.0)),
                );
            }
            Set::Tub => {
                // A shallow white tub: a soft rim round the puppy, water in it.
                let mut rim = Part::new();
                let pts: Vec<Vec3> = (0..=32)
                    .map(|i| {
                        let a = i as f32 / 32.0 * std::f32::consts::TAU;
                        Vec3::new(a.cos() * 0.27, 0.035, a.sin() * 0.21)
                    })
                    .collect();
                rim.tube(&pts, 10, 1, |_| 0.03, |_, _| bare(c3(0.97, 0.97, 0.99)));
                add(ctx, &rim.mesh(), mats.satin, Tf3::at_v(at));
                let water = disc(Vec2::new(0.26, 0.2), c3(0.7, 0.88, 1.0));
                add(
                    ctx,
                    &water,
                    mats.water,
                    Tf3::at_v(at + Vec3::new(0.0, 0.03, 0.0)),
                );
            }
            Set::Pool => {
                let mut rim = Part::new();
                let pts: Vec<Vec3> = (0..=32)
                    .map(|i| {
                        let a = i as f32 / 32.0 * std::f32::consts::TAU;
                        Vec3::new(a.cos() * 0.25, 0.04, a.sin() * 0.2)
                    })
                    .collect();
                rim.tube(&pts, 10, 1, |_| 0.04, |_, _| bare(c3(0.45, 0.75, 0.98)));
                add(ctx, &rim.mesh(), mats.satin, Tf3::at_v(at));
                let water = disc(Vec2::new(0.24, 0.19), c3(0.62, 0.86, 1.0));
                add(
                    ctx,
                    &water,
                    mats.water,
                    Tf3::at_v(at + Vec3::new(0.0, 0.03, 0.0)),
                );
            }
            Set::Blanket => {
                let b = floor(0.62, 0.5, 62, 50, |x, z| {
                    let cx = ((x / 0.06).floor() as i32).rem_euclid(2);
                    let cz = ((z / 0.06).floor() as i32).rem_euclid(2);
                    match cx + cz {
                        0 => c3(0.98, 0.96, 0.94),
                        1 => c3(0.97, 0.66, 0.68),
                        _ => c3(0.92, 0.45, 0.5),
                    }
                });
                add(
                    ctx,
                    &b,
                    mats.plain,
                    Tf3::at_v(at + Vec3::new(0.0, 0.003, 0.02)),
                );
            }
        }
        let sh = shadow(Vec2::new(0.19, 0.15));
        let y = if matches!(set, Set::Tub | Set::Pool) {
            0.032
        } else {
            0.006
        };
        add(
            ctx,
            &sh,
            mats.shadow,
            Tf3::at_v(at + Vec3::new(0.01, y, -0.01)),
        );
    }

    /// Keeps the first `n` lanes' furniture (a player left).
    pub fn retain_lanes(&mut self, ctx: &mut Ctx, n: usize) {
        while self.lanes.len() > n {
            for node in self.lanes.pop().unwrap_or_default() {
                ctx.despawn(node);
            }
        }
    }

    /// Soft shadows under animals that aren't on a lane's furniture (the
    /// title's and the end's lineups).
    pub fn shadow_at(&mut self, ctx: &mut Ctx, mats: &Mats, at: Vec3, s: f32) {
        if self.style == Style::Cosy {
            let mut k = Kit::default();
            k.shadow(
                at + Vec3::new(0.0, 0.004, 0.02 * s),
                Vec2::new(0.26, 0.1) * s,
            );
            let nodes = send_kit(ctx, mats, &k);
            self.nodes.extend(nodes);
            return;
        }
        let sh = shadow(Vec2::new(0.19, 0.15) * s);
        self.add(
            ctx,
            &sh,
            mats.shadow,
            Tf3::at_v(at + Vec3::new(0.0, 0.004, 0.0)),
        );
    }
}
