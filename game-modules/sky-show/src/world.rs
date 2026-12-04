//! The night on screen: the place's look, the scene's materials and nodes,
//! the fireworks' shells, and what changes each frame.
//!
//! - **The water** mirrors the sky, the far shore, the town and the
//!   fireworks through a mirror view (VIEW_MIRROR at y = 0, its own render
//!   layer), smeared into columns by the ripples, with every burst
//!   glittering on the ripples beneath it. At the lowest tier the mirror
//!   is off and the glitter stays.
//! - **The shells** are a pool of `POOL` nodes, one material each: a shell
//!   is drawn entirely by its vertex shader from params sent once at its
//!   launch (again only if it changes: an upgrade, a together). Idle ones
//!   are hidden.
//! - **The bursts' light:** the last four bursts light the clouds, the
//!   water, the shores, the trees and the town from their shaders, and the
//!   ambient light (so the players' avatars) takes a little of their
//!   colour as they fade.
//! - **The barges** float out on the water, one per player with a lamp in
//!   their colour; **the aim** is a soft ring in the sky where each
//!   player's next shell would burst.
//!
//! Everything is built on the title screen (or when the place changes);
//! play only moves, shows and hides things and sends shader params.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Fog, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d, ShaderMat, ShaderSrc, TexId,
    Tf3, Vec3, View,
};
use dadtainment_sdk::{Color, Ctx, MeshId, Node};

use crate::art;
use crate::place::{CAMERA, Look, Place};
use crate::quality::Tier;
use crate::shaders;
use crate::show::{Kind, POOL, SEATS, Shell, Show, player_colours};

/// Render layers: everything, and what the water mirrors.
pub const L_MAIN: u32 = 1;
pub const L_REFL: u32 = 2;
const BOTH: u32 = L_MAIN | L_REFL;
/// The breeze the smoke drifts on (m/s).
const WIND: Vec3 = Vec3::new(2.2, 0.0, -0.8);

fn p4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn hide() -> Tf3 {
    Tf3 {
        pos: Vec3::new(0.0, -80.0, 0.0),
        rot: Quat::IDENTITY,
        scale: Vec3::ZERO,
    }
}

fn shader(
    ctx: &mut Ctx,
    src: &'static str,
    params: &[[f32; 4]],
    m: ShaderMat<'static>,
) -> MaterialId {
    ctx.shader_material(&ShaderMat {
        source: ShaderSrc::Inline(src),
        params,
        ..m
    })
}

/// A burst's light (shaders.rs `flash_light`), and how long it shows on
/// the ambient light.
#[derive(Clone, Copy, Debug)]
struct Flash {
    pos: Vec3,
    at: f32,
    colour: Vec3,
    strength: f32,
}

impl Flash {
    fn off() -> Flash {
        Flash {
            pos: Vec3::new(0.0, -1000.0, 0.0),
            at: -100.0,
            colour: Vec3::ZERO,
            strength: 0.0,
        }
    }
    /// The shaders' curve (flash_k), with a 1.2 s afterglow.
    fn k(&self, now: f32) -> f32 {
        let a = now - self.at;
        if a < 0.0 {
            return 0.0;
        }
        let rise = (a / 0.06).min(1.0);
        rise * rise * (3.0 - 2.0 * rise) * ((-a / 0.4).exp() * 0.7 + (-a / 1.2).exp() * 0.3)
    }
}

pub struct World {
    pub place: Place,
    pub look: Look,
    tier: Tier,
    // Meshes.
    terrain_mesh: MeshId,
    trees_mesh: MeshId,
    town_mesh: MeshId,
    shell_mesh: MeshId,
    quad: MeshId,
    // Materials.
    sky_mat: MaterialId,
    water_mat: MaterialId,
    ground_mat: MaterialId,
    tree_mat: MaterialId,
    town_mat: MaterialId,
    lamp_mat: MaterialId,
    white_mat: MaterialId,
    red_mat: MaterialId,
    beacon_mat: MaterialId,
    lantern_mat: MaterialId,
    barge_lamp_mats: [MaterialId; SEATS],
    aim_mats: [MaterialId; SEATS],
    shell_mats: Vec<MaterialId>,
    // Nodes.
    moon: Option<Node>,
    mirror: Option<TexId>,
    scenery: Vec<Node>,
    shells: Vec<Node>,
    sent: Vec<u32>,
    shown: Vec<bool>,
    barges: [Node; SEATS],
    barge_at: [Option<Vec3>; SEATS],
    aims: [Node; SEATS],
    aim_at: [Vec3; SEATS],
    aim_glow: [f32; SEATS],
    // The bursts' lights.
    flashes: [Flash; 4],
    next_flash: usize,
    ambient_sent: [f32; 4],
}

