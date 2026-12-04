//! The two stages (venues): Prism Hall and Synthwave Drive, the two
//! styles chosen for the game. Each is built
//! once, under its own root node, the first time it is needed; switching
//! hides one root and shows the other and re-sends the scene's globals.
//!
//! Both answer the music the same way (`React`): materials that pulse on
//! the beat (verse and chorus levels), nodes shown from the chorus,
//! spectrum bars, arches lit in a chase, a floor ripple on every met move.
//!
//! Prism Hall stays white and spectral (no neon tubes), so it is apart
//! from Beat Dojo; Synthwave Drive has a black glass grid floor that
//! mirrors the sun and the dancers.

use crate::kit::*;
use crate::shaders;
use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2, mix};
use std::f32::consts::{PI, TAU};

/// The scene's settings a stage sets (re-sent when it is shown).
#[derive(Clone, Copy)]
pub struct Globals {
    pub clear: Color,
    pub tonemap: u8,
    pub ev: f32,
    pub ambient: (Color, f32),
    pub grade: Grade,
    pub fog: Option<(Fog, Option<(Color, f32)>)>,
}

impl Default for Globals {
    fn default() -> Self {
        Globals {
            clear: Color::BLACK,
            tonemap: op::TONEMAP_AGX,
            ev: 0.0,
            ambient: (Color::WHITE, 200.0),
            grade: Grade::default(),
            fog: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoteStyle {
    /// A faceted glass shard pointing the way, in a hexagon.
    Shard,
    /// A neon arrow in a diamond tile.
    Tile,
}

pub struct Notes {
    /// The direction symbol (points +Y) and its material per direction
    /// family (up, down, sideways, diagonal).
    pub glyph: MeshId,
    pub glyph_mats: [MaterialId; 4],
    /// Prism Hall: a spectral streak behind the symbol (with tail_mats).
    pub streak: Option<MeshId>,
    /// The frame round it, in the player's colour (whose note it is).
    pub frame: MeshId,
    pub frame_mats: [MaterialId; 2],
    /// The faint frame waiting at the landing spot from launch.
    pub ghost_mats: [MaterialId; 2],
    /// The comet tail behind a note in flight, per direction family.
    pub tail_mats: [MaterialId; 4],
    pub ring_mesh: MeshId,
    pub ring: [MaterialId; 2],
    pub timing: Option<MaterialId>,
    pub size: f32,
}

#[derive(Clone, Copy)]
pub enum Trail {
    /// Additive light, strength.
    Glow(f32),
}

pub struct Burst {
    pub mesh: MeshId,
    pub mats: [MaterialId; 2],
    pub flash: Option<[MaterialId; 2]>,
    pub count: usize,
    pub radius: f32,
    pub size: f32,
}

/// How the world answers the music.
pub struct React {
    /// (material, param index, base value, verse gain, chorus gain)
    pub beat: Vec<(MaterialId, usize, [f32; 4], f32, f32)>,
    pub chorus_on: Vec<Node>,
    /// (node, base transform, height)
    pub bars: Vec<(Node, Tf3, f32)>,
    pub chase: Vec<(MaterialId, usize, [f32; 4])>,
    /// (mesh, material, base colour)
    pub ripple: Option<(MeshId, MaterialId, [f32; 4])>,
    pub bloom: (f32, f32),
}

impl Default for React {
    fn default() -> Self {
        React {
            beat: Vec::new(),
            chorus_on: Vec::new(),
            bars: Vec::new(),
            chase: Vec::new(),
            ripple: None,
            bloom: (0.2, 0.25),
        }
    }
}

pub struct Look {
    pub finish: u8,
    pub rim: f32,
    pub outline: f32,
    pub notes: Notes,
    pub trail: Trail,
    pub trail_w: f32,
    pub burst: Burst,
    /// Where notes come from (relative to a dancer at x = 0).
    pub source: Vec3,
    pub cam_dy: f32,
    pub cam_dz: f32,
    pub fov: f32,
    pub halo_y: f32,
    pub react: React,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Prism,
    Synthwave,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Prism, Kind::Synthwave];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Prism => "PRISM HALL",
            Kind::Synthwave => "SYNTHWAVE DRIVE",
        }
    }
    // (The stage isn't chosen on the card any more: it follows the
    // song. Kept for a stage's own card, should one return.)
    #[allow(dead_code)]
    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Prism => "Glass, mirror and rainbow light",
            Kind::Synthwave => "Neon grid at sunset",
        }
    }
}

/// The four direction families (each with its chosen colour): up, down,
/// sideways, diagonal; `angle_deg` is the arrow's angle (0 right, 90 up).
pub fn family_of(angle_deg: f32) -> usize {
    match angle_deg.rem_euclid(360.0).round() as i32 {
        90 => 0,
        270 => 1,
        0 | 180 | 360 => 2,
        _ => 3,
    }
}

/// A built stage.
pub struct Stage {
    pub kind: Kind,
    root: Node,
    g: Globals,
    mirrors: Vec<(TexId, View, MaterialId, [f32; 4], f32)>,
    motes: Vec<Node>,
    pub look: Look,
    /// Shown at the Low tier (the phones): fewer chorus shafts.
    pub low: bool,
    /// The trail materials, per player colour.
    pub trail_mats: [MaterialId; 2],
}

