//! The show round the stage: what makes it feel like a concert and not a
//! practice room. All of it reacts to the music and to the players:
//! - **light beams** from a truss over the stage, sweeping on the beat in
//!   the section's colour, wider and brighter as the band powers up;
//! - **pyro**: flame jets on the speaker stacks and out wide at the back, with
//!   a fountain of sparks (the drop's big hit, the finale, the final hit,
//!   and whenever the crowd goes wild);
//! - **confetti** for the finale's last chord and the results;
//! - **the crowd**: a row of fans along the bottom of the screen, seen
//!   from behind as if from the audience: round, simple shapes in bright
//!   shirts, warm-lit from the stage (a gold rim along their tops), some
//!   with glow sticks or phone lights. Each has their own dance (bounce,
//!   sway, overhead clap, wave) and loose timing; they jump on the drops,
//!   throw both arms up in a chorus, and a cheering wave rolls out from
//!   each player's hits. In the middle, under the players, they stay low
//!   and their arms don't reach past the stage.
//!
//! No strobes: lights pulse on the beat and ease back; nothing flashes the
//! whole screen. Cheap for the phone: 6 beams, 4 flames, one instanced draw
//! for the sparks, three for the confetti (one per colour), one for the
//! whole crowd (its dancing runs in shaders/crowd.wgsl); the tiers trim
//! beams and the crowd (quality.rs).
//! Everything is built at start.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, Node};

use crate::stage::ring;

const BEAMS: usize = 6;
const TRUSS_Y: f32 = 5.4;
const TRUSS_Z: f32 = -3.2;
const SPARKS: usize = 72;
const CONFETTI: usize = 30;
pub const CROWD: usize = 30;
/// Cheering waves rolling through the crowd at once.
const WAVES: usize = 4;
/// The flame jets: two on the speaker stacks, two further back and out
/// wide (never behind a player, where a flame would muddle their outline).
const JETS: [(f32, f32, f32); 4] = [
    (-3.6, 1.95, -1.8),
    (3.6, 1.95, -1.8),
    (-5.4, 0.0, -4.6),
    (5.4, 0.0, -4.6),
];
const FLAME_LIFE: f32 = 1.1;

fn v4(c: Vec3) -> [f32; 4] {
    [c.x, c.y, c.z, 1.0]
}

fn lin(c: Color) -> Vec3 {
    let a = c.to_linear_array();
    Vec3::new(a[0], a[1], a[2])
}

/// A cheap hash to 0..1.
fn hash(n: u32) -> f32 {
    let mut h = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// A light cone hanging down from its apex (+Y up), additive: bright at
/// the top, fading to nothing at the floor.
fn cone_mesh(len: f32, r: f32) -> Mesh3 {
    let mut m = Mesh3::new();
    let segs = 20;
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.vertex(
            d * 0.06,
            Vec3::Y,
            None,
            Some(Color::linear_rgba(0.6, 0.6, 0.6, 1.0)),
        );
        m.vertex(
            d * r - Vec3::Y * len,
            Vec3::Y,
            None,
            Some(Color::linear_rgba(0.0, 0.0, 0.0, 1.0)),
        );
    }
    for i in 0..segs {
        let (p, q) = (2 * i, 2 * i + 2);
        m.idx.extend([p, q, p + 1, p + 1, q, q + 1]);
    }
    m
}

/// A flame: rings narrowing upwards, white-gold at the base to deep orange
/// and nothing at the tip (additive), 1 m tall, facing everywhere.
fn flame_mesh() -> Mesh3 {
    let mut m = Mesh3::new();
    let rings = 8;
    let segs = 14;
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let r = 0.2 * (1.0 - v).powf(0.7) * (0.6 + 1.6 * v * (1.0 - v));
        let c = if v < 0.3 {
            Color::linear_rgba(1.0, 0.85, 0.5, 1.0)
        } else {
            Color::linear_rgba(
                1.0 * (1.0 - v),
                0.35 * (1.0 - v) * (1.0 - v),
                0.05 * (1.0 - v),
                1.0,
            )
        };
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            m.vertex(
                Vec3::new(a.cos() * r, v, a.sin() * r),
                Vec3::Y,
                None,
                Some(c),
            );
        }
    }
    let w = segs + 1;
    for j in 0..rings {
        for i in 0..segs {
            let (p, q) = (j * w + i, (j + 1) * w + i);
            m.idx.extend([p, p + 1, q, q, p + 1, q + 1]);
        }
    }
    m
}

