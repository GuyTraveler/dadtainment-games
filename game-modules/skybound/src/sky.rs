//! The night sky and the clouds (the shipped look: "Aurora Night").
//!
//! - **Sky:** a big sphere round the camera drawn by sky.wgsl: a moonlit
//!   gradient, the last glow of dusk, stars and the full moon.
//! - **Aurora:** three far curtains of light (aurora.wgsl, additive).
//! - **Clouds:** raymarched in three small views that follow the main
//!   camera, at the phone setting (0.375 of the 3D target: 480x270 on a
//!   1080p TV):
//!   1. the *occluder* view draws the islands' far meshes, writing how far
//!      each pixel is (depth.wgsl): where the clouds stop;
//!   2. the *cloud* view draws one camera-facing quad that raymarches the
//!      cloud sea (clouds.wgsl), blending in last frame's result;
//!   3. the *history* view copies the cloud view (cloud_copy.wgsl): next
//!      frame's "last frame".
//!
//! The main scene lays the cloud view over everything with one quad
//! (composite.wgsl) 40 m out, depth-tested: the islands further than that
//! sit in the clouds. The quad's node sorts far away (5 km), so every
//! transparent thing nearer than that draws after it, over the clouds:
//! the flyers, ribbons, wisps, rings and the guiding bird (those are all
//! transparent, even where they look solid). Clouds never hide what you
//! fly for; islands still can.

use dadtainment_sdk::Color;
use dadtainment_sdk::Ctx;
use dadtainment_sdk::Node;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Camera3, Mat4, MaterialId, Mesh3, Quat, ShaderMat, ShaderSrc, TexId, Tf3, Vec3, View,
};

use crate::course::{BANK, CLOUD_BASE, CLOUD_TOP_HI, CLOUD_TOP_LO};
use crate::quality::Tier;

/// Render layers: the main scene, and the cloud pass's three views.
pub const L_MAIN: u32 = 1;
pub const L_CLOUDS: u32 = 1 << 1;
pub const L_OCCLUDERS: u32 = 1 << 2;
pub const L_COPY: u32 = 1 << 3;
/// Split screen: the second camera's cloud pass (its cloud and copy
/// quads), and each camera's own clouds composite (camera 0 draws
/// L_COMP0, camera 1 L_COMP1).
pub const L_CLOUDS2: u32 = 1 << 4;
pub const L_COPY2: u32 = 1 << 5;
pub const L_COMP0: u32 = 1 << 6;
pub const L_COMP1: u32 = 1 << 7;
/// What main camera `k` draws.
pub fn camera_layers(k: usize) -> u32 {
    L_MAIN | if k == 0 { L_COMP0 } else { L_COMP1 }
}

/// Where the composite's node sorts (m ahead): transparent things nearer
/// than this draw over the clouds. (Its shader draws the quad 40 m out.)
const COMPOSITE_SORT: f32 = 5000.0;

/// The night's palette (linear).
pub mod night {
    use dadtainment_sdk::scene3d::Vec3;
    pub const ZENITH: Vec3 = Vec3::new(0.0015, 0.0024, 0.006);
    pub const HORIZON_MOON: Vec3 = Vec3::new(0.035, 0.05, 0.08);
    pub const HORIZON_AWAY: Vec3 = Vec3::new(0.012, 0.018, 0.035);
    pub const DUSK: Vec3 = Vec3::new(0.09, 0.03, 0.06);
    pub const DEEP: Vec3 = Vec3::new(0.004, 0.008, 0.02);
    pub const MOON_LIGHT: Vec3 = Vec3::new(0.45, 0.6, 0.9);
    pub const FOG: Vec3 = Vec3::new(0.02, 0.03, 0.05);
}

/// Towards the moon (in the route's frame: ahead and up, a little right).
pub fn moon_dir() -> Vec3 {
    Vec3::new(0.35, 0.36, -0.86).normalize()
}

pub struct Sky {
    dome: Node,
    clouds: Option<Clouds>,
    /// Split screen: the second camera's own cloud pass (made as the
    /// screen splits, gone as it merges: two passes only while split).
    clouds2: Option<Clouds>,
    cloudy: bool,
    tier: Tier,
    aurora: Vec<Node>,
    aurora_mat: Option<MaterialId>,
}

struct Clouds {
    /// Which main camera it follows (its views and its composite's layer).
    camera: u8,
    material: MaterialId,
    composite: Node,
    /// Its quads (to take down).
    nodes: Vec<Node>,
    /// The occluder, cloud and history views, and their layers.
    views: [(TexId, u32, Color); 3],
    prev_clip: Option<Mat4>,
    frame: u32,
}

