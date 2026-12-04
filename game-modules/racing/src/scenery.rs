//! The circuits' world: the
//! road with its rubbered line, white edges and kerbs; verges, run-off,
//! barriers, the harbour's catch fence, tyre walls, braking boards and
//! marshal posts; the start gantry with its five lights, the pit wall,
//! the pit building and the grandstands with their crowds; and each
//! circuit's own setting:
//! - Harbour: quays over the sea, the marina, the old town, cranes and
//!   containers, the lighthouse at the Breakwater Hairpin; a bright dry
//!   afternoon.
//! - Oakwood Parkland: rolling grass, oaks, a lake; golden hour.
//! - Ridgeback Hill: hills shaped round the climbing road, pines, the
//!   quarry face at the hairpin; overcast and wet, with rain.
//!
//! Everything is real-world: no fantasy pieces, no brands or marks.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::{
    Alpha, Fog, Grade, Light, MaterialId, Mesh3, Pbr, Post, Quat, Scene3d, TexId, Tf3, Vec3,
};
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::geom::*;
use crate::quality::Tier;
use crate::track::{Id, Track};

/// A circuit's light and air.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub sky_top: Color,
    pub sky_horizon: Color,
    pub fog: Color,
    pub fog_density: f32,
    /// Toward the sun (normalised).
    pub sun_dir: Vec3,
    pub sun: Color,
    pub sun_lux: f32,
    pub ambient: Color,
    pub ambient_level: f32,
    pub exposure: f32,
    pub bloom: f32,
    pub grade: Grade,
    pub tarmac: Color,
    pub tarmac_rough: f32,
    pub wet: bool,
    pub clear: Color,
}

fn dir(elev_deg: f32, az_deg: f32) -> Vec3 {
    let (e, a) = (elev_deg.to_radians(), az_deg.to_radians());
    Vec3::new(e.cos() * a.sin(), e.sin(), -e.cos() * a.cos()).normalize()
}

pub fn theme(id: Id) -> Theme {
    match id {
        Id::Harbour => Theme {
            sky_top: Color::srgb(0.16, 0.38, 0.74),
            sky_horizon: Color::srgb(0.74, 0.84, 0.94),
            fog: Color::srgb(0.64, 0.74, 0.86),
            fog_density: 0.0006,
            sun_dir: dir(40.0, -35.0),
            sun: Color::srgb(1.0, 0.95, 0.88),
            sun_lux: 9000.0,
            ambient: Color::srgb(0.75, 0.83, 0.95),
            ambient_level: 1100.0,
            exposure: 0.0,
            bloom: 0.1,
            grade: Grade {
                contrast: 1.1,
                saturation: 1.02,
                vignette: 0.28,
                vignette_softness: 0.55,
                ..Grade::default()
            },
            tarmac: Color::srgb(0.6, 0.6, 0.62),
            tarmac_rough: 0.85,
            wet: false,
            clear: Color::srgb(0.8, 0.88, 0.95),
        },
        Id::Parkland => Theme {
            sky_top: Color::srgb(0.29, 0.45, 0.72),
            sky_horizon: Color::srgb(1.0, 0.86, 0.7),
            fog: Color::srgb(0.84, 0.8, 0.74),
            fog_density: 0.0013,
            sun_dir: dir(16.0, -60.0),
            sun: Color::srgb(1.0, 0.86, 0.7),
            sun_lux: 7000.0,
            ambient: Color::srgb(0.68, 0.74, 0.9),
            ambient_level: 650.0,
            exposure: 0.0,
            bloom: 0.14,
            grade: Grade {
                contrast: 1.12,
                saturation: 1.04,
                vignette: 0.32,
                vignette_softness: 0.55,
                tint: Vec3::new(1.0, 0.97, 0.93),
                ..Grade::default()
            },
            tarmac: Color::srgb(0.58, 0.57, 0.56),
            tarmac_rough: 0.85,
            wet: false,
            clear: Color::srgb(1.0, 0.82, 0.62),
        },
        Id::Ridge => Theme {
            sky_top: Color::srgb(0.36, 0.38, 0.41),
            sky_horizon: Color::srgb(0.6, 0.63, 0.66),
            fog: Color::srgb(0.54, 0.57, 0.6),
            fog_density: 0.0065,
            sun_dir: dir(55.0, 20.0),
            sun: Color::srgb(0.9, 0.93, 0.96),
            sun_lux: 2600.0,
            ambient: Color::srgb(0.7, 0.75, 0.82),
            ambient_level: 1500.0,
            exposure: 0.35,
            bloom: 0.12,
            grade: Grade {
                contrast: 1.1,
                saturation: 0.8,
                vignette: 0.36,
                vignette_softness: 0.55,
                tint: Vec3::new(0.95, 0.98, 1.03),
                ..Grade::default()
            },
            tarmac: Color::srgb(0.36, 0.37, 0.39),
            tarmac_rough: 0.16,
            wet: true,
            clear: Color::srgb(0.6, 0.63, 0.66),
        },
    }
}

pub struct World {
    pub id: Id,
    pub theme: Theme,
    nodes: Vec<Node>,
    lights: Vec<Node>,
    /// The start gantry's five lights.
    pub gantry: [Node; 5],
    light_on: MaterialId,
    light_off: MaterialId,
    lit: usize,
    /// The chequered flag (waved at the finish).
    pub flag: Node,
    flag_pos: Vec3,
    flag_yaw: f32,
    pub tris: usize,
    /// Rain streaks (Ridgeback Hill): one instanced group, kept round the
    /// camera.
    rain: Option<(Node, Vec<Tf3>)>,
    sun: Option<Node>,
}

struct Mats {
    tarmac: MaterialId,
    rubber: MaterialId,
    line: MaterialId,
    kerb_r: MaterialId,
    kerb_w: MaterialId,
    verge: MaterialId,
    runoff: MaterialId,
    barrier: MaterialId,
    steel: MaterialId,
    dark: MaterialId,
    white: MaterialId,
    orange: MaterialId,
    glass: MaterialId,
    ground: MaterialId,
}

fn pbr(ctx: &mut Ctx, c: Color, rough: f32, metal: f32) -> MaterialId {
    ctx.material3d(&Pbr {
        base: c,
        roughness: rough,
        metallic: metal,
        ..Pbr::default()
    })
}

fn tex(ctx: &mut Ctx, name: &str, srgb: bool) -> TexId {
    ctx.texture_asset(
        name,
        if srgb {
            op::TEXF_SRGB | op::TEXF_REPEAT
        } else {
            op::TEXF_REPEAT
        },
    )
}

fn tex_mat(ctx: &mut Ctx, t: TexId, c: Color, rough: f32) -> MaterialId {
    ctx.material3d(&Pbr {
        base: c,
        base_tex: t,
        roughness: rough,
        ..Pbr::default()
    })
}

/// Builds a ribbon along the track between two lateral offsets, `dy` up,
/// uvs in metres times `uvk`, optionally only where `mask` says.
fn ribbon(
    t: &Track,
    l0: &dyn Fn(usize) -> f32,
    l1: &dyn Fn(usize) -> f32,
    dy: f32,
    uvk: f32,
    mask: Option<&dyn Fn(usize) -> bool>,
) -> Mesh3 {
    let mut m = Mesh3::new();
    let n = t.n;
    let mut rows: Vec<Option<(u32, u32)>> = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let k = i % n;
        if mask.is_some_and(|f| !f(k)) {
            rows.push(None);
            continue;
        }
        let (a, b) = (l0(k), l1(k));
        let r = Track::right(t.yaw[k]);
        let p = t.p[k] + Vec3::Y * dy;
        let s = i as f32 * t.ds;
        let ia = m.vertex(p + r * a, Vec3::Y, Some(Vec2::new(a * uvk, s * uvk)), None);
        let ib = m.vertex(p + r * b, Vec3::Y, Some(Vec2::new(b * uvk, s * uvk)), None);
        rows.push(Some((ia, ib)));
    }
    for i in 0..n {
        if let (Some(r0), Some(r1)) = (rows[i], rows[i + 1]) {
            // Up-facing: a (left) to b (right) along travel.
            m.tri(r0.0, r0.1, r1.1);
            m.tri(r0.0, r1.1, r1.0);
        }
    }
    // Faces must point up.
    if m.idx.len() >= 3 {
        let [a, b, c] = [m.idx[0], m.idx[1], m.idx[2]].map(|i| Vec3::from(m.pos[i as usize]));
        if (b - a).cross(c - a).y < 0.0 {
            for tr in m.idx.chunks_exact_mut(3) {
                tr.swap(1, 2);
            }
        }
    }
    m.compute_normals();
    m
}