impl Stage {
    pub fn build(ctx: &mut Ctx, kind: Kind) -> Stage {
        let root = ctx.spawn3d(None, None, None, Tf3::IDENTITY);
        let mut b = B {
            ctx,
            rng: Rng(1234 + kind as u32 * 77),
            skip: String::new(),
            root,
            g: Globals::default(),
            mirrors: Vec::new(),
            motes: Vec::new(),
            fake_mode: 0.0,
        };
        let look = match kind {
            Kind::Prism => prism_hall(&mut b),
            Kind::Synthwave => synthwave(&mut b),
        };
        let (g, mirrors, motes) = (b.g, b.mirrors, b.motes);
        let trail_mats = [0, 1].map(|s| {
            let pc = crate::player_color(s);
            let Trail::Glow(k) = look.trail;
            ctx.shader_material(&ShaderMat {
                alpha: Alpha::Add,
                depth_write: false,
                double_sided: true,
                fog: false,
                params: &[p4(pc, k)],
                ..ShaderMat::new(ShaderSrc::Inline(shaders::TRAIL))
            })
        });
        Stage {
            kind,
            root,
            g,
            mirrors,
            motes,
            look,
            low: false,
            trail_mats,
        }
    }

    /// Shows or hides the stage; shown, it re-sends the scene's globals for
    /// the quality tier (render scale, MSAA, the mirror, the motes).
    pub fn show(&mut self, ctx: &mut Ctx, on: bool, tier: &crate::quality::Tier) {
        self.low = tier.mirror == 0.0;
        ctx.set_visible(self.root, on);
        for (tex, v, mat, base, mode) in &self.mirrors {
            if on && tier.mirror > 0.0 {
                ctx.set_view3d(
                    *tex,
                    &View {
                        scale: tier.mirror,
                        ..*v
                    },
                );
                ctx.set_material_texture(*mat, 0, *tex);
                ctx.set_params(*mat, 0, &[*base]);
                ctx.set_params(*mat, 4, &[[0.0, *mode, 0.0, 0.0]]);
            } else {
                // No mirror pass: the floor draws its own cheap reflection.
                // (Bound to a plain texture first: a removed view's texture
                // would leave the floor unable to draw.)
                ctx.set_material_texture(*mat, 0, TexId::BLACK);
                ctx.set_view3d(
                    *tex,
                    &View {
                        mode: op::VIEW_OFF,
                        ..*v
                    },
                );
                ctx.set_params(*mat, 0, &[[base[0], base[1], base[2], 0.0]]);
                ctx.set_params(*mat, 4, &[[1.0, *mode, 0.0, 0.0]]);
            }
        }
        for m in &self.motes {
            ctx.set_visible(*m, on && tier.motes);
        }
        if !on {
            return;
        }
        let g = self.g;
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.3,
            clear: g.clear,
        });
        ctx.ambient3d(g.ambient.0, g.ambient.1);
        ctx.grade3d(&g.grade);
        match g.fog {
            Some((f, sun)) => ctx.fog3d(&f, sun),
            None => ctx.fog3d(&Fog::Off, None),
        }
        ctx.post3d(&Post {
            tonemap: g.tonemap,
            exposure_ev: g.ev,
            bloom: self.look.react.bloom.0 * tier.bloom,
            bloom_boost: 0.7,
            bloom_threshold: 0.0,
        });
    }

    pub fn tonemap(&self) -> u8 {
        self.g.tonemap
    }
}

pub const FLOOR_LAYER: u32 = 1 << 3;

fn c(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}
fn hex(h: u32) -> Color {
    c(
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
    )
}

/// The direction families' colours: up, down, sideways, diagonal.
const FAM: [u32; 4] = [0x36d6ff, 0xff5aa8, 0xffd23a, 0x5cf07a];
fn fam() -> [Color; 4] {
    FAM.map(hex)
}

pub struct B<'a> {
    pub ctx: &'a mut Ctx,
    pub rng: Rng,
    pub skip: String,
    pub root: Node,
    pub g: Globals,
    pub mirrors: Vec<(TexId, View, MaterialId, [f32; 4], f32)>,
    pub motes: Vec<Node>,
    /// The Low tier's cheap reflection drawn into the floor: 1 spectral
    /// streaks (Prism Hall), 2 the sun's streak (Synthwave Drive).
    pub fake_mode: f32,
}

#[allow(dead_code)]
pub enum NK {
    Glow(f32),
    Plastic,
    Glass,
    Paper,
    Ink,
    Ice,
    Clay,
    Metal,
}

