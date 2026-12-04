//! The camp and the land round it, built once on the title screen, in the
//! Northern Pine look: a clearing on the south shore of
//! a pine-ringed lake with two canvas tents, the stone fire ring and its
//! log seats, the woodpile and the chopping blocks, a dock, the canoe
//! landing where the trip ends, and the trail climbing to a lookout flag.
//! The river comes down from the north into the lake (canoe.rs builds its
//! banks, rocks and water on the same ground, `terrain_h`).
//!
//! **The day.** Each activity has its own hour: dawn fishing,
//! the morning canoe trip, the midday hike, golden-afternoon chopping, dusk
//! for lighting the fire and night for marshmallows. `Tod` holds one
//! hour's light (the reference scenes' own values: sun, ambient, fog,
//! exposure, grade and the sky), and `World::set_light` eases between them.
//!
//! Coordinates: +Y up, the river flows towards -Z; the lake is round
//! `LAKE`, the camp's clearing round `CAMP` on its south shore.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, ShaderMat, ShaderSrc,
    Tf3, Vec3,
};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2, mix};

use crate::art;
use crate::mesh::*;
use crate::quality::Tier;
use crate::shaders;

use std::f32::consts::{PI, TAU};

/// The lake's centre and its radii (an ellipse).
pub const LAKE: Vec3 = Vec3::new(0.0, 0.0, -386.0);
pub const LAKE_R: Vec2 = Vec2::new(66.0, 50.0);
/// The camp's clearing (its ground is a little above the lake).
pub const CAMP: Vec3 = Vec3::new(0.0, 0.0, -456.0);
pub const CAMP_Y: f32 = 0.35;
/// The fire ring's centre.
pub const FIRE: Vec3 = Vec3::new(0.0, CAMP_Y, -462.0);
/// The chopping blocks' middle (two blocks either side of it in 2P).
pub const CHOP: Vec3 = Vec3::new(-9.0, CAMP_Y, -458.0);
/// The dock's root on the shore (it runs out north, +Z).
pub const DOCK: Vec3 = Vec3::new(13.0, 0.0, -437.0);
/// The canoe landing (the trip's end).
pub const LANDING: Vec3 = Vec3::new(-2.0, 0.0, -434.0);
/// The lookout flag on the hill behind the camp.
pub const LOOKOUT: Vec3 = Vec3::new(22.0, 0.0, -540.0);
/// The river: from its start (z = RIVER_TOP) to its mouth in the lake;
/// the falls' lip, and the water's height above and below it.
pub const RIVER_TOP: f32 = 14.0;
pub const RIVER_MOUTH: f32 = -338.0;
pub const FALLS_Z: f32 = -300.0;
pub const UPPER_Y: f32 = 1.8;
/// Particle pools.
pub const PUFFS: usize = 120;
pub const SPARKS: usize = 110;
pub const CHIPS: usize = 64;

/// The river's middle (x) at `z`: gentle bends, straight at the falls
/// and calming out into the lake.
pub fn river_x(z: f32) -> f32 {
    let bend = 6.5 * (z * 0.0135 + 0.4).sin() + 3.0 * (z * 0.033 + 1.1).sin();
    // Straight through the falls and the pool (the sheet is straight).
    let calm = 1.0 - smoothstep(30.0, 50.0, (z - FALLS_Z).abs());
    let base = bend * (1.0 - calm) + river_fall_x() * calm;
    // Into the lake towards the landing.
    let k = smoothstep(RIVER_MOUTH + 30.0, RIVER_MOUTH - 10.0, z);
    base * (1.0 - k) + LANDING.x * k
}

fn river_fall_x() -> f32 {
    let z = FALLS_Z;
    6.5 * (z * 0.0135 + 0.4).sin() + 3.0 * (z * 0.033 + 1.1).sin()
}

/// The river's half width at `z` (wider at the start pool and the falls'
/// pool, 8 m at the falls: the sheet's width).
pub fn river_half(z: f32) -> f32 {
    let pool = smoothstep(RIVER_TOP - 30.0, RIVER_TOP - 6.0, z) * 3.0;
    let falls_pool = (1.0 - smoothstep(4.0, 26.0, (z - (FALLS_Z - 18.0)).abs())) * 4.0;
    9.0 + pool + falls_pool
}

/// The water's height at `z` (above the falls, below them).
pub fn water_y(z: f32) -> f32 {
    if z > FALLS_Z { UPPER_Y } else { 0.0 }
}

/// The ground's height everywhere: the river's channel and banks, the
/// lake's basin, the camp's clearing, hills beyond.
pub fn terrain_h(x: f32, z: f32) -> f32 {
    let hills = 9.0 * vnoise(x * 0.012 + 4.0, z * 0.012) + 4.0 * vnoise(x * 0.04, z * 0.04 + 9.0);
    let lumps = (vnoise(x * 0.3, z * 0.3) - 0.5) * 0.25;
    // The lake: its basin and a gentle shore.
    let e = ((x - LAKE.x) / LAKE_R.x).powi(2) + ((z - LAKE.z) / LAKE_R.y).powi(2);
    let e = e.sqrt() + (vnoise(x * 0.05, z * 0.05) - 0.5) * 0.12;
    let lake_h = if e < 1.0 {
        -1.6 * smoothstep(1.0, 0.8, e) - 0.1
    } else {
        (e - 1.0) * 6.0
    };
    let mut h = lake_h.min(0.4 + (e - 1.0).max(0.0) * 3.0) + smoothstep(1.35, 2.4, e) * hills;
    // The camp: a flat clearing.
    let dc = Vec2::new(x - CAMP.x, (z - CAMP.z) * 1.2).length();
    let clear = 1.0 - smoothstep(18.0, 30.0, dc);
    h = h + (CAMP_Y + lumps * 0.3 - h) * clear * smoothstep(0.98, 1.05, e);
    // The hill to the lookout.
    let dl = Vec2::new(x - LOOKOUT.x, z - LOOKOUT.z).length();
    h += 14.0 * (1.0 - smoothstep(10.0, 70.0, dl)) * smoothstep(0.95, 1.2, e);
    // The river's valley (north of the lake).
    if z > RIVER_MOUTH - 25.0 {
        let d = (x - river_x(z)).abs();
        let half = river_half(z);
        let wy = water_y(z);
        let bed = wy - 1.4;
        let bank = wy
            + 0.35
            + smoothstep(half + 1.0, half + 14.0, d) * 2.2
            + smoothstep(half + 12.0, half + 60.0, d) * (6.0 + hills);
        let valley = if d < half {
            bed + (wy - 0.05 - bed) * smoothstep(half - 2.0, half, d)
        } else {
            bank + lumps
        };
        let k = smoothstep(RIVER_MOUTH - 25.0, RIVER_MOUTH + 5.0, z);
        h = h + (valley - h) * k;
    }
    h + lumps * 0.4
}

