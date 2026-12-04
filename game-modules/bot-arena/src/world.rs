//! The arena on screen: the steel pit (pit.rs), the two machines built in
//! parts so their weapons move, and the effects (spark bursts, flashes,
//! flying nuts and panels, dust, steam and smoke). Everything is built
//! once on the title screen; play only moves, shows and hides nodes and
//! updates a few material params.
//!
//! The rules (arena.rs) work in arena units; `WORLD` scales them into
//! metres for the drawing.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::arena::{self, Act, Event, Hazards, Move, Rand, Robot, Tool};
use crate::bots::{self, Kind};
use crate::geo::*;
use crate::pit::{self, Pit};
use crate::quality::Tier;
use crate::shaders;

/// Arena units to metres.
pub const WORLD: f32 = 0.66;
/// The drivers' platforms, behind the glass at each player's end.
pub const BOOTHS: [Vec3; 2] = [Vec3::new(-2.4, 0.0, 6.5), Vec3::new(2.4, 0.0, -6.5)];
pub const BOOTH_H: f32 = 0.4;
/// The machines' tumble pivot (about their middle).
const PIVOT_Y: f32 = 0.15;

const BURSTS: usize = 8;
const FLASHES: usize = 4;
const NUTS: usize = 16;
const SHARDS: usize = 8;
const PUFFS: usize = 30;
/// The title and finish's front light on the drivers (lumens).
pub const FACE_FILL_LUMENS: f32 = 220_000.0;

pub fn v2(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x * WORLD, y, p.y * WORLD)
}

/// A team's colour (sRGB): Red, Blue, Green, Purple; the computer amber.
pub fn team_srgb(slot: Option<usize>) -> [f32; 3] {
    match slot {
        Some(0) => [0.86, 0.2, 0.17],
        Some(1) => [0.2, 0.45, 0.9],
        Some(2) => [0.25, 0.7, 0.35],
        Some(_) => [0.6, 0.4, 0.9],
        None => [0.92, 0.62, 0.16],
    }
}

/// A team's colour, linear.
pub fn trim(slot: Option<usize>) -> Vec3 {
    let c = team_srgb(slot);
    let l = Color::srgb(c[0], c[1], c[2]).to_linear_array();
    Vec3::new(l[0], l[1], l[2])
}

pub fn mark_colors(robots: &[Robot]) -> [Vec3; 2] {
    [trim(robots[0].slot), trim(robots[1].slot)]
}

/// A rough count of triangles a view at a tier (stats=1 and the tests).
pub fn budget(t: &Tier) -> usize {
    budget_n(t, 2)
}

/// The same with `machines` in the pit (co-op with two players: three; Big
/// Iron is one machine drawn bigger, no more triangles).
pub fn budget_n(t: &Tier, machines: usize) -> usize {
    let crowd = if t.crowd > 130 { 90_000 } else { 30_000 };
    40_000 + crowd + machines * 9_000
}

const KINDS: [Kind; 5] = [
    Kind::Drum,
    Kind::Flipper,
    Kind::Hammer,
    Kind::Plow,
    Kind::Lifter,
];

fn kind_of(t: Tool) -> (usize, Kind) {
    match t {
        Tool::Drum => (0, Kind::Drum),
        Tool::Flipper => (1, Kind::Flipper),
        Tool::Hammer => (2, Kind::Hammer),
        Tool::Wedge => (3, Kind::Plow),
        Tool::Claw => (4, Kind::Lifter),
    }
}

/// How a bot looks and feels this frame, beyond the rules' state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Extra {
    /// Its bout's winner, celebrating (time since).
    pub cheer: Option<f32>,
    /// The repairs (time since).
    pub repair: Option<f32>,
}

/// One kind of machine's nodes on a rig.
struct KindNodes {
    group: Node,
    meshes: [MeshId; 3],
    weapon: Node,
    rams: Vec<Node>,
    panel: Node,
    panel_at: Vec3,
    ram_mesh: Option<MeshId>,
    /// The wheels: node, centre, radius.
    wheels: Vec<(Node, Vec3, f32)>,
}

struct Rig {
    root: Node,
    tilt: Node,
    kinds: Vec<KindNodes>,
    blur: Node,
    blur_mat: MaterialId,
    shield: Node,
    contact: Node,
    shown: Option<usize>,
    look: (usize, Option<usize>),
    spin: f32,
    spin_angle: f32,
    /// 0 whole, 1 a panel off, 2 smoking.
    damage: u8,
    /// The repairs: the loose panel flying home (time, from where).
    panel_home: Option<(f32, Vec3, Quat)>,
    smoke_t: f32,
    visible: bool,
    /// The boss's warning lamp while its hammer rises (time to the next
    /// flash).
    beacon_t: f32,
}

struct Burst {
    node: Node,
    mat: MaterialId,
    age: f32,
    origin: Vec3,
    dir: Vec3,
    spread: f32,
    strength: f32,
    speed: f32,
}

struct Flash {
    mat: MaterialId,
    age: f32,
    origin: Vec3,
    size: f32,
}

/// A loose piece: a nut, a shard, a knocked-off panel.
struct Chunk {
    node: Node,
    live: bool,
    pos: Vec3,
    vel: Vec3,
    rot: Quat,
    spin: Vec3,
    r: f32,
    age: f32,
    rest: bool,
}

impl Chunk {
    fn step(&mut self, dt: f32) {
        if !self.live {
            return;
        }
        self.age += dt;
        if self.rest {
            return;
        }
        self.vel.y -= 9.8 * dt;
        self.pos += self.vel * dt;
        self.rot = Quat::from_scaled_axis(self.spin * dt) * self.rot;
        if self.pos.y < self.r {
            self.pos.y = self.r;
            if self.vel.y.abs() > 1.2 {
                self.vel = Vec3::new(self.vel.x * 0.5, -self.vel.y * 0.3, self.vel.z * 0.5);
                self.spin *= 0.5;
            } else {
                self.vel *= 0.85;
                self.vel.y = 0.0;
                self.spin *= 0.8;
                // Settle flat: keep only its heading.
                let f = self.rot * Vec3::Z;
                let yaw = f.x.atan2(f.z);
                self.rot = self
                    .rot
                    .slerp(Quat::from_rotation_y(yaw), (dt * 10.0).min(1.0));
                if self.vel.length() < 0.05 && self.spin.length() < 0.5 {
                    self.rot = Quat::from_rotation_y(yaw);
                    self.rest = true;
                }
            }
        }
        // Stay inside the kerb.
        let lim = pit::PIT_HALF - 0.1;
        for v in [&mut self.pos.x, &mut self.pos.z] {
            if v.abs() > lim {
                *v = v.signum() * lim;
            }
        }
    }
}

struct Puff {
    node: Node,
    group: usize,
    live: bool,
    age: f32,
    life: f32,
    pos: Vec3,
    vel: Vec3,
    r0: f32,
    grow: f32,
}