/// The crowd's parts, tagged in uv.x for shaders/crowd.wgsl.
const BODY: f32 = 0.0;
const HEAD: f32 = 1.0;
const ARM_L: f32 = 2.0;
const ARM_R: f32 = 3.0;
const STICK: f32 = 4.0;
const BUN: f32 = 5.0;
const LIGHT: f32 = 6.0;
/// An arm's length to the hand (shoulder pivot at 0, along +Y).
const ARM: f32 = 0.44;

/// One part of a fan, tagged (`along` an arm: 0 shoulder .. 1 hand).
fn tagged(mut m: Mesh3, part: f32) -> Mesh3 {
    m.uv = m
        .pos
        .iter()
        .map(|p| [part, (p[1] / ARM).clamp(0.0, 1.0)])
        .collect();
    m.col.clear();
    m
}

/// A fan seen from behind, in one mesh: a round back, a head of hair, a
/// bun, both arms (pointing up from their shoulder pivots, which the
/// shader turns) and what the right hand may hold. Origin at the head.
fn fan_mesh() -> Mesh3 {
    let mut m = Mesh3::new();
    m.extend(
        &tagged(Mesh3::sphere(0.25, 14, 8), BODY),
        &Tf3::at(0.0, -0.42, 0.0).scaled_xyz(Vec3::new(1.12, 1.15, 0.62)),
    );
    m.extend(
        &tagged(Mesh3::sphere(0.118, 12, 8), HEAD),
        &Tf3::IDENTITY.scaled_xyz(Vec3::new(1.0, 1.06, 1.0)),
    );
    m.extend(
        &tagged(Mesh3::sphere(0.062, 8, 5), BUN),
        &Tf3::at(0.0, 0.125, 0.01),
    );
    for part in [ARM_L, ARM_R] {
        let mut arm = Mesh3::cylinder(0.047, ARM, 8);
        arm.extend(&Mesh3::sphere(0.06, 8, 4), &Tf3::IDENTITY);
        arm.extend(&Mesh3::sphere(0.06, 8, 5), &Tf3::at(0.0, ARM, 0.0));
        m.extend(&tagged(arm, part), &Tf3::IDENTITY);
    }
    // A glow stick held up from the right hand, and a phone light.
    m.extend(
        &tagged(Mesh3::cylinder(0.026, 0.28, 6), STICK),
        &Tf3::at(0.0, ARM, 0.0),
    );
    m.extend(
        &tagged(Mesh3::sphere(0.045, 6, 4), LIGHT),
        &Tf3::at(0.0, ARM + 0.07, 0.0),
    );
    m
}

#[derive(Clone, Copy, Default)]
struct Spark {
    at: Vec3,
    vel: Vec3,
    born: f32,
    life: f32,
}

#[derive(Clone, Copy, Default)]
struct Piece {
    x: f32,
    z: f32,
    y0: f32,
    speed: f32,
    phase: f32,
}

#[derive(Clone, Copy)]
struct Person {
    /// Across the screen (-1..1) and how far in front of the camera (m).
    x: f32,
    depth: f32,
    /// How low the head sits (the screen's -1 is its bottom edge).
    y: f32,
    size: f32,
    /// Their own look and dance, carried to the shader (0..1).
    seed: f32,
}

/// A cheering wave rolling out through the crowd from a player's hit.
#[derive(Clone, Copy)]
struct Wave {
    at: Vec3,
    born: f32,
    strength: f32,
}

pub struct Show {
    beams: Vec<(Node, MaterialId, f32)>,
    beams_shown: usize,
    flames: Vec<(Node, MaterialId)>,
    flame_at: [f32; 4],
    flame_lit: [bool; 4],
    sparks: Node,
    spark_items: Vec<Tf3>,
    spark_state: Vec<Spark>,
    next_spark: usize,
    confetti: Vec<Node>,
    confetti_items: Vec<Vec<Tf3>>,
    pieces: Vec<Piece>,
    confetti_at: f32,
    crowd: Node,
    crowd_mat: MaterialId,
    crowd_items: Vec<Tf3>,
    people: Vec<Person>,
    crowd_shown: usize,
    jump_at: f32,
    /// How high the crowd's arms are in a cheer (0 .. 1 up), eased.
    arms_up: f32,
    waves: [Wave; WAVES],
    next_wave: usize,
    /// The music's energy, eased for the crowd (a section change never snaps them).
    crowd_energy: f32,
    on: bool,
}