impl World {
    pub fn new(ctx: &mut Ctx, tier: &Tier, place: Place) -> World {
        let look = Look::of(place);
        let terrain_mesh = ctx.mesh3d(&art::terrain(place));
        let trees_mesh = ctx.mesh3d(&art::trees(place, tier.trees));
        let town_mesh = ctx.mesh3d(&art::town(place).mesh);
        let shell_mesh = ctx.mesh3d(&art::shell(tier.stars, tier.smoke, 7));
        let quad = ctx.mesh3d(&Mesh3::quad(1.0, 1.0));

        let plain = ShaderMat::new(ShaderSrc::Inline(""));
        let lit = [[0.0f32; 4]; 16];
        let sky_mat = shader(
            ctx,
            shaders::SKY,
            &lit,
            ShaderMat {
                double_sided: true,
                fog: false,
                ..plain
            },
        );
        let water_mat = shader(ctx, shaders::WATER, &lit, plain);
        let ground_mat = shader(
            ctx,
            shaders::GROUND,
            &lit,
            ShaderMat {
                double_sided: true,
                ..plain
            },
        );
        let tree_mat = shader(
            ctx,
            shaders::TREE,
            &lit,
            ShaderMat {
                double_sided: true,
                ..plain
            },
        );
        let town_mat = shader(
            ctx,
            shaders::TOWN,
            &lit,
            ShaderMat {
                double_sided: true,
                ..plain
            },
        );
        for m in [sky_mat, ground_mat] {
            ctx.set_material_texture(m, 0, TexId::NOISE);
        }
        ctx.set_material_texture(water_mat, 1, TexId::NOISE);
        let glow = ShaderMat {
            vertex: true,
            alpha: Alpha::Add,
            depth_write: false,
            fog: false,
            ..plain
        };
        let lamp_mat = shader(ctx, shaders::LAMP, &[[1.0, 0.62, 0.3, 1.6], [0.0; 4]], glow);
        let white_mat = shader(
            ctx,
            shaders::LAMP,
            &[[0.9, 0.92, 1.0, 1.4], [1.0, 0.0, 0.0, 0.0]],
            glow,
        );
        let red_mat = shader(
            ctx,
            shaders::LAMP,
            &[[1.0, 0.1, 0.06, 2.0], [1.0, 0.0, 0.0, 0.0]],
            glow,
        );
        let beacon_mat = shader(
            ctx,
            shaders::LAMP,
            &[[1.0, 0.85, 0.6, 3.0], [1.0, 0.0, 0.0, 0.0]],
            glow,
        );
        let lantern_mat = shader(
            ctx,
            shaders::LAMP,
            &[[1.0, 0.6, 0.28, 3.0], [1.0, 0.0, 0.0, 0.0]],
            glow,
        );
        let barge_lamp_mats: [MaterialId; SEATS] = std::array::from_fn(|_| {
            shader(ctx, shaders::LAMP, &[[1.0; 4], [1.0, 0.0, 0.0, 0.0]], glow)
        });
        let aim_mats: [MaterialId; SEATS] = std::array::from_fn(|_| {
            shader(
                ctx,
                shaders::AIM,
                &[[1.0; 4]],
                ShaderMat {
                    alpha: Alpha::Add,
                    vertex: true,
                    depth_write: false,
                    fog: false,
                    ..plain
                },
            )
        });
        let shell_mats: Vec<MaterialId> = (0..POOL)
            .map(|_| {
                shader(
                    ctx,
                    shaders::SHELL,
                    &[
                        [-100.0, -99.0, 0.0, 1.0],
                        [0.0; 4],
                        [0.0, -500.0, 0.0, 1.0],
                        [0.0; 4],
                        [0.0; 4],
                        [0.0; 4],
                        [0.0; 4],
                        [0.0, 0.0, 1.0, 1.0],
                    ],
                    ShaderMat {
                        vertex: true,
                        alpha: Alpha::Add,
                        depth_write: false,
                        fog: false,
                        ..plain
                    },
                )
            })
            .collect();
        let wood_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: 0.85,
            reflectance: 0.3,
            ..Pbr::default()
        });
        let barge_mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: 0.7,
            ..Pbr::default()
        });

        // Nodes that last.
        let sky_mesh = ctx.mesh3d(&art::sky());
        ctx.spawn3d_with(
            Some(sky_mesh),
            Some(sky_mat),
            None,
            Tf3::at_v(CAMERA),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            BOTH,
        );
        let water_mesh = ctx.mesh3d(&Mesh3::plane(14000.0, 14000.0));
        ctx.spawn3d_with(
            Some(water_mesh),
            Some(water_mat),
            None,
            Tf3::at(0.0, 0.0, -6000.0),
            op::NODEF_VISIBLE,
            L_MAIN,
        );
        let (jetty_mesh, lanterns) = art::jetty();
        let jm = ctx.mesh3d(&jetty_mesh);
        ctx.spawn3d_with(
            Some(jm),
            Some(wood_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            BOTH,
        );
        let lantern_tfs: Vec<Tf3> = lanterns.iter().map(|&l| Tf3::at_v(l).scaled(1.3)).collect();
        ctx.instances3d(
            quad,
            lantern_mat,
            None,
            &lantern_tfs,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            BOTH,
        );
        for l in lanterns {
            let mut warm = Light::point(Color::srgb(1.0, 0.68, 0.38), 24_000.0, 16.0);
            warm.radius = 0.15;
            ctx.light3d(&warm, None, Tf3::at_v(l - Vec3::Y * 0.1));
        }
        let shells: Vec<Node> = shell_mats
            .iter()
            .map(|&m| {
                ctx.spawn3d_with(
                    Some(shell_mesh),
                    Some(m),
                    None,
                    Tf3::IDENTITY,
                    op::NODEF_NO_CULL,
                    BOTH,
                )
            })
            .collect();
        let barge_mesh = ctx.mesh3d(&art::barge());
        let barges: [Node; SEATS] = std::array::from_fn(|s| {
            let root = ctx.spawn3d_with(None, None, None, hide(), op::NODEF_VISIBLE, BOTH);
            ctx.spawn3d_with(
                Some(barge_mesh),
                Some(barge_mat),
                Some(root),
                Tf3::IDENTITY,
                op::NODEF_VISIBLE,
                BOTH,
            );
            ctx.instances3d(
                quad,
                barge_lamp_mats[s],
                Some(root),
                &[
                    Tf3::at(-4.0, 2.4, 1.0).scaled(4.0),
                    Tf3::at(4.0, 2.4, 1.0).scaled(4.0),
                ],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                BOTH,
            );
            root
        });
        let aims: [Node; SEATS] = std::array::from_fn(|s| {
            ctx.instances3d(
                quad,
                aim_mats[s],
                None,
                &[Tf3::IDENTITY.scaled(22.0)],
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            )
        });
        for s in 0..SEATS {
            ctx.set_visible(aims[s], false);
            ctx.set_visible(barges[s], false);
        }

        let mut w = World {
            place,
            look,
            tier: *tier,
            terrain_mesh,
            trees_mesh,
            town_mesh,
            shell_mesh,
            quad,
            sky_mat,
            water_mat,
            ground_mat,
            tree_mat,
            town_mat,
            lamp_mat,
            white_mat,
            red_mat,
            beacon_mat,
            lantern_mat,
            barge_lamp_mats,
            aim_mats,
            shell_mats,
            moon: None,
            mirror: None,
            scenery: Vec::new(),
            shells,
            sent: vec![0; POOL],
            shown: vec![false; POOL],
            barges,
            barge_at: [None; SEATS],
            aims,
            aim_at: [Vec3::ZERO; SEATS],
            aim_glow: [0.0; SEATS],
            flashes: [Flash::off(); 4],
            next_flash: 0,
            ambient_sent: [-1.0; 4],
        };
        w.apply_tier(ctx, tier);
        w.set_look(ctx);
        w.build_scenery(ctx);
        w
    }

    /// The place's sky, light, fog, water and colours.
    fn set_look(&mut self, ctx: &mut Ctx) {
        let l = self.look;
        self.ambient_sent = [-1.0; 4];
        ctx.fog3d(
            &Fog::Exp {
                color: Color::linear_rgba(l.fog.x, l.fog.y, l.fog.z, 1.0),
                density: l.fog_density,
            },
            Some((
                Color::linear_rgba(
                    l.moonlight.x * 0.08,
                    l.moonlight.y * 0.08,
                    l.moonlight.z * 0.08,
                    0.3,
                ),
                12.0,
            )),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: l.exposure,
            bloom: l.bloom,
            bloom_boost: 0.75,
            bloom_threshold: 0.0,
        });
        ctx.grade3d(&l.grade);
        ctx.set_params(
            self.sky_mat,
            0,
            &[
                p4(l.zenith, l.stars),
                p4(l.horizon, l.milky),
                p4(l.glow, l.glow_strength),
                p4(l.moon_dir, l.moon),
                [l.clouds, l.cloud_lit, 700.0, 0.0015],
                p4(l.moonlight, 0.0),
            ],
        );
        ctx.set_params(
            self.water_mat,
            0,
            &[
                p4(l.water_deep, 1.5),
                [
                    if self.mirror.is_some() { 1.0 } else { 0.0 },
                    0.4,
                    0.0035,
                    18.0,
                ],
                p4(l.horizon * 1.2, 0.0),
                p4(l.zenith, 0.0),
                p4(l.moon_dir, 0.0),
                p4(l.moonlight * l.moon, 0.0),
            ],
        );
        ctx.set_params(
            self.ground_mat,
            0,
            &[
                p4(l.forest, 0.0),
                p4(l.rock, 0.0),
                [l.snow_line, 0.0, 0.0, 0.0],
            ],
        );
        ctx.set_params(self.tree_mat, 0, &[p4(l.tree, 0.0)]);
        ctx.set_params(self.town_mat, 0, &[[l.windows, 3.2, 0.0, 0.0]]);
        self.set_moon(ctx);
    }

    fn set_moon(&mut self, ctx: &mut Ctx) {
        if let Some(m) = self.moon.take() {
            ctx.despawn(m);
        }
        let l = self.look;
        let moon = Light::sun(
            Color::linear_rgba(l.moonlight.x, l.moonlight.y, l.moonlight.z, 1.0),
            l.lux,
            0,
        );
        self.moon = Some(ctx.light3d(&moon, None, Tf3::looking_dir(-l.moon_dir)));
    }

    /// A quality tier: the render scale, the mirror, the stars and smoke
    /// per shell, the trees.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.35,
            clear: Color::srgb(0.01, 0.015, 0.03),
        });
        let view = View {
            mode: op::VIEW_MIRROR,
            plane_y: 0.0,
            scale: t.mirror,
            hdr: true,
            layers: L_REFL,
            clear: Color::srgb(0.01, 0.012, 0.02),
            ..View::default()
        };
        match (self.mirror, t.mirror > 0.0) {
            (None, true) => {
                let tex = ctx.view3d(&view);
                ctx.set_material_texture(self.water_mat, 0, tex);
                self.mirror = Some(tex);
            }
            (Some(tex), true) => ctx.set_view3d(tex, &view),
            (Some(tex), false) => {
                ctx.view3d_off(tex);
                ctx.set_material_texture(self.water_mat, 0, TexId::BLACK);
                self.mirror = None;
            }
            (None, false) => ctx.set_material_texture(self.water_mat, 0, TexId::BLACK),
        }
        ctx.set_params(
            self.water_mat,
            1,
            &[[
                if self.mirror.is_some() { 1.0 } else { 0.0 },
                0.4,
                0.0035,
                18.0,
            ]],
        );
        if t.stars != self.tier.stars || t.smoke != self.tier.smoke {
            ctx.replace_mesh3d(self.shell_mesh, &art::shell(t.stars, t.smoke, 7));
            for (k, &m) in self.shell_mats.iter().enumerate() {
                ctx.set_params(m, 7, &[[0.0, 0.0, 1.0, t.stars as f32]]);
                self.sent[k] = 0;
            }
        }
        if (t.trees - self.tier.trees).abs() > 0.01 {
            ctx.replace_mesh3d(self.trees_mesh, &art::trees(self.place, t.trees));
        }
        self.tier = *t;
    }

    /// Another place: its shores, trees, town and look.
    pub fn set_place(&mut self, ctx: &mut Ctx, place: Place) {
        if place == self.place {
            return;
        }
        self.place = place;
        self.look = Look::of(place);
        ctx.replace_mesh3d(self.terrain_mesh, &art::terrain(place));
        ctx.replace_mesh3d(self.trees_mesh, &art::trees(place, self.tier.trees));
        ctx.replace_mesh3d(self.town_mesh, &art::town(place).mesh);
        self.set_look(ctx);
        self.build_scenery(ctx);
    }

    /// The shores, the trees, the town and its lights.
    fn build_scenery(&mut self, ctx: &mut Ctx) {
        for n in self.scenery.drain(..) {
            ctx.despawn(n);
        }
        let flags = op::NODEF_VISIBLE;
        let t = ctx.spawn3d_with(
            Some(self.terrain_mesh),
            Some(self.ground_mat),
            None,
            Tf3::IDENTITY,
            flags,
            BOTH,
        );
        let trees = ctx.spawn3d_with(
            Some(self.trees_mesh),
            Some(self.tree_mat),
            None,
            Tf3::IDENTITY,
            flags,
            BOTH,
        );
        let town = ctx.spawn3d_with(
            Some(self.town_mesh),
            Some(self.town_mat),
            None,
            Tf3::IDENTITY,
            flags,
            BOTH,
        );
        self.scenery.extend([t, trees, town]);
        let lights = art::town(self.place);
        let glow = op::NODEF_VISIBLE | op::NODEF_NO_CULL;
        for (points, mat, size) in [
            (&lights.lamps, self.lamp_mat, 5.5),
            (&lights.whites, self.white_mat, 3.0),
            (&lights.reds, self.red_mat, 4.0),
        ] {
            if !points.is_empty() {
                let tfs: Vec<Tf3> = points.iter().map(|&p| Tf3::at_v(p).scaled(size)).collect();
                self.scenery
                    .push(ctx.instances3d(self.quad, mat, None, &tfs, glow, BOTH));
            }
        }
        if let Some(b) = lights.beacon {
            self.scenery.push(ctx.instances3d(
                self.quad,
                self.beacon_mat,
                None,
                &[Tf3::at_v(b).scaled(12.0)],
                glow,
                BOTH,
            ));
        }
    }

    /// A shell's params (shaders.rs `SHELL`).
    fn shell_params(s: &Shell, stars: u32) -> [[f32; 4]; 8] {
        let kind = s.kind.index() as f32;
        let inner = matches!(s.kind, Kind::Peony | Kind::Chrysanthemum | Kind::Ring);
        let bright = match s.kind {
            Kind::Willow => 5.5,
            Kind::Crackle => 6.0,
            Kind::Comet => 6.0,
            _ => 7.5,
        };
        let smoke = match s.kind {
            Kind::Willow => 1.4,
            Kind::Crackle => 1.2,
            _ => 1.0,
        };
        // Rings tip a little this way or that; hearts face the family.
        let to_cam = (CAMERA - s.to).normalize();
        let tilt = match s.kind {
            Kind::Ring => {
                Quat::from_rotation_x((s.seed - 0.5) * 1.2)
                    * Quat::from_rotation_y((s.seed * 7.3).fract() * 0.9 - 0.45)
            }
            Kind::Heart => Quat::from_rotation_x(-0.15),
            _ => Quat::IDENTITY,
        };
        let face = tilt * to_cam;
        [
            [s.launch, s.burst, kind, s.size],
            p4(s.from, s.seed),
            p4(s.to, s.kind.life()),
            p4(s.colours[0], bright),
            p4(s.colours[1], if inner { 1.0 } else { 0.0 }),
            p4(s.colours[2], 0.0),
            p4(WIND, smoke),
            p4(face, stars as f32),
        ]
    }

    /// A burst: its light on the scene (the oldest of four replaced).
    pub fn burst(&mut self, ctx: &mut Ctx, pos: Vec3, colour: Vec3, size: f32, at: f32) {
        let strength = 0.55 + 0.45 * size;
        self.flashes[self.next_flash] = Flash {
            pos,
            at,
            colour,
            strength,
        };
        self.next_flash = (self.next_flash + 1) % self.flashes.len();
        let mut params = [[0.0f32; 4]; 8];
        for (k, f) in self.flashes.iter().enumerate() {
            params[k * 2] = p4(f.pos, f.at);
            params[k * 2 + 1] = p4(f.colour, f.strength);
        }
        for m in [
            self.sky_mat,
            self.water_mat,
            self.ground_mat,
            self.tree_mat,
            self.town_mat,
        ] {
            ctx.set_params(m, 8, &params);
        }
    }

    /// Where each seated player's barge floats and where their aim is
    /// (`aims`: slot, aim point, how strongly to show it).
    pub fn update(&mut self, ctx: &mut Ctx, show: &Show, aims: &[(usize, Vec3, f32)]) {
        let now = ctx.time();
        let dt = ctx.dt();
        // The shells: params when they change, shown while active.
        for (i, s) in show.shells.iter().enumerate() {
            if s.active && self.sent[i] != s.version {
                self.sent[i] = s.version;
                ctx.set_params(
                    self.shell_mats[i],
                    0,
                    &Self::shell_params(s, self.tier.stars),
                );
            }
            if s.active != self.shown[i] {
                self.shown[i] = s.active;
                ctx.set_visible(self.shells[i], s.active);
            }
        }
        // The barges, with lamps in their players' colours.
        for k in 0..SEATS {
            let at = show.seats.contains(&k).then(|| show.barge(k));
            if at != self.barge_at[k] {
                match at {
                    Some(p) => {
                        ctx.set_transform3d(self.barges[k], Tf3::at_v(p));
                        ctx.set_visible(self.barges[k], true);
                        ctx.set_params(
                            self.barge_lamp_mats[k],
                            0,
                            &[p4(player_colours(k)[0], 2.4)],
                        );
                    }
                    None => ctx.set_visible(self.barges[k], false),
                }
                self.barge_at[k] = at;
            }
        }
        // The aims: a soft ring, following calmly.
        for k in 0..SEATS {
            let want = aims.iter().find(|a| a.0 == k);
            let target = want.map_or(0.0, |a| a.2);
            let before = self.aim_glow[k];
            self.aim_glow[k] += (target - self.aim_glow[k]) * (1.0 - (-dt / 0.3).exp());
            if let Some(&(_, p, _)) = want {
                if before < 0.01 {
                    self.aim_at[k] = p;
                }
                self.aim_at[k] = self.aim_at[k].lerp(p, 1.0 - (-dt / 0.25).exp());
                ctx.set_instances3d(self.aims[k], 0, &[Tf3::at_v(self.aim_at[k]).scaled(26.0)]);
            }
            let on = self.aim_glow[k] > 0.02;
            if on != (before > 0.02) || (on && (self.aim_glow[k] - before).abs() > 0.004) {
                ctx.set_visible(self.aims[k], on);
                ctx.set_params(
                    self.aim_mats[k],
                    0,
                    &[p4(
                        player_colours(k)[0].lerp(Vec3::ONE, 0.25),
                        0.9 * self.aim_glow[k],
                    )],
                );
            }
        }
        // The ambient light takes a little of the bursts' colour.
        let l = self.look;
        let mut amb = l.ambient * l.ambient_lux;
        for f in &self.flashes {
            amb += f.colour * f.strength * f.k(now) * 420.0;
        }
        let bright = amb.max_element().max(1.0);
        let c = amb / bright;
        let msg = [c.x, c.y, c.z, bright];
        if msg
            .iter()
            .zip(self.ambient_sent)
            .any(|(a, b)| (a - b).abs() > 0.01 * b.abs().max(1.0))
        {
            self.ambient_sent = msg;
            ctx.ambient3d(Color::linear_rgba(c.x, c.y, c.z, 1.0), bright);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flash_rises_quickly_and_fades() {
        let f = Flash {
            pos: Vec3::ZERO,
            at: 10.0,
            colour: Vec3::ONE,
            strength: 1.0,
        };
        assert_eq!(f.k(9.9), 0.0);
        assert!(f.k(10.1) > 0.7);
        assert!(f.k(11.0) < 0.3);
        assert!(f.k(16.0) < 0.01);
    }

    #[test]
    fn every_kind_sends_its_params() {
        for k in Kind::ALL {
            let s = Shell {
                kind: k,
                slot: Some(0),
                launch: 1.0,
                burst: 3.0,
                from: Vec3::new(0.0, 1.5, -300.0),
                to: Vec3::new(10.0, 100.0, -325.0),
                size: 1.0,
                colours: player_colours(0),
                seed: 0.4,
                active: true,
                burst_seen: false,
                version: 1,
                together: false,
            };
            let p = World::shell_params(&s, 150);
            assert_eq!(p[0][2] as usize, k.index());
            assert!(p[2][3] > 1.0, "a life");
            let face = Vec3::new(p[7][0], p[7][1], p[7][2]);
            assert!(
                (face.length() - 1.0).abs() < 1e-3 && face.z > 0.5,
                "{k:?} faces the family: {face}"
            );
        }
    }
}