pub struct World {
    pit: Pit,
    rigs: Vec<Rig>,
    bursts: Vec<Burst>,
    next_burst: usize,
    flashes: Vec<Flash>,
    next_flash: usize,
    nuts: Vec<Chunk>,
    next_nut: usize,
    shards: Vec<Chunk>,
    next_shard: usize,
    /// Each rig's knocked-off panel (one per kind).
    panels: Vec<Vec<Chunk>>,
    puffs: Vec<Puff>,
    next_puff: usize,
    sun_node: Node,
    rand: Rand,
    clock: f32,
    tier_sparks: f32,
    /// The crowd's excitement (0..1, eased) and a cheer (1 -> 0).
    pub excite: f32,
    pub cheer: f32,
    /// Triangles a view (stats=1).
    pub tris: usize,
    look: pit::Look,
    points: bool,
    shadows: (u8, f32),
    haze: f32,
    rain_t: f32,
    /// The soft front light on the drivers (title and finish only).
    face_fill: Option<Node>,
}

fn fx() -> u8 {
    op::NODEF_VISIBLE | op::NODEF_NO_CULL
}

fn add_mat<'a>(src: &'static str, p: &'a [[f32; 4]], vertex: bool) -> ShaderMat<'a> {
    ShaderMat {
        alpha: Alpha::Add,
        vertex,
        double_sided: true,
        depth_write: false,
        fog: false,
        params: p,
        ..ShaderMat::new(ShaderSrc::Inline(src))
    }
}

fn spark_mesh(n: usize, rng: &mut Rng) -> Mesh3 {
    let mut m = Mesh3::new();
    for _ in 0..n {
        let seed = [rng.f(), rng.f()];
        let b = m.pos.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            m.vertex(
                Vec3::ZERO,
                Vec3::Y,
                Some(Vec2::new(u, v)),
                Some(Color::WHITE),
            );
            m.uv1.push(seed);
        }
        m.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    m
}

fn unit_quad_xz() -> Mesh3 {
    let mut g = G::new();
    g.raw_quad(
        [
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(0.5, 0.0, -0.5),
            Vec3::new(0.5, 0.0, 0.5),
            Vec3::new(-0.5, 0.0, 0.5),
        ],
        Vec3::Y,
        [1.0; 4],
    );
    g.build()
}

