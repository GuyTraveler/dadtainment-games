//! The snowy village at dusk, built once on the title screen: a square of
//! cottages with warm windows and fairy lights along their eaves, lamp
//! posts, a ring of pines and gentle hills, the big tree at the north end,
//! the sky, the falling snow, and pools of snow puffs and sparkles that
//! every mini-game shares. The hill for sledding is sled.rs's.
//!
//! The light: the sun has just set. A cool lavender sky light from high in
//! the west (the scene's "sun", no real-time shadow on the phones), a blue
//! ambient, a rose-amber afterglow low in the sky, and the warmth all
//! coming from emissive windows, lanterns and bulbs that bloom. One or two
//! real warm lamps hang over the stage being played (quality.rs).
//!
//! Every piece is registered with its bounds and triangles (`Piece`), so
//! the budget test (budget.rs) counts what each camera of each mini-game
//! actually has in view.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, ShaderMat, ShaderSrc,
    Tf3, Vec3,
};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, Deco};
use crate::mesh::*;
use crate::quality::Tier;
use crate::shaders;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The big tree's place (the north end of the square).
pub const TREE_AT: Vec3 = Vec3::new(0.0, 0.0, -11.0);
/// Bulbs on the big tree.
pub const TREE_BULBS: usize = 170;
/// The last light's direction of travel (from the afterglow, low in the
/// west-north-west: the sky's glow is drawn the same way).
pub const SUN_DIR: Vec3 = Vec3::new(0.75, -0.32, 0.55);
/// Particle pools.
pub const PUFFS: usize = 120;
pub const SPARKS: usize = 96;
const FLAKES: usize = 1800;

/// What a piece of the scene belongs to (shown with its mini-game). The
/// budget test (budget.rs) reads these.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Set {
    /// Always drawn: the sky, the falling snow, puffs and sparkles.
    Always,
    /// The square and its cottages, lamps and the big tree.
    Village,
    /// The pines round the village (the hill has its own forest).
    Forest,
    /// The finished decorations on the tree (hidden while decorating).
    TreeDone,
    /// One stretch of the sledding hill (by index).
    Hill(usize),
    /// A mini-game's own props.
    Fight,
    Snowmen,
    Sled,
    Decorating,
}

/// A registered piece: where it is, how big, how many triangles (the
/// budget test counts the pieces in each camera's view).
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Piece {
    pub name: &'static str,
    pub set: Set,
    pub centre: Vec3,
    pub radius: f32,
    pub tris: usize,
}

/// The bounding sphere of a mesh placed by `tf`.
pub fn bounds(m: &Mesh3, tf: &Tf3) -> (Vec3, f32) {
    if m.pos.is_empty() {
        return (tf.pos, 0.0);
    }
    let mx = tf.matrix();
    let pts: Vec<Vec3> = m
        .pos
        .iter()
        .map(|p| mx.transform_point3(Vec3::from(*p)))
        .collect();
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let c = (lo + hi) * 0.5;
    (c, (hi - lo).length() * 0.5)
}

/// The materials everything is drawn with.
#[derive(Clone, Copy, Debug)]
pub struct Mats {
    /// Vertex colours, matte (wood, plaster, pine, cloth).
    pub vcol: MaterialId,
    /// Vertex colours, glossy (baubles, the sled's paint, the hat).
    pub gloss: MaterialId,
    /// Vertex colours, a soft metal (bells, tinsel, the star's rim).
    pub gold: MaterialId,
    /// Packed and fresh snow (sparkling).
    pub snow: MaterialId,
    pub window: MaterialId,
    /// Lantern glass and star: emissive.
    pub lantern: MaterialId,
    pub star: MaterialId,
    /// The collectible stars on the hill.
    pub gold_glow: MaterialId,
}