/// One hour's light: the design scenes' values (sun elevation and
/// azimuth: azimuth 0 towards +Z, positive to the right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tod {
    pub elevation: f32,
    pub azimuth: f32,
    pub lux: f32,
    pub sun: Vec3,
    pub ambient: Vec3,
    pub ambient_lux: f32,
    pub fog: Vec3,
    pub fog_density: f32,
    pub fog_sun: Vec3,
    pub exposure: f32,
    pub bloom: f32,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub below: Vec3,
    pub sun_disc: f32,
    pub stars: f32,
    pub tint: Vec3,
    pub vignette: f32,
    /// The water's deep colour and the sky it shows.
    pub water: Vec3,
    pub water_sky: Vec3,
}

fn hex(c: u32) -> Vec3 {
    let s = |v: u32| {
        let x = (v & 255) as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(s(c >> 16), s(c >> 8), s(c))
}

impl Tod {
    /// Dawn on the lake (Lakeside Fishing).
    pub fn dawn() -> Tod {
        Tod {
            elevation: 7.0,
            azimuth: 20.0,
            lux: 5000.0,
            sun: hex(0xffc8a0),
            ambient: hex(0xb4b8d8),
            ambient_lux: 360.0,
            fog: hex(0xc4c8d6),
            fog_density: 0.005,
            fog_sun: hex(0xffc8a0),
            exposure: 0.4,
            bloom: 0.18,
            zenith: hex(0x5a7ab8),
            horizon: hex(0xf2d2bc),
            below: hex(0x3a4a50),
            sun_disc: 1.2,
            stars: 0.0,
            tint: hex(0xfff6f0),
            vignette: 0.28,
            water: hex(0x2a4058),
            water_sky: hex(0xc8cede),
        }
    }
    /// Late morning on the river (the canoe reference).
    pub fn morning() -> Tod {
        Tod {
            elevation: 30.0,
            azimuth: 155.0,
            lux: 15000.0,
            sun: hex(0xfff0d4),
            ambient: hex(0xbcd3ee),
            ambient_lux: 540.0,
            fog: hex(0xc7dbe9),
            fog_density: 0.0055,
            fog_sun: hex(0xffe6b8),
            exposure: 0.2,
            bloom: 0.15,
            zenith: hex(0x3d79d8),
            horizon: hex(0xd6e9f5),
            below: hex(0x4f6a48),
            sun_disc: 1.3,
            stars: 0.0,
            tint: hex(0xfffaf0),
            vignette: 0.25,
            water: hex(0x2e5a58),
            water_sky: hex(0xb8d4ea),
        }
    }
    /// Midday on the trail.
    pub fn midday() -> Tod {
        Tod {
            elevation: 55.0,
            azimuth: 165.0,
            lux: 17000.0,
            sun: hex(0xfff6e6),
            ambient: hex(0xc4d8f0),
            ambient_lux: 560.0,
            fog: hex(0xcfe0ee),
            fog_density: 0.005,
            fog_sun: hex(0xfff0d0),
            exposure: 0.15,
            bloom: 0.14,
            zenith: hex(0x3a78dc),
            horizon: hex(0xdaeaf6),
            below: hex(0x4f6a48),
            sun_disc: 1.3,
            stars: 0.0,
            tint: hex(0xfffaf4),
            vignette: 0.25,
            water: hex(0x2c5a60),
            water_sky: hex(0xbcd8ee),
        }
    }
    /// The golden afternoon (chopping wood).
    pub fn afternoon() -> Tod {
        Tod {
            elevation: 32.0,
            azimuth: 150.0,
            lux: 13000.0,
            sun: hex(0xffe2b8),
            ambient: hex(0xc4cce0),
            ambient_lux: 520.0,
            fog: hex(0xd8dccc),
            fog_density: 0.006,
            fog_sun: hex(0xffcf90),
            exposure: 0.2,
            bloom: 0.14,
            zenith: hex(0x4a82c8),
            horizon: hex(0xf3dcb4),
            below: hex(0x6a7a48),
            sun_disc: 1.2,
            stars: 0.0,
            tint: hex(0xfff7ec),
            vignette: 0.28,
            water: hex(0x34545a),
            water_sky: hex(0xe8d8c0),
        }
    }
    /// A golden evening on the lake (Lakeside Fishing, every other round).
    pub fn evening() -> Tod {
        Tod {
            elevation: 8.0,
            azimuth: 25.0,
            lux: 6000.0,
            sun: hex(0xffb878),
            ambient: hex(0xb0a8c8),
            ambient_lux: 380.0,
            fog: hex(0xd8c0b0),
            fog_density: 0.005,
            fog_sun: hex(0xffb070),
            exposure: 0.4,
            bloom: 0.2,
            zenith: hex(0x4a64a8),
            horizon: hex(0xf8c898),
            below: hex(0x3a4a50),
            sun_disc: 1.3,
            stars: 0.0,
            tint: hex(0xfff2e4),
            vignette: 0.28,
            water: hex(0x2c3c54),
            water_sky: hex(0xe8c8a8),
        }
    }
    /// Dusk (lighting the fire).
    pub fn dusk() -> Tod {
        Tod {
            elevation: 4.0,
            azimuth: 160.0,
            lux: 2200.0,
            sun: hex(0xff9a6a),
            ambient: hex(0x7a6a9a),
            ambient_lux: 420.0,
            fog: hex(0x8a6a80),
            fog_density: 0.008,
            fog_sun: hex(0xff9a60),
            exposure: 0.85,
            bloom: 0.28,
            zenith: hex(0x24306a),
            horizon: hex(0xff9a6a),
            below: hex(0x2a2a3a),
            sun_disc: 1.0,
            stars: 0.15,
            tint: hex(0xfff0ea),
            vignette: 0.35,
            water: hex(0x2a2a48),
            water_sky: hex(0xd08070),
        }
    }
    /// Night by the fire (marshmallows).
    pub fn night() -> Tod {
        Tod {
            elevation: 12.0,
            azimuth: 165.0,
            lux: 250.0,
            sun: hex(0x9fb4ff),
            ambient: hex(0x3a4a80),
            ambient_lux: 150.0,
            fog: hex(0x0e1530),
            fog_density: 0.012,
            fog_sun: hex(0x2a3460),
            exposure: 0.6,
            bloom: 0.28,
            zenith: hex(0x070b1e),
            horizon: hex(0x1c2a52),
            below: hex(0x05070f),
            sun_disc: 0.5,
            stars: 1.6,
            tint: hex(0xfff0e8),
            vignette: 0.42,
            water: hex(0x0a1020),
            water_sky: hex(0x1c2a52),
        }
    }

    pub fn lerp(&self, b: &Tod, k: f32) -> Tod {
        let k = k.clamp(0.0, 1.0);
        let f = |x: f32, y: f32| x + (y - x) * k;
        let v = |x: Vec3, y: Vec3| x.lerp(y, k);
        // (Brightness in log space: lux spans 250..17000.)
        let g = |x: f32, y: f32| (x.ln() + (y.ln() - x.ln()) * k).exp();
        Tod {
            elevation: f(self.elevation, b.elevation),
            azimuth: f(self.azimuth, b.azimuth),
            lux: g(self.lux, b.lux),
            sun: v(self.sun, b.sun),
            ambient: v(self.ambient, b.ambient),
            ambient_lux: g(self.ambient_lux, b.ambient_lux),
            fog: v(self.fog, b.fog),
            fog_density: f(self.fog_density, b.fog_density),
            fog_sun: v(self.fog_sun, b.fog_sun),
            exposure: f(self.exposure, b.exposure),
            bloom: f(self.bloom, b.bloom),
            zenith: v(self.zenith, b.zenith),
            horizon: v(self.horizon, b.horizon),
            below: v(self.below, b.below),
            sun_disc: f(self.sun_disc, b.sun_disc),
            stars: f(self.stars, b.stars),
            tint: v(self.tint, b.tint),
            vignette: f(self.vignette, b.vignette),
            water: v(self.water, b.water),
            water_sky: v(self.water_sky, b.water_sky),
        }
    }

    /// Towards the sun (unit).
    pub fn to_sun(&self) -> Vec3 {
        let (e, a) = (self.elevation.to_radians(), self.azimuth.to_radians());
        Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()).normalize()
    }

    /// How dark it is (0 day .. 1 night): lamps and fire glow.
    pub fn darkness(&self) -> f32 {
        1.0 - smoothstep(400.0, 9000.0, self.lux)
    }
}