impl<'a> B<'a> {
    fn scene(&mut self, clear: Color, bloom: f32, tonemap: u8, ev: f32) {
        self.g.clear = clear;
        self.g.tonemap = tonemap;
        self.g.ev = ev;
        let _ = bloom;
    }
    fn ambient(&mut self, c: Color, k: f32) {
        self.g.ambient = (c, k);
    }
    fn grade(&mut self, g: Grade) {
        self.g.grade = g;
    }
    fn fog(&mut self, f: Fog, sun: Option<(Color, f32)>) {
        self.g.fog = Some((f, sun));
    }
    fn mesh(&mut self, m: &Mesh3) -> MeshId {
        self.ctx.mesh3d(m)
    }
    fn pbr(&mut self, base: Color, rough: f32, metal: f32) -> MaterialId {
        self.ctx.material3d(&Pbr {
            base,
            roughness: rough,
            metallic: metal,
            ..Pbr::default()
        })
    }
    fn pbr_e(&mut self, base: Color, rough: f32, metal: f32, emit: Vec3) -> MaterialId {
        self.ctx.material3d(&Pbr {
            base,
            roughness: rough,
            metallic: metal,
            emissive: emit,
            ..Pbr::default()
        })
    }
    fn glow(&mut self, col: Color, k: f32) -> MaterialId {
        self.ctx.material3d(&Pbr {
            fog: false,
            ..Pbr::glow(col, k)
        })
    }
    fn glow_fog(&mut self, col: Color, k: f32) -> MaterialId {
        self.ctx.material3d(&Pbr::glow(col, k))
    }
    fn unlit(&mut self, col: Color) -> MaterialId {
        self.ctx.material3d(&Pbr {
            base: col,
            unlit: true,
            ..Pbr::default()
        })
    }
    fn shader(&mut self, src: &str, params: &[[f32; 4]]) -> MaterialId {
        self.ctx.shader_material(&ShaderMat {
            params,
            ..ShaderMat::new(ShaderSrc::Inline(src))
        })
    }
    fn additive(&mut self, src: &str, params: &[[f32; 4]], fog: bool) -> MaterialId {
        self.ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            depth_write: false,
            double_sided: true,
            fog,
            params,
            ..ShaderMat::new(ShaderSrc::Inline(src))
        })
    }
    fn put(&mut self, m: MeshId, mat: MaterialId, t: Tf3) -> Node {
        self.ctx
            .spawn3d_with(Some(m), Some(mat), Some(self.root), t, op::NODEF_DEFAULT, 1)
    }
    fn put_flat(&mut self, m: MeshId, mat: MaterialId, t: Tf3) -> Node {
        self.ctx.spawn3d_with(
            Some(m),
            Some(mat),
            Some(self.root),
            t,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        )
    }
    fn put_fx(&mut self, m: MeshId, mat: MaterialId, t: Tf3) -> Node {
        self.ctx.spawn3d_with(
            Some(m),
            Some(mat),
            Some(self.root),
            t,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        )
    }
    fn floor_node(&mut self, m: MeshId, mat: MaterialId, t: Tf3) -> Node {
        self.ctx.spawn3d_with(
            Some(m),
            Some(mat),
            Some(self.root),
            t,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            FLOOR_LAYER,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn sky(
        &mut self,
        top: Color,
        hor: Color,
        bot: Color,
        sun_dir: Vec3,
        sun_size: f32,
        sun: Color,
        sun_k: f32,
        stars: f32,
        nebula: f32,
        band: f32,
        neb: [Color; 2],
    ) {
        self.sky_m(
            top, hor, bot, sun_dir, sun_size, sun, sun_k, stars, nebula, band, neb,
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn sky_m(
        &mut self,
        top: Color,
        hor: Color,
        bot: Color,
        sun_dir: Vec3,
        sun_size: f32,
        sun: Color,
        sun_k: f32,
        stars: f32,
        nebula: f32,
        band: f32,
        neb: [Color; 2],
    ) -> MaterialId {
        let d = sun_dir.normalize();
        let params = [
            lin(top),
            lin(hor),
            lin(bot),
            [d.x, d.y, d.z, sun_size],
            rgbk(sun, sun_k),
            [stars, nebula, band, 3.7],
            lin(neb[0]),
            lin(neb[1]),
        ];
        let mat = self.ctx.shader_material(&ShaderMat {
            double_sided: true,
            fog: false,
            params: &params,
            ..ShaderMat::new(ShaderSrc::Inline(shaders::SKY))
        });
        let m = self.mesh(&Mesh3::sphere(450.0, 48, 24));
        self.ctx.spawn3d_with(
            Some(m),
            Some(mat),
            Some(self.root),
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1 | FLOOR_LAYER,
        );
        mat
    }
    /// A light shaft: a frustum from `from` along `dir`.
    fn beam(
        &mut self,
        col: Color,
        k: f32,
        from: Vec3,
        dir: Vec3,
        r0: f32,
        r1: f32,
        len: f32,
        fade: f32,
    ) {
        if self.skip.contains("beam") {
            return;
        }
        let m = self.mesh(&frustum(r0, r1, len, 24));
        let mat = self.additive(shaders::BEAM, &[p4(col, k), [fade, 1.5, 0.0, 0.0]], false);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir.normalize());
        self.put_fx(
            m,
            mat,
            Tf3 {
                pos: from,
                rot,
                scale: Vec3::ONE,
            },
        );
    }
    /// A light shaft that the music can drive: (node, material, its param 0).
    #[allow(clippy::too_many_arguments)]
    fn beam_m(
        &mut self,
        col: Color,
        k: f32,
        from: Vec3,
        dir: Vec3,
        r0: f32,
        r1: f32,
        len: f32,
        fade: f32,
    ) -> (Node, MaterialId, [f32; 4]) {
        let m = self.mesh(&frustum(r0, r1, len, 24));
        let p = p4(col, k);
        let mat = self.additive(shaders::BEAM, &[p, [fade, 1.5, 0.0, 0.0]], false);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir.normalize());
        (
            self.put_fx(
                m,
                mat,
                Tf3 {
                    pos: from,
                    rot,
                    scale: Vec3::ONE,
                },
            ),
            mat,
            p,
        )
    }
    /// A soft camera-facing glow disc.
    fn halo(&mut self, col: Color, k: f32, pos: Vec3, size: f32, cam: Vec3) -> Node {
        let m = self.mesh(&disc(0.5, 32));
        let mat = self.additive(shaders::GLOW, &[p4(col, k)], false);
        self.put_fx(
            m,
            mat,
            Tf3 {
                pos,
                rot: face_to(pos, cam),
                scale: Vec3::splat(size),
            },
        )
    }
    /// Instanced glowing motes (dust, fireflies, bubbles, snow).
    #[allow(clippy::too_many_arguments)]
    fn motes(
        &mut self,
        n: usize,
        lo: Vec3,
        hi: Vec3,
        a: Color,
        b: Color,
        k: f32,
        size: f32,
        twinkle: f32,
        rise: f32,
        height: f32,
    ) {
        if self.skip.contains("motes") {
            return;
        }
        let q = self.mesh(&Mesh3::quad(1.0, 1.0));
        let mat = self.ctx.shader_material(&ShaderMat {
            vertex: true,
            alpha: Alpha::Add,
            depth_write: false,
            double_sided: true,
            fog: false,
            params: &[p4(a, k), lin(b), [size, twinkle, rise, height]],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::MOTES))
        });
        let items: Vec<Tf3> = (0..n)
            .map(|_| {
                Tf3::at(
                    self.rng.r(lo.x, hi.x),
                    self.rng.r(lo.y, hi.y),
                    self.rng.r(lo.z, hi.z),
                )
            })
            .collect();
        let n = self.ctx.instances3d(
            q,
            mat,
            Some(self.root),
            &items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.motes.push(n);
    }
    fn sun(&mut self, col: Color, lux: f32, dir: Vec3, cascades: u8) -> Node {
        let mut l = Light::sun(col, lux, cascades);
        l.shadow_distance = 25.0;
        self.ctx.light3d(&l, Some(self.root), Tf3::looking_dir(dir))
    }
    fn spot(
        &mut self,
        col: Color,
        lm: f32,
        range: f32,
        inner: f32,
        outer: f32,
        from: Vec3,
        to: Vec3,
        shadows: bool,
    ) -> Node {
        let mut l = Light::spot(col, lm, range, inner, outer);
        l.shadows = shadows as u8;
        self.ctx
            .light3d(&l, Some(self.root), Tf3::at_v(from).looking_at(to))
    }
    fn point(&mut self, col: Color, lm: f32, range: f32, at: Vec3) -> Node {
        self.ctx.light3d(
            &Light::point(col, lm, range),
            Some(self.root),
            Tf3::at_v(at),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn mirror_floor(
        &mut self,
        size: f32,
        base: Color,
        refl: f32,
        grid: Color,
        grid_k: f32,
        spacing: f32,
        ripple: f32,
        tint: Color,
        blur: f32,
        clear: Color,
    ) {
        self.mirror_floor_m(
            size, base, refl, grid, grid_k, spacing, ripple, tint, blur, clear,
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn mirror_floor_m(
        &mut self,
        size: f32,
        base: Color,
        refl: f32,
        grid: Color,
        grid_k: f32,
        spacing: f32,
        ripple: f32,
        tint: Color,
        blur: f32,
        clear: Color,
    ) -> MaterialId {
        let v = View {
            mode: op::VIEW_MIRROR,
            plane_y: 0.0,
            scale: 0.5,
            layers: 1,
            hdr: true,
            clear,
            ..View::default()
        };
        let view = self.ctx.view3d(&v);
        let mat = self.ctx.shader_material(&ShaderMat {
            params: &[
                rgbk(base, refl),
                rgbk(grid, grid_k),
                [spacing, 0.02, ripple, 0.0],
                rgbk(tint, blur),
                [0.0, 0.0, 0.0, 0.0],
            ],
            textures: [view, TexId::NONE, TexId::NONE, TexId::NONE],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::MIRROR))
        });
        let m = self.mesh(&Mesh3::plane(size, size));
        self.floor_node(m, mat, Tf3::IDENTITY);
        self.mirrors
            .push((view, v, mat, rgbk(base, refl), self.fake_mode));
        self.ctx
            .set_params(mat, 4, &[[0.0, self.fake_mode, 0.0, 0.0]]);
        mat
    }

    /// The note kit for a material kind.
    /// The note kit: an original symbol per stage (not a chevron badge):
    /// Prism Hall's faceted glass shard in a hexagon, Synthwave Drive's
    /// neon arrow in a diamond tile. The symbol is coloured by direction
    /// family; the frame round it is the player's colour.
    fn notes(
        &mut self,
        style: NoteStyle,
        pal: [Color; 4],
        timing: Color,
        timing_k: f32,
        size: f32,
    ) -> Notes {
        let (glyph, frame) = match style {
            NoteStyle::Shard => (self.mesh(&shard()), self.mesh(&outline(6, 0.3, 0.022, 0.0))),
            NoteStyle::Tile => (
                self.mesh(&arrow_glyph()),
                self.mesh(&outline(4, 0.31, 0.024, std::f32::consts::FRAC_PI_4)),
            ),
        };
        let glyph_mats = pal.map(|col| match style {
            NoteStyle::Shard => self.ctx.shader_material(&ShaderMat {
                alpha: Alpha::Premultiplied,
                depth_write: false,
                params: &[p4(mix(col, Color::WHITE, 0.15), 0.75), p4(col, 7.0)],
                ..ShaderMat::new(ShaderSrc::Inline(shaders::GLASS))
            }),
            NoteStyle::Tile => self.glow(mix(col, Color::WHITE, 0.15), 6.0),
        });
        let frame_mats = [0, 1].map(|s| self.glow(crate::player_color(s), 3.2));
        let ghost_mats = [0, 1].map(|s| self.glow(crate::player_color(s), 0.7));
        let tail_mats = pal.map(|col| self.additive(shaders::TRAIL, &[p4(col, 2.2)], false));
        let ring_mesh = self.mesh(&torus(1.0, 0.045, 48, 8));
        let ring = [0, 1].map(|s| self.glow(crate::player_color(s), 3.0));
        let timing = Some(if timing_k > 0.0 {
            self.glow(timing, timing_k)
        } else {
            self.unlit(timing)
        });
        let streak = (style == NoteStyle::Shard).then(|| self.mesh(&streak()));
        Notes {
            glyph,
            glyph_mats,
            streak,
            frame,
            frame_mats,
            ghost_mats,
            tail_mats,
            ring_mesh,
            ring,
            timing,
            size,
        }
    }

    fn burst(
        &mut self,
        mesh: MeshId,
        glow_k: f32,
        solid: bool,
        flash: f32,
        count: usize,
        radius: f32,
        size: f32,
    ) -> Burst {
        let mats = [0, 1].map(|s| {
            let pc = crate::player_color(s);
            if solid {
                self.ctx.material3d(&Pbr {
                    base: pc,
                    roughness: 0.4,
                    emissive: lin3(pc, 0.4),
                    double_sided: true,
                    ..Pbr::default()
                })
            } else {
                self.glow(mix(pc, Color::WHITE, 0.35), glow_k)
            }
        });
        let flash = (flash > 0.0).then(|| {
            [0, 1].map(|s| {
                self.additive(
                    shaders::GLOW,
                    &[p4(mix(crate::player_color(s), Color::WHITE, 0.3), flash)],
                    false,
                )
            })
        });
        Burst {
            mesh,
            mats,
            flash,
            count,
            radius,
            size,
        }
    }
}

fn lin_c(c: Color, k: f32) -> Color {
    dadtainment_sdk::shade(c, k)
}

fn rgbk(c: Color, k: f32) -> [f32; 4] {
    let a = c.to_linear_array();
    [a[0], a[1], a[2], k]
}

fn shade(c: Color, k: f32) -> Color {
    dadtainment_sdk::shade(c, k)
}

fn base_look(notes: Notes, burst: Burst, finish: u8) -> Look {
    Look {
        react: React::default(),
        finish,
        rim: 1.0,
        outline: 0.012,
        notes,
        trail: Trail::Glow(2.5),
        trail_w: 0.05,
        burst,
        source: Vec3::new(0.0, 3.2, -9.0),
        cam_dy: 0.0,
        cam_dz: 0.0,
        fov: 38.0,
        halo_y: 1.22,
    }
}

/// The camera position for a solo dancer (for facing quads at build time).
const CAM: Vec3 = Vec3::new(0.0, 1.35, 5.8);

// ---------------------------------------------------------------------------
// 1. Prism Hall: a black mirror stage, prism glass and spectral light.
// White and spectral only (never neon tubes), so it stays apart from Beat
// Dojo. The music: spectrum bars under the blades, shafts that fan in on
// the chorus, a ripple over the mirror floor on every met move.

fn prism_hall(b: &mut B) -> Look {
    b.scene(c(0.0, 0.0, 0.0), 0.24, op::TONEMAP_AGX, 0.0);
    b.ambient(c(0.6, 0.6, 0.75), 70.0);
    b.grade(Grade {
        contrast: 1.14,
        saturation: 1.12,
        vignette: 0.5,
        vignette_softness: 0.6,
        ..Grade::default()
    });
    b.sky(
        c(0.0, 0.0, 0.005),
        c(0.015, 0.012, 0.03),
        c(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.3, -1.0),
        0.0,
        c(0.4, 0.3, 0.8),
        0.0,
        0.0,
        0.0,
        0.0,
        [Color::BLACK; 2],
    );
    b.fake_mode = 1.0;
    b.mirror_floor(
        80.0,
        c(0.004, 0.004, 0.006),
        1.15,
        c(0.6, 0.6, 1.0),
        0.0,
        1.0,
        0.0012,
        c(1.0, 1.0, 1.0),
        0.0025,
        Color::BLACK,
    );
    let mut react = React {
        bloom: (0.2, 0.3),
        ..React::default()
    };
    // The prism wall: tall glass blades in a shallow arc.
    let blade = b.mesh(&block(0.5, 9.0, 0.08));
    let bar = b.mesh(&block(0.42, 1.0, 0.1));
    for i in 0..23 {
        let u = i as f32 / 22.0;
        let x = (u - 0.5) * 22.0;
        let z = -9.5 + (x * 0.12).powi(2) * 2.0;
        let col = hsv(u * 0.85, 0.75, 1.0);
        let edge = p4(col, 5.0);
        let mat = b.ctx.shader_material(&ShaderMat {
            alpha: Alpha::Premultiplied,
            depth_write: false,
            params: &[p4(col, 0.22), edge],
            ..ShaderMat::new(ShaderSrc::Inline(shaders::GLASS))
        });
        react.beat.push((mat, 1, edge, 0.35, 1.0));
        let h = 0.55 + 0.45 * (1.0 - (u - 0.5).abs() * 1.6);
        let rot = Quat::from_rotation_y(0.35 * (u - 0.5) * 2.0 + 0.6);
        b.put_fx(
            blade,
            mat,
            Tf3 {
                pos: Vec3::new(x, 0.0, z),
                rot,
                scale: Vec3::new(1.0, h, 1.0),
            },
        );
        let bm = b.glow(col, 4.0);
        let base = Tf3 {
            pos: Vec3::new(x, 0.0, z + 0.25),
            rot,
            scale: Vec3::new(1.0, 1.0, 1.0),
        };
        let n = b.put_fx(bar, bm, base);
        react
            .bars
            .push((n, base, 0.3 + 1.7 * (1.0 - (u - 0.5).abs() * 1.4)));
    }
    // Spectral shafts fanning up behind the dancers: three in the verse,
    // all nine on the chorus.
    for i in 0..9 {
        let u = i as f32 / 8.0;
        let col = hsv(u * 0.82, 0.7, 1.0);
        let a = (u - 0.5) * 1.6;
        let (node, mat, p) = b.beam_m(
            col,
            0.45,
            Vec3::new((u - 0.5) * 3.0, 0.0, -5.0),
            Vec3::new(a.sin(), a.cos(), -0.35),
            0.05,
            1.6,
            16.0,
            1.4,
        );
        react.beat.push((mat, 0, p, 0.6, 1.0));
        if i % 4 != 0 {
            react.chorus_on.push(node);
        }
    }
    b.spot(
        c(1.0, 0.96, 0.92),
        1_000_000.0,
        25.0,
        12.0,
        26.0,
        Vec3::new(-3.5, 9.0, 4.0),
        Vec3::new(0.0, 1.0, 0.0),
        true,
    );
    b.spot(
        c(0.9, 0.93, 1.0),
        700_000.0,
        25.0,
        12.0,
        26.0,
        Vec3::new(3.5, 9.0, 4.0),
        Vec3::new(0.0, 1.0, 0.0),
        false,
    );
    b.spot(
        c(0.75, 0.6, 1.0),
        500_000.0,
        20.0,
        20.0,
        40.0,
        Vec3::new(0.0, 4.0, -6.0),
        Vec3::new(0.0, 1.5, 0.0),
        false,
    );
    let ripple = b.mesh(&torus(1.0, 0.007, 128, 6));
    let rm = b.glow(c(0.9, 0.92, 1.0), 3.0);
    react.ripple = Some((ripple, rm, p4(c(0.9, 0.92, 1.0), 3.0)));
    b.motes(
        110,
        Vec3::new(-8.0, 0.5, -8.0),
        Vec3::new(8.0, 7.0, -2.0),
        c(1.0, 1.0, 1.0),
        c(0.7, 0.8, 1.0),
        0.4,
        0.03,
        2.0,
        0.05,
        1.0,
    );
    let notes = b.notes(NoteStyle::Shard, fam(), Color::WHITE, 5.0, 1.0);
    let sp = b.mesh(&sparkle(1.0, 0.22));
    let burst = b.burst(sp, 9.0, false, 1.4, 16, 0.42, 0.07);
    let mut l = base_look(notes, burst, op::AV3F_REALISTIC);
    l.trail = Trail::Glow(3.0);
    l.rim = 1.3;
    l.source = Vec3::new(0.0, 3.6, -9.0);
    l.react = react;
    l
}

// ---------------------------------------------------------------------------
// 11. Synthwave Drive, rebuilt: a black glass grid floor that mirrors the
// sun and the dancer, arches that chase the beat towards you, lasers and
// stars on the chorus.

fn synthwave(b: &mut B) -> Look {
    b.scene(c(0.02, 0.0, 0.05), 0.22, op::TONEMAP_TONY, 0.0);
    b.ambient(c(0.7, 0.45, 0.95), 90.0);
    b.fog(
        Fog::Linear {
            color: c(0.14, 0.02, 0.2),
            start: 45.0,
            end: 280.0,
        },
        None,
    );
    b.grade(Grade {
        contrast: 1.15,
        saturation: 1.15,
        vignette: 0.5,
        lift: Vec3::new(0.0, 0.0, 0.01),
        ..Grade::default()
    });
    let sd = Vec3::new(0.0, 0.1, -1.0);
    let sky = b.sky_m(
        c(0.01, 0.0, 0.06),
        c(0.55, 0.08, 0.38),
        c(0.02, 0.0, 0.04),
        sd,
        0.0,
        c(1.0, 0.4, 0.5),
        0.5,
        0.6,
        0.0,
        0.0,
        [Color::BLACK; 2],
    );
    let mut react = React {
        bloom: (0.2, 0.28),
        ..React::default()
    };
    react.beat.push((sky, 5, [0.6, 0.0, 0.0, 3.7], 1.0, 2.6));
    b.sun(c(1.0, 0.5, 0.8), 2_500.0, Vec3::new(0.0, -0.4, -1.0), 2);
    b.spot(
        c(0.85, 0.7, 1.0),
        650_000.0,
        20.0,
        14.0,
        32.0,
        Vec3::new(0.0, 7.0, 6.0),
        Vec3::new(0.0, 1.0, 0.0),
        false,
    );
    b.spot(
        c(0.2, 0.9, 1.0),
        400_000.0,
        20.0,
        18.0,
        36.0,
        Vec3::new(-5.0, 5.0, 2.0),
        Vec3::new(0.0, 1.2, 0.0),
        false,
    );
    b.spot(
        c(1.0, 0.2, 0.7),
        400_000.0,
        20.0,
        18.0,
        36.0,
        Vec3::new(5.0, 5.0, 2.0),
        Vec3::new(0.0, 1.2, 0.0),
        false,
    );
    // The floor: black glass with a fine magenta grid, mirroring everything.
    let grid_col = c(1.0, 0.18, 0.75);
    b.fake_mode = 2.0;
    let gm = b.mirror_floor_m(
        500.0,
        c(0.004, 0.0, 0.01),
        0.75,
        grid_col,
        1.6,
        1.8,
        0.0015,
        c(1.0, 0.85, 1.0),
        0.003,
        c(0.02, 0.0, 0.05),
    );
    react
        .beat
        .push((gm, 1, rgbk(lin_c(grid_col, 1.6), 1.6), 0.7, 1.1));
    // A dark glass dance disc with a cyan rim under the dancers.
    let disc_m = b.mesh(&Mesh3::cylinder(1.0, 0.05, 96));
    let dm = b.pbr(c(0.02, 0.01, 0.04), 0.15, 0.6);
    b.put(
        disc_m,
        dm,
        Tf3::at(0.0, -0.03, -0.2).scaled_xyz(Vec3::new(3.6, 1.0, 2.2)),
    );
    let rim = b.mesh(&torus(1.0, 0.012, 128, 6));
    let rimm = b.glow(c(0.2, 0.95, 1.0), 4.0);
    react
        .beat
        .push((rimm, 1, p4(c(0.2, 0.95, 1.0), 4.0), 0.6, 1.2));
    b.put_fx(
        rim,
        rimm,
        Tf3 {
            pos: Vec3::new(0.0, 0.03, -0.2),
            rot: Quat::from_rotation_x(-PI / 2.0),
            scale: Vec3::new(3.6, 2.2, 1.0),
        },
    );
    // Striped sun.
    let sun_c = Vec3::new(0.0, 26.0, -200.0);
    for i in 0..14 {
        let y0 = -1.0 + i as f32 / 14.0 * 2.0;
        let gap = if y0 < 0.1 { (0.1 - y0) * 0.06 } else { 0.0 };
        let y1 = y0 + 2.0 / 14.0 - gap;
        let mut m = Mesh3::new();
        let n = 24;
        for k in 0..=n {
            let y = y0 + (y1 - y0) * k as f32 / n as f32;
            let w = (1.0 - y * y).max(0.0).sqrt();
            m.vertex(
                Vec3::new(-w, y, 0.0),
                Vec3::Z,
                Some(Vec2::new(0.0, y)),
                None,
            );
            m.vertex(Vec3::new(w, y, 0.0), Vec3::Z, Some(Vec2::new(1.0, y)), None);
            if k > 0 {
                let b0 = (k as u32) * 2;
                m.idx.extend([b0 - 2, b0 - 1, b0 + 1, b0 - 2, b0 + 1, b0]);
            }
        }
        let mesh = b.mesh(&fix_winding(m));
        let t = (y0 + 1.0) / 2.0;
        let col = mix(c(1.0, 0.1, 0.45), c(1.0, 0.82, 0.25), t);
        let mat = b.glow(col, 2.2);
        react.beat.push((mat, 1, p4(col, 2.2), 0.8, 1.3));
        b.put_fx(
            mesh,
            mat,
            Tf3 {
                pos: sun_c,
                rot: Quat::IDENTITY,
                scale: Vec3::new(48.0, 48.0, 1.0),
            },
        );
    }
    b.halo(c(1.0, 0.25, 0.55), 0.35, sun_c + Vec3::Z * 2.0, 120.0, CAM);
    // Dark chrome mountains with neon ridge lines.
    let mut rng = Rng(11);
    let ridge = b.glow(c(0.25, 0.9, 1.0), 3.0);
    react
        .beat
        .push((ridge, 1, p4(c(0.25, 0.9, 1.0), 3.0), 0.3, 1.0));
    let line = b.mesh(&block(0.35, 1.0, 0.35));
    for (layer, z) in [-90.0f32, -130.0].iter().enumerate() {
        for i in 0..8 {
            let x = -150.0 + i as f32 * 42.0 + rng.r(-8.0, 8.0);
            if x.abs() < 28.0 && layer == 0 {
                continue;
            }
            let h = rng.r(20.0, 36.0);
            let r = rng.r(24.0, 32.0);
            let pk = b.mesh(&cone(r, h, 5, 0.0, &mut Rng(i as u32 + 1)));
            let m = b.ctx.material3d(&Pbr {
                base: c(0.03, 0.01, 0.06),
                roughness: 0.2,
                metallic: 0.9,
                emissive: Vec3::new(0.02, 0.0, 0.04),
                ..Pbr::default()
            });
            b.put(pk, m, Tf3::at(x, -1.0, *z));
            for k in 0..2 {
                let foot = Vec3::new(x + if k == 0 { -r } else { r }, -1.0, *z);
                let peak = Vec3::new(x, h - 1.0, *z);
                let d = peak - foot;
                b.put_fx(
                    line,
                    ridge,
                    Tf3 {
                        pos: foot,
                        rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
                        scale: Vec3::new(1.0, d.length(), 1.0),
                    },
                );
            }
        }
    }
    // Palms in silhouette.
    let trunk = b.mesh(&Mesh3::cylinder(0.18, 1.0, 8));
    let tm = b.pbr(c(0.02, 0.0, 0.04), 0.7, 0.0);
    let frond = b.mesh(&block(0.25, 2.6, 0.04));
    for (x, z, h) in [
        (-7.5f32, -8.0f32, 6.5f32),
        (8.0, -9.0, 7.0),
        (-12.0, -15.0, 8.0),
        (13.0, -17.0, 7.5),
    ] {
        b.put(
            trunk,
            tm,
            Tf3 {
                pos: Vec3::new(x, 0.0, z),
                rot: Quat::from_rotation_z(if x < 0.0 { -0.08 } else { 0.08 }),
                scale: Vec3::new(1.0, h, 1.0),
            },
        );
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU;
            b.put(
                frond,
                tm,
                Tf3 {
                    pos: Vec3::new(x - h * 0.08 * x.signum(), h, z),
                    rot: Quat::from_rotation_y(a) * Quat::from_rotation_x(1.9),
                    scale: Vec3::ONE,
                },
            );
        }
    }
    // Arches that light up in a chase towards the dancers on every beat.
    let arch = b.mesh(&torus(1.0, 0.01, 128, 6));
    for k in 0..5 {
        let z = -40.0 + k as f32 * 7.0;
        let col = if k % 2 == 0 {
            c(0.2, 0.9, 1.0)
        } else {
            c(1.0, 0.2, 0.75)
        };
        let m = b.glow(col, 4.0);
        react.chase.push((m, 1, p4(col, 5.0)));
        b.put_fx(
            arch,
            m,
            Tf3::at(0.0, 0.0, z).scaled_xyz(Vec3::new(4.6, 4.0, 1.0)),
        );
    }
    // Lasers fanning from the horizon on the chorus.
    for i in 0..10 {
        let u = i as f32 / 9.0;
        let col = if i % 2 == 0 {
            c(0.2, 0.95, 1.0)
        } else {
            c(1.0, 0.25, 0.8)
        };
        let a = (u - 0.5) * 1.9;
        let (node, mat, p) = b.beam_m(
            col,
            1.2,
            Vec3::new((u - 0.5) * 30.0, 0.0, -60.0),
            Vec3::new(a.sin() * 0.6, 1.0, 0.25),
            0.05,
            0.4,
            70.0,
            1.0,
        );
        react.beat.push((mat, 0, p, 0.0, 1.0));
        react.chorus_on.push(node);
    }
    let ripple = b.mesh(&torus(1.0, 0.007, 128, 6));
    let rm = b.glow(c(1.0, 0.3, 0.85), 3.0);
    react.ripple = Some((ripple, rm, p4(c(1.0, 0.3, 0.85), 3.0)));
    b.motes(
        90,
        Vec3::new(-8.0, 0.3, -10.0),
        Vec3::new(8.0, 6.0, -1.0),
        c(1.0, 0.5, 1.0),
        c(0.4, 0.9, 1.0),
        0.6,
        0.03,
        3.0,
        0.0,
        0.1,
    );
    let notes = b.notes(NoteStyle::Tile, fam(), Color::WHITE, 6.0, 1.0);
    let sp = b.mesh(&sparkle(1.0, 0.18));
    let burst = b.burst(sp, 12.0, false, 1.5, 16, 0.45, 0.08);
    let mut l = base_look(notes, burst, op::AV3F_NEON);
    l.trail = Trail::Glow(4.0);
    l.source = Vec3::new(0.0, 8.0, -60.0);
    l.rim = 1.4;
    l.react = react;
    l
}

/// HSV (h in turns) to a colour.
pub fn hsv(h: f32, s: f32, v: f32) -> Color {
    let h = h.rem_euclid(1.0) * 6.0;
    let cc = v * s;
    let x = cc * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, bb) = match h as u32 {
        0 => (cc, x, 0.0),
        1 => (x, cc, 0.0),
        2 => (0.0, cc, x),
        3 => (0.0, x, cc),
        4 => (x, 0.0, cc),
        _ => (cc, 0.0, x),
    };
    let m = v - cc;
    c(r + m, g + m, bb + m)
}
