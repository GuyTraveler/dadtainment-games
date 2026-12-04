//! The stage: a sound stage at night, the 3D scene behind the players.
//!
//! Warm and electric, and nothing like Francci's neon paths: a dark wooden
//! floor, a back wall of acoustic slats with an oscilloscope trace drifting
//! across it (stage.wgsl), an equaliser of glowing bars over the players'
//! heads that rises with the notes they play, and a speaker stack each
//! side, its woofers ringed in amber, nudging forward on the beat. Patch
//! cables run across the floor; a soft pool of light sits under each
//! player. Amber and teal, never strobing: the anchors stay the brightest,
//! steadiest things on screen.
//!
//! Cheap on purpose (the phone held its pace at Low in Skybound with more):
//! no mirror pass, no shadows, no particles. Scenery is merged into a few
//! meshes (one draw each), the equaliser is one instanced draw, and the
//! wall is one quad.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, Node};

use crate::quality::Tier;

/// The equaliser's bars at High (lower tiers show the middle ones).
pub const EQ_BARS: usize = 32;
const EQ_SPAN: f32 = 12.0;
const EQ_Y: f32 = 3.0;
/// Where the trace runs on the wall (m).
const TRACE_Y: f32 = 1.5;
const WALL_Z: f32 = -6.0;

pub fn amber() -> Color {
    Color::srgb(1.0, 0.62, 0.26)
}

pub fn teal() -> Color {
    Color::srgb(0.25, 0.85, 0.8)
}

fn lin(c: Color, k: f32) -> Vec3 {
    let a = c.to_linear_array();
    Vec3::new(a[0], a[1], a[2]) * k
}

fn v4(c: Vec3) -> [f32; 4] {
    [c.x, c.y, c.z, 1.0]
}

/// A capsule along +Y from 0 to `h`.
fn capsule(r: f32, h: f32) -> Mesh3 {
    let mut m = Mesh3::cylinder(r, h, 10);
    let cap = Mesh3::sphere(r, 10, 5);
    m.extend(&cap, &Tf3::IDENTITY);
    m.extend(&cap, &Tf3::at(0.0, h, 0.0));
    m
}

/// A tube between two points.
fn tube(into: &mut Mesh3, a: Vec3, b: Vec3, r: f32) {
    let d = b - a;
    let len = d.length().max(1e-4);
    let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
    into.extend(&capsule(r, len), &Tf3::at_v(a).rotated(rot));
}

/// A flat ring (or disc, `inner` 0) facing +Z, coloured by radius.
pub fn ring(
    m: &mut Mesh3,
    c: Vec3,
    inner: f32,
    outer: f32,
    segs: u32,
    col_in: Color,
    col_out: Color,
) {
    let b = m.pos.len() as u32;
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        m.vertex(c + d * inner, Vec3::Z, None, Some(col_in));
        m.vertex(c + d * outer, Vec3::Z, None, Some(col_out));
    }
    for i in 0..segs {
        let (p, q) = (b + 2 * i, b + 2 * i + 2);
        m.idx.extend([p, q, p + 1, p + 1, q, q + 1]);
    }
}

/// A woofer: the surround, the cone and the dust cap (facing +Z).
fn cone(m: &mut Mesh3, c: Vec3, r: f32) {
    let surround = Color::srgb(0.13, 0.12, 0.13);
    let paper = Color::srgb(0.06, 0.055, 0.06);
    ring(m, c, r * 0.82, r, 24, surround, surround);
    ring(
        m,
        c - Vec3::Z * 0.04,
        r * 0.3,
        r * 0.82,
        24,
        Color::srgb(0.03, 0.03, 0.035),
        paper,
    );
    ring(
        m,
        c + Vec3::Z * 0.005,
        0.0,
        r * 0.3,
        16,
        Color::srgb(0.16, 0.15, 0.16),
        Color::srgb(0.1, 0.09, 0.1),
    );
}

pub struct Stage {
    pub clear: Color,
    wall: MaterialId,
    ring_glow: MaterialId,
    woofers: Vec<(Node, Vec3)>,
    rims: Vec<Node>,
    eq: Node,
    eq_shown: usize,
    eq_level: [f32; EQ_BARS],
    eq_items: Vec<Tf3>,
    pools: [Node; crate::PLAYERS],
    post: Post,
    level: f32,
}