fn lin3(v: Vec3) -> Color {
    Color::linear_rgba(v.x, v.y, v.z, 1.0)
}

/// The materials the scene is drawn with.
#[derive(Clone, Copy, Debug)]
pub struct Mats {
    /// Vertex colours, matte (wood, canvas, pines, rocks, ground).
    pub vcol: MaterialId,
    /// Vertex colours, a little glossy (the canoes' paint).
    pub gloss: MaterialId,
    /// Steel (the axe head, the striker).
    pub steel: MaterialId,
    /// The bright bit of the axe.
    pub bright: MaterialId,
    /// Wood textures (the reference's): bark, end grain, split face.
    pub bark: MaterialId,
    pub endgrain: MaterialId,
    pub splitface: MaterialId,
    /// Water (river and lake).
    pub water: MaterialId,
    /// Glows: the guide dots (Red, Blue), gold sparkle.
    pub glow: [MaterialId; 2],
    pub gold: MaterialId,
    /// Foam round the rocks.
    pub foam: MaterialId,
    pub falls: MaterialId,
    pub rainbow: MaterialId,
}

/// A pool of small particles (splashes, smoke, sparks, chips), simulated
/// here and sent as one instance group (Holiday Cheer's).
pub struct Pool {
    pub group: Node,
    parts: Vec<Part>,
    dirty: bool,
    gravity: f32,
    drag: f32,
    floor: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Part {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
    spin: f32,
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
            floor: f32::MIN,
        }
    }

    /// A burst of `count` at `at`, flung about `speed` m/s (up a little
    /// more than sideways, plus `bias`), each about `size` m, living about
    /// `life` s.
    pub fn burst(
        &mut self,
        at: Vec3,
        count: usize,
        speed: f32,
        size: f32,
        life: f32,
        seed: u32,
        bias: Vec3,
    ) {
        let mut order: Vec<usize> = (0..self.parts.len())
            .filter(|&i| self.parts[i].age >= self.parts[i].life)
            .collect();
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
                vel: dir * speed * (0.5 + h(3) * 0.7) + bias,
                age: 0.0,
                life: life * (0.6 + h(4) * 0.6),
                size: size * (0.6 + h(5) * 0.8),
                spin: h(6) * 6.0,
            };
        }
        self.dirty = true;
    }

    /// Particles stop at this height (chips settle on the grass).
    pub fn set_floor(&mut self, y: f32) {
        self.floor = y;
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
                if p.pos.y < self.floor + p.size * 0.3 && self.gravity > 0.0 {
                    p.pos.y = self.floor + p.size * 0.3;
                    p.vel = Vec3::ZERO;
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
                rot: Quat::from_rotation_y(p.spin) * Quat::from_rotation_x(p.spin * 0.7),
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

/// The campfire: flame cards, a halo, embers and its light, all following
/// `level` (0 out .. 1 a good fire); `ember` is the tinder's glow.
pub struct Fire {
    flames: Node,
    flame_mat: MaterialId,
    halo: Node,
    halo_mat: MaterialId,
    tinder: Node,
    tinder_mat: MaterialId,
    pub level: f32,
    shown: f32,
    pub ember: f32,
    ember_shown: f32,
    light: Option<Node>,
    light_lvl: f32,
    ember_t: f32,
}

/// Every lit window, lamp and fire's glow brightens as it gets dark.
pub struct World {
    pub mats: Mats,
    sky: Node,
    sky_mat: MaterialId,
    pub puffs: Pool,
    pub sparks: Pool,
    pub chips: Pool,
    pub embers: Pool,
    pub fire: Fire,
    sun: Option<Node>,
    tier: Tier,
    /// The light now and where it's heading.
    pub tod: Tod,
    from: Tod,
    want: Tod,
    blend: f32,
    blend_secs: f32,
    sent: Option<Tod>,
    /// The camp's own pieces (hidden on the river's far stretches).
    camp: Vec<Node>,
    forest: Vec<(Node, f32)>,
    camp_on: bool,
    /// The lake's water.
    pub lake: Node,
    /// Wood textures' meshes for blocks and halves.
    pub tex_ready: bool,
    /// A binocular look (0..1): the frame darkens round the edges.
    pub look_vignette: f32,
    sent_look: f32,
}

impl World {
    pub fn spawn(ctx: &mut Ctx, tier: Tier) -> World {
        let vcol = ctx.material3d(&Pbr {
            roughness: 0.85,
            reflectance: 0.3,
            ..Pbr::default()
        });
        let gloss = ctx.material3d(&Pbr {
            roughness: 0.35,
            reflectance: 0.5,
            ..Pbr::default()
        });
        let steel = ctx.material3d(&Pbr {
            base: Color::srgb(0.2, 0.21, 0.23),
            roughness: 0.38,
            metallic: 0.85,
            reflectance: 0.6,
            ..Pbr::default()
        });
        let bright = ctx.material3d(&Pbr {
            base: Color::srgb(0.86, 0.87, 0.9),
            roughness: 0.2,
            metallic: 1.0,
            reflectance: 0.8,
            ..Pbr::default()
        });
        let tex = |ctx: &mut Ctx, name: &str| ctx.texture_asset(name, 0);
        let (tb, te, ts) = (
            tex(ctx, "bark.png"),
            tex(ctx, "endgrain.png"),
            tex(ctx, "splitface.png"),
        );
        let bark = ctx.material3d(&Pbr {
            base_tex: tb,
            roughness: 0.9,
            reflectance: 0.25,
            ..Pbr::default()
        });
        let endgrain = ctx.material3d(&Pbr {
            base_tex: te,
            roughness: 0.85,
            reflectance: 0.25,
            ..Pbr::default()
        });
        let splitface = ctx.material3d(&Pbr {
            base_tex: ts,
            roughness: 0.85,
            reflectance: 0.25,
            double_sided: true,
            ..Pbr::default()
        });
        let water = ctx.shader_material(&ShaderMat {
            params: &[
                [0.03, 0.09, 0.09, 0.6],
                [0.5, 0.68, 0.84, 0.8],
                [0.95, 0.97, 1.0, 0.0],
                [1.0, 0.95, 0.85, 1.0],
            ],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::WATER))
        });
        let glow = [0, 1].map(|k| {
            ctx.material3d(&Pbr {
                double_sided: true,
                ..Pbr::glow(dadtainment_sdk::ui::player_light(k), 1.6)
            })
        });
        let gold = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.82, 0.35), 4.0));
        let foam = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            params: &[[0.95, 0.97, 1.0, 0.95]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::FOAM))
        });
        let falls = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            double_sided: true,
            params: &[
                [0.1, 0.3, 0.26, 0.75],
                [0.95, 0.97, 1.0, 1.0],
                [0.6, 0.0, 0.0, 0.0],
            ],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::FALLS))
        });
        let rainbow = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            depth_write: false,
            double_sided: true,
            fog: false,
            params: &[[0.0, 0.0, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::RAINBOW))
        });
        let mats = Mats {
            vcol,
            gloss,
            steel,
            bright,
            bark,
            endgrain,
            splitface,
            water,
            glow,
            gold,
            foam,
            falls,
            rainbow,
        };
        let empty = Pool {
            group: Node(0),
            parts: Vec::new(),
            dirty: false,
            gravity: 0.0,
            drag: 0.0,
            floor: 0.0,
        };
        let mut w = World {
            mats,
            sky: Node(0),
            sky_mat: MaterialId(0),
            puffs: empty,
            sparks: Pool {
                group: Node(0),
                parts: Vec::new(),
                dirty: false,
                gravity: 0.0,
                drag: 0.0,
                floor: 0.0,
            },
            chips: Pool {
                group: Node(0),
                parts: Vec::new(),
                dirty: false,
                gravity: 0.0,
                drag: 0.0,
                floor: 0.0,
            },
            embers: Pool {
                group: Node(0),
                parts: Vec::new(),
                dirty: false,
                gravity: 0.0,
                drag: 0.0,
                floor: 0.0,
            },
            fire: Fire {
                flames: Node(0),
                flame_mat: MaterialId(0),
                halo: Node(0),
                halo_mat: MaterialId(0),
                tinder: Node(0),
                tinder_mat: MaterialId(0),
                level: 0.0,
                shown: -1.0,
                ember: 0.0,
                ember_shown: -1.0,
                light: None,
                light_lvl: -1.0,
                ember_t: 0.0,
            },
            sun: None,
            tier,
            tod: Tod::morning(),
            from: Tod::morning(),
            want: Tod::morning(),
            blend: 1.0,
            blend_secs: 1.0,
            sent: None,
            camp: Vec::new(),
            forest: Vec::new(),
            camp_on: true,
            lake: Node(0),
            tex_ready: true,
            look_vignette: 0.0,
            sent_look: 0.0,
        };
        w.build_sky(ctx);
        w.build_land(ctx);
        w.build_camp(ctx);
        w.build_fire(ctx);
        w.build_fx(ctx);
        w.set_tier(ctx, tier);
        w
    }

    fn place(&mut self, ctx: &mut Ctx, m: &Mesh3, mat: MaterialId, t: Tf3, flags: u8) -> Node {
        let mesh = ctx.mesh3d(m);
        ctx.spawn3d_with(Some(mesh), Some(mat), None, t, flags, 1)
    }

    fn build_sky(&mut self, ctx: &mut Ctx) {
        self.sky_mat = ctx.shader_material(&ShaderMat {
            fog: false,
            double_sided: true,
            params: &sky_params(&self.tod),
            ..ShaderMat::new(ShaderSrc::Inline(shaders::SKY))
        });
        let dome = fix(Mesh3::sphere(1000.0, 24, 14), Color::WHITE);
        let mesh = ctx.mesh3d(&dome);
        self.sky = ctx.spawn3d_with(
            Some(mesh),
            Some(self.sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
    }

    /// The ground round the lake and the camp (the river's valley north of
    /// the lake is canoe.rs's), the lake's water, the far hills, the
    /// forest.
    fn build_land(&mut self, ctx: &mut Ctx) {
        let (x0, x1, z0, z1) = (-190.0f32, 190.0f32, -640.0f32, RIVER_MOUTH + 4.0);
        let (nx, nz) = (110u32, 120u32);
        let mut g = Mesh3::new();
        for j in 0..=nz {
            for i in 0..=nx {
                // Finer near the camp.
                let u = i as f32 / nx as f32 * 2.0 - 1.0;
                let x = u.signum() * u.abs().powf(1.5) * (x1 - x0) * 0.5;
                let v = j as f32 / nz as f32;
                let z = z0 + (z1 - z0) * v;
                let y = terrain_h(x, z);
                g.vertex(
                    Vec3::new(x, y, z),
                    Vec3::Y,
                    Some(Vec2::new(x * 0.2, z * 0.2)),
                    Some(ground_colour(x, y, z)),
                );
            }
        }
        let wr = nx + 1;
        for j in 0..nz {
            for i in 0..nx {
                let (a, b) = (j * wr + i, (j + 1) * wr + i);
                g.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        g.compute_normals();
        let n = self.place(
            ctx,
            &g,
            self.mats.vcol,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
        );
        self.camp.push(n);
        // The lake's water: an ellipse a little larger than the shore.
        let mut lake = Mesh3::new();
        let (rings, segs) = (10u32, 48u32);
        for j in 0..=rings {
            let r = j as f32 / rings as f32 * 1.25;
            for i in 0..=segs {
                let a = i as f32 / segs as f32 * TAU;
                let x = LAKE.x + a.cos() * LAKE_R.x * r;
                let z = LAKE.z + a.sin() * LAKE_R.y * r;
                // Darker near the shore (the trees' reflections).
                let shore = smoothstep(0.7, 1.0, r);
                let c = mix(Color::WHITE, lin(0.35, 0.48, 0.3), shore * 0.7);
                lake.vertex(
                    Vec3::new(x, -0.02, z),
                    Vec3::Y,
                    Some(Vec2::new(x, z)),
                    Some(c.with_alpha(smoothstep(0.96, 1.02, r) * 0.6)),
                );
            }
        }
        let w2 = segs + 1;
        for j in 0..rings {
            for i in 0..segs {
                let (a, b) = (j * w2 + i, (j + 1) * w2 + i);
                lake.idx.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        self.lake = self.place(
            ctx,
            &lake,
            self.mats.water,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
        );
        self.camp.push(self.lake);
        // Far hills: a ring of soft ridges, hazed by the fog.
        let mut hills = Mesh3::new();
        let segs = 64u32;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * TAU;
            let r = 520.0;
            let top = 40.0 + 55.0 * vnoise(a * 3.0, 1.0) + 25.0 * vnoise(a * 9.0, 3.0);
            let c =
                Vec3::new(LAKE.x, 0.0, LAKE.z - 60.0) + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
            hills.vertex(
                c - Vec3::Y * 10.0,
                Vec3::new(-a.cos(), 0.3, -a.sin()),
                None,
                Some(lin(0.25, 0.36, 0.22)),
            );
            hills.vertex(
                c + Vec3::Y * top,
                Vec3::new(-a.cos(), 0.6, -a.sin()),
                None,
                Some(lin(0.42, 0.52, 0.42)),
            );
        }
        for i in 0..segs {
            let a = i * 2;
            hills.idx.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
        let n = self.place(
            ctx,
            &hills,
            self.mats.vcol,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
        );
        let _ = n;
        // The forest round the lake and the camp, grouped by sector.
        let spots = forest_spots();
        let near = art::pine(1.0, 3);
        let near2 = art::pine(1.0, 4);
        for sector in 0..12 {
            for (variant, mesh) in [(0u32, &near), (1, &near2)] {
                let items: Vec<Tf3> = spots
                    .iter()
                    .enumerate()
                    .filter(|(i, (p, _))| {
                        (*i as u32 % 2) == variant
                            && (((p.z - LAKE.z).atan2(p.x - LAKE.x) + PI) / TAU * 12.0) as usize
                                % 12
                                == sector
                    })
                    .map(|(_, (p, h))| Tf3 {
                        pos: *p,
                        rot: yaw(p.x * 1.7 + p.z),
                        scale: Vec3::splat(*h),
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }
                let m = ctx.mesh3d(mesh);
                let n = ctx.instances3d(m, self.mats.vcol, None, &items, op::NODEF_DEFAULT, 1);
                let share = hash(sector as u32 * 3 + variant);
                self.forest.push((n, share));
                self.camp.push(n);
            }
        }
    }

    fn build_camp(&mut self, ctx: &mut Ctx) {
        let vcol = self.mats.vcol;
        let fl = op::NODEF_DEFAULT;
        let mut m = Mesh3::new();
        // Tents.
        add(
            &mut m,
            &art::tent(lin(0.86, 0.78, 0.6), lin(0.85, 0.48, 0.18)),
            Tf3 {
                pos: Vec3::new(-6.5, CAMP_Y, -467.0),
                rot: yaw(0.35),
                scale: Vec3::ONE,
            },
        );
        add(
            &mut m,
            &art::tent(lin(0.86, 0.8, 0.62), lin(0.3, 0.48, 0.32)),
            Tf3 {
                pos: Vec3::new(6.0, CAMP_Y, -468.5),
                rot: yaw(-0.3),
                scale: Vec3::ONE,
            },
        );
        // The fire ring and its log seats (the one behind it faces the camera).
        add(&mut m, &art::fire_ring(), Tf3::at_v(FIRE));
        add(
            &mut m,
            &art::log(2.6, 0.2, 3),
            Tf3::at_v(FIRE + Vec3::new(0.0, -0.06, -1.75)),
        );
        add(
            &mut m,
            &art::log(2.0, 0.18, 4),
            Tf3 {
                pos: FIRE + Vec3::new(-2.0, -0.06, 0.4),
                rot: yaw(1.2),
                scale: Vec3::ONE,
            },
        );
        // The woodpile beside the chopping blocks.
        // (The woodpile is textured like the blocks: below.)
        // The dock, out into the lake.
        add(
            &mut m,
            &art::dock(10.0),
            Tf3 {
                pos: DOCK,
                rot: yaw(PI),
                scale: Vec3::ONE,
            },
        );
        // Two canoes pulled up on the shore by the landing, ready (one red,
        // one blue).
        let hull = crate::objs::load(crate::objs::CANOE_HULL, lin(0.62, 0.2, 0.14), false);
        let wood = crate::objs::load(crate::objs::CANOE_WOOD, lin(0.62, 0.45, 0.28), true);
        for (k, x) in [(0, -9.0f32), (1, -6.6)] {
            let t = Tf3 {
                pos: Vec3::new(x, terrain_h(x, -437.0) + 0.12, -437.5),
                rot: yaw(0.15 + k as f32 * 0.1),
                scale: Vec3::ONE,
            };
            let hc = if k == 0 {
                lin(0.62, 0.2, 0.14)
            } else {
                lin(0.18, 0.3, 0.58)
            };
            add(&mut m, &paint(hull.clone(), |_, _, _| hc), t);
            add(&mut m, &wood, t);
        }
        // The lookout flag on its hill, and a few rocks and reeds.
        let fy = terrain_h(LOOKOUT.x, LOOKOUT.z);
        add(
            &mut m,
            &art::flag(lin(0.95, 0.55, 0.15)),
            Tf3::at(LOOKOUT.x, fy, LOOKOUT.z),
        );
        for i in 0..14u32 {
            let a = hash(i * 5 + 1) * TAU;
            let r = 14.0 + hash(i * 3) * 10.0;
            let (x, z) = (CAMP.x + a.cos() * r, CAMP.z + a.sin() * r * 0.8 - 6.0);
            if z > -440.0 {
                continue;
            }
            add(
                &mut m,
                &art::boulder(0.3 + hash(i) * 0.6, i),
                Tf3::at(x, terrain_h(x, z), z),
            );
        }
        for i in 0..18u32 {
            let a = hash(i * 11 + 4) * TAU;
            let e = 1.0 + hash(i * 7) * 0.04;
            let (x, z) = (
                LAKE.x + a.cos() * LAKE_R.x * e,
                LAKE.z + a.sin() * LAKE_R.y * e,
            );
            if (x - DOCK.x).abs() < 3.0 && z < -430.0
                || (x - LANDING.x).abs() < 7.0 && z < -425.0
                || z > RIVER_MOUTH - 8.0 && (x - river_x(z)).abs() < 14.0
            {
                continue;
            }
            add(
                &mut m,
                &art::reeds(i),
                Tf3::at(x, terrain_h(x, z).max(-0.1), z),
            );
        }
        let n = self.place(ctx, &m, vcol, Tf3::IDENTITY, fl);
        self.camp.push(n);
        // The chopping blocks: bark round, end grain on top (textured).
        let (side, top) = art::round(0.32, 0.45);
        for x in [-1.1f32, 1.1] {
            let t = Tf3::at_v(CHOP + Vec3::new(x, 0.0, 0.0));
            let a = self.place(ctx, &side, self.mats.bark, t, fl);
            let b = self.place(ctx, &top, self.mats.endgrain, t, fl);
            self.camp.extend([a, b]);
        }
        // The woodpile: logs stacked four, three, two, with the same bark
        // and end-grain textures (each log a round on its side, both ends).
        let (lside, lend) = art::round(0.14, 1.1);
        let mut sides = Mesh3::new();
        let mut ends = Mesh3::new();
        let pile = Tf3 {
            pos: CHOP + Vec3::new(-3.3, 0.0, -1.2),
            rot: yaw(0.2),
            scale: Vec3::ONE,
        };
        let mut k = 0u32;
        for (row, n) in [(0u32, 4u32), (1, 3), (2, 2)] {
            for i in 0..n {
                k += 1;
                let z = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.29;
                let local = Tf3 {
                    pos: Vec3::new(-0.55 + hash(k) * 0.08, 0.14 + row as f32 * 0.245, z),
                    rot: Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)
                        * Quat::from_rotation_y(hash(k + 9) * TAU),
                    scale: Vec3::ONE,
                };
                let t = tf_from(pile.matrix() * local.matrix());
                add(&mut sides, &lside, t);
                add(&mut ends, &lend, t);
                // (The other end: the cap turned round.)
                let back = tf_from(
                    pile.matrix()
                        * local.matrix()
                        * Tf3 {
                            pos: Vec3::new(0.0, 0.55, 0.0),
                            rot: Quat::from_rotation_x(PI),
                            scale: Vec3::ONE,
                        }
                        .matrix()
                        * Tf3::at(0.0, -0.55, 0.0).matrix(),
                );
                add(&mut ends, &lend, back);
            }
        }
        let a = self.place(ctx, &sides, self.mats.bark, Tf3::IDENTITY, fl);
        let b = self.place(ctx, &ends, self.mats.endgrain, Tf3::IDENTITY, fl);
        self.camp.extend([a, b]);
    }

    fn build_fire(&mut self, ctx: &mut Ctx) {
        let lay = art::teepee(7, 1.0);
        let n = self.place(
            ctx,
            &lay,
            self.mats.vcol,
            Tf3::at_v(FIRE),
            op::NODEF_DEFAULT,
        );
        self.camp.push(n);
        self.fire.tinder_mat = ctx.material3d(&Pbr {
            base: Color::srgb(0.85, 0.72, 0.45),
            roughness: 0.9,
            ..Pbr::default()
        });
        let t = art::tinder();
        self.fire.tinder = self.place(
            ctx,
            &t,
            self.fire.tinder_mat,
            Tf3::at_v(FIRE + Vec3::Y * 0.05),
            op::NODEF_DEFAULT,
        );
        self.camp.push(self.fire.tinder);
        self.fire.flame_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            vertex: true,
            depth_write: false,
            double_sided: true,
            params: &[[1.0, 0.78, 0.4, 1.0], [1.0, 0.3, 0.05, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::FLAMES))
        });
        let card = ctx.mesh3d(&art::card());
        let items: Vec<Tf3> = (0..6)
            .map(|i| {
                let a = i as f32 * 2.3;
                let r = if i == 0 {
                    0.0
                } else {
                    0.12 + 0.05 * (i % 2) as f32
                };
                Tf3::at_v(FIRE + Vec3::new(a.cos() * r, 0.05, a.sin() * r))
            })
            .collect();
        self.fire.flames = ctx.instances3d(
            card,
            self.fire.flame_mat,
            None,
            &items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.fire.halo_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            vertex: true,
            depth_write: false,
            double_sided: true,
            params: &[[1.0, 0.55, 0.2, 0.0], [1.0, 0.18, 0.0, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::HALO))
        });
        self.fire.halo = ctx.instances3d(
            card,
            self.fire.halo_mat,
            None,
            &[Tf3 {
                pos: FIRE + Vec3::Y * 0.45,
                rot: Quat::IDENTITY,
                scale: Vec3::splat(0.8),
            }],
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
    }

    fn build_fx(&mut self, ctx: &mut Ctx) {
        let puff = ball(Vec3::ONE, 6, 4, Color::WHITE);
        let puff_mat = ctx.shader_material(&ShaderMat {
            params: &[[0.92, 0.95, 1.0, 0.25]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::PUFF))
        });
        let pm = ctx.mesh3d(&puff);
        self.puffs = Pool::spawn(ctx, pm, puff_mat, PUFFS, 4.0, 2.0);
        let spark = ball(Vec3::splat(0.5), 5, 3, Color::WHITE);
        let spark_mat = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.82, 0.42), 6.0));
        let sm = ctx.mesh3d(&spark);
        self.sparks = Pool::spawn(ctx, sm, spark_mat, SPARKS, 2.5, 1.0);
        let chip = cube(Vec3::new(0.05, 0.012, 0.03), lin(0.85, 0.7, 0.48));
        let chip_mat = ctx.material3d(&Pbr {
            roughness: 0.9,
            ..Pbr::default()
        });
        let cm = ctx.mesh3d(&chip);
        self.chips = Pool::spawn(ctx, cm, chip_mat, CHIPS, 9.0, 0.6);
        let ember_mat = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.55, 0.18), 7.0));
        self.embers = Pool::spawn(ctx, sm, ember_mat, 40, -0.6, 0.8);
    }

    /// The light, fog and grade (at start and when the tier changes).
    pub fn set_tier(&mut self, ctx: &mut Ctx, tier: Tier) {
        self.tier = tier;
        for (n, share) in &self.forest {
            ctx.set_visible(*n, *share < tier.forest + 0.05 && self.camp_on);
        }
        self.sent = None;
        if let Some(l) = self.fire.light.take() {
            ctx.despawn(l);
        }
        // (The fire's light is made again at its level, next frame.)
        self.fire.light_lvl = -1.0;
        self.fire.shown = -1.0;
    }

    /// Heads for this light over `secs` (0: at once).
    pub fn light_to(&mut self, tod: Tod, secs: f32) {
        if secs <= 0.0 {
            self.tod = tod;
            self.want = tod;
            self.blend = 1.0;
        } else {
            self.from = self.tod;
            self.want = tod;
            self.blend = 0.0;
            self.blend_secs = secs;
        }
    }

    /// Shows or hides the camp's own pieces (the river's far stretches).
    pub fn show_camp(&mut self, ctx: &mut Ctx, on: bool) {
        if on == self.camp_on {
            return;
        }
        self.camp_on = on;
        for n in &self.camp {
            ctx.set_visible(*n, on);
        }
        if on {
            for (n, share) in &self.forest {
                ctx.set_visible(*n, *share < self.tier.forest + 0.05);
            }
        }
        ctx.set_visible(self.fire.flames, on);
        ctx.set_visible(self.fire.halo, on);
    }

    fn send_light(&mut self, ctx: &mut Ctx) {
        let t = self.tod;
        if self.sent.as_ref() == Some(&t) {
            // (Only the binocular look changed: the grade alone.)
            if (self.look_vignette - self.sent_look).abs() >= 0.02 {
                self.sent_look = self.look_vignette;
                ctx.grade3d(&Grade {
                    contrast: 1.08,
                    saturation: 1.13,
                    vignette: (t.vignette + self.look_vignette).min(1.0),
                    vignette_softness: 0.55 - self.look_vignette * 0.3,
                    tint: t.tint,
                    ..Grade::default()
                });
            }
            return;
        }
        self.sent = Some(t);
        self.sent_look = self.look_vignette;
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let mut l = Light::sun(lin3(t.sun), t.lux, self.tier.shadows);
        l.shadow_distance = self.tier.shadow_distance;
        self.sun = Some(ctx.light3d(&l, None, Tf3::looking_dir(-t.to_sun())));
        ctx.ambient3d(lin3(t.ambient), t.ambient_lux);
        // (The reference's linear fog, 70 to 300 m, is about this light an
        // exponential one: the near scene clear, the far hills hazed.)
        ctx.fog3d(
            &Fog::Exp {
                color: lin3(t.fog),
                density: t.fog_density * 0.45,
            },
            Some((
                Color::linear_rgba(t.fog_sun.x, t.fog_sun.y, t.fog_sun.z, 0.12),
                10.0,
            )),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_AGX,
            exposure_ev: t.exposure,
            bloom: t.bloom.min(self.tier.bloom + 0.12),
            bloom_boost: 0.6,
            bloom_threshold: 0.0,
        });
        ctx.grade3d(&Grade {
            contrast: 1.08,
            saturation: 1.13,
            vignette: (t.vignette + self.look_vignette).min(1.0),
            vignette_softness: 0.55 - self.look_vignette * 0.3,
            tint: t.tint,
            ..Grade::default()
        });
        ctx.set_params(self.sky_mat, 0, &sky_params(&t));
        ctx.set_params(
            self.mats.water,
            0,
            &[
                [t.water.x, t.water.y, t.water.z, 0.6],
                [t.water_sky.x, t.water_sky.y, t.water_sky.z, 0.85],
            ],
        );
    }

    /// Every frame: the sky round the camera, the light easing, the fire,
    /// the particles.
    pub fn update(&mut self, ctx: &mut Ctx, cam: &Camera3, dt: f32) {
        ctx.set_transform3d(self.sky, Tf3::at_v(cam.pos));
        if self.blend < 1.0 {
            self.blend = (self.blend + dt / self.blend_secs.max(0.01)).min(1.0);
            self.tod = self.from.lerp(&self.want, smoothstep(0.0, 1.0, self.blend));
        }
        self.send_light(ctx);
        self.update_fire(ctx, dt);
        self.puffs.update(ctx, dt);
        self.sparks.update(ctx, dt);
        self.chips.update(ctx, dt);
        self.embers.update(ctx, dt);
    }

    fn update_fire(&mut self, ctx: &mut Ctx, dt: f32) {
        let f = &mut self.fire;
        let lvl = f.level.clamp(0.0, 1.2);
        let flick = 0.92 + 0.08 * (ctx.time() * 9.1).sin() * (ctx.time() * 3.7).sin();
        if (lvl - f.shown).abs() > 0.004 || lvl > 0.0 {
            f.shown = lvl;
            // (A campfire's flames: knee to waist high, never a bonfire.)
            let size = 0.16 + 0.36 * lvl;
            ctx.set_params(
                f.flame_mat,
                1,
                &[[1.0, 0.32, 0.06, if lvl > 0.01 { size } else { 0.0 }]],
            );
            ctx.set_params(
                f.halo_mat,
                0,
                &[
                    [1.0, 0.5, 0.18, (lvl * 0.28 + f.ember * 0.12) * flick],
                    [0.8 + lvl * 0.4, 0.15, 0.0, 0.0],
                ],
            );
        }
        // The fire's real light: sent again only when its strength has
        // changed enough to see (in steps; no per-frame flicker).
        let want = (lvl + f.ember * 0.06).clamp(0.0, 1.2);
        if self.tier.lamps > 0
            && ((want - f.light_lvl).abs() > 0.15 || (want <= 0.01) != (f.light_lvl <= 0.01))
        {
            f.light_lvl = want;
            if let Some(l) = f.light.take() {
                ctx.despawn(l);
            }
            if want > 0.01 {
                let mut li = Light::point(Color::srgb(1.0, 0.54, 0.22), want * 45_000.0, 10.0);
                // (No shadow from the fire: the sticks streaked the ground.)
                li.shadows = 0;
                li.radius = 0.3;
                f.light =
                    Some(ctx.light3d(&li, None, Tf3::at_v(FIRE + Vec3::Y * (0.5 + 0.25 * lvl))));
            }
        }
        if (f.ember - f.ember_shown).abs() > 0.01 {
            f.ember_shown = f.ember;
            let e = f.ember.clamp(0.0, 1.0);
            let c = mix(
                Color::srgb(0.85, 0.72, 0.45),
                Color::srgb(0.25, 0.12, 0.06),
                e * 0.6,
            );
            ctx.set_material3d(
                f.tinder_mat,
                &Pbr {
                    base: c,
                    emissive: Vec3::new(4.0, 1.2, 0.2) * e,
                    roughness: 0.9,
                    ..Pbr::default()
                },
            );
        }
        // Embers rising from a good fire.
        if lvl > 0.25 {
            f.ember_t -= dt * lvl * self.tier.flakes;
            if f.ember_t <= 0.0 {
                f.ember_t = 0.35;
                let s = (ctx.time() * 1000.0) as u32;
                self.embers.burst(
                    FIRE + Vec3::Y * 0.5,
                    1,
                    0.5,
                    0.025,
                    2.6,
                    s,
                    Vec3::new(0.0, 0.9, 0.0),
                );
            }
        }
    }
}