fn yaw_q(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

impl World {
    pub fn build(ctx: &mut Ctx, t: &Track, tier: &Tier) -> World {
        let id = t.id;
        let th = theme(id);
        let d = t.def();
        let mut w = World {
            id,
            theme: th,
            nodes: Vec::new(),
            lights: Vec::new(),
            gantry: [dadtainment_sdk::Node(0); 5],
            light_on: MaterialId(0),
            light_off: MaterialId(0),
            lit: 99,
            flag: dadtainment_sdk::Node(0),
            flag_pos: Vec3::ZERO,
            flag_yaw: 0.0,
            tris: 0,
            rain: None,
            sun: None,
        };
        w.apply_tier(ctx, tier);
        // ---- materials
        let asphalt = tex(ctx, "tex/asphalt_02.png", true);
        let asphalt_n = tex(ctx, "tex/asphalt_02_nor.png", false);
        let concrete = tex(ctx, "tex/concrete_wall_008.png", true);
        let grass = tex(ctx, "tex/aerial_grass_rock.png", true);
        let gravel = tex(ctx, "tex/gravel_floor_02.png", true);
        let forest = tex(ctx, "tex/forrest_ground_01.png", true);
        let light_asphalt = tex(ctx, "tex/asphalt_04.png", true);
        let tarmac = ctx.material3d(&Pbr {
            base: th.tarmac,
            base_tex: asphalt,
            normal_tex: asphalt_n,
            roughness: th.tarmac_rough,
            reflectance: if th.wet { 0.7 } else { 0.4 },
            ..Pbr::default()
        });
        let m = Mats {
            tarmac,
            rubber: ctx.material3d(&Pbr {
                base: Color::srgba(0.0, 0.0, 0.0, if th.wet { 0.2 } else { 0.3 }),
                roughness: if th.wet { 0.25 } else { 0.9 },
                alpha: Alpha::Blend,
                ..Pbr::default()
            }),
            line: pbr(
                ctx,
                Color::srgb(0.9, 0.9, 0.87),
                if th.wet { 0.25 } else { 0.6 },
                0.0,
            ),
            kerb_r: pbr(
                ctx,
                Color::srgb(0.77, 0.11, 0.11),
                if th.wet { 0.2 } else { 0.5 },
                0.0,
            ),
            kerb_w: pbr(
                ctx,
                Color::srgb(0.92, 0.92, 0.9),
                if th.wet { 0.2 } else { 0.5 },
                0.0,
            ),
            verge: match id {
                Id::Harbour => tex_mat(ctx, concrete, Color::srgb(0.72, 0.7, 0.67), 0.85),
                Id::Parkland => tex_mat(ctx, grass, Color::srgb(0.6, 0.72, 0.45), 0.95),
                Id::Ridge => tex_mat(ctx, grass, Color::srgb(0.46, 0.57, 0.38), 0.6),
            },
            runoff: match id {
                Id::Harbour => tex_mat(ctx, light_asphalt, Color::srgb(0.78, 0.78, 0.78), 0.85),
                Id::Parkland => tex_mat(ctx, gravel, Color::srgb(0.85, 0.8, 0.72), 0.95),
                Id::Ridge => tex_mat(ctx, gravel, Color::srgb(0.63, 0.6, 0.56), 0.5),
            },
            barrier: if id == Id::Harbour {
                ctx.material3d(&Pbr {
                    base: Color::srgb(0.85, 0.84, 0.81),
                    base_tex: concrete,
                    roughness: 0.8,
                    double_sided: true,
                    ..Pbr::default()
                })
            } else {
                ctx.material3d(&Pbr {
                    base: Color::srgb(0.66, 0.67, 0.69),
                    roughness: if th.wet { 0.2 } else { 0.35 },
                    metallic: 0.85,
                    double_sided: true,
                    ..Pbr::default()
                })
            },
            steel: ctx.material3d(&Pbr {
                base: Color::srgb(0.6, 0.62, 0.64),
                roughness: 0.4,
                metallic: 0.8,
                double_sided: true,
                ..Pbr::default()
            }),
            dark: pbr(ctx, Color::srgb(0.05, 0.05, 0.05), 0.6, 0.0),
            white: pbr(ctx, Color::srgb(0.92, 0.92, 0.9), 0.6, 0.0),
            orange: pbr(ctx, Color::srgb(1.0, 0.42, 0.06), 0.6, 0.0),
            glass: pbr(ctx, Color::srgb(0.17, 0.22, 0.27), 0.1, 0.6),
            ground: match id {
                Id::Harbour => tex_mat(ctx, concrete, Color::srgb(0.62, 0.6, 0.57), 0.9),
                Id::Parkland => tex_mat(ctx, grass, Color::srgb(0.5, 0.62, 0.36), 0.95),
                Id::Ridge => tex_mat(ctx, forest, Color::srgb(0.48, 0.55, 0.38), 0.9),
            },
        };
        w.road(ctx, t, &m);
        w.edges(ctx, t, &m, tier);
        w.start_area(ctx, t, &m, tier);
        w.markers(ctx, t);
        match id {
            Id::Harbour => w.harbour(ctx, t, &m, tier),
            Id::Parkland => w.parkland(ctx, t, &m, tier),
            Id::Ridge => w.ridge(ctx, t, &m, tier),
        }
        w.sky(ctx);
        let _ = d;
        w
    }

    fn put(&mut self, ctx: &mut Ctx, mesh: &Mesh3, mat: MaterialId, shadow: bool) -> Node {
        self.tris += tris(mesh);
        let id = ctx.mesh3d(mesh);
        let flags = if shadow {
            op::NODEF_DEFAULT
        } else {
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW
        };
        let n = ctx.spawn3d_with(Some(id), Some(mat), None, Tf3::IDENTITY, flags, 1);
        self.nodes.push(n);
        n
    }

    fn instances(
        &mut self,
        ctx: &mut Ctx,
        mesh: MeshId,
        tri: usize,
        mat: MaterialId,
        items: &[Tf3],
        shadow: bool,
    ) {
        if items.is_empty() {
            return;
        }
        self.tris += tri * items.len();
        let flags = if shadow {
            op::NODEF_DEFAULT
        } else {
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW
        };
        let n = ctx.instances3d(mesh, mat, None, items, flags, 1);
        self.nodes.push(n);
    }

    /// The scene's light, air and resolution for a quality tier.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, tier: &Tier) {
        let th = self.theme;
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.35,
            clear: th.clear,
        });
        ctx.ambient3d(th.ambient, th.ambient_level);
        ctx.fog3d(
            &Fog::Exp {
                color: th.fog,
                density: th.fog_density,
            },
            Some((th.sun, 0.12)),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: th.exposure,
            bloom: th.bloom * tier.bloom,
            ..Post::default()
        });
        ctx.grade3d(&th.grade);
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let l = Light {
            shadow_distance: tier.shadow_distance,
            ..Light::sun(th.sun, th.sun_lux, tier.shadows)
        };
        self.sun = Some(ctx.light3d(&l, None, Tf3::looking_dir(-th.sun_dir)));
    }

    // ------------------------------------------------------------ the road

    fn road(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats) {
        let w2 = t.width / 2.0;
        let uv = 0.25;
        let tarmac = ribbon(t, &|_| -w2, &|_| w2, 0.0, uv, None);
        self.put(ctx, &tarmac, m.tarmac, false);
        let lat = t.lat.clone();
        let lat2 = t.lat.clone();
        let rubber = ribbon(
            t,
            &move |i| lat[i] - 0.95,
            &move |i| lat2[i] + 0.95,
            0.012,
            uv,
            None,
        );
        self.put(ctx, &rubber, m.rubber, false);
        let mut lines = ribbon(t, &|_| -w2 + 0.08, &|_| -w2 + 0.24, 0.014, uv, None);
        merge(
            &mut lines,
            &ribbon(t, &|_| w2 - 0.24, &|_| w2 - 0.08, 0.014, uv, None),
        );
        self.put(ctx, &lines, m.line, false);
        // Kerbs: the inside of tight corners, and the outside at their exits.
        let (mut kr, mut kw) = (Mesh3::new(), Mesh3::new());
        let n = t.n;
        for i in 0..n {
            if !t.tight[i] {
                continue;
            }
            let k = t.curv[i];
            let inside = if k > 0.0 { -1.0 } else { 1.0 };
            let kb = t.curv[(i + n - 14) % n];
            for (sgn, on) in [
                (inside, true),
                (-inside, kb.abs() > 1.0 / 55.0 && k.abs() < 1.0 / 40.0),
            ] {
                if !on {
                    continue;
                }
                let j = (i + 1) % n;
                let p =
                    |q: usize, l: f32, dy: f32| t.p[q] + Track::right(t.yaw[q]) * l + Vec3::Y * dy;
                let (l0, l1) = (sgn * w2, sgn * (w2 + 1.1));
                let red = ((i as f32 * t.ds / 1.4) as i32) % 2 == 0;
                let tgt = if red { &mut kr } else { &mut kw };
                // A kerb's profile: low at the road, raised outward.
                let a0 = add(tgt, p(i, l0, 0.01), Vec2::ZERO);
                let a1 = add(tgt, p(i, l1, 0.06), Vec2::ZERO);
                let b1 = add(tgt, p(j, l1, 0.06), Vec2::ZERO);
                let b0 = add(tgt, p(j, l0, 0.01), Vec2::ZERO);
                quad(tgt, a0, a1, b1, b0);
            }
        }
        for (mesh, mat) in [(kr, m.kerb_r), (kw, m.kerb_w)] {
            let mut mesh = mesh;
            for tr in mesh.idx.chunks_exact_mut(3) {
                let [a, b, c] = [tr[0], tr[1], tr[2]].map(|i| Vec3::from(mesh.pos[i as usize]));
                if (b - a).cross(c - a).y < 0.0 {
                    tr.swap(1, 2);
                }
            }
            let mesh = flat(&mesh);
            self.put(ctx, &mesh, mat, false);
        }
        // The start/finish line: a chequered band.
        let mut chq = (Mesh3::new(), Mesh3::new());
        let cells = 12;
        for a in 0..cells {
            for b in 0..2 {
                let l0 = -w2 + t.width * a as f32 / cells as f32;
                let l1 = l0 + t.width / cells as f32;
                let s0 = -0.5 + b as f32 * 0.5;
                let tgt = if (a + b) % 2 == 0 {
                    &mut chq.0
                } else {
                    &mut chq.1
                };
                let q = [
                    t.at(s0, l0, 0.016),
                    t.at(s0, l1, 0.016),
                    t.at(s0 + 0.5, l1, 0.016),
                    t.at(s0 + 0.5, l0, 0.016),
                ]
                .map(|p| add(tgt, p, Vec2::ZERO));
                quad(tgt, q[0], q[3], q[2], q[1]);
            }
        }
        for (mut mesh, mat) in [(chq.0, m.dark), (chq.1, m.white)] {
            for tr in mesh.idx.chunks_exact_mut(3) {
                let [a, b, c] = [tr[0], tr[1], tr[2]].map(|i| Vec3::from(mesh.pos[i as usize]));
                if (b - a).cross(c - a).y < 0.0 {
                    tr.swap(1, 2);
                }
            }
            let mesh = flat(&mesh);
            self.put(ctx, &mesh, mat, false);
        }
    }

    fn edges(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats, tier: &Tier) {
        let d = t.def();
        let e = d.edge;
        let w2 = t.width / 2.0;
        let ew = t.edge_w.clone();
        for side in [-1.0f32, 1.0] {
            let si = (side > 0.0) as usize;
            let verge = ribbon(
                t,
                &|_| side * w2,
                &|i| side * (w2 + ew[i][si].min(e.verge)),
                -0.004,
                0.2,
                None,
            );
            self.put(ctx, &verge, m.verge, false);
            let runoff = ribbon(
                t,
                &|i| side * (w2 + ew[i][si].min(e.verge)),
                &|i| side * (w2 + ew[i][si]),
                -0.006,
                0.15,
                Some(&|i: usize| ew[i][si] > e.verge + 0.3),
            );
            self.put(ctx, &runoff, m.runoff, false);
            // The barrier: a box section at the run-off's outer edge.
            let (h0, h1, th) = e.bar;
            let mut bar = Mesh3::new();
            let n = t.n;
            let mut rows = Vec::new();
            for i in 0..=n {
                let k = i % n;
                let l = side * (w2 + ew[k][si] + 0.2);
                let r = Track::right(t.yaw[k]);
                let p = t.p[k];
                let (li, lo) = (l, l + side * th);
                let u = i as f32 * t.ds * 0.25;
                rows.push([
                    add(&mut bar, p + r * li + Vec3::Y * h0, Vec2::new(u, 1.0)),
                    add(&mut bar, p + r * li + Vec3::Y * h1, Vec2::new(u, 0.0)),
                    add(&mut bar, p + r * lo + Vec3::Y * h1, Vec2::new(u, 0.1)),
                    add(&mut bar, p + r * lo + Vec3::Y * h0, Vec2::new(u, 1.0)),
                ]);
            }
            for i in 0..n {
                let (a, b) = (rows[i], rows[i + 1]);
                for f in 0..3 {
                    if side > 0.0 {
                        quad(&mut bar, a[f], a[f + 1], b[f + 1], b[f]);
                    } else {
                        quad(&mut bar, a[f], b[f], b[f + 1], a[f + 1]);
                    }
                }
            }
            bar.compute_normals();
            self.put(ctx, &bar, m.barrier, true);
            // Steel posts (armco) or the catch fence's posts and wires.
            let post_h = if e.fence { 3.6 } else { 0.8 };
            let post = Mesh3::cuboid(v3(0.08, post_h, 0.08));
            let pm = ctx.mesh3d(&post);
            let step = (4.0 / t.ds).max(1.0) as usize;
            let items: Vec<Tf3> = (0..n)
                .step_by(step)
                .map(|i| {
                    let l = side * (w2 + ew[i][si] + 0.2 + th + 0.06);
                    Tf3::at_v(t.p[i] + Track::right(t.yaw[i]) * l + Vec3::Y * post_h / 2.0)
                        .rotated(yaw_q(t.yaw[i]))
                })
                .collect();
            self.instances(ctx, pm, 12, m.steel, &items, tier.shadows > 0);
            if e.fence {
                let mut fence = Mesh3::new();
                for hgt in [1.5, 2.2, 2.9, 3.5] {
                    let r = ribbon(
                        t,
                        &|i| side * (w2 + ew[i][si] + 0.2 + th + 0.08),
                        &|i| side * (w2 + ew[i][si] + 0.2 + th + 0.08),
                        hgt,
                        1.0,
                        None,
                    );
                    // A wire: a thin vertical strip (built as a ribbon raised).
                    let mut strip = Mesh3::new();
                    for k in 0..r.pos.len() / 2 {
                        let p = Vec3::from(r.pos[2 * k]);
                        add(&mut strip, p, Vec2::ZERO);
                        add(&mut strip, p + Vec3::Y * 0.03, Vec2::ZERO);
                    }
                    for k in 0..strip.pos.len() as u32 / 2 - 1 {
                        quad(&mut strip, 2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2);
                    }
                    strip.compute_normals();
                    merge(&mut fence, &strip);
                }
                self.put(ctx, &fence, m.steel, false);
            }
        }
        // Tyre walls on the outside of corners, braking boards before them,
        // marshal posts.
        let tyre = smooth(Mesh3::cylinder(0.3, 0.72, 10));
        let tm = ctx.mesh3d(&tyre);
        let tyre_mat = pbr(ctx, Color::srgb(0.06, 0.06, 0.065), 0.85, 0.0);
        let mut tyres = Vec::new();
        let n = t.n;
        let step = (0.62 / t.ds).max(1.0) as usize;
        for i in (0..n).step_by(step) {
            let k = t.curv[(i + n - 8) % n];
            if k.abs() < 1.0 / 60.0 {
                continue;
            }
            let side = if k > 0.0 { 1.0 } else { -1.0 };
            let si = (side > 0.0) as usize;
            let l = side * (w2 + t.edge_w[i][si] - 0.25);
            tyres.push(Tf3::at_v(t.p[i] + Track::right(t.yaw[i]) * l));
        }
        self.instances(ctx, tm, tris(&tyre), tyre_mat, &tyres, tier.shadows > 0);
        // Boards: 3, 2, 1 stripes before each named corner, outside.
        let mut boards = Mesh3::new();
        let mut stripes = Mesh3::new();
        for c in &t.corners {
            let side = if c.left { 1.0 } else { -1.0 };
            for (dist, count) in [(75.0, 3), (50.0, 2), (25.0, 1)] {
                let s = t.s_of(c.turn_in) - dist;
                let (p, yaw) = t.frame(s);
                let si = (side > 0.0) as usize;
                let (i, _, _) = t.idx(s);
                let base =
                    p + Track::right(yaw) * side * (w2 + t.edge_w[i][si].min(d.edge.verge) - 0.3);
                let rot = yaw_q(yaw);
                merge(
                    &mut boards,
                    &placed(
                        &Mesh3::cuboid(v3(1.0, 1.6, 0.08)),
                        &Tf3::at_v(base + Vec3::Y * 1.1).rotated(rot),
                    ),
                );
                merge(
                    &mut boards,
                    &placed(
                        &Mesh3::cuboid(v3(0.08, 0.6, 0.08)),
                        &Tf3::at_v(base + Vec3::Y * 0.15).rotated(rot),
                    ),
                );
                for k in 0..count {
                    merge(
                        &mut stripes,
                        &placed(
                            &Mesh3::cuboid(v3(0.7, 0.16, 0.09)),
                            &Tf3::at_v(base + Vec3::Y * (0.75 + 0.33 * k as f32)).rotated(rot),
                        ),
                    );
                }
            }
        }
        self.put(ctx, &boards, m.white, tier.shadows > 0);
        self.put(ctx, &stripes, m.dark, false);
        // Marshal posts: a small white hut with an orange roof.
        let mut huts = Mesh3::new();
        let mut roofs = Mesh3::new();
        for (k, i) in (40..n).step_by(150).enumerate() {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let si = (side > 0.0) as usize;
            let l = side * (w2 + t.edge_w[i][si] + 2.2);
            let p = t.p[i] + Track::right(t.yaw[i]) * l;
            let rot = yaw_q(t.yaw[i]);
            merge(
                &mut huts,
                &placed(
                    &Mesh3::cuboid(v3(1.6, 2.2, 1.6)),
                    &Tf3::at_v(p + Vec3::Y * 1.1).rotated(rot),
                ),
            );
            merge(
                &mut roofs,
                &placed(
                    &Mesh3::cuboid(v3(1.8, 0.14, 1.8)),
                    &Tf3::at_v(p + Vec3::Y * 2.27).rotated(rot),
                ),
            );
        }
        self.put(ctx, &huts, m.white, tier.shadows > 0);
        self.put(ctx, &roofs, m.orange, false);
    }

    // ------------------------------------------------------------ the start

    fn start_area(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats, tier: &Tier) {
        let w2 = t.width / 2.0;
        let (_, y0) = t.frame(0.0);
        let rot = yaw_q(y0);
        // The gantry over the line, 6 m on.
        let mut g = Mesh3::new();
        for l in [-w2 - 1.2, w2 + 1.2] {
            merge(
                &mut g,
                &placed(
                    &Mesh3::cuboid(v3(0.5, 6.5, 0.5)),
                    &Tf3::at_v(t.at(6.0, l, 3.25)).rotated(rot),
                ),
            );
        }
        merge(
            &mut g,
            &placed(
                &Mesh3::cuboid(v3(t.width + 3.0, 0.9, 0.6)),
                &Tf3::at_v(t.at(6.0, 0.0, 5.8)).rotated(rot),
            ),
        );
        self.put(ctx, &g, m.steel, true);
        let housing = placed(
            &Mesh3::cuboid(v3(5.6, 1.0, 0.3)),
            &Tf3::at_v(t.at(5.6, 0.0, 5.0)).rotated(rot),
        );
        self.put(ctx, &housing, m.dark, false);
        self.light_on = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.08, 0.05), 9.0));
        self.light_off = pbr(ctx, Color::srgb(0.12, 0.02, 0.02), 0.3, 0.0);
        let lamp = ctx.mesh3d(&smooth(Mesh3::sphere(0.3, 12, 8)));
        for k in 0..5 {
            let p = t.at(5.42, -2.2 + 1.1 * k as f32, 5.0);
            self.gantry[k] = ctx.spawn3d(
                Some(lamp),
                Some(self.light_off),
                None,
                Tf3::at_v(p).scaled_xyz(v3(1.0, 1.0, 0.35)).rotated(rot),
            );
            self.nodes.push(self.gantry[k]);
        }
        self.lit = 0;
        // The flag marshal's chequered flag on the platform by the gantry.
        self.flag_pos = t.at(4.0, -(w2 + 3.0), 3.4);
        self.flag_yaw = y0;
        let mut flag = Mesh3::new();
        for a in 0..4 {
            for b in 0..3 {
                if (a + b) % 2 == 0 {
                    merge(
                        &mut flag,
                        &cube(
                            v3(0.0, 0.3 - b as f32 * 0.3, 0.2 + a as f32 * 0.3),
                            v3(0.02, 0.3, 0.3),
                        ),
                    );
                }
            }
        }
        let fm = ctx.mesh3d(&flag);
        self.flag = ctx.spawn3d(
            Some(fm),
            Some(m.dark),
            None,
            Tf3::at_v(self.flag_pos).rotated(rot),
        );
        let mut back = Mesh3::new();
        for a in 0..4 {
            for b in 0..3 {
                if (a + b) % 2 == 1 {
                    merge(
                        &mut back,
                        &cube(
                            v3(0.0, 0.3 - b as f32 * 0.3, 0.2 + a as f32 * 0.3),
                            v3(0.02, 0.3, 0.3),
                        ),
                    );
                }
            }
        }
        let bm = ctx.mesh3d(&back);
        ctx.spawn3d(Some(bm), Some(m.white), Some(self.flag), Tf3::IDENTITY);
        self.nodes.push(self.flag);
        let plat = placed(
            &Mesh3::cuboid(v3(2.2, 1.6, 2.2)),
            &Tf3::at_v(t.at(4.0, -(w2 + 3.2), 0.8)).rotated(rot),
        );
        self.put(ctx, &plat, m.white, true);
        // The pit wall (right) and the pit building behind it.
        let mut wall = Mesh3::new();
        let mut s = -90.0;
        while s < 30.0 {
            let (p, y) = t.frame(s);
            merge(
                &mut wall,
                &placed(
                    &Mesh3::cuboid(v3(0.6, 1.1, 6.05)),
                    &Tf3::at_v(p + Track::right(y) * (w2 + 3.3) + Vec3::Y * 0.55).rotated(yaw_q(y)),
                ),
            );
            s += 6.0;
        }
        self.put(ctx, &wall, m.barrier, true);
        let pb = t.at(-30.0, w2 + 17.0, 4.0);
        let pit_mat = pbr(ctx, Color::srgb(0.85, 0.86, 0.87), 0.5, 0.2);
        let pit = placed(
            &Mesh3::cuboid(v3(14.0, 8.0, 90.0)),
            &Tf3::at_v(pb).rotated(rot),
        );
        self.put(ctx, &pit, pit_mat, true);
        let band = placed(
            &Mesh3::cuboid(v3(14.2, 1.4, 90.2)),
            &Tf3::at_v(pb + Vec3::Y * 2.6).rotated(rot),
        );
        self.put(ctx, &band, m.glass, false);
        // Garage doors facing the pit lane.
        let mut doors = Mesh3::new();
        for k in 0..10 {
            let p = t.at(-30.0 - 40.0 + k as f32 * 9.0, w2 + 9.95, 1.6);
            merge(
                &mut doors,
                &placed(
                    &Mesh3::cuboid(v3(0.1, 3.2, 6.5)),
                    &Tf3::at_v(p).rotated(rot),
                ),
            );
        }
        self.put(ctx, &doors, m.dark, false);
        // Grandstands on the left, with their crowds.
        let stand_mat = pbr(ctx, Color::srgb(0.54, 0.55, 0.57), 0.8, 0.0);
        let roof_mat = pbr(ctx, Color::srgb(0.9, 0.9, 0.9), 0.4, 0.4);
        let mut stand = Mesh3::new();
        let mut roof = Mesh3::new();
        let rows = tier.crowd_rows;
        let fan_colors = [
            [0.85, 0.23, 0.23],
            [0.23, 0.42, 0.85],
            [0.91, 0.91, 0.91],
            [0.16, 0.16, 0.16],
            [0.91, 0.72, 0.23],
            [0.3, 0.6, 0.35],
        ];
        let mut fans: Vec<Vec<Tf3>> = vec![Vec::new(); fan_colors.len()];
        let mut seed = 12345u32;
        for s in [-60.0f32, -20.0, 20.0] {
            let (p0, y) = t.frame(s);
            let r = Track::right(y);
            let f = Track::forward(y);
            for row in 0..7 {
                let l = -(w2 + 7.0 + row as f32 * 0.9);
                merge(
                    &mut stand,
                    &placed(
                        &Mesh3::cuboid(v3(0.9, 0.55 + row as f32 * 0.55 + 0.6, 34.0)),
                        &Tf3::at_v(p0 + r * l + Vec3::Y * (0.55 + row as f32 * 0.55 + 0.6) * 0.5)
                            .rotated(yaw_q(y)),
                    ),
                );
                if row >= rows {
                    continue;
                }
                for k in 0..40 {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    if seed % 10 < 2 {
                        continue;
                    }
                    let along = -16.4 + k as f32 * 0.82;
                    let pos = p0 + r * l + f * along + Vec3::Y * (1.15 + row as f32 * 0.55);
                    let c = (seed / 10) as usize % fan_colors.len();
                    let sc = 0.9 + (seed % 7) as f32 * 0.03;
                    fans[c].push(
                        Tf3::at_v(pos)
                            .rotated(yaw_q(y + std::f32::consts::FRAC_PI_2))
                            .scaled(sc),
                    );
                }
            }
            merge(
                &mut roof,
                &placed(
                    &Mesh3::cuboid(v3(8.0, 0.3, 35.0)),
                    &Tf3::at_v(p0 + r * -(w2 + 10.5) + Vec3::Y * 6.4)
                        .rotated(yaw_q(y) * Quat::from_rotation_z(0.14)),
                ),
            );
            for k in [-16.0, 0.0, 16.0] {
                merge(
                    &mut roof,
                    &placed(
                        &Mesh3::cuboid(v3(0.25, 6.4, 0.25)),
                        &Tf3::at_v(p0 + r * -(w2 + 13.6) + f * k + Vec3::Y * 3.2).rotated(yaw_q(y)),
                    ),
                );
            }
        }
        self.put(ctx, &stand, stand_mat, true);
        self.put(ctx, &roof, roof_mat, true);
        // A fan: a body and a head (seated, facing the track).
        let mut fan = placed(&Mesh3::cuboid(v3(0.42, 0.62, 0.3)), &Tf3::at(0.0, 0.0, 0.0));
        merge(
            &mut fan,
            &placed(&Mesh3::sphere(0.13, 6, 4), &Tf3::at(0.0, 0.46, 0.0)),
        );
        let fan_m = ctx.mesh3d(&fan);
        let ft = tris(&fan);
        for (c, items) in fans.iter().enumerate() {
            let col = fan_colors[c];
            let mat = pbr(ctx, Color::srgb(col[0], col[1], col[2]), 0.8, 0.0);
            self.instances(ctx, fan_m, ft, mat, items, false);
        }
    }

    /// The racing line's three markers at every named corner: turn-in
    /// (yellow chevrons), apex (green, at the inside kerb), exit (white).
    fn markers(&mut self, ctx: &mut Ctx, t: &Track) {
        let mut chevron = Mesh3::new();
        // A flat chevron pointing forward (-Z), 1.6 wide.
        let pts = [
            v3(-0.8, 0.0, 0.35),
            v3(0.0, 0.0, -0.45),
            v3(0.8, 0.0, 0.35),
            v3(0.8, 0.0, 0.7),
            v3(0.0, 0.0, -0.1),
            v3(-0.8, 0.0, 0.7),
        ];
        let ids: Vec<u32> = pts
            .iter()
            .map(|&p| add(&mut chevron, p, Vec2::ZERO))
            .collect();
        quad(&mut chevron, ids[0], ids[5], ids[4], ids[1]);
        quad(&mut chevron, ids[1], ids[4], ids[3], ids[2]);
        for tr in chevron.idx.chunks_exact_mut(3) {
            let [a, b, c] = [tr[0], tr[1], tr[2]].map(|i| Vec3::from(chevron.pos[i as usize]));
            if (b - a).cross(c - a).y < 0.0 {
                tr.swap(1, 2);
            }
        }
        let chevron = flat(&chevron);
        let cm = ctx.mesh3d(&chevron);
        let mk = |ctx: &mut Ctx, c: Color, e: f32| {
            let l = c.to_linear_array();
            // Painted on the road in its own colour (lit, so it sits in
            // the scene), with a touch of glow so it reads from afar.
            ctx.material3d(&Pbr {
                base: Color::linear_rgba(l[0], l[1], l[2], 0.9),
                emissive: Vec3::new(l[0], l[1], l[2]) * e * 0.35,
                roughness: 0.6,
                alpha: Alpha::Blend,
                ..Pbr::default()
            })
        };
        let mats = [
            mk(ctx, Color::srgb(1.0, 0.8, 0.15), 1.1),
            mk(ctx, Color::srgb(0.2, 0.86, 0.45), 1.1),
            mk(ctx, Color::srgb(0.95, 0.95, 0.95), 0.8),
        ];
        let mut items: [Vec<Tf3>; 3] = Default::default();
        for c in &t.corners {
            for (k, idx) in [c.turn_in, c.apex, c.exit].into_iter().enumerate() {
                let s = t.s_of(idx);
                let inside = if c.left { -1.0 } else { 1.0 };
                let l = if k == 1 {
                    (t.lat[idx] + inside * 0.8).clamp(-t.width / 2.0 + 0.9, t.width / 2.0 - 0.9)
                } else {
                    t.lat[idx]
                };
                for j in 0..3 {
                    // (Laid on from the marker point: the first chevron
                    // is the point the cue is timed to.)
                    let ss = s + 1.7 * j as f32;
                    let (_, y) = t.frame(ss);
                    items[k].push(Tf3::at_v(t.at(ss, l, 0.03)).rotated(yaw_q(y)));
                }
            }
        }
        for k in 0..3 {
            self.instances(ctx, cm, tris(&chevron), mats[k], &items[k], false);
        }
    }

    // ------------------------------------------------------------ settings

    fn harbour(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats, tier: &Tier) {
        // The sea, and the quays standing out of it.
        // Glossy where there are real shadows (the desktop); on the phone
        // tiers a cheap unlit sea with the sky's colour mixed in.
        let sea = if tier.shadows > 0 {
            ctx.material3d(&Pbr {
                base: Color::srgb(0.05, 0.17, 0.25),
                roughness: 0.06,
                metallic: 0.0,
                reflectance: 0.9,
                ..Pbr::default()
            })
        } else {
            ctx.material3d(&Pbr {
                base: Color::srgb(0.16, 0.3, 0.42),
                unlit: true,
                ..Pbr::default()
            })
        };
        let water = placed(&Mesh3::plane(3000.0, 3000.0), &Tf3::at(0.0, -1.3, 0.0));
        self.put(ctx, &water, sea, false);
        let mut quay = Mesh3::new();
        for (x0, x1, z0, z1) in [
            (-280.0f32, 280.0f32, -16.0f32, 12.0f32),
            (-280.0, -60.0, 12.0, 240.0),
            (150.0, 280.0, 12.0, 240.0),
            (-60.0, 150.0, 56.0, 240.0),
        ] {
            let mut b = Mesh3::cuboid(v3(x1 - x0, 2.0, z1 - z0));
            for (p, uv) in b.pos.iter_mut().zip(b.uv.iter_mut()) {
                *uv = [p[0] * 0.08 + p[1] * 0.1, p[2] * 0.08];
            }
            merge(
                &mut quay,
                &moved(b, v3((x0 + x1) / 2.0, -1.03, (z0 + z1) / 2.0)),
            );
        }
        // (uv recomputed in world units for the concrete.)
        for (p, uv) in quay.pos.iter().zip(quay.uv.iter_mut()) {
            *uv = [(p[0] + p[1]) * 0.08, (p[2] + p[1]) * 0.08];
        }
        self.put(ctx, &quay, m.ground, false);
        let mut rng = 4u32;
        let mut rnd = move || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng % 10_000) as f32 / 10_000.0
        };
        // Yachts in the basin and along the outer quay.
        let hull_mat = pbr(ctx, Color::srgb(0.95, 0.95, 0.94), 0.3, 0.0);
        let navy = pbr(ctx, Color::srgb(0.11, 0.16, 0.27), 0.4, 0.0);
        let mut hulls = Mesh3::new();
        let mut trim = Mesh3::new();
        let mut masts = Mesh3::new();
        let mut boats: Vec<(f32, f32, f32, f32)> = Vec::new();
        for k in 0..14 {
            boats.push((
                -50.0 + k as f32 * 14.0,
                22.0 + (k % 2) as f32 * 18.0,
                std::f32::consts::FRAC_PI_2 + (rnd() - 0.5) * 0.2,
                0.8 + rnd() * 0.4,
            ));
        }
        for k in 0..10 {
            boats.push((
                -180.0 + k as f32 * 26.0,
                -30.0 - (k % 3) as f32 * 6.0,
                (rnd() - 0.5) * 0.35,
                0.9 + rnd() * 0.6,
            ));
        }
        for (x, z, yaw, s) in boats {
            let tf = |p: Vec3| {
                Tf3::at(x, -1.3, z)
                    .rotated(Quat::from_rotation_y(yaw))
                    .scaled(s)
                    .matrix()
                    .transform_point3(p)
            };
            let base = Tf3::at(x, -1.3, z)
                .rotated(Quat::from_rotation_y(yaw))
                .scaled(s);
            let mut hull = Mesh3::sphere(1.0, 14, 8);
            for p in hull.pos.iter_mut() {
                let q = Vec3::from(*p);
                let y = if q.y < 0.0 { q.y * 0.5 } else { q.y * 0.35 };
                *p = v3(
                    q.x * 1.3,
                    y + 0.8,
                    q.z * 5.5 * (1.0 - 0.25 * (q.z.max(0.0))),
                )
                .to_array();
            }
            hull.compute_normals();
            merge(&mut hulls, &placed(&hull, &base));
            merge(
                &mut hulls,
                &placed(
                    &Mesh3::cuboid(v3(1.9, 1.1, 4.0)),
                    &Tf3 {
                        pos: tf(v3(0.0, 1.5, 0.6)),
                        ..base
                    },
                ),
            );
            merge(
                &mut trim,
                &placed(
                    &Mesh3::cuboid(v3(1.95, 0.35, 3.2)),
                    &Tf3 {
                        pos: tf(v3(0.0, 1.85, 0.6)),
                        ..base
                    },
                ),
            );
            merge(
                &mut masts,
                &placed(
                    &Mesh3::cylinder(0.07, 10.0, 6),
                    &Tf3 {
                        pos: tf(v3(0.0, 1.3, -1.2)),
                        ..base
                    },
                ),
            );
        }
        self.put(ctx, &hulls, hull_mat, tier.shadows > 0);
        self.put(ctx, &trim, navy, false);
        self.put(ctx, &masts, m.steel, false);
        // The old town and the fish market: rows of houses with windows.
        let walls = [
            [0.91, 0.85, 0.72],
            [0.85, 0.66, 0.53],
            [0.72, 0.78, 0.78],
            [0.94, 0.93, 0.89],
            [0.8, 0.72, 0.6],
        ];
        let mut by_wall: Vec<Mesh3> = vec![Mesh3::new(); walls.len()];
        let mut roofs = Mesh3::new();
        let mut windows = Mesh3::new();
        let mut house =
            |x: f32, z: f32, w: f32, h: f32, dd: f32, c: usize, by_wall: &mut Vec<Mesh3>| {
                merge(&mut by_wall[c], &cube(v3(x, h / 2.0, z), v3(w, h, dd)));
                let mut roof = frustum(w.max(dd) * 0.72, 0.0, 2.4, 4, false);
                roof = placed(
                    &roof,
                    &Tf3::at(x, h, z)
                        .rotated(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4))
                        .scaled_xyz(v3(w / w.max(dd), 1.0, dd / w.max(dd))),
                );
                merge(&mut roofs, &roof);
                let cols = ((w - 1.5) / 2.2).max(1.0) as i32;
                let rows = ((h - 2.0) / 3.0).max(1.0) as i32;
                for a in 0..cols {
                    for b in 0..rows {
                        for face in [-1.0, 1.0] {
                            merge(
                                &mut windows,
                                &cube(
                                    v3(
                                        x - w / 2.0 + 1.3 + a as f32 * 2.2,
                                        2.2 + b as f32 * 3.0,
                                        z + face * (dd / 2.0 + 0.02),
                                    ),
                                    v3(0.9, 1.3, 0.06),
                                ),
                            );
                        }
                    }
                }
            };
        for k in 0..14 {
            house(
                -200.0 + k as f32 * 11.5,
                150.0 + (k % 3) as f32 * 4.0,
                10.0,
                10.0 + ((k * 7) % 4) as f32 * 3.0,
                10.0,
                k % 5,
                &mut by_wall,
            );
        }
        for k in 0..8 {
            house(
                -215.0 - (k % 2) as f32 * 4.0,
                130.0 - k as f32 * 13.0,
                11.0,
                12.0 + ((k * 5) % 3) as f32 * 3.0,
                11.0,
                (k + 2) % 5,
                &mut by_wall,
            );
        }
        for k in 0..5 {
            house(
                -40.0 + k as f32 * 13.0,
                132.0,
                12.0,
                7.0,
                18.0,
                3,
                &mut by_wall,
            );
        }
        for k in 0..6 {
            house(
                200.0 + (k % 2) as f32 * 14.0,
                90.0 + k as f32 * 18.0,
                12.0,
                9.0 + (k % 3) as f32 * 4.0,
                12.0,
                (k + 1) % 5,
                &mut by_wall,
            );
        }
        for (c, mesh) in by_wall.iter().enumerate() {
            let col = walls[c];
            let mat = pbr(ctx, Color::srgb(col[0], col[1], col[2]), 0.85, 0.0);
            self.put(ctx, mesh, mat, tier.shadows > 0);
        }
        let roof_mat = pbr(ctx, Color::srgb(0.66, 0.29, 0.2), 0.8, 0.0);
        self.put(ctx, &roofs, roof_mat, false);
        self.put(ctx, &windows, m.glass, false);
        // Cranes and containers on the breakwater side.
        let crane_mat = pbr(ctx, Color::srgb(0.88, 0.63, 0.13), 0.5, 0.4);
        let mut cranes = Mesh3::new();
        for x in [70.0f32, 115.0] {
            for dx in [0.0, 10.0] {
                for dz in [0.0, 8.0] {
                    merge(
                        &mut cranes,
                        &cube(v3(x + dx, 17.0, 100.0 + dz), v3(1.2, 34.0, 1.2)),
                    );
                }
            }
            merge(
                &mut cranes,
                &cube(v3(x + 5.0, 34.5, 98.0), v3(3.0, 2.2, 44.0)),
            );
            merge(
                &mut cranes,
                &cube(v3(x + 5.0, 30.0, 104.0), v3(12.0, 1.0, 1.0)),
            );
            merge(
                &mut cranes,
                &cube(v3(x + 5.0, 30.0, 96.0), v3(12.0, 1.0, 1.0)),
            );
            merge(
                &mut cranes,
                &cube(v3(x + 5.0, 38.0, 104.0), v3(4.0, 6.0, 6.0)),
            );
        }
        self.put(ctx, &cranes, crane_mat, tier.shadows > 0);
        let cont = [
            [0.16, 0.35, 0.54],
            [0.72, 0.23, 0.16],
            [0.23, 0.48, 0.29],
            [0.85, 0.85, 0.82],
        ];
        let mut cm: Vec<Mesh3> = vec![Mesh3::new(); cont.len()];
        for k in 0..30 {
            let c = (k * 7 + k / 6) % cont.len();
            merge(
                &mut cm[c],
                &cube(
                    v3(
                        30.0 + (k % 6) as f32 * 13.0,
                        1.3 + (k / 6 % 3) as f32 * 2.6,
                        116.0 + (k / 18) as f32 * 3.0,
                    ),
                    v3(12.0, 2.6, 2.5),
                ),
            );
        }
        for (c, mesh) in cm.iter().enumerate() {
            let col = cont[c];
            let mat = pbr(ctx, Color::srgb(col[0], col[1], col[2]), 0.6, 0.3);
            self.put(ctx, mesh, mat, tier.shadows > 0);
        }
        // The lighthouse at the Breakwater Hairpin.
        let lh = v3(214.0, 0.0, 28.0);
        let white = pbr(ctx, Color::srgb(0.96, 0.96, 0.95), 0.4, 0.0);
        let red = pbr(ctx, Color::srgb(0.78, 0.17, 0.14), 0.5, 0.0);
        self.put(
            ctx,
            &moved(smooth(frustum(2.4, 1.7, 18.0, 20, true)), lh),
            white,
            true,
        );
        let mut bands = Mesh3::new();
        for h in [4.0f32, 10.0] {
            merge(
                &mut bands,
                &moved(
                    smooth(frustum(
                        2.42 - h * 0.039,
                        2.42 - (h + 2.5) * 0.039,
                        2.5,
                        20,
                        false,
                    )),
                    lh + Vec3::Y * h,
                ),
            );
        }
        merge(
            &mut bands,
            &moved(
                smooth(frustum(1.8, 0.0, 1.6, 16, false)),
                lh + Vec3::Y * 20.0,
            ),
        );
        merge(
            &mut bands,
            &moved(cube(Vec3::ZERO, v3(4.4, 0.25, 4.4)), lh + Vec3::Y * 18.1),
        );
        self.put(ctx, &bands, red, false);
        let lamp = ctx.material3d(&Pbr::glow(Color::srgb(1.0, 0.95, 0.75), 3.0));
        self.put(
            ctx,
            &moved(Mesh3::cylinder(1.3, 2.0, 16), lh + Vec3::Y * 18.0),
            lamp,
            false,
        );
        let _ = t;
    }

    fn trees(
        &mut self,
        ctx: &mut Ctx,
        t: &Track,
        tier: &Tier,
        pine: bool,
        every: usize,
        near: f32,
        far: f32,
        seed: u32,
        height: &dyn Fn(Vec3) -> f32,
    ) {
        let mut rng = seed;
        let mut rnd = move || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng % 10_000) as f32 / 10_000.0
        };
        let w2 = t.width / 2.0;
        let mut items = Vec::new();
        let step = (every as f32 / t.ds).max(1.0) as usize;
        for i in (0..t.n).step_by(step) {
            for side in [-1.0f32, 1.0] {
                // (Clear of the start area's stands and pits.)
                let s = t.s_of(i);
                if !(30.0..t.length - 95.0).contains(&s) {
                    continue;
                }
                let si = (side > 0.0) as usize;
                let l = side * (w2 + t.edge_w[i][si] + near + rnd() * (far - near));
                if rnd() > tier.trees {
                    continue;
                }
                let mut p = t.p[i] + Track::right(t.yaw[i]) * l;
                // Never on the road elsewhere (a closer stretch of track).
                let clear =
                    t.p.iter()
                        .step_by(4)
                        .all(|q| (v3(q.x, 0.0, q.z) - v3(p.x, 0.0, p.z)).length() > w2 + 6.0);
                if !clear {
                    continue;
                }
                p.y = height(p);
                items.push(
                    Tf3::at_v(p)
                        .rotated(Quat::from_rotation_y(rnd() * std::f32::consts::TAU))
                        .scaled(0.9 + rnd() * 0.7),
                );
            }
        }
        let bark = pbr(ctx, Color::srgb(0.23, 0.17, 0.12), 0.9, 0.0);
        if pine {
            let trunk = Mesh3::cylinder(0.25, 4.0, 6);
            let mut crown = Mesh3::new();
            for (r, h, y) in [(2.4, 5.0, 2.5), (1.8, 4.2, 5.5), (1.1, 3.4, 8.2)] {
                merge(
                    &mut crown,
                    &moved(smooth(frustum(r, 0.0, h, 9, false)), v3(0.0, y, 0.0)),
                );
            }
            let (tm, cm) = (ctx.mesh3d(&trunk), ctx.mesh3d(&crown));
            let leaf = pbr(ctx, Color::srgb(0.12, 0.22, 0.15), 0.9, 0.0);
            self.instances(ctx, tm, tris(&trunk), bark, &items, false);
            self.instances(ctx, cm, tris(&crown), leaf, &items, tier.shadows > 0);
        } else {
            let trunk = Mesh3::cylinder(0.35, 4.5, 6);
            let mut crown = Mesh3::new();
            let mut r2 = 7u32;
            for (r, p) in [
                (3.6, v3(0.0, 6.6, 0.0)),
                (2.6, v3(1.8, 8.0, 0.6)),
                (2.4, v3(-1.6, 7.6, -0.8)),
                (2.2, v3(0.3, 8.6, -1.6)),
            ] {
                let mut s = Mesh3::sphere(r, 8, 6);
                for q in s.pos.iter_mut() {
                    r2 ^= r2 << 13;
                    r2 ^= r2 >> 17;
                    r2 ^= r2 << 5;
                    let j = 1.0 + ((r2 % 100) as f32 / 100.0 - 0.5) * 0.22;
                    *q = (Vec3::from(*q) * v3(1.1 * j, 0.85 * j, 1.1 * j) + p).to_array();
                }
                s.compute_normals();
                merge(&mut crown, &s);
            }
            let (tm, cm) = (ctx.mesh3d(&trunk), ctx.mesh3d(&crown));
            let half = items.len() / 2;
            let leaf = [
                pbr(ctx, Color::srgb(0.24, 0.35, 0.16), 0.9, 0.0),
                pbr(ctx, Color::srgb(0.34, 0.44, 0.18), 0.9, 0.0),
            ];
            self.instances(ctx, tm, tris(&trunk), bark, &items, false);
            self.instances(
                ctx,
                cm,
                tris(&crown),
                leaf[0],
                &items[..half],
                tier.shadows > 0,
            );
            self.instances(
                ctx,
                cm,
                tris(&crown),
                leaf[1],
                &items[half..],
                tier.shadows > 0,
            );
        }
    }

    fn parkland(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats, tier: &Tier) {
        let mut ground = placed(&Mesh3::plane(2400.0, 2400.0), &Tf3::at(20.0, -0.06, 100.0));
        for (p, uv) in ground.pos.iter().zip(ground.uv.iter_mut()) {
            *uv = [p[0] * 0.05, p[2] * 0.05];
        }
        self.put(ctx, &ground, m.ground, false);
        // The lake in the infield, by the double-apex.
        let lake = if tier.shadows > 0 {
            ctx.material3d(&Pbr {
                base: Color::srgb(0.1, 0.19, 0.25),
                roughness: 0.05,
                reflectance: 0.9,
                ..Pbr::default()
            })
        } else {
            ctx.material3d(&Pbr {
                base: Color::srgb(0.2, 0.3, 0.36),
                unlit: true,
                ..Pbr::default()
            })
        };
        let mut disc = Mesh3::cylinder(1.0, 0.02, 40);
        for p in disc.pos.iter_mut() {
            *p = v3(p[0] * 48.0, p[1], p[2] * 26.0).to_array();
        }
        self.put(ctx, &moved(disc, v3(40.0, -0.05, 150.0)), lake, false);
        let mut reeds = Mesh3::new();
        for k in 0..60 {
            let a = k as f32 / 60.0 * std::f32::consts::TAU;
            merge(
                &mut reeds,
                &cube(
                    v3(40.0 + a.cos() * 48.5, 0.4, 150.0 + a.sin() * 26.5),
                    v3(0.6, 0.8, 0.6),
                ),
            );
        }
        let reed = pbr(ctx, Color::srgb(0.4, 0.45, 0.22), 0.9, 0.0);
        self.put(ctx, &reeds, reed, false);
        self.trees(ctx, t, tier, false, 9, 11.0, 50.0, 2, &|_| 0.0);
        self.trees(ctx, t, tier, false, 14, 50.0, 120.0, 9, &|_| 0.0);
    }

    fn ridge(&mut self, ctx: &mut Ctx, t: &Track, m: &Mats, tier: &Tier) {
        // Hills shaped round the climbing road: the ground follows the
        // road's height near it and rises into ridged hills away from it.
        let size = 900.0;
        let res = 120usize;
        let c = v3(40.0, 0.0, 70.0);
        let samples: Vec<Vec3> = t.p.iter().step_by(3).copied().collect();
        let w2 = t.width / 2.0;
        let noise = |x: f32, z: f32| {
            let mut h = 0.0;
            let mut a = 1.0;
            let mut f = 0.006;
            for o in 0..5 {
                let n = ((x * f + o as f32 * 1.7).sin() * (z * f * 1.3 - o as f32).cos()
                    + (x * f * 0.7 - z * f * 1.1 + o as f32).sin())
                    * 0.5;
                h += (1.0 - n.abs()) * a;
                a *= 0.5;
                f *= 2.1;
            }
            h
        };
        let height = |x: f32, z: f32| {
            let mut best = f32::MAX;
            let mut hy = 0.0;
            for q in &samples {
                let d = (q.x - x).powi(2) + (q.z - z).powi(2);
                if d < best {
                    best = d;
                    hy = q.y;
                }
            }
            let d = best.sqrt();
            let hill = noise(x, z) * 34.0 - 8.0;
            let k = ((d - w2 - 14.0) / 60.0).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            (hy - 0.08) * (1.0 - k) + (hy + hill.max(-4.0)) * k
        };
        let mut g = Mesh3::new();
        for j in 0..=res {
            for i in 0..=res {
                let x = c.x - size / 2.0 + size * i as f32 / res as f32;
                let z = c.z - size / 2.0 + size * j as f32 / res as f32;
                let y = height(x, z);
                g.vertex(
                    v3(x, y, z),
                    Vec3::Y,
                    Some(Vec2::new(x * 0.05, z * 0.05)),
                    None,
                );
            }
        }
        let w = res as u32 + 1;
        for j in 0..res as u32 {
            for i in 0..res as u32 {
                let a = j * w + i;
                g.idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
            }
        }
        g.compute_normals();
        self.put(ctx, &g, m.ground, false);
        // The quarry face beside the hairpin.
        if let Some(cq) = t.corners.iter().find(|c| c.signature) {
            let i = cq.apex;
            let out = if cq.left { 1.0 } else { -1.0 };
            let rock = pbr(ctx, Color::srgb(0.42, 0.41, 0.39), 0.9, 0.0);
            let mut face = Mesh3::new();
            let mut r = 3u32;
            for k in 0..14 {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                let s = t.s_of(i) - 40.0 + k as f32 * 6.0;
                let (p, y) = t.frame(s);
                let base =
                    p + Track::right(y) * out * (w2 + t.runoff(s, out) + 9.0 + (r % 5) as f32);
                let h = 8.0 + (r % 9) as f32;
                merge(
                    &mut face,
                    &placed(
                        &Mesh3::cuboid(v3(5.0 + (r % 3) as f32, h, 7.0)),
                        &Tf3::at_v(base + Vec3::Y * (h / 2.0 - 1.0))
                            .rotated(Quat::from_rotation_y(y + (r % 7) as f32 * 0.1)),
                    ),
                );
            }
            self.put(ctx, &flat(&face), rock, tier.shadows > 0);
        }
        let hf = |p: Vec3| height(p.x, p.z) - 0.1;
        self.trees(ctx, t, tier, true, 6, 5.0, 30.0, 3, &hf);
        self.trees(ctx, t, tier, true, 12, 30.0, 90.0, 5, &hf);
        // Rain: thin streaks kept round the camera.
        let streak = Mesh3::quad(0.012, 0.55);
        let sm = ctx.mesh3d(&streak);
        let mat = ctx.material3d(&Pbr {
            base: Color::srgba(0.78, 0.83, 0.9, 0.32),
            unlit: true,
            double_sided: true,
            alpha: Alpha::Blend,
            ..Pbr::default()
        });
        let count = tier.rain;
        let mut rr = 11u32;
        let items: Vec<Tf3> = (0..count)
            .map(|_| {
                let mut f = || {
                    rr ^= rr << 13;
                    rr ^= rr >> 17;
                    rr ^= rr << 5;
                    (rr % 10_000) as f32 / 10_000.0
                };
                Tf3::at((f() - 0.5) * 30.0, f() * 9.0, -f() * 26.0)
                    .rotated(Quat::from_rotation_z(0.08))
            })
            .collect();
        let node = ctx.instances3d(
            sm,
            mat,
            None,
            &items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.nodes.push(node);
        self.rain = Some((node, items));
    }

    fn sky(&mut self, ctx: &mut Ctx) {
        let th = self.theme;
        let mut dome = Mesh3::sphere(1800.0, 24, 14);
        let (top, hor) = (
            th.sky_top.to_linear_array(),
            th.sky_horizon.to_linear_array(),
        );
        dome.col = dome
            .pos
            .iter()
            .map(|p| {
                let y = (p[1] / 1800.0).max(0.0);
                let k = y.powf(0.6);
                [
                    hor[0] + (top[0] - hor[0]) * k,
                    hor[1] + (top[1] - hor[1]) * k,
                    hor[2] + (top[2] - hor[2]) * k,
                    1.0,
                ]
            })
            .collect();
        for tr in dome.idx.chunks_exact_mut(3) {
            tr.swap(1, 2);
        }
        let mat = ctx.material3d(&Pbr {
            base: Color::WHITE,
            unlit: true,
            fog: false,
            double_sided: true,
            ..Pbr::default()
        });
        let id = ctx.mesh3d(&dome);
        let n = ctx.spawn3d_with(
            Some(id),
            Some(mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        self.nodes.push(n);
        self.lights.push(n);
        if !th.wet {
            let sun_mat = ctx.material3d(&Pbr {
                fog: false,
                ..Pbr::glow(th.sun, 6.0)
            });
            let disc = ctx.mesh3d(&Mesh3::sphere(30.0, 12, 8));
            let n = ctx.spawn3d_with(
                Some(disc),
                Some(sun_mat),
                None,
                Tf3::at_v(th.sun_dir * 1500.0),
                op::NODEF_VISIBLE | op::NODEF_NO_CULL,
                1,
            );
            self.nodes.push(n);
        }
    }

    // ------------------------------------------------------------ per frame

    /// The start lights: `n` of five lit.
    pub fn set_lights(&mut self, ctx: &mut Ctx, n: usize) {
        if n == self.lit {
            return;
        }
        self.lit = n;
        for k in 0..5 {
            ctx.set_mesh3d(
                self.gantry[k],
                None,
                Some(if k < n { self.light_on } else { self.light_off }),
            );
        }
    }

    /// The chequered flag: still (furled, low) or waving.
    pub fn wave_flag(&mut self, ctx: &mut Ctx, time: f32, waving: bool) {
        let a = if waving {
            (time * 6.0).sin() * 0.55
        } else {
            -1.2
        };
        let rot = yaw_q(self.flag_yaw)
            * Quat::from_rotation_z(a)
            * Quat::from_rotation_x(if waving {
                (time * 3.0).cos() * 0.2
            } else {
                0.0
            });
        ctx.set_transform3d(self.flag, Tf3::at_v(self.flag_pos).rotated(rot));
    }

    /// Rain round the camera (it falls through a box in front of it).
    pub fn rain(&mut self, ctx: &mut Ctx, cam: Vec3, yaw: f32, time: f32) {
        let Some((node, base)) = self.rain.as_ref() else {
            return;
        };
        let fwd = Track::forward(yaw);
        let right = Track::right(yaw);
        let items: Vec<Tf3> = base
            .iter()
            .enumerate()
            .map(|(k, b)| {
                let fall = (b.pos.y - time * 9.0 - k as f32 * 0.37).rem_euclid(9.0);
                let p = cam + right * b.pos.x + fwd * (-b.pos.z + 1.0) + Vec3::Y * (fall - 3.0);
                Tf3 {
                    pos: p,
                    rot: Quat::from_rotation_y(yaw) * b.rot,
                    scale: Vec3::ONE,
                }
            })
            .collect();
        ctx.set_instances3d(*node, 0, &items);
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        for n in self.nodes {
            ctx.despawn(n);
        }
        if let Some(s) = self.sun {
            ctx.despawn(s);
        }
    }
}