/// One of the cloud pass's small views, following main camera `camera`.
fn small_view(scale: f32, layers: u32, clear: Color, camera: u8) -> View {
    View {
        mode: op::VIEW_FOLLOW,
        scale,
        hdr: true,
        depth: false,
        clear,
        layers,
        camera,
        ..View::default()
    }
}

/// The raymarch's cost switches for a tier (param 14).
fn switches(t: &Tier) -> [f32; 4] {
    [
        t.light_taps,
        t.occlusion as u8 as f32,
        t.detail as u8 as f32,
        t.march,
    ]
}

fn shader<'a>(path: &'a str, params: &'a [[f32; 4]], alpha: Alpha) -> ShaderMat<'a> {
    ShaderMat {
        alpha,
        fog: false,
        params,
        ..ShaderMat::new(ShaderSrc::Asset(path))
    }
}

fn v4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

impl Sky {
    pub fn spawn(ctx: &mut Ctx, route_fwd: Vec3, clouds: bool, tier: &Tier) -> Sky {
        let moon = moon_dir();
        let dusk = -route_fwd + Vec3::new(0.3, 0.0, 0.0);
        let sky = ctx.shader_material(&ShaderMat {
            double_sided: true,
            ..shader(
                "shaders/sky.wgsl",
                &[
                    v4(moon, 3.0),
                    v4(night::ZENITH, 0.0),
                    v4(night::HORIZON_MOON, 0.0),
                    v4(night::HORIZON_AWAY, 0.0),
                    v4(night::DUSK, 1.0),
                    v4(dusk, 0.0),
                    v4(night::DEEP, 0.0),
                ],
                Alpha::Opaque,
            )
        });
        let sphere = ctx.mesh3d(&Mesh3::sphere(1.0, 32, 16));
        let dome = ctx.spawn3d_with(
            Some(sphere),
            Some(sky),
            None,
            Tf3::IDENTITY.scaled(40_000.0),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            L_MAIN,
        );
        let cloudy = clouds;
        let clouds = clouds.then(|| Clouds::spawn(ctx, moon, tier, 0));
        Sky {
            dome,
            clouds,
            clouds2: None,
            cloudy,
            tier: *tier,
            aurora: Vec::new(),
            aurora_mat: None,
        }
    }

    /// Split screen on or off: the second camera's cloud pass is made or
    /// taken down (only two cloud passes while split).
    pub fn set_split(&mut self, ctx: &mut Ctx, on: bool) {
        if on && self.clouds2.is_none() && self.cloudy {
            self.clouds2 = Some(Clouds::spawn(ctx, moon_dir(), &self.tier, 1));
        } else if !on {
            if let Some(c) = self.clouds2.take() {
                c.despawn(ctx);
            }
        }
    }

    /// A quality tier (from the start, or the governor stepping down):
    /// the cloud views' sizes, the raymarch's cost, the aurora's curtains.
    /// A tier's settings. `sizes`: also the views' sizes (that reallocates
    /// their targets: never mid-flight, where it would hitch).
    pub fn set_quality(&mut self, ctx: &mut Ctx, t: &Tier, sizes: bool) {
        self.tier = *t;
        for c in self.clouds.iter().chain(self.clouds2.iter()) {
            if sizes {
                for (k, (tex, layers, clear)) in c.views.iter().enumerate() {
                    let scale = if k == 0 {
                        t.occluder_scale
                    } else {
                        t.cloud_scale
                    };
                    ctx.set_view3d(*tex, &small_view(scale, *layers, *clear, c.camera));
                }
            }
            let moon = moon_dir();
            ctx.set_params(c.material, 0, &[v4(moon, t.steps)]);
            ctx.set_params(
                c.material,
                6,
                &[v4(Vec3::new(0.0, 0.16, 0.2), t.history_blend)],
            );
            ctx.set_params(c.material, 14, &[switches(t)]);
        }
        for (k, &n) in self.aurora.iter().enumerate() {
            ctx.set_visible(n, k < t.aurora);
        }
        if let Some(m) = self.aurora_mat {
            ctx.set_params(m, 0, &[[0.12, 1.0, 0.5, t.aurora_strength]]);
        }
    }

    /// Every frame, after the camera moved (`aspect`: its picture's).
    pub fn update(&mut self, ctx: &mut Ctx, cam: &Camera3, aspect: f32) {
        ctx.set_transform3d(self.dome, Tf3::at_v(cam.pos).scaled(40_000.0));
        if let Some(c) = &mut self.clouds {
            c.update(ctx, cam, aspect);
        }
    }