/// The ground's colour: grass with drier patches, earth in the camp,
/// sand and mud at the waterline, darker in the forest.
pub fn ground_colour(x: f32, y: f32, z: f32) -> Color {
    let n = vnoise(x * 0.08, z * 0.08);
    let n2 = vnoise(x * 0.5 + 3.0, z * 0.5);
    let mut c = mix(lin(0.27, 0.45, 0.19), lin(0.4, 0.5, 0.22), n * 0.8);
    c = dadtainment_sdk::shade(c, 0.9 + n2 * 0.2);
    // Trodden earth round the fire and the blocks.
    for (p, r) in [
        (FIRE, 3.2f32),
        (CHOP, 2.6),
        (CAMP + Vec3::new(0.0, 0.0, 4.0), 3.5),
    ] {
        let d = Vec2::new(x - p.x, z - p.z).length();
        c = mix(
            c,
            lin(0.48, 0.4, 0.28),
            (1.0 - smoothstep(r * 0.5, r, d)) * 0.7,
        );
    }
    // Sand and mud near the water.
    let wl = if z > FALLS_Z { UPPER_Y } else { 0.0 };
    let shore = 1.0 - smoothstep(wl + 0.05, wl + 0.6, y);
    c = mix(c, lin(0.6, 0.53, 0.38), shore * 0.85);
    let under = 1.0 - smoothstep(wl - 0.5, wl, y);
    mix(c, lin(0.3, 0.3, 0.22), under)
}