impl Stage {
    pub fn spawn(ctx: &mut Ctx, tier: &Tier) -> Stage {
        let clear = Color::srgb(0.03, 0.02, 0.026);
        let post = Post {
            tonemap: op::TONEMAP_ACES,
            exposure_ev: 0.1,
            bloom: 0.22,
            bloom_boost: 0.6,
            bloom_threshold: 0.0,
        };
        ctx.grade3d(&Grade {
            contrast: 1.05,
            saturation: 1.05,
            vignette: 0.3,
            tint: Vec3::new(1.03, 1.0, 0.95),
            ..Grade::default()
        });
        ctx.fog3d(
            &Fog::Exp {
                color: Color::srgb(0.06, 0.035, 0.03),
                density: 0.02,
            },
            None,
        );
        ctx.ambient3d(Color::srgb(0.75, 0.55, 0.45), 60.0);
        let mut nodes = Vec::new();
        // A warm key from the TV's side (no shadows: the avatars bring
        // their own contact shadows), and an amber and a teal rim behind.
        nodes.push(ctx.light3d(
            &Light::sun(Color::srgb(1.0, 0.86, 0.72), 2200.0, 0),
            None,
            Tf3::looking_dir(Vec3::new(0.25, -0.55, -1.0)),
        ));
        let rims: Vec<Node> = [(-2.0, amber()), (2.0, teal())]
            .into_iter()
            .map(|(x, c)| {
                ctx.light3d(
                    &Light::point(c, 600_000.0, 8.0),
                    None,
                    Tf3::at(x, 2.5, -1.8),
                )
            })
            .collect();

        // The back wall.
        let wall = ctx.shader_material(&ShaderMat {
            params: &[
                [0.0, 0.0, 0.0, TRACE_Y],
                [0.07, 0.035, 0.03, 0.0],
                [0.012, 0.01, 0.025, 0.0],
                v4(lin(teal(), 1.6)),
                v4(lin(amber(), 0.16)),
                [0.0, 0.0, 0.0, 1.0],
            ],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/stage.wgsl"))
        });
        let wm = ctx.mesh3d(&Mesh3::quad(40.0, 14.0));
        nodes.push(ctx.spawn3d_with(
            Some(wm),
            Some(wall),
            None,
            Tf3::at(0.0, 6.0, WALL_Z),
            op::NODEF_VISIBLE,
            1,
        ));

        // The floor: dark, warm, a little glossy.
        let floor = ctx.material3d(&Pbr {
            base: Color::srgb(0.09, 0.06, 0.05),
            roughness: 0.7,
            ..Pbr::default()
        });
        let fm = ctx.mesh3d(&Mesh3::plane(40.0, 24.0));
        nodes.push(ctx.spawn3d_with(
            Some(fm),
            Some(floor),
            None,
            Tf3::at(0.0, 0.0, -2.0),
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        ));

        // The speaker stacks: cabinets, cones, and amber rings round the
        // woofers (the woofers themselves are nodes, to nudge on the beat).
        let mut cabs = Mesh3::new();
        let mut cones = Mesh3::new();
        let mut rings = Mesh3::new();
        let mut woofer = Mesh3::new();
        cone(&mut woofer, Vec3::ZERO, 0.36);
        let mut cables = Mesh3::new();
        let mut woofer_at = Vec::new();
        for side in [-1.0f32, 1.0] {
            let x = side * 3.6;
            let z = -1.8;
            cabs.extend(
                &Mesh3::cuboid(Vec3::new(1.0, 1.05, 0.7)),
                &Tf3::at(x, 0.525, z),
            );
            cabs.extend(
                &Mesh3::cuboid(Vec3::new(0.9, 0.8, 0.62)),
                &Tf3::at(x, 1.47, z + 0.02),
            );
            let front = z + 0.36;
            woofer_at.push(Vec3::new(x, 0.52, front));
            ring(
                &mut rings,
                Vec3::new(x, 0.52, front + 0.01),
                0.39,
                0.42,
                32,
                Color::WHITE,
                Color::WHITE,
            );
            ring(
                &mut rings,
                Vec3::new(x - 0.18, 1.5, front + 0.02),
                0.16,
                0.18,
                28,
                Color::WHITE,
                Color::WHITE,
            );
            cone(&mut cones, Vec3::new(x - 0.18, 1.5, front + 0.01), 0.15);
            cone(&mut cones, Vec3::new(x + 0.2, 1.62, front + 0.01), 0.07);
            cone(&mut cones, Vec3::new(x + 0.2, 1.36, front + 0.01), 0.07);
            // Cables from the stack, curving over the floor to the back.
            for k in 0..3 {
                let mut prev = Vec3::new(x + side * 0.1 * k as f32, 0.03, z - 0.3);
                for s in 1..=10 {
                    let u = s as f32 / 10.0;
                    let p = Vec3::new(
                        x * (1.0 - 0.6 * u) + (u * 7.0 + k as f32).sin() * 0.25,
                        0.03,
                        z - 0.3 - u * 3.2 + (u * 5.0).sin() * 0.3 * side,
                    );
                    tube(&mut cables, prev, p, 0.022);
                    prev = p;
                }
            }
        }
        let cab_mat = ctx.material3d(&Pbr {
            base: Color::srgb(0.05, 0.045, 0.05),
            roughness: 0.75,
            ..Pbr::default()
        });
        let cone_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: 0.8,
            ..Pbr::default()
        });
        let ring_glow = ctx.material3d(&Pbr {
            base: Color::BLACK,
            emissive: lin(amber(), 2.2),
            unlit: true,
            double_sided: true,
            ..Pbr::default()
        });
        let cable_mat = ctx.material3d(&Pbr {
            base: Color::srgb(0.03, 0.03, 0.035),
            roughness: 0.4,
            ..Pbr::default()
        });
        for (mesh, mat) in [
            (&cabs, cab_mat),
            (&cones, cone_mat),
            (&rings, ring_glow),
            (&cables, cable_mat),
        ] {
            let m = ctx.mesh3d(mesh);
            nodes.push(ctx.spawn3d_with(
                Some(m),
                Some(mat),
                None,
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                1,
            ));
        }
        let wm = ctx.mesh3d(&woofer);
        let woofers: Vec<(Node, Vec3)> = woofer_at
            .into_iter()
            .map(|p| {
                (
                    ctx.spawn3d_with(
                        Some(wm),
                        Some(cone_mat),
                        None,
                        Tf3::at_v(p),
                        op::NODEF_VISIBLE,
                        1,
                    ),
                    p,
                )
            })
            .collect();
        nodes.extend(woofers.iter().map(|w| w.0));

        // The equaliser: one instanced bar, teal at its middle to amber at
        // its tips (it grows both ways from EQ_Y).
        // A flat strip (tip, middle, tip) so the colour can change along it.
        let mut bar = Mesh3::new();
        for (y, k) in [(-0.5f32, 1.0), (0.0, 0.0), (0.5, 1.0)] {
            let c = dadtainment_sdk::mix(teal(), amber(), k).to_linear_array();
            let col = Color::linear_rgba(c[0] * 1.4, c[1] * 1.4, c[2] * 1.4, 1.0);
            bar.vertex(Vec3::new(-0.08, y, 0.0), Vec3::Z, None, Some(col));
            bar.vertex(Vec3::new(0.08, y, 0.0), Vec3::Z, None, Some(col));
        }
        bar.idx = vec![0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4];
        let eq_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            unlit: true,
            ..Pbr::default()
        });
        let em = ctx.mesh3d(&bar);
        let eq_items: Vec<Tf3> = (0..EQ_BARS).map(|_| Tf3::IDENTITY.scaled(0.0)).collect();
        let eq = ctx.instances3d(
            em,
            eq_mat,
            None,
            &eq_items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );

        // A soft pool of light under each player (additive, faded out).
        let mut pool = Mesh3::new();
        ring(
            &mut pool,
            Vec3::ZERO,
            0.0,
            1.0,
            32,
            Color::linear_rgba(0.3, 0.17, 0.08, 1.0),
            Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
        );
        let pm = ctx.mesh3d(&pool);
        let pool_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            unlit: true,
            alpha: Alpha::Add,
            double_sided: true,
            fog: false,
            ..Pbr::default()
        });
        let pools: [Node; crate::PLAYERS] = std::array::from_fn(|_| {
            ctx.spawn3d_with(
                Some(pm),
                Some(pool_mat),
                None,
                Tf3::IDENTITY.scaled(0.0),
                op::NODEF_VISIBLE,
                1,
            )
        });
        nodes.extend(pools);

        // (The stage stays for the whole game: its nodes are never moved
        // or removed, so they aren't kept.)
        drop(nodes);
        let mut s = Stage {
            clear,
            wall,
            ring_glow,
            woofers,
            rims,
            eq,
            eq_shown: EQ_BARS,
            eq_level: [0.0; EQ_BARS],
            eq_items,
            pools,
            post,
            level: 0.0,
        };
        s.set_quality(ctx, tier);
        s
    }

    /// Applies a quality tier: the 3D target, bloom, rim lights, bars.
    pub fn set_quality(&mut self, ctx: &mut Ctx, tier: &Tier) {
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.35,
            clear: self.clear,
        });
        ctx.post3d(&Post {
            bloom: self.post.bloom * tier.bloom,
            ..self.post
        });
        for &r in &self.rims {
            ctx.set_visible(r, tier.rims);
        }
        self.eq_shown = tier.eq_bars.min(EQ_BARS);
    }

    /// A note sounded: lifts the equaliser round its pitch (0 low .. 1
    /// high) by `volume`.
    pub fn note(&mut self, pitch: f32, volume: f32) {
        let centre = pitch.clamp(0.0, 1.0) * (EQ_BARS - 1) as f32;
        for (i, l) in self.eq_level.iter_mut().enumerate() {
            let d = (i as f32 - centre) / 2.5;
            *l = (*l + volume * 0.6 * (-d * d).exp()).min(1.0);
        }
        self.level = (self.level + volume * 0.15).min(1.0);
    }

    /// The light show on the back wall: the section's colour, already
    /// scaled by how strong it is (black: none).
    pub fn wash(&mut self, ctx: &mut Ctx, color: Vec3) {
        ctx.set_params(self.wall, 5, &[v4(color)]);
    }

    /// Light pools under the players (world x of each seat, or None).
    pub fn pools(&mut self, ctx: &mut Ctx, at: [Option<f32>; crate::PLAYERS]) {
        for (i, x) in at.into_iter().enumerate() {
            let t = match x {
                Some(x) => Tf3::at(x, 0.005, 0.1)
                    .rotated(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                    .scaled_xyz(Vec3::new(0.95, 0.75, 1.0)),
                None => Tf3::IDENTITY.scaled(0.0),
            };
            ctx.set_transform3d(self.pools[i], t);
        }
    }

    /// Every frame: chart time `t`, the beat's pulse (0..1), and how full
    /// the backing is (0..1).
    pub fn update(&mut self, ctx: &mut Ctx, t: f32, pulse: f32, energy: f32, dt: f32) {
        // Everything eases: the bars rise quickly and settle slowly.
        let fall = (-dt / 0.5).exp();
        self.level = (self.level * (-dt / 1.5).exp()).max(energy * 0.5);
        let shown = self.eq_shown;
        let first = (EQ_BARS - shown) / 2;
        let gap = EQ_SPAN / EQ_BARS as f32;
        for i in 0..EQ_BARS {
            self.eq_level[i] *= fall;
            let idle = 0.08
                + 0.06 * energy * (0.5 + 0.5 * (t * 0.9 + i as f32 * 0.7).sin())
                + 0.05 * pulse * energy;
            let h = 0.3 + 2.0 * (self.eq_level[i] + idle).min(1.0);
            let x = (i as f32 - (EQ_BARS as f32 - 1.0) * 0.5) * gap;
            self.eq_items[i] = if (first..first + shown).contains(&i) {
                Tf3::at(x, EQ_Y, WALL_Z + 0.2).scaled_xyz(Vec3::new(1.0, h, 1.0))
            } else {
                Tf3::IDENTITY.scaled(0.0)
            };
        }
        ctx.set_instances3d(self.eq, 0, &self.eq_items);
        ctx.set_params(self.wall, 0, &[[t, pulse, self.level, TRACE_Y]]);
        ctx.set_params(self.ring_glow, 1, &[v4(lin(amber(), 2.0 + 0.6 * pulse))]);
        for &(n, p) in &self.woofers {
            ctx.set_transform3d(n, Tf3::at_v(p + Vec3::Z * 0.025 * pulse));
        }
    }
}

/// The beat's pulse at chart time `t`: 1 on a beat (more on a bar's
/// first), fading quickly.
pub fn beat_pulse(t: f32, beat: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let i = (t / beat).floor();
    (-(t - i * beat) * 6.0).exp() * if (i as i64) % 4 == 0 { 1.0 } else { 0.6 }
}