    /// Split screen, every frame: the second camera's clouds.
    pub fn update2(&mut self, ctx: &mut Ctx, cam: &Camera3, aspect: f32) {
        if let Some(c) = &mut self.clouds2 {
            c.update(ctx, cam, aspect);
        }
    }

    /// Aurora curtains far ahead along the route (`at`: where the route
    /// heads, `fwd` its heading).
    pub fn aurora(&mut self, ctx: &mut Ctx, at: Vec3, fwd: Vec3) {
        let mat = ctx.shader_material(&ShaderMat {
            double_sided: true,
            depth_write: false,
            ..shader(
                "shaders/aurora.wgsl",
                &[[0.12, 1.0, 0.5, 0.55], [0.6, 0.2, 1.0, 1.0]],
                Alpha::Add,
            )
        });
        self.aurora_mat = Some(mat);
        let right = fwd.cross(Vec3::Y);
        // The main curtain first: the lower tiers keep the first one or two.
        for (j, (dist, off, alt, len)) in [
            (16000.0, -3000.0, 1800.0, 26000.0),
            (22000.0, 7000.0, 2600.0, 26000.0),
            (12000.0, 11000.0, 1400.0, 9000.0),
        ]
        .into_iter()
        .enumerate()
        {
            let mut m = Mesh3::new();
            let n = 96;
            let centre = at + fwd * dist + right * off;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                let wob = (u * 7.0 + j as f32).sin() * 1500.0 + (u * 17.0).sin() * 400.0;
                let p = at + fwd * (dist + wob) + right * ((u - 0.5) * len + off);
                let h = 5000.0 + (u * 5.0 + j as f32 * 2.0).sin() * 1400.0;
                for (k, y) in [(0.0, alt), (1.0, alt + h)] {
                    m.vertex(
                        Vec3::new(p.x, y, p.z) - centre,
                        -fwd,
                        Some(dadtainment_sdk::Vec2::new(u, k)),
                        None,
                    );
                }
                if i < n {
                    let b = (i * 2) as u32;
                    m.idx.extend([b, b + 2, b + 1, b + 1, b + 2, b + 3]);
                }
            }
            let mesh = ctx.mesh3d(&m);
            // Its node at the curtain's middle, so it sorts out there (behind
            // the clouds' composite).
            self.aurora.push(ctx.spawn3d_with(
                Some(mesh),
                Some(mat),
                None,
                Tf3::at_v(centre),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                L_MAIN,
            ));
        }
    }
}