/// What the music is doing this frame, for the show.
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    /// Song time (s) and the beat's pulse (1 on the beat, fading).
    pub t: f32,
    pub pulse: f32,
    /// The beat's length (s).
    pub beat: f32,
    /// How full the music is (0..1), the band's power (0..1).
    pub energy: f32,
    pub power: f32,
    /// The section's colour.
    pub color: Color,
    /// Arms up (a chorus, or the band powered up).
    pub cheer: bool,
}

impl Show {
    pub fn spawn(ctx: &mut Ctx) -> Show {
        let flags = op::NODEF_VISIBLE | op::NODEF_NO_CULL;
        let add = |ctx: &mut Ctx| {
            ctx.material3d(&Pbr {
                base: Color::BLACK,
                unlit: true,
                alpha: Alpha::Add,
                fog: false,
                double_sided: true,
                ..Pbr::default()
            })
        };
        // The beams.
        let cone = ctx.mesh3d(&cone_mesh(6.5, 1.1));
        let beams = (0..BEAMS)
            .map(|i| {
                let x = (i as f32 - (BEAMS as f32 - 1.0) * 0.5) * 1.9;
                let mat = add(ctx);
                (
                    ctx.spawn3d_with(
                        Some(cone),
                        Some(mat),
                        None,
                        Tf3::at(x, TRUSS_Y, TRUSS_Z),
                        0,
                        1,
                    ),
                    mat,
                    x,
                )
            })
            .collect();
        // The truss itself: a dark bar with a lamp under each beam.
        let mut truss = Mesh3::cuboid(Vec3::new(12.5, 0.18, 0.18));
        for i in 0..BEAMS {
            let x = (i as f32 - (BEAMS as f32 - 1.0) * 0.5) * 1.9;
            truss.extend(&Mesh3::cylinder(0.13, 0.25, 10), &Tf3::at(x, -0.3, 0.0));
        }
        let truss_mat = ctx.material3d(&Pbr {
            base: Color::srgb(0.05, 0.05, 0.06),
            roughness: 0.5,
            metallic: 0.6,
            ..Pbr::default()
        });
        let tm = ctx.mesh3d(&truss);
        ctx.spawn3d_with(
            Some(tm),
            Some(truss_mat),
            None,
            Tf3::at(0.0, TRUSS_Y + 0.15, TRUSS_Z),
            op::NODEF_VISIBLE,
            1,
        );
        // The flames.
        let fm = ctx.mesh3d(&flame_mesh());
        let flames = JETS
            .iter()
            .map(|&(x, y, z)| {
                let mat = add(ctx);
                // (Hidden until it fires.)
                (
                    ctx.spawn3d_with(Some(fm), Some(mat), None, Tf3::at(x, y, z), 0, 1),
                    mat,
                )
            })
            .collect();
        // Their nozzles: small dark boxes, always there.
        let mut nozzles = Mesh3::new();
        for &(x, y, z) in &JETS {
            nozzles.extend(
                &Mesh3::cuboid(Vec3::new(0.3, 0.12, 0.3)),
                &Tf3::at(x, y + 0.06, z),
            );
        }
        let nm = ctx.mesh3d(&nozzles);
        ctx.spawn3d_with(
            Some(nm),
            Some(truss_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );
        // Sparks: small additive diamonds.
        let mut spark = Mesh3::new();
        ring(
            &mut spark,
            Vec3::ZERO,
            0.0,
            1.0,
            4,
            Color::WHITE,
            Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
        );
        let sm = ctx.mesh3d(&spark);
        let spark_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(3.0, 1.9, 0.6, 1.0),
            unlit: true,
            alpha: Alpha::Add,
            fog: false,
            double_sided: true,
            ..Pbr::default()
        });
        let spark_items = vec![Tf3::IDENTITY.scaled(0.0); SPARKS];
        let sparks = ctx.instances3d(sm, spark_mat, None, &spark_items, flags, 1);
        // Confetti: three colours, one draw each.
        let piece = ctx.mesh3d(&Mesh3::quad(0.07, 0.11));
        let colors = [
            Color::srgb(1.0, 0.3, 0.55),
            Color::srgb(0.25, 0.9, 1.0),
            Color::srgb(1.0, 0.85, 0.2),
        ];
        let confetti_items = vec![vec![Tf3::IDENTITY.scaled(0.0); CONFETTI]; 3];
        let confetti = colors
            .iter()
            .map(|&c| {
                let mat = ctx.material3d(&Pbr {
                    base: c,
                    emissive: lin(c) * 0.6,
                    unlit: true,
                    double_sided: true,
                    fog: false,
                    ..Pbr::default()
                });
                ctx.instances3d(piece, mat, None, &confetti_items[0], flags, 1)
            })
            .collect();
        let pieces = (0..3 * CONFETTI)
            .map(|i| Piece {
                x: (hash(i as u32 * 3) - 0.5) * 9.0,
                z: -3.0 + hash(i as u32 * 7 + 1) * 4.0,
                y0: 5.0 + hash(i as u32 * 11 + 2) * 3.0,
                speed: 0.9 + hash(i as u32 * 13 + 3) * 0.8,
                phase: hash(i as u32 * 17 + 4) * std::f32::consts::TAU,
            })
            .collect();
        // The crowd: one mesh, one draw; the shader does the dancing.
        let fm = ctx.mesh3d(&fan_mesh());
        let crowd_mat = ctx.shader_material(&ShaderMat {
            vertex: true,
            fog: false,
            params: &[[0.0; 4]; 7],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/crowd.wgsl"))
        });
        let crowd_items = vec![Tf3::IDENTITY.scaled(0.0); CROWD];
        let crowd = ctx.instances3d(fm, crowd_mat, None, &crowd_items, flags, 1);
        let people = (0..CROWD)
            .map(|i| {
                let u = i as f32 / (CROWD - 1) as f32;
                let x = (u * 2.0 - 1.0) * 1.08 + (hash(i as u32 * 5 + 9) - 0.5) * 0.05;
                // Lower in the middle (under the players), higher at the
                // sides, two rows; grown-ups and children.
                let side = smooth(0.35, 0.75, x.abs());
                let back = i % 2 == 0;
                Person {
                    x,
                    depth: if back { 3.2 } else { 2.6 },
                    y: -0.93 + 0.1 * side - if back { 0.0 } else { 0.03 }
                        + hash(i as u32 * 3 + 7) * 0.04,
                    size: 0.5 + hash(i as u32 * 19) * 0.22,
                    seed: hash(i as u32 * 23 + 5),
                }
            })
            .collect();
        Show {
            beams,
            beams_shown: BEAMS,
            flames,
            flame_at: [-100.0; 4],
            flame_lit: [false; 4],
            sparks,
            spark_items,
            spark_state: vec![Spark::default(); SPARKS],
            next_spark: 0,
            confetti,
            confetti_items,
            pieces,
            confetti_at: -100.0,
            crowd,
            crowd_mat,
            crowd_items,
            people,
            crowd_shown: CROWD,
            jump_at: -100.0,
            arms_up: 0.0,
            waves: [Wave {
                at: Vec3::ZERO,
                born: -100.0,
                strength: 0.0,
            }; WAVES],
            next_wave: 0,
            crowd_energy: 0.3,
            on: true,
        }
    }

    /// How much of the show a quality tier keeps: beams and crowd.
    pub fn set_quality(&mut self, beams: usize, crowd: usize) {
        self.beams_shown = beams.min(BEAMS);
        self.crowd_shown = crowd.min(CROWD);
    }

    /// The show's lights and pyro on (a round) or resting (menus: no
    /// beams, no flames; the crowd stays).
    pub fn set_on(&mut self, ctx: &mut Ctx, on: bool) {
        if self.on != on {
            self.on = on;
            if !on {
                for &(n, _, _) in &self.beams {
                    ctx.set_visible(n, false);
                }
            }
        }
    }

    /// Flame jets and a fountain of sparks at time `now` (`all`: every jet,
    /// else the two on the speakers).
    pub fn pyro(&mut self, now: f32, all: bool) {
        for (i, f) in self.flame_at.iter_mut().enumerate() {
            if all || i < 2 {
                *f = now;
            }
        }
        for (j, &(x, y, z)) in JETS.iter().enumerate().take(if all { 4 } else { 2 }) {
            for k in 0..12 {
                let n = (now * 1000.0) as u32 + (j * 31 + k) as u32;
                let a = hash(n) * std::f32::consts::TAU;
                let s = 0.6 + hash(n + 7) * 1.4;
                let s_up = 5.0 + hash(n + 13) * 3.0;
                let spark = Spark {
                    at: Vec3::new(x, y + 0.3, z),
                    vel: Vec3::new(a.cos() * s, s_up, a.sin() * s * 0.6),
                    born: now,
                    life: 1.0 + hash(n + 21) * 0.5,
                };
                self.spark_state[self.next_spark] = spark;
                self.next_spark = (self.next_spark + 1) % SPARKS;
            }
        }
    }

    /// Confetti from above, from `now`.
    pub fn confetti(&mut self, now: f32) {
        self.confetti_at = now;
    }

    /// The crowd jumps (a drop lands).
    pub fn jump(&mut self, now: f32) {
        self.jump_at = now;
    }

    /// A player's hit at `at` (world): a cheering wave rolls out through
    /// the crowd from their side (`strength` 0..1; big hits and streaks
    /// are stronger). Hits close together share a wave.
    pub fn hit(&mut self, now: f32, at: Vec3, strength: f32) {
        if self
            .waves
            .iter()
            .any(|w| now - w.born < 0.3 && (w.at.x - at.x).abs() < 1.0 && w.strength >= strength)
        {
            return;
        }
        self.waves[self.next_wave] = Wave {
            at,
            born: now,
            strength,
        };
        self.next_wave = (self.next_wave + 1) % WAVES;
    }

    /// Every frame.
    pub fn update(&mut self, ctx: &mut Ctx, cam: &Camera3, now: f32, cue: Cue, dt: f32) {
        // ---- beams: sweeping on the beat, in the section's colour --------
        let c = lin(cue.color);
        for (i, &(n, mat, x)) in self.beams.iter().enumerate() {
            let shown = self.on && i < self.beams_shown && cue.energy > 0.32;
            ctx.set_visible(n, shown);
            if !shown {
                continue;
            }
            let side = if x < 0.0 { 1.0 } else { -1.0 };
            let speed = 0.6 + 0.9 * cue.energy;
            let swing = (cue.t * speed + i as f32 * 0.9).sin() * (0.15 + 0.35 * cue.power);
            let tilt = side * 0.18 + swing;
            // Down and a little towards the TV, onto the stage.
            let rot = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(-0.35);
            ctx.set_transform3d(n, Tf3::at(x, TRUSS_Y, TRUSS_Z).rotated(rot));
            // Alternate beams take the off-beats in a chorus.
            let pulse = if cue.energy > 0.9 && i % 2 == 1 {
                1.0 - cue.pulse
            } else {
                cue.pulse
            };
            let k = (0.12 + 0.3 * cue.energy + 0.25 * cue.power) * (0.75 + 0.35 * pulse);
            ctx.set_params(mat, 0, &[v4(c * k)]);
        }
        // ---- flames ----------------------------------------------------
        for (i, &(n, mat)) in self.flames.iter().enumerate() {
            let age = now - self.flame_at[i];
            let (x, y, z) = JETS[i];
            let lit = (0.0..FLAME_LIFE).contains(&age);
            if lit != self.flame_lit[i] {
                self.flame_lit[i] = lit;
                ctx.set_visible(n, lit);
            }
            if !lit {
                continue;
            }
            let k = age / FLAME_LIFE;
            let rise = (age / 0.12).min(1.0);
            let h = 2.6 * rise * (1.0 - 0.5 * k);
            let flick = 1.0 + 0.12 * (now * 37.0 + i as f32).sin();
            ctx.set_transform3d(
                n,
                Tf3::at(x, y + 0.1, z).scaled_xyz(Vec3::new(1.4 * flick, h, 1.4 * flick)),
            );
            let fade = (1.0 - k).powf(1.5);
            ctx.set_params(mat, 0, &[[2.6 * fade, 2.0 * fade, 1.6 * fade, 1.0]]);
        }
        // ---- sparks ------------------------------------------------------
        let to_cam = cam.rot;
        for (s, item) in self.spark_state.iter_mut().zip(self.spark_items.iter_mut()) {
            let age = now - s.born;
            if s.life <= 0.0 || !(0.0..s.life).contains(&age) {
                *item = Tf3::IDENTITY.scaled(0.0);
                continue;
            }
            s.vel.y -= 9.0 * dt;
            s.at += s.vel * dt;
            let size = 0.09 * (1.0 - age / s.life);
            *item = Tf3::at_v(s.at).rotated(to_cam).scaled(size);
        }
        ctx.set_instances3d(self.sparks, 0, &self.spark_items);
        // ---- confetti ----------------------------------------------------
        let age = now - self.confetti_at;
        let falling = (0.0..9.0).contains(&age);
        for (k, items) in self.confetti_items.iter_mut().enumerate() {
            for (j, item) in items.iter_mut().enumerate() {
                let p = self.pieces[k * CONFETTI + j];
                if !falling {
                    *item = Tf3::IDENTITY.scaled(0.0);
                    continue;
                }
                let y = p.y0 - p.speed * age;
                let x = p.x + 0.25 * (age * 1.7 + p.phase).sin();
                let rot = Quat::from_rotation_y(age * 3.0 + p.phase)
                    * Quat::from_rotation_x(age * 2.1 + p.phase * 0.5);
                *item = if y > -0.2 {
                    Tf3::at(x, y, p.z).rotated(rot)
                } else {
                    Tf3::IDENTITY.scaled(0.0)
                };
            }
        }
        for (n, items) in self.confetti.iter().zip(&self.confetti_items) {
            ctx.set_instances3d(*n, 0, items);
        }
        // ---- the crowd -----------------------------------------------------
        // Placed here (camera-relative, along the bottom of the screen); the
        // shader does the dancing from what the music is doing.
        let want = if cue.cheer { 1.0 } else { 0.25 * cue.power };
        self.arms_up += (want - self.arms_up) * (1.0 - (-dt / 0.35).exp());
        let fwd = cam.rot * -Vec3::Z;
        let right = cam.rot * Vec3::X;
        let up = cam.rot * Vec3::Y;
        let ty = (cam.fov_y_deg.to_radians() * 0.5).tan();
        let tx = ty * 16.0 / 9.0;
        let jump = {
            let a = now - self.jump_at;
            if (0.0..0.5).contains(&a) {
                (a / 0.5 * std::f32::consts::PI).sin()
            } else {
                0.0
            }
        };
        for (i, p) in self.people.iter().enumerate() {
            self.crowd_items[i] = if i < self.crowd_shown {
                let d = p.depth;
                let head = cam.pos + fwd * d + right * (p.x * tx * d) + up * (p.y * ty * d);
                // The seed rides in the z scale (see crowd.wgsl).
                Tf3::at_v(head).scaled_xyz(Vec3::new(p.size, p.size, 1.0 + p.seed))
            } else {
                Tf3::IDENTITY.scaled(0.0)
            };
        }
        let mut params = [[0.0f32; 4]; 7];
        self.crowd_energy += (cue.energy - self.crowd_energy) * (1.0 - (-dt / 0.6).exp());
        params[0] = [
            cue.t / cue.beat.max(0.1),
            cue.pulse,
            self.crowd_energy,
            self.arms_up,
        ];
        params[1] = [c.x, c.y, c.z, jump];
        for (k, w) in self.waves.iter().enumerate() {
            // Where the hit is across the screen (-1..1).
            let rel = w.at - cam.pos;
            let sx = rel.dot(right) / (rel.dot(fwd).max(0.5) * tx);
            params[2 + k] = [sx, (now - w.born).min(100.0), w.strength, 0.0];
        }
        params[6] = [0.4, 0.0, 0.0, 0.0];
        ctx.set_params(self.crowd_mat, 0, &params);
        ctx.set_instances3d(self.crowd, 0, &self.crowd_items);
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
