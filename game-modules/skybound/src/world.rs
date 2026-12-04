//! The archipelago on screen: islands (streamed in near, far versions
//! beyond), wind rings, wisps, the guiding bird, the flyers' ribbons and
//! the wind streaks; the light, fog and grade of the night.

use std::collections::VecDeque;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, ShaderMat, ShaderSrc, Tf3, Vec3,
};
use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2, mix};

use crate::course::{Course, IslandKind};
use crate::flock::{Flock, MAX_PLAYERS};
use crate::islands::{Mb, island, rnd};
use crate::sky::{L_MAIN, L_OCCLUDERS, moon_dir, night};

/// Islands switch to their near version within this (m, plus 2.5 radii).
const NEAR: f32 = 700.0;
/// A near mesh is built when its island comes this close (one a frame).
const STREAM: f32 = 1600.0;
const STREAKS: usize = 90;
/// Wisps this near a flyer (m) start drifting toward them.
const MAGNET: f32 = 12.0;
/// A catch: a burst of this many sparks in the flyer's colour (two bursts
/// can overlap), how long it lasts (s), and the flash on the flyer.
const BURST: usize = 14;
const BURSTS: usize = 2;
const BURST_LIFE: f32 = 0.7;
const FLASH_LIFE: f32 = 0.5;
/// Per flyer: the bursts' sparks, the flash, the streak glow.
const FX_N: usize = BURST * BURSTS + 2;
/// A streak: catches less than this far apart (s) keep it going; its
/// glow starts at the third and is full by the tenth.
const STREAK_GAP: f32 = 1.4;

/// One flyer's catch effects.
#[derive(Clone, Copy, Debug)]
struct Fx {
    /// Each burst: its age (s), where the wisp was (from the flyer), seed.
    bursts: [(f32, Vec3, u32); BURSTS],
    next: usize,
    flash: f32,
    streak: u32,
    last: f32,
    combo: f32,
    shown: bool,
}

impl Default for Fx {
    fn default() -> Fx {
        Fx {
            bursts: [(99.0, Vec3::ZERO, 0); BURSTS],
            next: 0,
            flash: 99.0,
            streak: 0,
            last: -99.0,
            combo: 0.0,
            shown: false,
        }
    }
}

/// A repeatable unit direction for spark `i` of burst `seed`.
/// A square for halo.wgsl, `w` across. The shader turns it to face the
/// camera and spins it, so its corners can reach w/2·√2 from the centre in
/// any direction: two vertices no triangle uses stretch the mesh's bounds
/// over that sphere, so halos off screen are culled (and never drawn: a
/// vertex without a triangle draws nothing).
fn billboard(w: f32) -> Mesh3 {
    let mut m = Mesh3::quad(w, w);
    let r = w * 0.5 * std::f32::consts::SQRT_2 * 1.01;
    m.vertex(Vec3::splat(-r), Vec3::Z, Some(Vec2::ZERO), None);
    m.vertex(Vec3::splat(r), Vec3::Z, Some(Vec2::ZERO), None);
    m
}

fn spark_dir(seed: u32, i: u32) -> Vec3 {
    let h = |k: u32| {
        let mut x = seed.wrapping_mul(0x9E37_79B1) ^ (i * 3 + k).wrapping_mul(0x85EB_CA77);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        (x & 0xffff) as f32 / 65535.0
    };
    let z = h(0) * 2.0 - 1.0;
    let a = h(1) * std::f32::consts::TAU;
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(r * a.cos(), r * a.sin(), z)
}
/// Its size, and where its wings' hands start (m, before scaling).
const BIRD_SCALE: f32 = 1.6;
const WING_INNER: f32 = 1.5;