/// Pines round the lake and the camp: (position, height).
pub fn forest_spots() -> Vec<(Vec3, f32)> {
    let mut v = Vec::new();
    let mut k = 0u32;
    for ring in 0..5 {
        let n = 46 + ring * 10;
        for i in 0..n {
            k += 1;
            let a = i as f32 / n as f32 * TAU + hash(k) * 0.12;
            let e = 1.08 + ring as f32 * 0.16 + hash(k + 300) * 0.12;
            let x = LAKE.x + a.cos() * LAKE_R.x * e;
            let z = LAKE.z + a.sin() * LAKE_R.y * e;
            if !pine_ok(x, z) {
                continue;
            }
            v.push((
                Vec3::new(x, terrain_h(x, z) - 0.1, z),
                7.0 + hash(k + 900) * 6.0,
            ));
        }
    }
    // Behind the camp: a band of forest up the hill.
    for i in 0..90u32 {
        let x = -70.0 + hash(i * 3 + 7) * 140.0;
        let z = -480.0 - hash(i * 5 + 2) * 120.0;
        if pine_ok(x, z) {
            v.push((
                Vec3::new(x, terrain_h(x, z) - 0.1, z),
                8.0 + hash(i + 77) * 6.0,
            ));
        }
    }
    v
}

/// No pine in the camp's clearing, on the trail, by the landing or the
/// dock, or in the river.
pub fn pine_ok(x: f32, z: f32) -> bool {
    let dc = Vec2::new(x - CAMP.x, (z - CAMP.z) * 1.2).length();
    if dc < 24.0 {
        return false;
    }
    if z > RIVER_MOUTH - 30.0 && (x - river_x(z)).abs() < river_half(z) + 5.0 {
        return false;
    }
    // The trail from the camp to the lookout.
    let t = trail_dist(x, z);
    if t < 4.0 {
        return false;
    }
    let e = (((x - LAKE.x) / LAKE_R.x).powi(2) + ((z - LAKE.z) / LAKE_R.y).powi(2)).sqrt();
    e > 1.06
}