impl World {
    /// Builds everything (the title screen's job).
    pub fn new(ctx: &mut Ctx, tier: &Tier) -> World {
        let pit = pit::build(ctx);
        let metal = pit.metal;
        let mut rng = Rng(0x51ee_15ad);
        // ---- the two rigs, each with every kind built (shown one at a time)
        let contact_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            params: &[[0.8, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::CONTACT))
        });
        let quad = ctx.mesh3d(&unit_quad_xz());
        let shield_mesh = {
            let mut g = G::new();
            g.cbox(
                Vec3::ZERO,
                Vec3::new(0.95, 0.32, 0.035),
                0.008,
                m(HAZARD, srgb(1.0, 1.0, 1.0)),
            );
            g.cbox(
                Vec3::new(0.0, 0.17, 0.0),
                Vec3::new(0.97, 0.03, 0.05),
                0.006,
                m(STEEL, srgb(0.5, 0.5, 0.52)),
            );
            ctx.mesh3d(&g.build())
        };
        let make_rig = |ctx: &mut Ctx, i: usize| -> Rig {
            let root = ctx.spawn3d(None, None, None, Tf3::at(0.0, -50.0, 0.0));
            let tilt = ctx.spawn3d(None, None, Some(root), Tf3::at(0.0, PIVOT_Y, 0.0));
            let look = bots::finish(0, team_srgb(if i == 0 { Some(0) } else { None }));
            let mut kinds = Vec::new();
            for kind in KINDS {
                let p = bots::parts(kind, &look);
                let group = ctx.spawn3d(None, None, Some(tilt), Tf3::at(0.0, -PIVOT_Y, 0.0));
                let bm = ctx.mesh3d(&p.body.build());
                ctx.spawn3d(Some(bm), Some(metal), Some(group), Tf3::IDENTITY);
                let wm = ctx.mesh3d(&p.weapon.build());
                let weapon =
                    ctx.spawn3d(Some(wm), Some(metal), Some(group), Tf3::at_v(p.weapon_at));
                let pm = ctx.mesh3d(&p.panel.build());
                let panel = ctx.spawn3d(Some(pm), Some(metal), Some(group), Tf3::at_v(p.panel_at));
                let mut rams = Vec::new();
                let mut ram_mesh = None;
                if let Some(r) = p.ram {
                    let rm = ctx.mesh3d(&r.build());
                    ram_mesh = Some(rm);
                    for _ in 0..2 {
                        rams.push(ctx.spawn3d(Some(rm), Some(metal), Some(group), Tf3::IDENTITY));
                    }
                }
                let mut wheels = Vec::new();
                for wa in &p.wheels {
                    let wm =
                        ctx.mesh3d(&bots::wheel_mesh(wa.r, wa.w, wa.lugs, wa.c.x >= 0.0).build());
                    let n = ctx.spawn3d(Some(wm), Some(metal), Some(group), Tf3::at_v(wa.c));
                    wheels.push((n, wa.c, wa.r));
                }
                ctx.set_visible(group, false);
                kinds.push(KindNodes {
                    group,
                    meshes: [bm, wm, pm],
                    weapon,
                    rams,
                    panel,
                    panel_at: p.panel_at,
                    ram_mesh,
                    wheels,
                });
            }
            let blur_mat =
                ctx.shader_material(&add_mat(shaders::BLUR, &[[0.55, 0.55, 0.6, 0.0]], false));
            let mut bg = G::new();
            for x in [-0.25f32, 0.0, 0.25] {
                bg.raw_quad(
                    [
                        Vec3::new(x, -0.17, -0.17),
                        Vec3::new(x, 0.17, -0.17),
                        Vec3::new(x, 0.17, 0.17),
                        Vec3::new(x, -0.17, 0.17),
                    ],
                    Vec3::X,
                    [1.0; 4],
                );
            }
            let blm = ctx.mesh3d(&bg.build());
            let blur = ctx.spawn3d_with(
                Some(blm),
                Some(blur_mat),
                Some(tilt),
                Tf3::at_v(bots::DRUM_AXLE - Vec3::Y * PIVOT_Y),
                fx(),
                1,
            );
            ctx.set_visible(blur, false);
            let shield = ctx.spawn3d(
                Some(shield_mesh),
                Some(metal),
                Some(tilt),
                Tf3::at(0.0, 0.5, 0.72),
            );
            ctx.set_visible(shield, false);
            let contact =
                ctx.spawn3d_with(Some(quad), Some(contact_mat), None, Tf3::IDENTITY, fx(), 1);
            Rig {
                root,
                tilt,
                kinds,
                blur,
                blur_mat,
                shield,
                contact,
                shown: None,
                look: (usize::MAX, None),
                spin: 0.0,
                spin_angle: 0.0,
                damage: 0,
                panel_home: None,
                smoke_t: 0.0,
                visible: true,
                beacon_t: 0.0,
            }
        };
        let rigs: Vec<Rig> = (0..arena::MAX_ROBOTS).map(|i| make_rig(ctx, i)).collect();
        // ---- effects
        let sm = ctx.mesh3d(&spark_mesh(90, &mut rng));
        let mut bursts = Vec::new();
        for _ in 0..BURSTS {
            let mat = ctx.shader_material(&add_mat(shaders::SPARKS_V, &[[0.0; 4]; 3], true));
            let node = ctx.spawn3d_with(Some(sm), Some(mat), None, Tf3::IDENTITY, fx(), 1);
            ctx.set_visible(node, false);
            bursts.push(Burst {
                node,
                mat,
                age: 99.0,
                origin: Vec3::ZERO,
                dir: Vec3::Y,
                spread: 1.0,
                strength: 0.0,
                speed: 1.0,
            });
        }
        let fm = {
            let mut g = G::new();
            g.raw_quad(
                [
                    Vec3::new(0.0, 0.0, 0.0),
                    Vec3::new(1.0, 0.0, 0.0),
                    Vec3::new(1.0, 1.0, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                ],
                Vec3::Z,
                [1.0; 4],
            );
            ctx.mesh3d(&g.build())
        };
        let mut flashes = Vec::new();
        for _ in 0..FLASHES {
            let mat = ctx.shader_material(&add_mat(shaders::FLASH_V, &[[0.0; 4]; 2], true));
            ctx.spawn3d_with(Some(fm), Some(mat), None, Tf3::IDENTITY, fx(), 1);
            flashes.push(Flash {
                mat,
                age: 99.0,
                origin: Vec3::ZERO,
                size: 0.3,
            });
        }
        let nut_mesh = {
            let mut g = G::new();
            let nm = m(STEEL, srgb(0.5, 0.5, 0.52));
            g.cyl_x(0.02, 0.016, 6, 0.004, nm, nm);
            ctx.mesh3d(&g.build())
        };
        let chunk = |ctx: &mut Ctx, mesh: MeshId, r: f32| {
            let node = ctx.spawn3d(Some(mesh), Some(metal), None, Tf3::IDENTITY);
            ctx.set_visible(node, false);
            Chunk {
                node,
                live: false,
                pos: Vec3::ZERO,
                vel: Vec3::ZERO,
                rot: Quat::IDENTITY,
                spin: Vec3::ZERO,
                r,
                age: 0.0,
                rest: false,
            }
        };
        let nuts = (0..NUTS).map(|_| chunk(ctx, nut_mesh, 0.012)).collect();
        let shard_mesh = {
            let mut g = G::new();
            g.cbox(
                Vec3::ZERO,
                Vec3::new(0.14, 0.012, 0.09),
                0.003,
                m(PAINT, srgb(0.35, 0.35, 0.34)),
            );
            ctx.mesh3d(&g.build())
        };
        let shards = (0..SHARDS).map(|_| chunk(ctx, shard_mesh, 0.008)).collect();
        let mut panels: Vec<Vec<Chunk>> = (0..rigs.len()).map(|_| Vec::new()).collect();
        for (i, rig) in rigs.iter().enumerate() {
            for k in &rig.kinds {
                panels[i].push(chunk(ctx, k.meshes[2], 0.014));
            }
        }
        let sphere = {
            let mut g = G::new();
            let prof: Vec<Vec2> = (0..=6)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 6.0 * std::f32::consts::PI;
                    Vec2::new(a.cos().max(0.0005), a.sin())
                })
                .collect();
            g.lathe(&prof, 10, m(0.0, Color::WHITE), &[]);
            ctx.mesh3d(&g.build())
        };
        let smoke_mat = |ctx: &mut Ctx, c: [f32; 4]| {
            ctx.shader_material(&ShaderMat {
                alpha: Alpha::Blend,
                depth_write: false,
                params: &[c],
                ..ShaderMat::new(ShaderSrc::Inline(shaders::SMOKE))
            })
        };
        // Dust, steam and the dark smoke of a hurt machine.
        let puff_mats = [
            smoke_mat(ctx, [0.55, 0.53, 0.5, 0.42]),
            smoke_mat(ctx, [0.88, 0.9, 0.93, 0.38]),
            smoke_mat(ctx, [0.08, 0.08, 0.085, 0.42]),
        ];
        let mut puffs = Vec::new();
        for k in 0..PUFFS {
            let group = k % 3;
            let node = ctx.spawn3d_with(
                Some(sphere),
                Some(puff_mats[group]),
                None,
                Tf3::IDENTITY,
                fx(),
                1,
            );
            ctx.set_visible(node, false);
            puffs.push(Puff {
                node,
                group,
                live: false,
                age: 0.0,
                life: 1.0,
                pos: Vec3::ZERO,
                vel: Vec3::ZERO,
                r0: 0.1,
                grow: 0.3,
            });
        }
        let sun_node = pit.sun;
        let mut w = World {
            pit,
            rigs,
            bursts,
            next_burst: 0,
            flashes,
            next_flash: 0,
            nuts,
            next_nut: 0,
            shards,
            next_shard: 0,
            panels,
            puffs,
            next_puff: 0,
            sun_node,
            rand: Rand::new(17),
            clock: 0.0,
            tier_sparks: 1.0,
            excite: 0.3,
            cheer: 0.0,
            tris: 0,
            look: pit::PIT_LIGHTS,
            points: false,
            shadows: (0, 1.0),
            haze: 1.0,
            rain_t: 0.0,
            face_fill: None,
        };
        w.apply_tier(ctx, tier);
        w
    }

    /// A tier's settings: resolution, MSAA, bloom, the sun's shadow, the
    /// real spot lights (the best tier) or the floor's baked light pools,
    /// the crowd and the haze shafts.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::srgb(0.015, 0.016, 0.02),
        });
        let bloom = if ctx.phone() { t.phone_bloom } else { t.bloom };
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: 0.0,
            bloom,
            ..Post::default()
        });
        self.points = t.points > 0;
        let full = t.crowd > 130;
        ctx.set_visible(self.pit.crowd_full, full);
        ctx.set_visible(self.pit.crowd_lite, !full);
        for (k, b) in self.pit.beams.iter().enumerate() {
            ctx.set_visible(*b, k < 4 + t.beams);
        }
        self.tier_sparks = if t.sparks >= 40 { 1.0 } else { 0.7 };
        self.tris = self.pit.tris_static
            + if full {
                self.pit.tris_crowd[0]
            } else {
                self.pit.tris_crowd[1]
            }
            + 18_000;
        self.shadows = (t.shadows, t.shadow_distance);
        self.light_up(ctx);
    }

    /// The look's lights on the current tier: the sun, the spots (the best
    /// tier) or the floor's baked pools, the floor's tint and the haze.
    fn light_up(&mut self, ctx: &mut Ctx) {
        let l = self.look;
        ctx.despawn(self.sun_node);
        let [r, g, b] = l.sun;
        // (No sun shadow while the drivers stand at the front: from overhead
        // it cast their own heads' shadow over their faces.)
        let cascades = if self.face_fill.is_some() {
            0
        } else {
            self.shadows.0
        };
        let mut sl = Light::sun(
            Color::srgb(r, g, b),
            if self.points { 1200.0 } else { 2600.0 },
            cascades,
        );
        sl.shadow_distance = self.shadows.1.max(1.0);
        self.sun_node = ctx.light3d(&sl, None, Tf3::looking_dir(Vec3::new(-0.25, -1.0, -0.3)));
        for s in &self.pit.spots {
            ctx.set_visible(*s, self.points);
        }
        // Without the spots, the floor's pools carry the rig's light.
        let [r, g, b] = l.spot;
        ctx.set_params(
            self.pit.floor,
            3,
            &[[r, g, b, if self.points { 0.2 } else { 0.75 }]],
        );
        ctx.set_params(self.pit.floor, 1, &[l.floor1, l.floor2]);
        ctx.set_params(self.pit.floor, 9, &[l.floor9]);
        self.tint_haze(ctx);
    }

    fn tint_haze(&self, ctx: &mut Ctx) {
        let [r, g, b] = self.look.beam;
        for (m, p) in &self.pit.beam_mats {
            ctx.set_params(*m, 0, &[[p[0] * r, p[1] * g, p[2] * b, p[3] * self.haze]]);
        }
    }

    /// Switches the arena's look (a light-rig and floor-tint swap on the
    /// same pit; no new geometry).
    pub fn set_look(&mut self, ctx: &mut Ctx, look: pit::Look) {
        if look == self.look {
            return;
        }
        self.look = look;
        pit::atmosphere(ctx, &look);
        for s in std::mem::take(&mut self.pit.spots) {
            ctx.despawn(s);
        }
        self.pit.spots = pit::spots(ctx, &look);
        self.light_up(ctx);
    }

    /// A soft front light on the drivers for the title and the finish (on),
    /// or none (in the bouts, where they stand as dark figures on their
    /// platforms). The pit's lights all come from overhead with little
    /// ambient, which left the lower half of a driver's face in deep
    /// shadow, like a mask; this lights the face from the camera's side.
    pub fn face_fill(&mut self, ctx: &mut Ctx, on: bool) {
        match (on, self.face_fill) {
            (true, None) => {
                let l = Light::spot(
                    Color::srgb(1.0, 0.93, 0.84),
                    FACE_FILL_LUMENS,
                    14.0,
                    26.0,
                    46.0,
                );
                self.face_fill = Some(ctx.light3d(
                    &l,
                    None,
                    Tf3::at(0.0, 1.7, 3.2).looking_at(Vec3::new(0.0, 1.05, -1.8)),
                ));
                self.light_up(ctx);
            }
            (false, Some(n)) => {
                ctx.despawn(n);
                self.face_fill = None;
                self.light_up(ctx);
            }
            _ => {}
        }
    }

    /// The haze shafts' strength (1 in play; faded for the finish, whose
    /// camera looks along the shafts and sees them as soft blobs).
    pub fn set_haze(&mut self, ctx: &mut Ctx, k: f32) {
        if (k - self.haze).abs() > 1e-3 {
            self.haze = k;
            self.tint_haze(ctx);
        }
    }

    /// A machine's kind, paint and team colour (rebuilt only on a change).
    pub fn look(
        &mut self,
        ctx: &mut Ctx,
        i: usize,
        paint: usize,
        slot: Option<usize>,
        tool: Tool,
        shown: bool,
    ) {
        let rig = &mut self.rigs[i];
        if rig.look != (paint, slot) {
            rig.look = (paint, slot);
            let look = bots::finish(paint, team_srgb(slot));
            for (k, kind) in KINDS.iter().enumerate() {
                let p = bots::parts(*kind, &look);
                let kn = &rig.kinds[k];
                ctx.replace_mesh3d(kn.meshes[0], &p.body.build());
                ctx.replace_mesh3d(kn.meshes[1], &p.weapon.build());
                ctx.replace_mesh3d(kn.meshes[2], &p.panel.build());
                if let (Some(rm), Some(r)) = (kn.ram_mesh, p.ram) {
                    ctx.replace_mesh3d(rm, &r.build());
                }
            }
        }
        let (k, _) = kind_of(tool);
        if rig.shown != Some(k) {
            if let Some(old) = rig.shown {
                ctx.set_visible(rig.kinds[old].group, false);
            }
            ctx.set_visible(rig.kinds[k].group, true);
            rig.shown = Some(k);
        }
        rig.visible = shown;
        ctx.set_visible(rig.root, shown);
        ctx.set_visible(rig.contact, shown);
    }

    /// (Glowing start marks: unused, the steel pit has painted lines.)
    pub fn marks(&mut self, _ctx: &mut Ctx, _on: [f32; 2], _colors: [Vec3; 2]) {}

    /// Places machine `i`: its body, tumble and hop, its weapon's motion,
    /// its brace plate, its damage, its shadow.
    pub fn draw_robot(&mut self, ctx: &mut Ctx, i: usize, r: &Robot, x: &Extra) {
        let dt = crate::dt(ctx);
        let clock = self.clock;
        let (k, kind) = kind_of(r.tool);
        let w = r.tool.weapon();
        // Celebrations: a hop and a twirl.
        let (mut hop, mut twirl) = (0.0, 0.0);
        if let Some(c) = x.cheer {
            let t = c % 2.4;
            if t < 0.9 {
                hop = 0.12 * (t / 0.9 * std::f32::consts::PI).sin();
                twirl = std::f32::consts::TAU * (t / 0.9);
            }
        }
        // Self-righting kicks it up as it rolls over.
        if let Some(u) = r.upside {
            let kk = ((u - arena::RIGHT_DELAY) / arena::RIGHT_ANIM).clamp(0.0, 1.0);
            hop += 0.28 * (kk * std::f32::consts::PI).sin();
        }
        let flash_tip = -0.1 * r.flash * (clock * 40.0).sin().abs();
        // Powered down (co-op): it settles on its springs, nose dipped.
        let slump = r.beaten.map_or(0.0, |t| (t / 0.5).min(1.0));
        let size = r.size;
        let pos = v2(r.pos, r.lift * WORLD + hop - 0.05 * slump * size);
        let yaw = std::f32::consts::PI - r.yaw + twirl;
        let rig = &mut self.rigs[i];
        ctx.set_transform3d(
            rig.root,
            Tf3 {
                pos,
                rot: Quat::from_rotation_y(yaw),
                scale: Vec3::splat(size),
            },
        );
        ctx.set_transform3d(
            rig.tilt,
            Tf3 {
                pos: Vec3::new(0.0, PIVOT_Y, 0.0),
                rot: Quat::from_rotation_x(r.roll + flash_tip + 0.16 * slump),
                scale: Vec3::ONE,
            },
        );
        // The boss's telegraph: while its hammer rises, a warning lamp
        // flashes over it (the shared flash pool; nothing new to draw).
        let winding = r.is_boss() && r.raise > 0.2 && r.act.is_none() && r.active();
        rig.beacon_t -= dt;
        let beacon = winding && rig.beacon_t <= 0.0 && rig.visible;
        if beacon {
            rig.beacon_t = 0.22;
        }
        // The weapon.
        let kn = &rig.kinds[k];
        match kind {
            Kind::Drum => {
                let want = match r.act {
                    Some(Act::Weapon {
                        kind: Move::Spin, ..
                    }) => 1.0,
                    _ => r.charge.max(if r.out.is_some() { 0.0 } else { 0.15 }),
                };
                let rate = if want > rig.spin { 4.0 } else { 0.8 };
                rig.spin += (want - rig.spin) * (1.0 - (-dt * rate).exp());
                rig.spin_angle = (rig.spin_angle + rig.spin * 46.0 * dt) % std::f32::consts::TAU;
                ctx.set_transform3d(
                    kn.weapon,
                    Tf3::at_v(bots::DRUM_AXLE).rotated(Quat::from_rotation_x(-rig.spin_angle)),
                );
                ctx.set_visible(rig.blur, rig.spin > 0.3 && rig.visible);
                ctx.set_params(rig.blur_mat, 0, &[[0.55, 0.55, 0.6, 0.3 * rig.spin]]);
            }
            Kind::Flipper => {
                let mut lift = match r.act {
                    Some(Act::Weapon {
                        kind: Move::Flip,
                        t,
                        ..
                    }) => {
                        if t < 0.1 {
                            t / 0.1 * 1.15
                        } else if t < 0.35 {
                            1.15
                        } else {
                            1.15 * (1.0 - (t - 0.35) / (w.anim - 0.35)).max(0.0)
                        }
                    }
                    _ => 0.0,
                };
                if let Some(u) = r.upside {
                    let kk = ((u - arena::RIGHT_DELAY + 0.1) / arena::RIGHT_ANIM).clamp(0.0, 1.0);
                    lift = lift.max(1.3 * (kk * std::f32::consts::PI).sin());
                }
                let a = bots::lid_rest() - lift;
                let rot = Quat::from_rotation_x(a);
                ctx.set_transform3d(kn.weapon, Tf3::at_v(bots::LID_HINGE).rotated(rot));
                for (j, sx) in [-0.2f32, 0.2].iter().enumerate() {
                    let base = Vec3::new(*sx, 0.05, -0.05);
                    let top = bots::LID_HINGE + rot * Vec3::new(*sx, -0.03, 0.45);
                    let d = top - base;
                    ctx.set_transform3d(
                        kn.rams[j],
                        Tf3 {
                            pos: base,
                            rot: Quat::from_rotation_arc(Vec3::X, d.normalize()),
                            scale: Vec3::new(d.length(), 1.0, 1.0),
                        },
                    );
                }
                ctx.set_visible(rig.blur, false);
            }
            Kind::Hammer => {
                let up = -2.3;
                let a = match r.act {
                    Some(Act::Weapon {
                        kind: Move::Chop,
                        t,
                        ..
                    }) => {
                        if t < w.strike {
                            let kk = (t / w.strike).powi(2);
                            up + (bots::ARM_DOWN - up) * kk
                        } else {
                            bots::ARM_DOWN
                                - 0.25
                                    * ((t - w.strike) / (w.anim - w.strike) * std::f32::consts::PI)
                                        .sin()
                        }
                    }
                    _ => bots::ARM_DOWN + (up - bots::ARM_DOWN) * r.raise,
                };
                ctx.set_transform3d(
                    kn.weapon,
                    Tf3::at_v(bots::ARM_PIVOT).rotated(Quat::from_rotation_x(a)),
                );
                ctx.set_visible(rig.blur, false);
            }
            Kind::Plow => {
                // The plough punches out on its push frame as it rams.
                let push = match r.act {
                    Some(Act::Weapon {
                        kind: Move::Ram, t, ..
                    }) => (t / w.anim * std::f32::consts::PI).sin(),
                    _ => 0.0,
                };
                ctx.set_transform3d(
                    kn.weapon,
                    Tf3::at_v(bots::PLOUGH_AT + Vec3::Z * 0.16 * push),
                );
                ctx.set_visible(rig.blur, false);
            }
            Kind::Lifter => {
                // The forks slide under and lift; the clamp comes with them.
                let lift = match r.act {
                    Some(Act::Weapon {
                        kind: Move::Grab,
                        t,
                        ..
                    }) => {
                        let k = t / w.anim;
                        if k < 0.3 {
                            0.0
                        } else {
                            (((k - 0.3) / 0.25).min(1.0))
                                * (1.0 - ((k - 0.75) / 0.25).clamp(0.0, 1.0))
                        }
                    }
                    _ => 0.0,
                };
                ctx.set_transform3d(
                    kn.weapon,
                    Tf3::at_v(bots::FORK_PIVOT).rotated(Quat::from_rotation_x(-0.55 * lift)),
                );
                ctx.set_visible(rig.blur, false);
            }
            _ => {}
        }
        for &(n, c, wr) in &kn.wheels {
            let a = r.wheel * 0.3 * WORLD / wr;
            ctx.set_transform3d(n, Tf3::at_v(c).rotated(Quat::from_rotation_x(a)));
        }
        // The brace plate drops in front.
        let s = r.shield;
        ctx.set_visible(rig.shield, s > 0.02 && rig.visible);
        if s > 0.02 {
            // It rises from the floor in front (never floats).
            ctx.set_transform3d(
                rig.shield,
                Tf3 {
                    pos: Vec3::new(0.0, 0.17 * s - PIVOT_Y, 0.72),
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(1.0, s.max(0.05), 1.0),
                },
            );
        }
        // Damage: a panel off below two-thirds power, smoke below a third.
        let stage = if r.power < arena::FULL * 0.34 {
            2
        } else if r.power < arena::FULL * 0.66 {
            1
        } else {
            0
        };
        let panel_at = rig.kinds[k].panel_at;
        let panel_node = rig.kinds[k].panel;
        let was = rig.damage;
        rig.damage = stage;
        ctx.set_visible(panel_node, stage == 0);
        if stage >= 1 && was == 0 {
            // The panel flies off from where it sits.
            let world_rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(r.roll);
            let at = pos + world_rot * panel_at;
            let away = Vec3::new(r.hurt_dir.x, 0.0, r.hurt_dir.y).normalize_or(Vec3::Z);
            let c = &mut self.panels[i][k];
            c.live = true;
            c.rest = false;
            c.age = 0.0;
            c.pos = at;
            c.vel = away * 1.6 + Vec3::Y * 3.0;
            c.rot = world_rot;
            c.spin = Vec3::new(5.0, 1.5, 3.0);
            ctx.set_visible(c.node, true);
        }
        let world_rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(r.roll);
        let home = pos + world_rot * panel_at;
        if stage == 0 && was > 0 {
            // Repaired: the loose panel flies home onto the machine.
            let c = &self.panels[i][k];
            if c.live {
                self.rigs[i].panel_home = Some((0.0, c.pos, c.rot));
            }
        }
        if let Some((t, from, from_rot)) = self.rigs[i].panel_home {
            let t = t + dt;
            let k2 = (t / 0.8).min(1.0);
            let e = k2 * k2 * (3.0 - 2.0 * k2);
            let c = &mut self.panels[i][k];
            c.rest = true;
            c.pos = from.lerp(home, e) + Vec3::Y * 0.6 * (k2 * std::f32::consts::PI).sin();
            c.rot = from_rot.slerp(world_rot, e);
            ctx.set_transform3d(
                c.node,
                Tf3 {
                    pos: c.pos,
                    rot: c.rot,
                    scale: Vec3::ONE,
                },
            );
            ctx.set_visible(panel_node, k2 >= 1.0);
            if k2 >= 1.0 {
                c.live = false;
                ctx.set_visible(c.node, false);
                self.rigs[i].panel_home = None;
                self.spawn_burst(home, Vec3::Y, 1.4, 0.5, 0.5);
            } else {
                self.rigs[i].panel_home = Some((t, from, from_rot));
            }
        }
        let visible = self.rigs[i].visible;
        if stage == 2 && visible {
            self.rigs[i].smoke_t -= dt;
            if self.rigs[i].smoke_t <= 0.0 {
                self.rigs[i].smoke_t = 0.22;
                // From the rear vent, above and behind the hull.
                let back = Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.42, -0.62);
                self.spawn_puff(
                    2,
                    pos + back,
                    Vec3::new(0.0, 0.55, 0.0)
                        + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.0, -0.25),
                    0.045,
                    1.5,
                );
            }
        }
        // The contact shadow.
        let rig = &self.rigs[i];
        let h = r.lift * WORLD;
        let kk = (1.0 - h / 1.2).clamp(0.3, 1.0);
        let sc = (1.25 + h * 0.8) * size;
        ctx.set_transform3d(
            rig.contact,
            Tf3 {
                pos: Vec3::new(pos.x, 0.006, pos.z),
                rot: Quat::from_rotation_y(yaw),
                scale: Vec3::new(sc * kk, 1.0, (sc + 0.15 * size) * kk),
            },
        );
        if beacon {
            // Over the hammer's pivot, a touch behind the head.
            let at = pos + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.62 * size, -0.2 * size);
            self.spawn_flash(at, 0.34);
        }
    }

    /// Hides machine `i` (a rig the line-up doesn't use).
    pub fn hide(&mut self, ctx: &mut Ctx, i: usize) {
        if let Some(rig) = self.rigs.get_mut(i) {
            rig.visible = false;
            ctx.set_visible(rig.root, false);
            ctx.set_visible(rig.contact, false);
            ctx.set_visible(rig.blur, false);
            ctx.set_visible(rig.shield, false);
        }
    }

    /// The boss open after its slam: steam from both sides, low.
    pub fn vent_sides(&mut self, r: &Robot) {
        let side = Vec2::new(-r.forward().y, r.forward().x);
        for s in [-1.0f32, 1.0] {
            let at = v2(r.pos + side * s * 0.55 * r.size, 0.3 * r.size);
            self.spawn_puff(
                1,
                at,
                Vec3::new(side.x * s, 0.6, side.y * s) * 0.7,
                0.06 * r.size,
                1.0,
            );
        }
    }

    /// How many machines the world can draw.
    pub fn capacity(&self) -> usize {
        self.rigs.len()
    }

    /// (Orbiting repair wrenches: unused, the repairs are welding sparks,
    /// `repair_burst`.)
    pub fn wrenches(&mut self, _ctx: &mut Ctx, _i: usize, _r: &Robot, _t: Option<f32>) {}

    fn spawn_burst(&mut self, origin: Vec3, dir: Vec3, spread: f32, strength: f32, speed: f32) {
        let b = &mut self.bursts[self.next_burst];
        self.next_burst = (self.next_burst + 1) % BURSTS;
        b.age = 0.0;
        b.origin = origin;
        b.dir = dir;
        b.spread = spread;
        b.strength = strength * self.tier_sparks;
        b.speed = speed;
    }

    fn spawn_flash(&mut self, origin: Vec3, size: f32) {
        let f = &mut self.flashes[self.next_flash];
        self.next_flash = (self.next_flash + 1) % FLASHES;
        f.age = 0.0;
        f.origin = origin;
        f.size = size;
    }

    fn spawn_chunks(&mut self, ctx: &mut Ctx, at: Vec3, away: Vec3, nuts: usize, shards: usize) {
        for n in 0..nuts + shards {
            let shard = n >= nuts;
            let r = &mut self.rand;
            let v = away * r.r(0.6, 1.8) + Vec3::new(r.r(-1.2, 1.2), r.r(1.6, 3.4), r.r(-1.2, 1.2));
            let spin = Vec3::new(r.r(-14.0, 14.0), r.r(-14.0, 14.0), r.r(-14.0, 14.0));
            let c = if shard {
                let c = &mut self.shards[self.next_shard];
                self.next_shard = (self.next_shard + 1) % SHARDS;
                c
            } else {
                let c = &mut self.nuts[self.next_nut];
                self.next_nut = (self.next_nut + 1) % NUTS;
                c
            };
            c.live = true;
            c.rest = false;
            c.age = 0.0;
            c.pos = at;
            c.vel = v;
            c.rot = Quat::IDENTITY;
            c.spin = spin;
            ctx.set_visible(c.node, true);
        }
    }

    fn spawn_puff(&mut self, group: usize, at: Vec3, vel: Vec3, r0: f32, life: f32) {
        // Round the pool, taking the next puff of the wanted kind.
        for _ in 0..PUFFS {
            let k = self.next_puff;
            self.next_puff = (self.next_puff + 1) % PUFFS;
            if self.puffs[k].group == group {
                let r = &mut self.rand;
                let p = &mut self.puffs[k];
                p.live = true;
                p.age = 0.0;
                p.life = life * r.r(0.8, 1.2);
                p.pos = at + Vec3::new(r.r(-0.08, 0.08), 0.0, r.r(-0.08, 0.08));
                p.vel = vel + Vec3::new(r.r(-0.3, 0.3), r.r(0.0, 0.3), r.r(-0.3, 0.3));
                p.r0 = r0 * r.r(0.7, 1.3);
                p.grow = r0 * 3.0;
                return;
            }
        }
    }

    /// Effects for what happened.
    pub fn event(&mut self, ctx: &mut Ctx, e: &Event, robots: &[Robot], _t: &Tier) {
        match *e {
            Event::Hit {
                by,
                on,
                kind,
                damage,
                blocked,
                dir,
                combo,
                ..
            } => {
                let me = &robots[by];
                let foe = &robots[on];
                let d = Vec3::new(dir.x, 0.0, dir.y).normalize_or(Vec3::Z);
                // Where they meet: the attacker's nose, at the other's height.
                let at = v2(me.pos, 0.0)
                    + d * 0.62 * me.size
                    + Vec3::Y * (0.2 * foe.size + foe.lift * WORLD);
                let big = damage > 7.0 && !blocked;
                let up: f32 = if kind == Move::Chop { -0.3 } else { 0.8 };
                self.spawn_burst(
                    at,
                    d * 0.6 + Vec3::Y * up.max(0.2),
                    0.9,
                    if blocked { 0.5 } else { 1.0 },
                    if big { 1.2 } else { 0.9 },
                );
                if kind == Move::Spin && !blocked {
                    self.spawn_burst(at, d + Vec3::Y * 0.4, 1.1, 0.8, 1.0);
                }
                if combo {
                    // A tag team: a second fountain straight up, and the
                    // crowd on its feet.
                    self.spawn_burst(at + Vec3::Y * 0.1, Vec3::Y, 0.6, 1.0, 1.25);
                    self.cheer = 1.0;
                }
                if me.is_boss() && kind == Move::Chop {
                    // The slam: dust thrown out all round its front.
                    let p = v2(me.pos, 0.03) + d * 0.9 * me.size;
                    for k in 0..3 {
                        let a = (k as f32 - 1.0) * 0.7;
                        let out = Quat::from_rotation_y(a) * d;
                        self.spawn_puff(0, p + out * 0.3, out * 0.9 + Vec3::Y * 0.15, 0.1, 1.3);
                    }
                }
                self.spawn_flash(at, if big { 0.42 } else { 0.3 });
                if !blocked {
                    self.spawn_chunks(ctx, at, d, if big { 3 } else { 2 }, if big { 2 } else { 0 });
                    // Dust kicked up between the two, never inside a hull.
                    let gap = at - d * 0.35;
                    self.spawn_puff(
                        0,
                        Vec3::new(gap.x, 0.03, gap.z),
                        Vec3::Y * 0.2 - d * 0.3,
                        0.07,
                        1.0,
                    );
                }
                self.cheer = self.cheer.max(if big { 1.0 } else { 0.6 });
            }
            Event::Landed { robot, speed } => {
                // A ring of dust round the machine's footprint (outside the
                // hull, rolling outwards).
                let p = v2(robots[robot].pos, 0.03);
                for k in 0..4 {
                    let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
                    let out = Vec3::new(a.cos(), 0.0, a.sin());
                    self.spawn_puff(0, p + out * 0.62, out * 0.5 + Vec3::Y * 0.1, 0.09, 1.4);
                }
                if speed > 6.0 {
                    self.spawn_burst(p, Vec3::Y * 0.3 + Vec3::X * 0.3, 1.4, 0.5, 0.6);
                }
            }
            Event::Overturned { .. } => self.cheer = 1.0,
            Event::Righted { robot } => {
                let p = v2(robots[robot].pos, 0.03);
                for sx in [-1.0f32, 1.0] {
                    let out = Vec3::new(sx, 0.0, 0.3).normalize();
                    self.spawn_puff(0, p + out * 0.6, out * 0.4, 0.08, 1.1);
                }
            }
            Event::Overheat { robot } => {
                let r = &robots[robot];
                let back = -r.forward();
                let p = v2(r.pos + back * 0.9, 0.45);
                for _ in 0..3 {
                    self.spawn_puff(1, p, Vec3::Y * 0.8, 0.08, 1.8);
                }
            }
            Event::Beaten { robot, .. } => {
                // Powered down: a gout of steam from its vents and a last
                // shower of sparks from its middle; the crowd roars.
                let r = &robots[robot];
                let back = -r.forward();
                let p = v2(r.pos + back * 0.8 * r.size, 0.45 * r.size);
                for _ in 0..4 {
                    self.spawn_puff(1, p, Vec3::Y * 0.9, 0.1 * r.size, 2.0);
                }
                self.spawn_burst(v2(r.pos, 0.35 * r.size), Vec3::Y, 1.2, 1.0, 1.1);
                self.spawn_flash(v2(r.pos, 0.4 * r.size), 0.5 * r.size);
                // And one dark plume from its rear vent: it's down.
                for k in 0..3 {
                    self.spawn_puff(
                        2,
                        p + Vec3::Y * 0.1 * k as f32,
                        Vec3::Y * 0.6,
                        0.07 * r.size,
                        2.4,
                    );
                }
                self.cheer = 1.0;
            }
            Event::SecondWind { robot } => {
                // Big Iron powers back up: steam all round and a flash.
                let r = robots[robot].clone();
                self.vent_sides(&r);
                self.puff(&r);
                self.spawn_flash(v2(r.pos, 0.62 * r.size), 0.6);
                self.spawn_burst(v2(r.pos, 0.5 * r.size), Vec3::Y, 1.0, 0.8, 0.9);
            }
            Event::Open { robot } => {
                let r = robots[robot].clone();
                self.vent_sides(&r);
            }
            _ => {}
        }
    }

    /// Steam from an overheated (or powered-down) machine's top vents, now
    /// and then.
    pub fn puff(&mut self, r: &Robot) {
        let back = -r.forward();
        let at = v2(r.pos + back * 0.9 * r.size, 0.45 * r.size);
        self.spawn_puff(
            1,
            at,
            Vec3::Y * 0.7 + Vec3::new(back.x, 0.0, back.y) * 0.3,
            0.06 * r.size,
            1.6,
        );
    }

    /// How fast machine `i`'s drum spins (0..1), for its whine.
    pub fn spin(&self, i: usize) -> f32 {
        self.rigs[i].spin
    }

    /// Welding sparks on a machine (the repairs between bouts).
    pub fn repair_burst(&mut self, r: &Robot, _count: usize) {
        let s = self.rand.r(-0.3, 0.3);
        let at = v2(r.pos, 0.3) + Vec3::new(s, 0.0, -s);
        self.spawn_burst(at, Vec3::Y, 1.4, 0.45, 0.5);
    }

    /// The celebration: spark fountains from the pit's corners.
    pub fn confetti(&mut self, _centre: Vec3, count: usize) {
        let h = pit::PIT_HALF - 0.4;
        let k = (self.clock * 3.0) as usize;
        let corners = [
            Vec3::new(-h, 0.05, -h),
            Vec3::new(h, 0.05, -h),
            Vec3::new(-h, 0.05, h),
            Vec3::new(h, 0.05, h),
        ];
        let c = corners[k % 4];
        self.spawn_burst(
            c,
            Vec3::Y * 1.6 - c * 0.05,
            0.35,
            if count > 20 { 1.0 } else { 0.8 },
            1.3,
        );
    }

    /// Clears the effects (a new match).
    pub fn reset(&mut self) {
        for b in &mut self.bursts {
            b.age = 99.0;
        }
        for c in self.nuts.iter_mut().chain(self.shards.iter_mut()) {
            c.live = false;
        }
        for p in &mut self.puffs {
            p.live = false;
        }
        for rig in &mut self.rigs {
            rig.damage = 0;
        }
    }

    /// One frame of effects and the crowd's mood.
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        _cam: Quat,
        _hz: &Hazards,
        _screen: ([f32; 2], [Vec3; 2], bool),
        excite: f32,
    ) {
        let dt = crate::dt(ctx);
        self.clock += dt;
        self.excite += (excite - self.excite) * (1.0 - (-dt / 0.8).exp());
        self.cheer = (self.cheer - dt * 0.7).max(0.0);
        // Foundry: sparks rain now and then from the rig over the pit
        // (the shared spark pool; nothing new to draw).
        if self.look.rain {
            self.rain_t -= dt;
            if self.rain_t <= 0.0 {
                self.rain_t = self.rand.r(0.8, 1.6);
                let h = pit::PIT_HALF - 0.8;
                let at = Vec3::new(self.rand.r(-h, h), pit::RIG_Y - 1.2, self.rand.r(-h, h));
                let dir = Vec3::new(self.rand.r(-0.2, 0.2), -1.0, self.rand.r(-0.2, 0.2));
                self.spawn_burst(at, dir, 0.35, 0.55 * self.tier_sparks, 0.6);
            }
        }
        for b in &mut self.bursts {
            b.age += dt;
            let on = b.age < 1.6;
            ctx.set_visible(b.node, on);
            if on {
                let p = [
                    [b.age, b.strength, 1.0, b.speed],
                    [b.origin.x, b.origin.y, b.origin.z, 0.0],
                    [b.dir.x, b.dir.y, b.dir.z, b.spread],
                ];
                ctx.set_params(b.mat, 0, &p);
            }
        }
        for f in &mut self.flashes {
            f.age += dt;
            let k = if f.age < 0.3 {
                (1.0 - f.age / 0.3).powi(2)
            } else {
                0.0
            };
            if f.age < 0.45 {
                let size = f.size * (0.6 + f.age * 2.0);
                ctx.set_params(
                    f.mat,
                    0,
                    &[
                        [f.origin.x, f.origin.y, f.origin.z, size],
                        [1.0, 0.82, 0.6, 1.6 * k],
                    ],
                );
            }
        }
        for c in self
            .nuts
            .iter_mut()
            .chain(self.shards.iter_mut())
            .chain(self.panels.iter_mut().flatten())
        {
            if !c.live {
                continue;
            }
            let was_rest = c.rest;
            c.step(dt);
            // Small pieces clear away after a while.
            if c.age > 9.0 && c.r < 0.013 {
                c.live = false;
                ctx.set_visible(c.node, false);
                continue;
            }
            if !was_rest {
                ctx.set_transform3d(
                    c.node,
                    Tf3 {
                        pos: c.pos,
                        rot: c.rot,
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        for p in &mut self.puffs {
            if !p.live {
                continue;
            }
            p.age += dt;
            if p.age > p.life {
                p.live = false;
                ctx.set_visible(p.node, false);
                continue;
            }
            let k = p.age / p.life;
            p.pos += p.vel * dt;
            p.vel *= (-dt * 1.5).exp();
            p.vel.y += 0.3 * dt;
            let r = (p.r0 + p.grow * p.age) * (1.0 - k).sqrt().max(0.05);
            ctx.set_visible(p.node, true);
            ctx.set_transform3d(
                p.node,
                Tf3 {
                    pos: p.pos,
                    rot: Quat::IDENTITY,
                    scale: Vec3::splat(r),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::TIERS;

    fn bounds(m: &Mesh3) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in &m.pos {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        (lo, hi)
    }

    #[test]
    fn every_machine_stands_on_its_wheels_and_is_low_and_wide() {
        for kind in KINDS {
            let p = bots::parts(kind, &bots::finish(0, team_srgb(Some(0))));
            let tris = p.body.tris();
            let (lo, hi) = bounds(&p.body.build());
            let ground = p
                .wheels
                .iter()
                .map(|w| w.c.y - w.r)
                .fold(f32::MAX, f32::min);
            assert!(
                ground.abs() < 0.01,
                "{kind:?} stands on its wheels: {ground}"
            );
            assert!(lo.y > -0.01, "{kind:?}: nothing under the floor: {lo:?}");
            assert!(hi.y < 0.5, "{kind:?} is low: {hi:?}");
            assert!(hi.x - lo.x > hi.y - lo.y, "{kind:?} is wider than tall");
            assert!(tris < 9_000, "{kind:?}: {tris} triangles");
        }
    }

    /// The hammer's arm and head never pass through its own chassis, at any
    /// point of the swing the drawing makes: raised over the back, the
    /// slam's fall, landing on the floor in front, and the recoil.
    #[test]
    fn the_hammer_never_cuts_through_its_own_chassis() {
        let p = bots::parts(Kind::Hammer, &bots::finish(0, team_srgb(Some(0))));
        let arm = p.weapon.build();
        // The chassis: the hull's profile (z, y) across its 0.8 width, and
        // the top plate.
        let hull = [
            Vec2::new(-0.5, 0.04),
            Vec2::new(0.42, 0.03),
            Vec2::new(0.5, 0.08),
            Vec2::new(0.36, 0.24),
            Vec2::new(-0.5, 0.24),
        ];
        let inside_hull = |q: Vec3| {
            if q.x.abs() > 0.4 {
                return false;
            }
            let pt = Vec2::new(q.z, q.y);
            let mut inside = false;
            let n = hull.len();
            for i in 0..n {
                let (a, b) = (hull[i], hull[(i + 1) % n]);
                if (a.y > pt.y) != (b.y > pt.y)
                    && pt.x < a.x + (pt.y - a.y) / (b.y - a.y) * (b.x - a.x)
                {
                    inside = !inside;
                }
            }
            inside
        };
        let in_plate = |q: Vec3| {
            q.x.abs() < 0.31
                && q.y < 0.262
                && q.y > 0.2
                && q.z > p.panel_at.z - 0.18
                && q.z < p.panel_at.z + 0.18
        };
        let up = -2.3f32;
        let mut angles: Vec<f32> = (0..=60)
            .map(|k| up + (bots::ARM_DOWN - up) * k as f32 / 60.0)
            .collect();
        angles.extend(
            (0..=10)
                .map(|k| bots::ARM_DOWN - 0.25 * (k as f32 / 10.0 * std::f32::consts::PI).sin()),
        );
        let mut lowest = f32::MAX;
        for a in angles {
            let rot = Quat::from_rotation_x(a);
            for v in &arm.pos {
                let local = Vec3::from(*v);
                // (The bearing itself sits in the pivot tower.)
                if local.length() < 0.14 {
                    continue;
                }
                let q = p.weapon_at + rot * local;
                assert!(
                    !inside_hull(q),
                    "angle {a:.2}: the arm or head is inside the hull at {q:?}"
                );
                assert!(
                    !in_plate(q),
                    "angle {a:.2}: the arm or head is inside the top plate at {q:?}"
                );
                assert!(q.y > -0.01, "angle {a:.2}: below the floor at {q:?}");
                lowest = lowest.min(q.y);
            }
        }
        // It still lands: the head comes down to the floor in front.
        assert!(lowest < 0.05, "the head reaches the floor ({lowest:.3})");
        // And the machine stays low (the pivot tower too).
        let (_, hi) = bounds(&p.body.build());
        assert!(hi.y < 0.5, "{hi:?}");
    }

    #[test]
    fn the_paints_never_use_the_players_red_or_blue() {
        for (name, c) in bots::PAINTS {
            let sat = c.iter().cloned().fold(0.0, f32::max) - c.iter().cloned().fold(1.0, f32::min);
            assert!(sat < 0.2, "{name} is muted, not a team colour");
        }
    }

    #[test]
    fn lower_tiers_draw_fewer_triangles() {
        for w in TIERS.windows(2) {
            assert!(budget(&w[1]) <= budget(&w[0]));
        }
        assert!(
            budget(&TIERS[1]) <= 100_000,
            "the phone's first tier fits 100k a view"
        );
        // Co-op with two players: three machines.
        assert!(
            budget_n(&TIERS[1], arena::MAX_ROBOTS) <= 100_000,
            "co-op's three machines fit too"
        );
    }

    #[test]
    fn a_loose_panel_settles_flat_on_the_floor() {
        let mut c = Chunk {
            node: Node(1),
            live: true,
            pos: Vec3::new(0.0, 0.5, 0.0),
            vel: Vec3::new(1.0, 3.0, 0.5),
            rot: Quat::from_rotation_x(1.2),
            spin: Vec3::new(6.0, 2.0, 4.0),
            r: 0.014,
            age: 0.0,
            rest: false,
        };
        for _ in 0..600 {
            c.step(1.0 / 60.0);
        }
        assert!(c.rest, "came to rest");
        let up = c.rot * Vec3::Y;
        assert!(up.y > 0.99, "lies flat: {up:?}");
        assert!(c.pos.x.abs() < pit::PIT_HALF && c.pos.z.abs() < pit::PIT_HALF);
    }

    #[test]
    fn the_hud_lettering_measures_its_lines() {
        let a = crate::text::measure("RED", 30.0, crate::text::Weight::Medium);
        let b = crate::text::measure("RED   DRUM SPINNER", 30.0, crate::text::Weight::Medium);
        assert!(a > 20.0 && b > a * 3.0, "{a} {b}");
    }
}