/// The guardian bird's meshes: a body with head, beak and a fan of tail
/// feathers, and per side an inner wing and a hand of splayed primaries.
/// Its light is in the vertex colours (HDR: it glows and blooms): a white
/// heart, cyan feathers, violet tips.
fn guardian(ctx: &mut Ctx) -> (Node, [(Node, Node); 2]) {
    use dadtainment_sdk::scene3d::Vec4;
    let heart = Vec4::new(2.4, 2.6, 2.8, 1.0);
    let cyan = Vec4::new(0.35, 1.7, 2.1, 1.0);
    let violet = Vec4::new(1.1, 0.5, 2.0, 1.0);
    let mut body = Mb::default();
    body.blob(Vec3::ZERO, Vec3::new(0.34, 0.3, 0.95), cyan, heart);
    body.blob(
        Vec3::new(0.0, 0.1, -0.95),
        Vec3::new(0.24, 0.24, 0.28),
        cyan,
        heart,
    );
    body.cone(
        Vec3::new(0.0, 0.08, -1.18),
        Vec3::new(0.0, 0.04, -1.45),
        0.07,
        5,
        heart,
        heart,
    );
    // The tail: five long feathers fanning back.
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.16;
        let tip = Vec3::new(a.sin() * 2.2, -0.05, 0.8 + a.cos() * 2.0);
        body.cone(Vec3::new(0.0, 0.0, 0.75), tip, 0.13, 4, cyan, violet);
    }
    let mut inner = Mb::default();
    let i = [
        (0.0, -0.35),
        (WING_INNER, -0.1),
        (WING_INNER, 0.5),
        (0.6, 0.75),
        (0.0, 0.5),
    ]
    .map(|(x, z)| inner.v(Vec3::new(x, 0.0, z), if x == 0.0 { heart } else { cyan }));
    inner.tri(i[0], i[1], i[2], Vec3::Y);
    inner.tri(i[0], i[2], i[3], Vec3::Y);
    inner.tri(i[0], i[3], i[4], Vec3::Y);
    let mut hand = Mb::default();
    for k in 0..5 {
        let a = 0.05 + k as f32 * 0.17;
        let len = 1.9 - k as f32 * 0.15;
        let root = Vec3::new(0.0, 0.0, -0.05 + k as f32 * 0.13);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x) * 0.16;
        let (r0, r1) = (hand.v(root - side, cyan), hand.v(root + side, cyan));
        let mid = hand.v(root + dir * len * 0.6 + side * 0.8, cyan.lerp(violet, 0.5));
        let tip = hand.v(root + dir * len, violet);
        hand.tri(r0, r1, mid, Vec3::Y);
        hand.tri(r0, mid, tip, Vec3::Y);
    }
    // Blend (at full alpha: it looks solid) so it draws over the clouds.
    let mat = ctx.material3d(&Pbr {
        unlit: true,
        double_sided: true,
        fog: false,
        alpha: Alpha::Blend,
        ..Pbr::default()
    });
    let (bm, im, hm) = (
        ctx.mesh3d(&body.mesh()),
        ctx.mesh3d(&inner.mesh()),
        ctx.mesh3d(&hand.mesh()),
    );
    let f = op::NODEF_VISIBLE;
    let bird = ctx.spawn3d_with(
        Some(bm),
        Some(mat),
        None,
        Tf3::IDENTITY.scaled(BIRD_SCALE),
        f,
        L_MAIN,
    );
    let wings = [1.0f32, -1.0].map(|k| {
        let w = ctx.spawn3d_with(
            Some(im),
            Some(mat),
            Some(bird),
            Tf3::IDENTITY.scaled_xyz(Vec3::new(k, 1.0, 1.0)),
            f,
            L_MAIN,
        );
        let h = ctx.spawn3d_with(
            Some(hm),
            Some(mat),
            Some(w),
            Tf3::at(WING_INNER, 0.0, 0.15),
            f,
            L_MAIN,
        );
        (w, h)
    });
    (bird, wings)
}

struct IslandNode {
    index: usize,
    far: Node,
    near: Option<(Node, Option<Node>)>,
    near_on: bool,
}

pub struct World {
    pub course: Course,
    islands: Vec<IslandNode>,
    island_mat: MaterialId,
    glow_mat: MaterialId,
    rings: Vec<Node>,
    ring_mats: [MaterialId; MAX_PLAYERS],
    ring_gold: MaterialId,
    ring_mesh: MeshId,
    wisp_cores: Node,
    wisp_halos: Node,
    bird: Node,
    /// Each wing: the inner part (from the body) and the outer (the hand).
    bird_wings: [(Node, Node); 2],
    /// The bird's glow round it.
    bird_aura: Node,
    /// Catch effects: one instance group per flyer (their colour).
    fx: [Node; MAX_PLAYERS],
    fx_state: [Fx; MAX_PLAYERS],
    ribbon_mesh: MeshId,
    ribbons: [VecDeque<(Vec3, Vec3)>; MAX_PLAYERS],
    ribbon_clock: f32,
    /// Ribbon samples kept (30 a second; fewer on the lower tiers).
    ribbon_points: usize,
    streaks_on: bool,
    streaks: MaterialId,
    lod_clock: f32,
    nodes: Vec<Node>,
    wisp_tf: Vec<Tf3>,
    /// Wisps the magnet has moved this frame.
    pulled: Vec<usize>,
    ring_cyan: MaterialId,
}