/// The trail from behind the camp up to the lookout (u 0..1): it winds up
/// the hill in wide switchbacks.
pub fn trail_point(u: f32) -> Vec2 {
    let a = Vec2::new(CAMP.x + 6.0, CAMP.z - 14.0);
    let b = Vec2::new(LOOKOUT.x, LOOKOUT.z + 3.0);
    let ab = b - a;
    let perp = Vec2::new(-ab.y, ab.x).normalize();
    a + ab * u + perp * (9.0 * (u * PI * 5.0).sin() * (1.0 - u * 0.35))
}

/// How far a point is from the trail.
pub fn trail_dist(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let mut best = f32::MAX;
    let mut prev = trail_point(0.0);
    for i in 1..=120 {
        let q = trail_point(i as f32 / 120.0);
        let ab = q - prev;
        let t = ((p - prev).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        best = best.min((prev + ab * t).distance(p));
        prev = q;
    }
    best
}

fn sky_params(t: &Tod) -> [[f32; 4]; 5] {
    let s = t.to_sun();
    [
        [t.zenith.x, t.zenith.y, t.zenith.z, t.stars],
        [t.horizon.x, t.horizon.y, t.horizon.z, 0.35],
        [t.sun.x, t.sun.y, t.sun.z, t.sun_disc * 6.0],
        [s.x, s.y, s.z, 0.7 + (1.0 - s.y) * 0.5],
        [t.below.x, t.below.y, t.below.z, 0.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_river_runs_into_the_lake_and_the_camp_is_dry() {
        // The water reaches the lake's shore at the river's mouth.
        let e = ((river_x(RIVER_MOUTH) - LAKE.x) / LAKE_R.x).powi(2)
            + ((RIVER_MOUTH - LAKE.z) / LAKE_R.y).powi(2);
        assert!(e.sqrt() < 1.05, "{}", e.sqrt());
        // The camp's ground is above the lake.
        assert!(terrain_h(FIRE.x, FIRE.z) > 0.2);
        assert!(terrain_h(CHOP.x, CHOP.z) > 0.2);
        // The river's bed is under its water.
        for z in [0.0, -100.0, -250.0, -320.0] {
            let x = river_x(z);
            assert!(terrain_h(x, z) < water_y(z) - 0.5, "{z}");
        }
    }

    #[test]
    fn the_light_eases_between_hours() {
        let a = Tod::morning();
        let b = Tod::night();
        let m = a.lerp(&b, 0.5);
        assert!(m.lux < a.lux && m.lux > b.lux);
        assert!(Tod::night().darkness() > 0.9 && Tod::morning().darkness() < 0.1);
        assert!(a.to_sun().y > 0.4);
    }
}

/// A transform from a matrix (scale, rotation, translation).
fn tf_from(m: dadtainment_sdk::scene3d::Mat4) -> Tf3 {
    let (scale, rot, pos) = m.to_scale_rotation_translation();
    Tf3 { pos, rot, scale }
}