/// A pool of small particles (snow puffs or sparkles), simulated here and
/// sent as one instance group.
pub struct Pool {
    pub group: Node,
    parts: Vec<Part>,
    dirty: bool,
    gravity: f32,
    drag: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Part {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

impl Pool {
    fn spawn(
        ctx: &mut Ctx,
        mesh: MeshId,
        mat: MaterialId,
        n: usize,
        gravity: f32,
        drag: f32,
    ) -> Pool {
        let items = vec![
            Tf3 {
                scale: Vec3::ZERO,
                ..Tf3::IDENTITY
            };
            n
        ];
        let group = ctx.instances3d(
            mesh,
            mat,
            None,
            &items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        Pool {
            group,
            parts: vec![Part::default(); n],
            dirty: false,
            gravity,
            drag,
        }
    }

    /// A burst of `count` at `at`: flung out at about `speed` (m/s), up a
    /// little more than sideways, each about `size` m across, living
    /// about `life` s.
    pub fn burst(&mut self, at: Vec3, count: usize, speed: f32, size: f32, life: f32, seed: u32) {
        let mut placed = 0;
        let free: Vec<usize> = (0..self.parts.len())
            .filter(|&i| self.parts[i].age >= self.parts[i].life)
            .collect();
        // Take free ones first, then the oldest.
        let mut order = free;
        if order.len() < count {
            let mut busy: Vec<usize> = (0..self.parts.len())
                .filter(|i| !order.contains(i))
                .collect();
            busy.sort_by(|a, b| {
                (self.parts[*b].age / self.parts[*b].life.max(0.01))
                    .total_cmp(&(self.parts[*a].age / self.parts[*a].life.max(0.01)))
            });
            order.extend(busy);
        }
        for (k, &i) in order.iter().take(count).enumerate() {
            let h = |j: u32| hash(seed.wrapping_mul(977).wrapping_add(k as u32 * 13 + j));
            let a = h(1) * TAU;
            let up = 0.35 + h(2) * 0.9;
            let dir = Vec3::new(a.cos(), up, a.sin()).normalize();
            self.parts[i] = Part {
                pos: at + dir * size * 0.3,
                vel: dir * speed * (0.5 + h(3) * 0.7),
                age: 0.0,
                life: life * (0.6 + h(4) * 0.6),
                size: size * (0.6 + h(5) * 0.8),
            };
            placed += 1;
        }
        if placed > 0 {
            self.dirty = true;
        }
    }

    pub fn active(&self) -> bool {
        self.parts.iter().any(|p| p.age < p.life)
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if !self.dirty && !self.active() {
            return;
        }
        let mut items = Vec::with_capacity(self.parts.len());
        for p in &mut self.parts {
            if p.age < p.life {
                p.age += dt;
                p.vel.y -= self.gravity * dt;
                p.vel *= (-self.drag * dt).exp();
                p.pos += p.vel * dt;
                if p.pos.y < 0.03 && self.gravity > 0.0 {
                    p.pos.y = 0.03;
                    p.vel.y = 0.0;
                }
            }
            let k = (p.age / p.life.max(1e-3)).clamp(0.0, 1.0);
            let s = if p.age < p.life {
                p.size * (0.4 + 0.9 * (k * 3.0).min(1.0)) * (1.0 - k * k)
            } else {
                0.0
            };
            items.push(Tf3 {
                pos: p.pos,
                rot: Quat::IDENTITY,
                scale: Vec3::splat(s),
            });
        }
        ctx.set_instances3d(self.group, 0, &items);
        self.dirty = self.active();
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for p in &mut self.parts {
            p.age = p.life;
        }
        self.dirty = true;
        self.update(ctx, 0.0);
    }
}

/// The big tree's lights and star.
pub struct TreeLights {
    pub bulbs: Node,
    pub mat: MaterialId,
    pub star: Node,
    pub star_halo: Node,
    /// The finished decorations (other mini-games show the tree done).
    pub done: Node,
    /// Lit below this height (m), on (0..1), pulse.
    pub lit: f32,
    pub on: f32,
    pub pulse: f32,
    pub star_y: f32,
    /// How far in front of the tree the star floats (0 on top).
    pub star_front: f32,
    pub star_shown: bool,
}

pub struct World {
    pub mats: Mats,
    pub pieces: Vec<Piece>,
    village: Vec<Node>,
    forest: Vec<Node>,
    sky: Node,
    sky_mat: MaterialId,
    flakes_mat: MaterialId,
    snow_mat: MaterialId,
    eave_mat: MaterialId,
    lamp_halo_mat: MaterialId,
    star_halo_mat: MaterialId,
    pub tree: TreeLights,
    pub puffs: Pool,
    pub sparks: Pool,
    lamps: Vec<Node>,
    sun: Option<Node>,
    tier: Tier,
    /// More snow for a while (finales): extra share, fading.
    snow_boost: f32,
    /// The grade's warmth (0 dusk .. 1 everything lit: finales).
    pub warmth: f32,
    warmth_shown: f32,
    /// Lamp posts' lantern positions (stage lamps pick the nearest).
    pub lanterns: Vec<Vec3>,
    /// The houses' doors (pictures, the sled's finish).
    pub doors: Vec<Vec3>,
}

/// Where the cottages stand: (x, z, yaw, floors, style, width).
pub fn houses() -> Vec<(f32, f32, f32, u32, u32, f32)> {
    let mut v = Vec::new();
    for (k, x) in [-21.0f32, -10.5, 0.0, 10.5, 21.0].into_iter().enumerate() {
        v.push((x, -27.0, 0.0, 1 + (k as u32 + 1) % 2, k as u32, 8.0));
        v.push((x, 27.0, PI, 1 + k as u32 % 2, k as u32 + 3, 8.0));
    }
    for (k, z) in [-13.0f32, 0.0, 13.0].into_iter().enumerate() {
        v.push((-27.0, z, FRAC_PI_2, 1 + k as u32 % 2, k as u32 + 1, 8.5));
        v.push((
            27.0,
            z,
            -FRAC_PI_2,
            1 + (k as u32 + 1) % 2,
            k as u32 + 4,
            8.5,
        ));
    }
    v
}

/// Lamp posts round the square.
pub fn lamp_spots() -> Vec<Vec3> {
    vec![
        Vec3::new(-14.0, 0.0, -16.0),
        Vec3::new(14.0, 0.0, -16.0),
        Vec3::new(-17.0, 0.0, 0.0),
        Vec3::new(17.0, 0.0, 0.0),
        Vec3::new(-14.0, 0.0, 16.0),
        Vec3::new(14.0, 0.0, 16.0),
    ]
}

/// The ground's height (the square is flat; hills rise beyond the houses).
pub fn ground_h(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let hill = smoothstep(36.0, 110.0, r) * 14.0 * (0.6 + 0.8 * vnoise(x * 0.02 + 3.0, z * 0.02));
    let lumps = (vnoise(x * 0.25, z * 0.25) - 0.5) * 0.12 * smoothstep(18.0, 30.0, r);
    let h = hill + lumps;
    // The sled run's way in from the north, and its run-out: the ground
    // kept under the run's snow (the hill rose over its last stretch, and
    // the sleds ended under it).
    let lane = (1.0 - smoothstep(crate::sled::HALF + 3.0, crate::sled::HALF + 9.0, x.abs()))
        * (1.0 - smoothstep(-35.0, -31.5, z));
    if lane > 0.0 {
        let under = crate::sled::run_surface(x, z) - 0.06;
        h + (h.min(under) - h) * lane
    } else {
        h
    }
}

fn ground_mesh() -> Mesh3 {
    let (w, d) = (260.0f32, 200.0f32);
    let (z0, n) = (-60.0f32, 64u32);
    let mut m = Mesh3::new();
    let nz = (n as f32 * d / w) as u32;
    for j in 0..=nz {
        for i in 0..=n {
            // Finer cells near the square (where the cameras look).
            let u = i as f32 / n as f32 * 2.0 - 1.0;
            let v = j as f32 / nz as f32;
            let x = u.signum() * u.abs().powf(1.6) * w * 0.5;
            let z = z0 + v.powf(1.0) * d;
            let y = ground_h(x, z);
            // Bluer in the dips and along the walls (occlusion), a faint
            // warm tint near the windows.
            let r = (x * x + z * z).sqrt();
            let near_houses = smoothstep(18.0, 23.0, r.min(x.abs().max(z.abs())))
                * (1.0 - smoothstep(30.0, 34.0, x.abs().max(z.abs())));
            let col = dadtainment_sdk::mix(snow(), lin(1.0, 0.9, 0.78), near_houses * 0.25);
            m.vertex(
                Vec3::new(x, y, z),
                Vec3::Y,
                Some(Vec2::new(x * 0.1, z * 0.1)),
                Some(col),
            );
        }
    }
    let wr = n + 1;
    for j in 0..nz {
        for i in 0..n {
            let (a, b) = (j * wr + i, (j + 1) * wr + i);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m.compute_normals();
    m
}

/// Pines round the village: (position, height, near detail).
pub fn pine_spots() -> Vec<(Vec3, f32, bool)> {
    let mut v = Vec::new();
    // Corners of the square, between the rows of houses.
    for (x, z) in [
        (-25.0f32, -24.0f32),
        (25.0, -24.0),
        (-25.0, 24.0),
        (25.0, 24.0),
        (-16.0, -31.0),
        (16.0, -31.0),
        (-31.0, 7.0),
        (31.0, -7.0),
    ] {
        v.push((
            Vec3::new(x, ground_h(x, z), z),
            6.5 + hash((x * 3.0 + z) as i32 as u32) * 2.0,
            true,
        ));
    }
    // A ring of forest beyond, leaving the sled's way in from the north.
    let mut k = 0u32;
    for ring in 0..3 {
        let r0 = 40.0 + ring as f32 * 16.0;
        let n = 26 + ring * 8;
        for i in 0..n {
            k += 1;
            let a = i as f32 / n as f32 * TAU + hash(k) * 0.2;
            let r = r0 + hash(k + 500) * 10.0;
            let (x, z) = (a.cos() * r, a.sin() * r);
            if z < -35.0 && x.abs() < 16.0 {
                continue;
            }
            v.push((
                Vec3::new(x, ground_h(x, z) - 0.2, z),
                7.0 + hash(k + 900) * 5.0,
                ring == 0,
            ));
        }
    }
    v
}

impl World {
    pub fn spawn(ctx: &mut Ctx, tier: Tier) -> World {
        let vcol = ctx.material3d(&Pbr {
            roughness: 0.85,
            reflectance: 0.3,
            ..Pbr::default()
        });
        let gloss = ctx.material3d(&Pbr {
            roughness: 0.18,
            reflectance: 0.75,
            ..Pbr::default()
        });
        let gold = ctx.material3d(&Pbr {
            roughness: 0.3,
            metallic: 0.7,
            reflectance: 0.8,
            emissive: Vec3::new(0.08, 0.05, 0.01),
            ..Pbr::default()
        });
        let snow_mat = ctx.shader_material(&ShaderMat {
            params: &snow_params(&tier),
            ..ShaderMat::new(ShaderSrc::Inline(shaders::SNOW))
        });
        let window = ctx.shader_material(&ShaderMat {
            params: &[[1.0, 0.62, 0.3, 5.0], [0.6, 0.15, 0.12, 0.9]],
            fog: true,
            ..ShaderMat::new(ShaderSrc::Inline(shaders::WINDOW))
        });
        let lantern = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.78, 0.45), 6.0));
        let star = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.85, 0.4), 9.0));
        // (The stars' gold: 5.0, up from 4.0, to read from afar.)
        let gold_glow = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.82, 0.32), 5.0));
        let halo = |ctx: &mut Ctx, c: [f32; 4], size: f32, flicker: f32| {
            ctx.shader_material(&ShaderMat {
                alpha: Alpha::Add,
                vertex: true,
                depth_write: false,
                double_sided: true,
                params: &[c, [size, flicker, 0.0, 0.0]],
                ..ShaderMat::new(ShaderSrc::Inline(shaders::HALO))
            })
        };
        let lamp_halo_mat = halo(ctx, [1.0, 0.62, 0.28, 0.9], 0.9, 0.08);
        let star_halo_mat = halo(ctx, [1.0, 0.8, 0.35, 1.6], 1.8, 0.0);
        let mats = Mats {
            vcol,
            gloss,
            gold,
            snow: snow_mat,
            window,
            lantern,
            star,
            gold_glow,
        };
        let mut w = World {
            mats,
            pieces: Vec::new(),
            village: Vec::new(),
            forest: Vec::new(),
            sky: Node(0),
            sky_mat: MaterialId(0),
            flakes_mat: MaterialId(0),
            snow_mat,
            eave_mat: MaterialId(0),
            lamp_halo_mat,
            star_halo_mat,
            tree: TreeLights {
                bulbs: Node(0),
                mat: MaterialId(0),
                star: Node(0),
                star_halo: Node(0),
                done: Node(0),
                lit: 99.0,
                on: 1.0,
                pulse: 0.0,
                star_y: art::TREE_TOP + 0.45,
                star_front: 0.0,
                star_shown: true,
            },
            puffs: Pool {
                group: Node(0),
                parts: Vec::new(),
                dirty: false,
                gravity: 0.0,
                drag: 0.0,
            },
            sparks: Pool {
                group: Node(0),
                parts: Vec::new(),
                dirty: false,
                gravity: 0.0,
                drag: 0.0,
            },
            lamps: Vec::new(),
            sun: None,
            tier,
            snow_boost: 0.0,
            warmth: 0.0,
            warmth_shown: -1.0,
            lanterns: Vec::new(),
            doors: Vec::new(),
        };
        w.build_sky(ctx);
        w.build_village(ctx);
        w.build_tree(ctx);
        w.build_fx(ctx);
        w.set_tier(ctx, tier);
        w
    }

    /// Registers a static mesh as a node.
    pub fn place(
        &mut self,
        ctx: &mut Ctx,
        name: &'static str,
        set: Set,
        m: &Mesh3,
        mat: MaterialId,
        t: Tf3,
        flags: u8,
    ) -> Node {
        let mesh = ctx.mesh3d(m);
        let n = ctx.spawn3d_with(Some(mesh), Some(mat), None, t, flags, 1);
        let (centre, radius) = bounds(m, &t);
        self.pieces.push(Piece {
            name,
            set,
            centre,
            radius,
            tris: tris(m),
        });
        n
    }

    /// Registers an instance group (counted whole when any of it shows).
    pub fn place_instances(
        &mut self,
        ctx: &mut Ctx,
        name: &'static str,
        set: Set,
        m: &Mesh3,
        mat: MaterialId,
        items: &[Tf3],
        flags: u8,
    ) -> Node {
        let mesh = ctx.mesh3d(m);
        let n = ctx.instances3d(mesh, mat, None, items, flags, 1);
        if !items.is_empty() {
            let (mut lo, mut hi) = (items[0].pos, items[0].pos);
            for t in items {
                lo = lo.min(t.pos);
                hi = hi.max(t.pos);
            }
            let (_, r) = bounds(m, &Tf3::IDENTITY);
            let s = items
                .iter()
                .map(|t| t.scale.max_element())
                .fold(0.0, f32::max);
            self.pieces.push(Piece {
                name,
                set,
                centre: (lo + hi) * 0.5,
                radius: (hi - lo).length() * 0.5 + r * s,
                tris: tris(m) * items.len(),
            });
        }
        n
    }

    fn build_sky(&mut self, ctx: &mut Ctx) {
        let glow_dir = Vec3::new(-SUN_DIR.x, 0.0, -SUN_DIR.z).normalize();
        let moon = Vec3::new(0.45, 0.42, -0.79).normalize();
        let params = [
            [0.012, 0.016, 0.06, 1.0],
            [0.32, 0.26, 0.42, 0.22],
            [1.0, 0.42, 0.22, 0.9],
            [glow_dir.x, glow_dir.y, glow_dir.z, 1.0],
            [moon.x, moon.y, moon.z, 1.0],
        ];
        self.sky_mat = ctx.shader_material(&ShaderMat {
            fog: false,
            double_sided: true,
            params: &params,
            ..ShaderMat::new(ShaderSrc::Inline(shaders::SKY))
        });
        let dome = fix(Mesh3::sphere(900.0, 24, 14), Color::WHITE);
        let mesh = ctx.mesh3d(&dome);
        self.sky = ctx.spawn3d_with(
            Some(mesh),
            Some(self.sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.pieces.push(Piece {
            name: "sky",
            set: Set::Always,
            centre: Vec3::ZERO,
            radius: 1e6,
            tris: tris(&dome),
        });
    }

    fn build_village(&mut self, ctx: &mut Ctx) {
        let g = ground_mesh();
        let n = self.place(
            ctx,
            "ground",
            Set::Village,
            &g,
            self.snow_mat,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
        );
        self.village.push(n);
        // The cottages: each its own node (so each can be culled), and
        // all their windows in one draw.
        let mut windows = Mesh3::new();
        let mut eave_bulbs: Vec<Tf3> = Vec::new();
        for (k, &(x, z, yaw_a, floors, style, wdt)) in houses().iter().enumerate() {
            let h = art::house(wdt, 6.5, floors, style);
            let t = Tf3 {
                pos: Vec3::new(x, 0.0, z),
                rot: yaw(yaw_a),
                scale: Vec3::ONE,
            };
            let node = self.place(
                ctx,
                "cottage",
                Set::Village,
                &h.body,
                self.mats.vcol,
                t,
                op::NODEF_DEFAULT,
            );
            self.village.push(node);
            add(&mut windows, &h.windows, t);
            self.doors.push(t.matrix().transform_point3(h.door));
            // Fairy lights along the front eave, sagging between hooks.
            let (a, b) = (
                t.matrix().transform_point3(h.eave.0),
                t.matrix().transform_point3(h.eave.1),
            );
            let count = 16;
            for i in 0..count {
                let u = (i as f32 + 0.5) / count as f32;
                let seg = (u * 3.0).fract();
                let sag = (seg * PI).sin() * 0.22;
                let p = a.lerp(b, u) - Vec3::Y * sag;
                eave_bulbs.push(Tf3 {
                    pos: p,
                    rot: Quat::IDENTITY,
                    scale: Vec3::ONE,
                });
            }
            let _ = k;
        }
        // Each window gets its own seed (some rooms dark, most lit).
        let n = self.place(
            ctx,
            "windows",
            Set::Village,
            &windows,
            self.mats.window,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
        );
        self.village.push(n);
        self.eave_mat = ctx.shader_material(&ShaderMat {
            vertex: true,
            params: &[[99.0, 1.0, 0.0, 0.35], [3.2, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::BULBS))
        });
        let n = self.place_instances(
            ctx,
            "eave lights",
            Set::Village,
            &art::bulb(0.055),
            self.eave_mat,
            &eave_bulbs,
            op::NODEF_VISIBLE,
        );
        self.village.push(n);
        // Lamp posts with glowing lanterns and halos.
        let post = art::lamp_post();
        let glass = art::lamp_glass();
        let mut halos = Vec::new();
        for p in lamp_spots() {
            let n = self.place(
                ctx,
                "lamp",
                Set::Village,
                &post,
                self.mats.vcol,
                Tf3::at_v(p),
                op::NODEF_DEFAULT,
            );
            self.village.push(n);
            let n = self.place(
                ctx,
                "lantern",
                Set::Village,
                &glass,
                self.mats.lantern,
                Tf3::at_v(p),
                op::NODEF_VISIBLE,
            );
            self.village.push(n);
            halos.push(Tf3::at_v(p + Vec3::Y * 3.0));
            self.lanterns.push(p + Vec3::Y * 3.0);
        }
        let quad = fix(Mesh3::quad(1.0, 1.0), Color::WHITE);
        let n = self.place_instances(
            ctx,
            "lamp halos",
            Set::Village,
            &quad,
            self.lamp_halo_mat,
            &halos,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
        );
        self.village.push(n);
        // Pines: near ones in detail, the forest beyond simpler, grouped
        // by sector so each group can be culled.
        let near = art::pine(1.0, 1.0, 3);
        let far = art::pine(1.0, 0.0, 5);
        let spots = pine_spots();
        for sector in 0..8 {
            let pick = |want_near: bool| -> Vec<Tf3> {
                spots
                    .iter()
                    .filter(|(p, _, n)| {
                        *n == want_near
                            && (((p.z.atan2(p.x) + PI) / TAU * 8.0) as usize).min(7) == sector
                    })
                    .map(|(p, h, _)| Tf3 {
                        pos: *p,
                        rot: yaw(p.x * 1.7 + p.z),
                        scale: Vec3::splat(*h),
                    })
                    .collect()
            };
            let (a, b) = (pick(true), pick(false));
            if !a.is_empty() {
                let n = self.place_instances(
                    ctx,
                    "pines near",
                    Set::Forest,
                    &near,
                    self.mats.vcol,
                    &a,
                    op::NODEF_DEFAULT,
                );
                self.forest.push(n);
            }
            if !b.is_empty() {
                let n = self.place_instances(
                    ctx,
                    "forest",
                    Set::Forest,
                    &far,
                    self.mats.vcol,
                    &b,
                    op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
                );
                self.forest.push(n);
            }
        }
    }

    fn build_tree(&mut self, ctx: &mut Ctx) {
        let tree = art::big_tree();
        let t = Tf3::at_v(TREE_AT);
        let n = self.place(
            ctx,
            "big tree",
            Set::Village,
            &tree,
            self.mats.vcol,
            t,
            op::NODEF_DEFAULT,
        );
        self.village.push(n);
        self.tree.mat = ctx.shader_material(&ShaderMat {
            vertex: true,
            params: &[[99.0, 1.0, 0.0, 0.3], [3.5, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::BULBS))
        });
        let bulbs: Vec<Tf3> = art::tree_bulbs(TREE_BULBS)
            .into_iter()
            .map(|p| Tf3::at_v(TREE_AT + p))
            .collect();
        self.tree.bulbs = self.place_instances(
            ctx,
            "tree lights",
            Set::Village,
            &art::bulb(0.085),
            self.tree.mat,
            &bulbs,
            op::NODEF_VISIBLE,
        );
        self.village.push(self.tree.bulbs);
        // The finished decorations (shown when the tree isn't being
        // decorated): baubles, bells, canes and tinsel all round.
        let mut gloss = Mesh3::new();
        let mut metal = Mesh3::new();
        for i in 0..44u32 {
            let tt = (i as f32 + 0.5) / 44.0;
            let y = art::TREE_BASE + 0.4 + tt * (art::TREE_TOP - art::TREE_BASE - 1.4);
            let a = i as f32 * 2.399 + 0.3;
            let r = art::tree_radius(y) + 0.06;
            let p = Vec3::new(a.cos() * r, y - 0.12, a.sin() * r);
            let face = Quat::from_rotation_y(-a + FRAC_PI_2);
            let d = match i % 6 {
                0 | 2 | 4 => Deco::Bauble(i),
                1 => Deco::Bell,
                3 => Deco::Cane,
                _ => Deco::Bauble(i + 1),
            };
            let m = art::deco_mesh(d);
            if d == Deco::Bell {
                add(
                    &mut metal,
                    &m,
                    Tf3 {
                        pos: p,
                        rot: face,
                        scale: Vec3::ONE,
                    },
                )
            } else {
                add(
                    &mut gloss,
                    &m,
                    Tf3 {
                        pos: p,
                        rot: face,
                        scale: Vec3::ONE,
                    },
                )
            }
        }
        for i in 0..7u32 {
            let y = art::TREE_BASE + 0.9 + i as f32 * 0.85;
            let a = i as f32 * 1.3;
            let r = art::tree_radius(y) + 0.1;
            let m = art::deco_mesh(Deco::Tinsel);
            add(
                &mut metal,
                &m,
                Tf3 {
                    pos: Vec3::new(a.cos() * r, y, a.sin() * r),
                    rot: Quat::from_rotation_y(-a + FRAC_PI_2),
                    scale: Vec3::new(r * 0.75, 1.0, 1.0),
                },
            );
        }
        let group = ctx.spawn3d(None, None, None, t);
        let gm = ctx.mesh3d(&gloss);
        ctx.spawn3d_with(
            Some(gm),
            Some(self.mats.gloss),
            Some(group),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        let mm = ctx.mesh3d(&metal);
        ctx.spawn3d_with(
            Some(mm),
            Some(self.mats.gold),
            Some(group),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        let (c, r) = bounds(&tree, &t);
        self.pieces.push(Piece {
            name: "tree decorations",
            set: Set::TreeDone,
            centre: c,
            radius: r,
            tris: tris(&gloss) + tris(&metal),
        });
        self.tree.done = group;
        // The star on top, and its glory.
        let star = art::deco_mesh(Deco::Star);
        let sm = ctx.mesh3d(&star);
        self.tree.star = ctx.spawn3d_with(
            Some(sm),
            Some(self.mats.star),
            None,
            Tf3::at_v(TREE_AT + Vec3::Y * self.tree.star_y),
            op::NODEF_VISIBLE,
            1,
        );
        let quad = fix(Mesh3::quad(1.0, 1.0), Color::WHITE);
        let qm = ctx.mesh3d(&quad);
        self.tree.star_halo = ctx.instances3d(
            qm,
            self.star_halo_mat,
            None,
            &[Tf3::at_v(TREE_AT + Vec3::Y * self.tree.star_y)],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.pieces.push(Piece {
            name: "star",
            set: Set::Village,
            centre: TREE_AT + Vec3::Y * 8.0,
            radius: 1.0,
            tris: tris(&star) + 2,
        });
    }

    fn build_fx(&mut self, ctx: &mut Ctx) {
        // Falling snow: one mesh of flake quads.
        let mut m = Mesh3::new();
        for i in 0..FLAKES {
            let seed = (i as f32 + 0.5) / FLAKES as f32 * 97.0;
            let b = m.pos.len() as u32;
            for (u, v) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
                m.pos.push([0.0, 0.0, 0.0]);
                m.nrm.push([0.0, 0.0, 1.0]);
                m.uv.push([u, v]);
                m.uv1.push([seed, 0.0]);
                m.col.push([1.0; 4]);
            }
            m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        self.flakes_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            vertex: true,
            depth_write: false,
            double_sided: true,
            params: &flake_params(&self.tier, 0.0),
            ..ShaderMat::new(ShaderSrc::Inline(shaders::FLAKES))
        });
        let mesh = ctx.mesh3d(&m);
        ctx.spawn3d_with(
            Some(mesh),
            Some(self.flakes_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.pieces.push(Piece {
            name: "snowfall",
            set: Set::Always,
            centre: Vec3::ZERO,
            radius: 1e6,
            tris: tris(&m),
        });
        // Puffs of snow and gold sparkles.
        let puff = ball(Vec3::ONE, 6, 4, Color::WHITE);
        let puff_mat = ctx.shader_material(&ShaderMat {
            params: &[[0.92, 0.95, 1.0, 0.25]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::PUFF))
        });
        let pm = ctx.mesh3d(&puff);
        self.puffs = Pool::spawn(ctx, pm, puff_mat, PUFFS, 3.5, 2.2);
        self.pieces.push(Piece {
            name: "puffs",
            set: Set::Always,
            centre: Vec3::ZERO,
            radius: 1e6,
            tris: tris(&puff) * PUFFS,
        });
        let spark = art::bulb(0.5);
        let spark_mat = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.85, 0.45), 5.0));
        let sm = ctx.mesh3d(&spark);
        self.sparks = Pool::spawn(ctx, sm, spark_mat, SPARKS, -0.3, 1.2);
        self.pieces.push(Piece {
            name: "sparks",
            set: Set::Always,
            centre: Vec3::ZERO,
            radius: 1e6,
            tris: tris(&spark) * SPARKS,
        });
    }

    /// The lighting, fog and grade (sent at start and when the tier or
    /// the warmth changes).
    pub fn set_tier(&mut self, ctx: &mut Ctx, tier: Tier) {
        self.tier = tier;
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        // The last light: low and rose-gold from the afterglow in the west,
        // so the snow is warm where it faces the glow and blue in its own
        // shade (the sky's blue ambient), the classic dusk on snow.
        let mut l = Light::sun(Color::srgb(1.0, 0.76, 0.58), 1500.0, tier.shadows);
        l.shadow_distance = tier.shadow_distance;
        self.sun = Some(ctx.light3d(&l, None, Tf3::looking_dir(SUN_DIR)));
        ctx.ambient3d(Color::srgb(0.4, 0.52, 0.95), 500.0);
        ctx.fog3d(
            &Fog::Exp {
                color: Color::srgb(0.18, 0.2, 0.36),
                density: 0.0105,
            },
            Some((Color::srgba(1.0, 0.6, 0.4, 0.25), 6.0)),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: 1.0,
            bloom: tier.bloom,
            bloom_boost: 0.72,
            bloom_threshold: 0.0,
        });
        ctx.set_params(self.snow_mat, 0, &snow_params(&tier));
        ctx.set_params(self.flakes_mat, 0, &flake_params(&tier, self.snow_boost));
        // Real lamps over the stage: rebuilt for the tier's count.
        for n in self.lamps.drain(..) {
            ctx.despawn(n);
        }
        for _ in 0..tier.lamps {
            let n = ctx.light3d(
                &Light::point(Color::srgb(1.0, 0.72, 0.42), 90_000.0, 14.0),
                None,
                Tf3::at(0.0, -50.0, 0.0),
            );
            self.lamps.push(n);
        }
        self.warmth_shown = -1.0;
    }

    /// Hangs the real warm lamps at these places (the stage's).
    pub fn stage_lamps(&mut self, ctx: &mut Ctx, at: &[Vec3]) {
        for (k, n) in self.lamps.iter().enumerate() {
            let p = at.get(k).copied().unwrap_or(Vec3::new(0.0, -50.0, 0.0));
            ctx.set_transform3d(*n, Tf3::at_v(p));
        }
    }

    /// A finale's extra snowfall (0..1), fading over a few seconds.
    pub fn more_snow(&mut self, k: f32) {
        self.snow_boost = self.snow_boost.max(k);
    }

    /// Shows or hides the tree's finished decorations.
    pub fn tree_done(&mut self, ctx: &mut Ctx, on: bool) {
        ctx.set_visible(self.tree.done, on);
    }

    /// Every frame: the sky round the camera, snow, lights, particles.
    pub fn update(&mut self, ctx: &mut Ctx, cam: &Camera3, dt: f32) {
        ctx.set_transform3d(self.sky, Tf3::at_v(cam.pos));
        if self.snow_boost > 0.0 {
            self.snow_boost = (self.snow_boost - dt * 0.08).max(0.0);
            ctx.set_params(
                self.flakes_mat,
                0,
                &flake_params(&self.tier, self.snow_boost),
            );
        }
        let t = &mut self.tree;
        ctx.set_params(t.mat, 0, &[[t.lit, t.on, t.pulse, 0.3]]);
        let star = TREE_AT + Vec3::new(0.0, t.star_y, t.star_front);
        let spin = ctx.time() * 0.6;
        let s = if t.star_shown { 1.0 } else { 0.0 };
        ctx.set_transform3d(
            t.star,
            Tf3 {
                pos: star,
                rot: Quat::from_rotation_y(spin.sin() * 0.35),
                scale: Vec3::splat(s),
            },
        );
        ctx.set_instances3d(
            t.star_halo,
            0,
            &[Tf3 {
                pos: star,
                rot: Quat::IDENTITY,
                scale: Vec3::splat(s),
            }],
        );
        if (self.warmth - self.warmth_shown).abs() > 0.01 {
            self.warmth_shown = self.warmth;
            let w = self.warmth;
            ctx.grade3d(&Grade {
                lift: Vec3::new(0.012, 0.012, 0.03),
                gamma: Vec3::new(1.0, 1.0, 1.02),
                gain: Vec3::new(1.04 + w * 0.05, 1.0 + w * 0.02, 0.98 - w * 0.04),
                contrast: 1.08,
                saturation: 1.02 + w * 0.08,
                vignette: 0.42,
                vignette_softness: 0.55,
                tint: Vec3::ONE,
            });
            ctx.set_params(self.eave_mat, 0, &[[99.0, 1.0, w * 0.5, 0.35]]);
        }
        self.puffs.update(ctx, dt);
        self.sparks.update(ctx, dt);
    }

    /// Shows or hides the whole village (the hill's far stretches).
    pub fn show_village(&mut self, ctx: &mut Ctx, on: bool) {
        for n in &self.village {
            ctx.set_visible(*n, on);
        }
    }

    /// Shows or hides the pines round the village (the hill has its own).
    pub fn show_forest(&mut self, ctx: &mut Ctx, on: bool) {
        for n in &self.forest {
            ctx.set_visible(*n, on);
        }
    }
}

fn snow_params(t: &Tier) -> [[f32; 4]; 4] {
    let glints = t.glint_reach > 0.0;
    [
        [0.86, 0.9, 1.0, 0.55],
        [
            34.0,
            if glints { 0.55 } else { 2.0 },
            t.glint_reach * 0.45,
            t.glint_reach.max(0.1),
        ],
        [1.0, 0.95, 0.85, 9.0],
        [0.18, 0.28, 0.6, 1.0],
    ]
}

fn flake_params(t: &Tier, boost: f32) -> [[f32; 4]; 2] {
    [
        [13.0, 7.0, 13.0, 0.85],
        [
            0.032,
            0.25,
            (t.flakes + boost * 0.4).min(1.0),
            1.0 + boost * 0.5,
        ],
    ]
}