fn v4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

/// A torus in the XZ plane (a wind ring stands it up).
fn torus(major: f32, minor: f32) -> Mesh3 {
    let (nu, nv) = (48, 10);
    let mut m = Mesh3::new();
    for i in 0..=nu {
        let u = i as f32 / nu as f32 * std::f32::consts::TAU;
        for j in 0..=nv {
            let v = j as f32 / nv as f32 * std::f32::consts::TAU;
            let n = Vec3::new(u.cos() * v.cos(), v.sin(), u.sin() * v.cos());
            m.vertex(
                Vec3::new(u.cos() * major, 0.0, u.sin() * major) + n * minor,
                n,
                None,
                None,
            );
        }
    }
    let w = nv + 1;
    for i in 0..nu {
        for j in 0..nv {
            let (a, b) = ((i * w + j) as u32, ((i + 1) * w + j) as u32);
            m.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

impl World {
    pub fn spawn(ctx: &mut Ctx) -> World {
        let course = Course::new();
        let moon = moon_dir();
        let mut nodes = Vec::new();
        // The moon is the only real light (the flyers' avatars catch it);
        // the islands have it baked in.
        let l = ctx.light3d(
            &Light::sun(
                Color::linear_rgba(
                    night::MOON_LIGHT.x,
                    night::MOON_LIGHT.y,
                    night::MOON_LIGHT.z,
                    1.0,
                ),
                700.0,
                0,
            ),
            None,
            Tf3::looking_dir(-moon),
        );
        nodes.push(l);
        ctx.ambient3d(Color::srgb(0.2, 0.35, 0.6), 140.0);
        ctx.fog3d(
            &dadtainment_sdk::scene3d::Fog::Exp {
                color: Color::linear_rgba(night::FOG.x, night::FOG.y, night::FOG.z, 1.0),
                density: 0.00019,
            },
            None,
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: 0.35,
            bloom: 0.3,
            ..Post::default()
        });
        ctx.grade3d(&Grade {
            lift: Vec3::splat(0.01),
            contrast: 1.12,
            saturation: 1.18,
            vignette: 0.25,
            vignette_softness: 0.6,
            ..Grade::default()
        });

        let island_mat = ctx.material3d(&Pbr {
            unlit: true,
            ..Pbr::default()
        });
        let glow_mat = ctx.material3d(&Pbr {
            unlit: true,
            fog: true,
            ..Pbr::default()
        });
        let occluder = ctx.shader_material(&ShaderMat {
            fog: false,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/depth.wgsl"))
        });
        // Far versions at once (small); near ones streamed in on approach.
        let mut islands = Vec::new();
        for (index, isl) in course.islands.iter().enumerate() {
            let far = island(isl.seed, isl.r, isl.kind, moon, true);
            let mesh = ctx.mesh3d(&far.body);
            let tf = Tf3::at_v(isl.pos).rotated(Quat::from_rotation_y(
                rnd(5, index as u32) * std::f32::consts::TAU,
            ));
            let far = ctx.spawn3d_with(
                Some(mesh),
                Some(island_mat),
                None,
                tf,
                op::NODEF_VISIBLE,
                L_MAIN,
            );
            // The same mesh tells the cloud pass where the island stands.
            nodes.push(ctx.spawn3d_with(
                Some(mesh),
                Some(occluder),
                None,
                tf,
                op::NODEF_VISIBLE,
                L_OCCLUDERS,
            ));
            islands.push(IslandNode {
                index,
                far,
                near: None,
                near_on: false,
            });
        }

        // Wind rings: a soft cyan until someone flies through. Rings and
        // wisp cores blend (at full alpha) so they draw over the clouds.
        let ring_mesh = ctx.mesh3d(&torus(6.2, 0.35));
        let over = |p: Pbr| Pbr {
            alpha: Alpha::Blend,
            ..p
        };
        let cyan = ctx.material3d(&over(Pbr::glow(Color::srgb(0.45, 0.9, 1.0), 4.0)));
        let ring_mats =
            std::array::from_fn(|k| ctx.material3d(&over(Pbr::glow(PLAYER_COLORS[k], 5.0))));
        let ring_gold = ctx.material3d(&over(Pbr::glow(Color::srgb(1.0, 0.85, 0.45), 8.0)));
        let rings = course
            .rings
            .iter()
            .map(|r| {
                let p = course.at(r.s);
                let pos = course.place(r.s, r.x, r.y);
                let up = Vec3::new(0.0, 1.0, 0.0);
                let rot = Quat::from_rotation_arc(up, p.fwd);
                ctx.spawn3d_with(
                    Some(ring_mesh),
                    Some(cyan),
                    None,
                    Tf3::at_v(pos).rotated(rot),
                    op::NODEF_VISIBLE,
                    L_MAIN,
                )
            })
            .collect();

        // Wisps: a hot core and a sparkling halo each, one draw for all.
        let wisp_tf: Vec<Tf3> = course
            .wisps
            .iter()
            .map(|w| Tf3::at_v(course.place(w.s, w.x, w.y)))
            .collect();
        let core = ctx.mesh3d(&Mesh3::sphere(0.38, 12, 8));
        let core_mat = ctx.material3d(&over(Pbr::glow(Color::srgb(0.75, 1.0, 1.0), 6.0)));
        let wisp_cores = ctx.instances3d(core, core_mat, None, &wisp_tf, op::NODEF_VISIBLE, L_MAIN);
        let halo = ctx.mesh3d(&billboard(4.8));
        let halo_mat = ctx.shader_material(&ShaderMat {
            vertex: true,
            depth_write: false,
            fog: false,
            alpha: Alpha::Add,
            double_sided: true,
            params: &[[0.3, 1.0, 1.1, 0.7], [0.4, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/halo.wgsl"))
        });
        let wisp_halos = ctx.instances3d(halo, halo_mat, None, &wisp_tf, op::NODEF_VISIBLE, L_MAIN);

        // The guardian bird: a big glowing swallow of light, its wings in
        // two parts (they fold and flex as they beat), a long fan of tail
        // feathers and an aura (no loose sparkles: they read as wisps).
        let (bird, bird_wings) = guardian(ctx);
        let aura_mat = ctx.shader_material(&ShaderMat {
            vertex: true,
            depth_write: false,
            fog: false,
            alpha: Alpha::Add,
            double_sided: true,
            params: &[[0.15, 0.6, 0.8, 0.35], [0.1, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/halo.wgsl"))
        });
        let aura_quad = ctx.mesh3d(&Mesh3::quad(9.0, 9.0));
        let bird_aura = ctx.instances3d(
            aura_quad,
            aura_mat,
            None,
            &[Tf3::IDENTITY],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        );
        // Catches: sparks, a flash and a streak glow in each flyer's colour.
        let spark_quad = ctx.mesh3d(&billboard(1.0));
        let hidden_fx = [Tf3 {
            scale: Vec3::ZERO,
            ..Tf3::IDENTITY
        }; FX_N];
        let fx = std::array::from_fn(|k| {
            let c = mix(PLAYER_COLORS[k], Color::WHITE, 0.25).to_linear_array();
            let mat = ctx.shader_material(&ShaderMat {
                vertex: true,
                depth_write: false,
                fog: false,
                alpha: Alpha::Add,
                double_sided: true,
                params: &[[c[0], c[1], c[2], 1.6], [2.0, 0.0, 0.0, 0.0]],
                ..ShaderMat::new(ShaderSrc::Asset("shaders/halo.wgsl"))
            });
            ctx.instances3d(spark_quad, mat, None, &hidden_fx, op::NODEF_VISIBLE, L_MAIN)
        });

        // The flyers' ribbons: one mesh, rebuilt every frame.
        let ribbon_mesh = ctx.mesh3d(&Mesh3::quad(0.01, 0.01).colored(Color::NONE));
        let ribbon_mat = ctx.material3d(&Pbr {
            unlit: true,
            alpha: Alpha::Add,
            double_sided: true,
            fog: false,
            ..Pbr::default()
        });
        nodes.push(ctx.spawn3d_with(
            Some(ribbon_mesh),
            Some(ribbon_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        ));

        // Wind streaks: a static mesh the shader moves round the camera.
        let mut sm = Mesh3::new();
        for i in 0..STREAKS as u32 {
            let seed = Vec2::new(rnd(41, i), rnd(42, i));
            let b = sm.pos.len() as u32;
            for (end, side) in [(0.0, -1.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0)] {
                sm.vertex(Vec3::ZERO, Vec3::Y, Some(Vec2::new(end, side)), None);
                sm.uv1.push(seed.to_array());
            }
            sm.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        let streaks = ctx.shader_material(&ShaderMat {
            vertex: true,
            depth_write: false,
            fog: false,
            alpha: Alpha::Add,
            double_sided: true,
            params: &[[0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4], [0.5, 0.9, 1.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/streaks.wgsl"))
        });
        let streak_mesh = ctx.mesh3d(&sm);
        nodes.push(ctx.spawn3d_with(
            Some(streak_mesh),
            Some(streaks),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        ));

        World {
            course,
            islands,
            island_mat,
            glow_mat,
            rings,
            ring_mats,
            ring_gold,
            ring_mesh,
            wisp_cores,
            wisp_halos,
            bird,
            bird_wings,
            bird_aura,
            fx,
            fx_state: [Fx::default(); MAX_PLAYERS],
            ribbon_mesh,
            ribbons: Default::default(),
            ribbon_clock: 0.0,
            ribbon_points: 40,
            streaks_on: true,
            streaks,
            lod_clock: 0.0,
            nodes,
            wisp_tf,
            pulled: Vec::new(),
            ring_cyan: cyan,
        }
    }

    /// Every wisp back, every ring cyan again (a new flight).
    pub fn reset(&mut self, ctx: &mut Ctx) {
        ctx.set_instances3d(self.wisp_cores, 0, &self.wisp_tf);
        ctx.set_instances3d(self.wisp_halos, 0, &self.wisp_tf);
        for &r in &self.rings {
            ctx.set_mesh3d(r, Some(self.ring_mesh), Some(self.ring_cyan));
        }
        for r in &mut self.ribbons {
            r.clear();
        }
        ctx.set_visible(self.bird, true);
        ctx.set_visible(self.bird_aura, true);
        self.fx_state = [Fx::default(); MAX_PLAYERS];
        let n = self.nodes.len();
        ctx.set_visible(self.nodes[n - 2], true);
        ctx.set_visible(self.nodes[n - 1], self.streaks_on);
    }

    /// The little rock the flyers stand on before take-off (title and
    /// ready screens), its top at `top`.
    pub fn launch_rock(&mut self, ctx: &mut Ctx, top: Vec3) {
        let m = island(77, 8.0, IslandKind::Plain, moon_dir(), false);
        let body = ctx.mesh3d(&m.body);
        let node = ctx.spawn3d_with(
            Some(body),
            Some(self.island_mat),
            None,
            Tf3::at_v(top - Vec3::Y * 0.2),
            op::NODEF_VISIBLE,
            L_MAIN,
        );
        self.nodes.insert(0, node);
        if let Some(g) = m.glow {
            let gm = ctx.mesh3d(&g);
            let glow = ctx.spawn3d_with(
                Some(gm),
                Some(self.glow_mat),
                None,
                Tf3::at_v(top - Vec3::Y * 0.2),
                op::NODEF_VISIBLE,
                L_MAIN,
            );
            self.nodes.insert(0, glow);
        }
    }

    /// Near islands in, far ones out (a few times a second), and at most
    /// one near mesh built a frame.
    pub fn stream(&mut self, ctx: &mut Ctx, cam: Vec3, dt: f32) {
        self.lod_clock -= dt;
        if self.lod_clock > 0.0 {
            return;
        }
        self.lod_clock = 0.25;
        let mut built = false;
        for k in 0..self.islands.len() {
            let isl = &self.course.islands[self.islands[k].index];
            let (d, r, nest) = (
                (isl.pos - cam).length(),
                isl.r,
                isl.kind == IslandKind::Nest,
            );
            if self.islands[k].near.is_none() && d < STREAM + r * 2.5 && !built {
                built = true;
                self.build_near(ctx, k);
            }
            let n = &mut self.islands[k];
            let want = d < NEAR + r * 2.5 || nest && d < 3000.0;
            if let Some((node, glow)) = n.near
                && want != n.near_on
            {
                n.near_on = want;
                ctx.set_visible(node, want);
                if let Some(g) = glow {
                    ctx.set_visible(g, want);
                }
                ctx.set_visible(n.far, !want);
            }
        }
    }

    /// The gentle magnet: wisps near a flyer drift toward them (the catch
    /// itself is generous, flock.rs REACH: kids collect plenty without
    /// precision flying). Wisps that drifted and are left behind go home.
    pub fn magnet(
        &mut self,
        ctx: &mut Ctx,
        flock: &Flock,
        places: &[Option<(Vec3, Vec3)>; MAX_PLAYERS],
    ) {
        let lo = self.course.wisps.partition_point(|w| w.s < flock.s - 30.0);
        let mut pulled = Vec::new();
        for (i, w) in self.course.wisps.iter().enumerate().skip(lo) {
            if w.s > flock.s + 45.0 {
                break;
            }
            if flock.wisp_taken(i) {
                continue;
            }
            let home = self.wisp_tf[i].pos;
            let near = places
                .iter()
                .flatten()
                .map(|(p, _)| *p)
                .min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)));
            if let Some(p) = near {
                let d = p.distance(home);
                if d < MAGNET {
                    let k = (1.0 - d / MAGNET).powi(2) * 0.7;
                    let tf = Tf3::at_v(home.lerp(p, k));
                    ctx.set_instances3d(self.wisp_cores, i, &[tf]);
                    ctx.set_instances3d(self.wisp_halos, i, &[tf]);
                    pulled.push(i);
                }
            }
        }
        for &i in &self.pulled {
            if !pulled.contains(&i) && !flock.wisp_taken(i) {
                ctx.set_instances3d(self.wisp_cores, i, &[self.wisp_tf[i]]);
                ctx.set_instances3d(self.wisp_halos, i, &[self.wisp_tf[i]]);
            }
        }
        self.pulled = pulled;
    }

    /// A wisp caught: it goes out.
    pub fn take_wisp(&mut self, ctx: &mut Ctx, index: usize) {
        let gone = [Tf3 {
            scale: Vec3::ZERO,
            ..Tf3::IDENTITY
        }];
        ctx.set_instances3d(self.wisp_cores, index, &gone);
        ctx.set_instances3d(self.wisp_halos, index, &gone);
    }

    /// A wisp caught by `slot` (at `wisp`, their body at `body`, at time
    /// `t`): a burst of sparks in their colour where it was, a flash on
    /// them, and their streak grows.
    pub fn catch_fx(&mut self, slot: usize, wisp: Vec3, body: Vec3, t: f32) {
        let fx = &mut self.fx_state[slot];
        let seed = (t * 1000.0) as u32 ^ (slot as u32) << 20;
        fx.bursts[fx.next] = (0.0, wisp - body, seed);
        fx.next = (fx.next + 1) % BURSTS;
        fx.flash = 0.0;
        fx.streak = if t - fx.last < STREAK_GAP {
            fx.streak + 1
        } else {
            1
        };
        fx.last = t;
    }

    /// The catch effects, following each flyer (`places`: their bodies).
    pub fn fx(
        &mut self,
        ctx: &mut Ctx,
        places: &[Option<(Vec3, Vec3)>; MAX_PLAYERS],
        t: f32,
        dt: f32,
    ) {
        let gone = Tf3 {
            scale: Vec3::ZERO,
            ..Tf3::IDENTITY
        };
        for (slot, place) in places.iter().enumerate() {
            let fx = &mut self.fx_state[slot];
            let Some((body, _)) = *place else {
                if fx.shown {
                    fx.shown = false;
                    ctx.set_instances3d(self.fx[slot], 0, &[gone; FX_N]);
                }
                continue;
            };
            fx.shown = true;
            let mut items = [gone; FX_N];
            for (b, burst) in fx.bursts.iter_mut().enumerate() {
                burst.0 += dt;
                let a = burst.0 / BURST_LIFE;
                if a >= 1.0 {
                    continue;
                }
                // From where the wisp was toward the flyer, spraying out.
                let out = 1.0 - (1.0 - a) * (1.0 - a);
                let centre = body + burst.1 * (1.0 - out);
                for i in 0..BURST {
                    let d = spark_dir(burst.2, i as u32);
                    let pos = centre + d * (0.3 + 2.6 * out) + Vec3::Y * 0.6 * out;
                    items[b * BURST + i] =
                        Tf3::at_v(pos).scaled((1.0 - a) * (0.7 + 0.4 * (i % 3) as f32 * 0.5));
                }
            }
            // The flash: a quick pop of light on the flyer.
            fx.flash += dt;
            if fx.flash < FLASH_LIFE {
                let f = fx.flash;
                let size = if f < 0.07 {
                    f / 0.07
                } else {
                    1.0 - (f - 0.07) / (FLASH_LIFE - 0.07)
                };
                items[BURST * BURSTS] = Tf3::at_v(body).scaled(3.6 * size);
            }
            // The streak glow: grows with each catch in a row, gently
            // pulsing; fades when the streak ends.
            if t - fx.last > STREAK_GAP {
                fx.streak = 0;
            }
            let want = ((fx.streak as f32 - 2.0) / 8.0).clamp(0.0, 1.0);
            fx.combo += (want - fx.combo) * (1.0 - (-dt / 0.3).exp());
            if fx.combo > 0.01 {
                let size = fx.combo * (2.4 + 2.0 * fx.combo) * (1.0 + 0.12 * (t * 8.0).sin());
                items[BURST * BURSTS + 1] = Tf3::at_v(body).scaled(size);
            }
            ctx.set_instances3d(self.fx[slot], 0, &items);
        }
    }

    /// Where a wisp hangs in the world.
    pub fn wisp_pos(&self, index: usize) -> Vec3 {
        self.wisp_tf[index].pos
    }

    /// A ring flown through: it takes the flyer's colour (gold when the
    /// whole flock went through).
    pub fn light_ring(&mut self, ctx: &mut Ctx, index: usize, slot: Option<usize>) {
        let mat = slot.map_or(self.ring_gold, |s| self.ring_mats[s]);
        ctx.set_mesh3d(self.rings[index], Some(self.ring_mesh), Some(mat));
    }

    /// The guardian bird, ahead of the flock: banking into the turns it
    /// leads, beating its wings slowly (with glides between), its aura and
    /// and its aura.
    pub fn bird(&mut self, ctx: &mut Ctx, flock: &Flock, t: f32) {
        let g = flock.guide;
        let s = flock.s + g.ahead;
        let p = self.course.at(s);
        let pos = self.course.place(s, g.x, g.y + 1.5 + (t * 0.9).sin() * 0.6);
        let rot = dadtainment_sdk::scene3d::look_rotation(p.fwd + Vec3::Y * p.slope, Vec3::Y)
            * Quat::from_rotation_z(-g.bank * 0.8);
        ctx.set_transform3d(self.bird, Tf3::at_v(pos).rotated(rot).scaled(BIRD_SCALE));
        // Graceful beats: a slow stroke, the hands trailing it, and every
        // few seconds a long glide.
        let glide = 0.5 + 0.5 * (t * 0.45).sin();
        let ph = t * std::f32::consts::TAU / 1.3;
        let inner = 0.12 + ph.sin() * 0.55 * glide;
        let outer = (ph - 0.7).sin() * 0.4 * glide - 0.05;
        for (side, (w, hand)) in self.bird_wings.iter().enumerate() {
            let k = if side == 0 { 1.0 } else { -1.0 };
            ctx.set_transform3d(
                *w,
                Tf3::IDENTITY
                    .rotated(Quat::from_rotation_z(inner * k))
                    .scaled_xyz(Vec3::new(k, 1.0, 1.0)),
            );
            ctx.set_transform3d(
                *hand,
                Tf3::at(WING_INNER, 0.0, 0.15).rotated(Quat::from_rotation_z(outer)),
            );
        }
        ctx.set_instances3d(self.bird_aura, 0, &[Tf3::at_v(pos)]);
    }

    /// The ribbons: each flyer's trail in their colour, wider and brighter
    /// in a slipstream, braided bright when the flock is together.
    pub fn ribbons(
        &mut self,
        ctx: &mut Ctx,
        flock: &Flock,
        places: &[Option<(Vec3, Vec3)>; MAX_PLAYERS],
        cam: Vec3,
        dt: f32,
    ) {
        self.ribbon_clock += dt;
        if self.ribbon_clock >= 1.0 / 30.0 {
            self.ribbon_clock = 0.0;
            for (slot, p) in places.iter().enumerate() {
                let r = &mut self.ribbons[slot];
                match p {
                    Some(p) => {
                        r.push_front(*p);
                        r.truncate(self.ribbon_points);
                    }
                    None => r.clear(),
                }
            }
        }
        let mut m = Mesh3::new();
        for (slot, pts) in self.ribbons.iter().enumerate() {
            if pts.len() < 2 {
                continue;
            }
            let f = flock.flyers[slot];
            let width = 0.16 + 0.2 * f.wake + 0.35 * flock.together;
            let glow = 0.35 + 0.45 * f.wake + 0.8 * flock.together;
            let c = PLAYER_COLORS[slot].to_linear_array();
            let n = pts.len();
            let mut prev: Option<(u32, u32)> = None;
            for (i, (p, side)) in pts.iter().enumerate() {
                let age = i as f32 / (n - 1) as f32;
                // Silk: the band twists slowly along its length.
                let twist = Quat::from_axis_angle(
                    side.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z),
                    (age * 9.0).sin() * 0.9,
                );
                let s = twist * *side * width * (1.0 - age * 0.6) * (age * 12.0).min(1.0) * 0.5;
                let near = ((*p - cam).length() / 14.0).clamp(0.0, 1.0);
                let a = (1.0 - age).powf(2.0) * near * glow;
                let col = [c[0] * a, c[1] * a, c[2] * a, 1.0];
                let i0 = m.pos.len() as u32;
                for q in [*p - s, *p + s] {
                    m.pos.push(q.to_array());
                    m.nrm.push([0.0, 1.0, 0.0]);
                    m.col.push(col);
                }
                if let Some((a0, b0)) = prev {
                    m.idx.extend([a0, b0, i0, b0, i0 + 1, i0]);
                }
                prev = Some((i0, i0 + 1));
            }
        }
        if m.pos.is_empty() {
            m = Mesh3::quad(0.01, 0.01).colored(Color::NONE);
        }
        ctx.replace_mesh3d(self.ribbon_mesh, &m);
    }

    /// The wind streaks follow the camera; more and brighter with speed.
    pub fn streaks(&mut self, ctx: &mut Ctx, cam: Vec3, fwd: Vec3, speed: f32, in_cloud: bool) {
        let right = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(fwd);
        let bright = ((speed - 18.0) / 20.0).clamp(0.1, 1.0) * if in_cloud { 0.5 } else { 0.22 };
        ctx.set_params(
            self.streaks,
            0,
            &[v4(cam, speed), v4(fwd, bright), v4(right, 0.0), v4(up, 0.0)],
        );
    }

    /// A quality tier: shorter ribbons, no wind streaks on the lowest.
    pub fn set_quality(&mut self, ctx: &mut Ctx, t: &crate::quality::Tier) {
        self.ribbon_points = t.ribbon_points;
        self.streaks_on = t.streaks;
        if let Some(&streaks) = self.nodes.last() {
            ctx.set_visible(streaks, t.streaks);
        }
    }

    /// An island's near mesh, built hidden.
    fn build_near(&mut self, ctx: &mut Ctx, k: usize) {
        let n = &self.islands[k];
        let isl = &self.course.islands[n.index];
        let m = island(isl.seed, isl.r, isl.kind, moon_dir(), false);
        let tf = Tf3::at_v(isl.pos).rotated(Quat::from_rotation_y(
            rnd(5, n.index as u32) * std::f32::consts::TAU,
        ));
        let body = ctx.mesh3d(&m.body);
        let node = ctx.spawn3d_with(Some(body), Some(self.island_mat), None, tf, 0, L_MAIN);
        let glow = m.glow.map(|g| {
            let gm = ctx.mesh3d(&g);
            ctx.spawn3d_with(Some(gm), Some(self.glow_mat), None, tf, 0, L_MAIN)
        });
        let n = &mut self.islands[k];
        n.near = Some((node, glow));
        n.near_on = false;
    }

    /// Off the flight (title, ready): builds the next island's near mesh
    /// ahead of time, one a frame, so the flight itself never builds a
    /// mesh (that hitched).
    pub fn prebuild(&mut self, ctx: &mut Ctx) {
        if let Some(k) = self.islands.iter().position(|n| n.near.is_none()) {
            self.build_near(ctx, k);
        }
    }

    /// Hides the flight's moving pieces (the photo).
    pub fn quiet(&mut self, ctx: &mut Ctx) {
        ctx.set_visible(self.bird, false);
        ctx.set_visible(self.bird_aura, false);
        let gone = Tf3 {
            scale: Vec3::ZERO,
            ..Tf3::IDENTITY
        };
        for (slot, fx) in self.fx_state.iter_mut().enumerate() {
            fx.shown = false;
            ctx.set_instances3d(self.fx[slot], 0, &[gone; FX_N]);
        }
        for n in &self.nodes[self.nodes.len() - 2..] {
            ctx.set_visible(*n, false);
        }
    }
}