impl Clouds {
    /// The cloud pass for main camera `camera` (0, or 1 while split): its
    /// three views follow that camera; its composite is on that camera's
    /// own layer.
    fn spawn(ctx: &mut Ctx, moon: Vec3, t: &Tier, camera: u8) -> Clouds {
        let (l_clouds, l_copy, l_comp) = if camera == 0 {
            (L_CLOUDS, L_COPY, L_COMP0)
        } else {
            (L_CLOUDS2, L_COPY2, L_COMP1)
        };
        // 1. Where the islands are (m), cleared to "nothing, far away".
        let far = Color([60_000.0, 0.0, 0.0, 1.0]);
        let occluder_view = ctx.view3d(&small_view(t.occluder_scale, L_OCCLUDERS, far, camera));
        // 2. and 3. The clouds, and their copy for next frame.
        let cloud_view = ctx.view3d(&small_view(t.cloud_scale, l_clouds, Color::NONE, camera));
        let history_view = ctx.view3d(&small_view(t.cloud_scale, l_copy, Color::NONE, camera));
        let params = [
            v4(moon, t.steps),
            v4(night::MOON_LIGHT * 0.45, 0.11),
            v4(Vec3::new(0.03, 0.09, 0.08), CLOUD_BASE),
            v4(
                Vec3::new(0.01, 0.015, 0.035),
                (CLOUD_TOP_HI + 60.0).max(BANK[3] + 20.0),
            ),
            BANK,
            [CLOUD_TOP_LO, CLOUD_TOP_HI, 1.1, 7000.0],
            v4(Vec3::new(0.0, 0.16, 0.2), t.history_blend),
            [0.0, 0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            v4(night::FOG * 1.6, 0.0),
            [3.0, 640.0, 150.0, 16_000.0],
            switches(t),
        ];
        let material = ctx.shader_material(&ShaderMat {
            double_sided: true,
            depth_write: false,
            depth_test: false,
            vertex: true,
            textures: [TexId::NOISE, history_view, occluder_view, TexId::NONE],
            ..shader("shaders/clouds.wgsl", &params, Alpha::Premultiplied)
        });
        let copy_mat = ctx.shader_material(&ShaderMat {
            double_sided: true,
            depth_write: false,
            depth_test: false,
            vertex: true,
            textures: [cloud_view, TexId::NONE, TexId::NONE, TexId::NONE],
            ..shader("shaders/cloud_copy.wgsl", &[], Alpha::Premultiplied)
        });
        let comp_mat = ctx.shader_material(&ShaderMat {
            double_sided: true,
            depth_write: false,
            vertex: true,
            textures: [cloud_view, TexId::NONE, TexId::NONE, TexId::NONE],
            ..shader("shaders/composite.wgsl", &[], Alpha::Premultiplied)
        });
        let q = ctx.mesh3d(&Mesh3::quad(1.0, 1.0));
        let flags = op::NODEF_VISIBLE | op::NODEF_NO_CULL;
        // (The pass quads place themselves in their shaders: fill_view.)
        let pass = ctx.spawn3d_with(
            Some(q),
            Some(material),
            None,
            Tf3::IDENTITY,
            flags,
            l_clouds,
        );
        let copy = ctx.spawn3d_with(Some(q), Some(copy_mat), None, Tf3::IDENTITY, flags, l_copy);
        let composite =
            ctx.spawn3d_with(Some(q), Some(comp_mat), None, Tf3::IDENTITY, flags, l_comp);
        let views = [
            (occluder_view, L_OCCLUDERS, far),
            (cloud_view, l_clouds, Color::NONE),
            (history_view, l_copy, Color::NONE),
        ];
        Clouds {
            camera,
            material,
            composite,
            nodes: vec![pass, copy, composite],
            views,
            prev_clip: None,
            frame: 0,
        }
    }

    fn despawn(self, ctx: &mut Ctx) {
        for (tex, ..) in self.views {
            ctx.view3d_off(tex);
        }
        for n in self.nodes {
            ctx.despawn(n);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, cam: &Camera3, aspect: f32) {
        // The composite's node sorts far out: everything transparent along
        // the route draws after it.
        let fwd = cam.rot * Vec3::NEG_Z;
        ctx.set_transform3d(self.composite, Tf3::at_v(cam.pos + fwd * COMPOSITE_SORT));
        // Last frame's camera, for the reprojection; this frame's, kept.
        let clip = clip_from_world(cam, aspect);
        let prev = self.prev_clip.unwrap_or(clip);
        let valid = if self.prev_clip.is_some() { 1.0 } else { 0.0 };
        let c = |i: usize| prev.col(i).to_array();
        ctx.set_params(
            self.material,
            7,
            &[
                v4(fwd, (self.frame % 64) as f32),
                c(0),
                c(1),
                c(2),
                c(3),
                v4(night::FOG * 1.6, valid),
            ],
        );
        self.prev_clip = Some(clip);
        self.frame += 1;
    }
}

/// The engine's main camera projection (Bevy's infinite reverse-Z
/// perspective) times the view.
pub fn clip_from_world(cam: &Camera3, aspect: f32) -> Mat4 {
    let proj = Mat4::perspective_infinite_reverse_rh(cam.fov_y_deg.to_radians(), aspect, cam.near);
    let view = Mat4::from_rotation_translation(cam.rot, cam.pos).inverse();
    proj * view
}

/// A camera at `pos` looking along `fwd`, rolled by `roll` (rad).
pub fn camera(pos: Vec3, fwd: Vec3, roll: f32, fov_y_deg: f32) -> Camera3 {
    let rot = dadtainment_sdk::scene3d::look_rotation(fwd, Vec3::Y) * Quat::from_rotation_z(roll);
    Camera3 {
        pos,
        rot,
        fov_y_deg,
        near: 0.3,
        far: 60_000.0,
        layers: camera_layers(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_ahead_reprojects_to_the_middle() {
        let cam = camera(Vec3::new(10.0, 50.0, 0.0), Vec3::NEG_Z, 0.0, 56.0);
        let c = clip_from_world(&cam, 16.0 / 9.0) * Vec3::new(10.0, 50.0, -100.0).extend(1.0);
        assert!(c.w > 0.0);
        assert!((c.x / c.w).abs() < 1e-4 && (c.y / c.w).abs() < 1e-4);
        // Up in the world is up on screen.
        let up = clip_from_world(&cam, 16.0 / 9.0) * Vec3::new(10.0, 60.0, -100.0).extend(1.0);
        assert!(up.y / up.w > 0.05);
    }
}
