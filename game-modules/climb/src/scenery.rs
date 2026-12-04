//! The levels' places: the training gym (from the style pick's #6) and
//! Granite Gold (#1), built for a pitch whose face ends at `top`.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, Node, Vec2, mix};

use crate::geo::*;
use crate::shaders;

pub fn c(hex: u32) -> Color {
    Color::srgb(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
    )
}

pub fn lin(col: Color) -> [f32; 4] {
    col.to_linear_array()
}

pub fn rgbw(col: Color, w: f32) -> [f32; 4] {
    let a = col.to_linear_array();
    [a[0], a[1], a[2], w]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Training,
    Granite,
    SeaCliff,
    Karst,
}

/// A rest ledge: a shelf across the lanes (x -3.2..3.2) whose flat top is
/// at the given height, standing this far out from the face (m).
pub const LEDGE_OUT: f32 = 0.55;

/// What a level's place gives the game.
pub struct Place {
    pub wall: Wall,
    /// The face ends here (over it: the top), or the gym's wall's height.
    pub top: f32,
    /// A top to stand on (outdoors) or not (the gym: lowered off).
    pub summit: bool,
    /// Hold materials: by kind for the hands, the feet; the rock's own.
    pub rock: MaterialId,
    pub hold_mats: Vec<MaterialId>,
    pub foot_mat: MaterialId,
    pub natural: bool,
}

pub struct Env<'a> {
    pub ctx: &'a mut Ctx,
}

impl Env<'_> {
    pub fn pbr(&mut self, base: Color, rough: f32) -> MaterialId {
        self.ctx.material3d(&Pbr {
            base,
            roughness: rough,
            ..Pbr::default()
        })
    }
    pub fn vcol(&mut self, rough: f32) -> MaterialId {
        self.ctx.material3d(&Pbr {
            base: Color::WHITE,
            roughness: rough,
            ..Pbr::default()
        })
    }
    pub fn glow(&mut self, col: Color, k: f32) -> MaterialId {
        self.ctx.material3d(&Pbr::glow(col, k))
    }
    pub fn shader(
        &mut self,
        src: &str,
        params: &[[f32; 4]],
        alpha: Alpha,
        depth_write: bool,
        fog: bool,
        double: bool,
    ) -> MaterialId {
        self.ctx.shader_material(&ShaderMat {
            alpha,
            depth_write,
            fog,
            double_sided: double,
            params,
            ..ShaderMat::new(ShaderSrc::Inline(src))
        })
    }
    pub fn put(&mut self, m: &Mesh3, mat: MaterialId, t: Tf3) -> Node {
        let id = self.ctx.mesh3d(m);
        self.ctx.spawn3d(Some(id), Some(mat), None, t)
    }
    fn sky(
        &mut self,
        bottom: Color,
        horizon: Color,
        top: Color,
        sun: Vec3,
        glow: Color,
        power: f32,
    ) {
        let m = sky(bottom, horizon, top, sun, glow, power);
        let mat = self.ctx.material3d(&Pbr {
            base: Color::WHITE,
            unlit: true,
            fog: false,
            double_sided: true,
            ..Pbr::default()
        });
        let id = self.ctx.mesh3d(&m);
        self.ctx.spawn3d_with(
            Some(id),
            Some(mat),
            None,
            Tf3::IDENTITY.scaled(900.0),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
    }
    pub fn scatter(&mut self, mesh: &Mesh3, mat: MaterialId, items: &[Tf3], shadows: bool) -> Node {
        let id = self.ctx.mesh3d(mesh);
        self.ctx.instances3d(
            id,
            mat,
            None,
            items,
            if shadows {
                op::NODEF_DEFAULT
            } else {
                op::NODEF_VISIBLE
            },
            1,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn rock_mat(
    env: &mut Env,
    grain: (f32, f32),
    lichen: (Color, f32),
    bump: f32,
    streak: (Color, f32),
    rough: f32,
    speckle: f32,
    coat: (Color, f32),
) -> MaterialId {
    let p = [
        [grain.0, grain.1, lichen.1, bump],
        rgbw(lichen.0, 0.0),
        rgbw(streak.0, streak.1),
        [rough, speckle, 0.0, 0.0],
        rgbw(coat.0, coat.1),
        rgbw(Color::BLACK, 0.0),
    ];
    env.shader(shaders::ROCK, &p, Alpha::Opaque, true, true, false)
}

/// The sun's shadow cascades: two on the desktop; none on a phone, as the
/// other 3D games' phone tiers (S10e, granite, two climbers: 23.9 fps
/// with two cascades, 25.6 with one, 29.7 with none, GPU 99% -> 71-87%).
/// `shadows=0..2` overrides it (measuring).
pub const PHONE_CASCADES: u8 = 0;

fn sun_cascades(ctx: &Ctx) -> u8 {
    match ctx.arg("shadows").and_then(|s| s.parse::<u8>().ok()) {
        Some(n) => n.min(2),
        None if ctx.phone() => PHONE_CASCADES,
        None => 2,
    }
}

/// sky=<k> (desktop renders only, for the launcher card; never in play,
/// zero on a phone): Granite's sky that much deeper blue overhead, 0..2.
fn sky_depth(ctx: &Ctx) -> f32 {
    if ctx.phone() {
        return 0.0;
    }
    ctx.arg("sky")
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, 2.0)
}

fn look(
    ctx: &mut Ctx,
    clear: Color,
    ambient: (Color, f32),
    sun: (Color, f32, Vec3),
    fog: Fog,
    sun_fog: Option<(Color, f32)>,
    post: Post,
    grade: Grade,
    render_scale: f32,
) {
    ctx.scene3d(&Scene3d {
        msaa: 1,
        render_scale,
        sharpen: 0.35,
        clear,
    });
    ctx.ambient3d(ambient.0, ambient.1);
    ctx.fog3d(&fog, sun_fog);
    ctx.post3d(&post);
    ctx.grade3d(&grade);
    let mut l = Light::sun(sun.0, sun.1, sun_cascades(ctx));
    l.shadow_distance = 16.0;
    ctx.light3d(&l, None, Tf3::looking_dir(sun.2));
}

/// The training gym: bright panels, coloured bolt-ons, thick mats.
pub fn gym(ctx: &mut Ctx, top: f32, render_scale: f32, _ledges: &[f32]) -> Place {
    let to_sun = Vec3::new(0.3, 0.8, 0.5).normalize();
    look(
        ctx,
        c(0xdfe4ea),
        (c(0xf2f0ea), 720.0),
        (c(0xffffff), 4_000.0, -to_sun),
        Fog::Linear {
            color: c(0xe4e6ea),
            start: 20.0,
            end: 120.0,
        },
        None,
        Post {
            bloom: 0.1,
            exposure_ev: 0.25,
            ..Post::default()
        },
        Grade {
            saturation: 1.1,
            contrast: 1.04,
            vignette: 0.25,
            vignette_softness: 0.55,
            ..Grade::default()
        },
        render_scale,
    );
    let mut env = Env { ctx };
    let wall = Wall {
        amp: 0.0,
        freq: 0.3,
        seed: 1,
        lean: 0.03,
        bulge: 0.0,
        curve: 0.0,
        calm: 0.0,
        ridged: 0.0,
        ..Wall::default()
    };
    let height = top + 1.4;
    let panel = env.shader(
        shaders::PANEL,
        &[lin(c(0xe8e5de)), [0.45, 0.7, 1.22, 0.2]],
        Alpha::Opaque,
        true,
        true,
        false,
    );
    env.put(
        &wall_mesh(
            &wall,
            -7.0,
            7.0,
            -0.6,
            height,
            14,
            18,
            1.5,
            true,
            &|_, _| Color::WHITE,
        ),
        panel,
        Tf3::IDENTITY,
    );
    // Side walls in other colours, angled; the floor and the mats.
    let side_a = env.shader(
        shaders::PANEL,
        &[lin(c(0x3c4558)), [0.4, 0.6, 1.22, 0.2]],
        Alpha::Opaque,
        true,
        true,
        false,
    );
    let side_b = env.shader(
        shaders::PANEL,
        &[lin(c(0xf2c14e)), [0.3, 0.5, 1.22, 0.2]],
        Alpha::Opaque,
        true,
        true,
        false,
    );
    let flat = Wall {
        amp: 0.0,
        lean: 0.08,
        curve: 0.0,
        calm: 0.0,
        ..Wall::default()
    };
    let sm = wall_mesh(&flat, -4.0, 4.0, -0.6, height, 8, 10, 1.5, true, &|_, _| {
        Color::WHITE
    });
    env.put(
        &sm,
        side_a,
        Tf3::at(-10.5, 0.0, 2.4).rotated(Quat::from_rotation_y(0.75)),
    );
    env.put(
        &sm,
        side_b,
        Tf3::at(10.5, 0.0, 2.4).rotated(Quat::from_rotation_y(-0.75)),
    );
    let floor = env.pbr(c(0x8a8f99), 0.9);
    env.put(
        &Mesh3::cuboid(Vec3::new(60.0, 0.2, 60.0)),
        floor,
        Tf3::at(0.0, -0.95, 10.0),
    );
    let mat_top = env.pbr(c(0x2f3542), 0.95);
    let mat_edge = env.pbr(c(0xffcf3a), 0.8);
    for k in 0..4 {
        let x = -9.0 + k as f32 * 6.0;
        env.put(
            &Mesh3::cuboid(Vec3::new(5.9, 0.5, 4.2)),
            mat_top,
            Tf3::at(x, -0.6, 2.2),
        );
        env.put(
            &Mesh3::cuboid(Vec3::new(5.9, 0.06, 0.06)),
            mat_edge,
            Tf3::at(x, -0.33, 4.3),
        );
    }
    // The top: a glowing bar the climbers reach for.
    let finish = env.glow(c(0xfff2c0), 4.0);
    env.put(
        &Mesh3::cuboid(Vec3::new(9.0, 0.06, 0.08)),
        finish,
        Tf3::at(0.0, top + 0.35, wall.z(0.0, top + 0.35) + 0.04),
    );
    let truss = env.pbr(c(0x2a2d33), 0.6);
    let light = env.glow(c(0xfff6e8), 5.0);
    for k in 0..5 {
        let z = -1.0 + k as f32 * 3.0;
        env.put(
            &Mesh3::cuboid(Vec3::new(40.0, 0.18, 0.18)),
            truss,
            Tf3::at(0.0, height + 0.9, z),
        );
        env.put(
            &Mesh3::cuboid(Vec3::new(6.0, 0.06, 0.3)),
            light,
            Tf3::at(-6.0, height + 0.7, z),
        );
        env.put(
            &Mesh3::cuboid(Vec3::new(6.0, 0.06, 0.3)),
            light,
            Tf3::at(6.0, height + 0.7, z),
        );
    }
    env.ctx.light3d(
        &Light::spot(c(0xfff8f0), 2_000_000.0, 30.0, 25.0, 50.0),
        None,
        Tf3::at(0.0, height + 0.5, 7.0).looking_at(Vec3::new(0.0, 2.5, 0.0)),
    );
    // Background bolt-ons in route colours (not the players' colours).
    let mut rng = Rng(61);
    let cols = [c(0xffd23c), c(0xf2f2f2), c(0x24262c), c(0xff8c1a)];
    let bolt = lump(5, 0.25, false);
    for (k, col) in cols.iter().enumerate() {
        let mat = env.pbr(*col, 0.55);
        let items: Vec<Tf3> = (0..26)
            .filter_map(|_| {
                let (x, y) = (rng.range(-6.6, 6.6), rng.range(-0.3, height - 0.3));
                // Not on the lanes the routes use.
                if x.abs() < 3.0 {
                    return None;
                }
                let s = rng.range(0.07, 0.14);
                Some(Tf3 {
                    pos: Vec3::new(x, y, wall.z(x, y) + s * 0.25),
                    rot: Quat::from_rotation_z(rng.range(0.0, 6.0)),
                    scale: Vec3::new(s, s * 0.7, s * 0.35),
                })
            })
            .collect();
        let _ = k;
        env.scatter(&bolt, mat, &items, true);
    }
    // Volumes.
    let vol_w = env.pbr(c(0xf4f4f0), 0.5);
    let vol_k = env.pbr(c(0x2b2f38), 0.5);
    for (x, y, s, k) in [
        (-4.6f32, 2.6f32, 0.9f32, 0),
        (4.4, 2.0, 1.0, 1),
        (-3.8, 6.0, 0.8, 1),
        (4.0, 5.6, 0.9, 0),
    ] {
        let m = flatten(&Mesh3::sphere(1.0, 5, 2));
        env.put(
            &m,
            if k == 0 { vol_w } else { vol_k },
            Tf3::at(x, y, wall.z(x, y) + 0.1)
                .rotated(Quat::from_rotation_z(rng.range(0.0, 3.0)))
                .scaled_xyz(Vec3::new(s, s * 0.8, s * 0.45)),
        );
    }
    // Route holds: easy line yellow, harder line white, choices orange.
    let hold_mats = vec![
        env.pbr(c(0xffd23c), 0.5),
        env.pbr(c(0xf2f2ee), 0.5),
        env.pbr(c(0xff8c1a), 0.5),
        env.pbr(c(0x6a7080), 0.5),
    ];
    let foot_mat = env.pbr(c(0x31343c), 0.6);
    Place {
        wall,
        top,
        summit: false,
        rock: panel,
        hold_mats,
        foot_mat,
        natural: false,
    }
}

/// Granite Gold's face (pure: the game and the tests share it): the rest
/// ledges step it back over each (a shelf to stand on).
pub fn granite_wall(top: f32, ledges: &[f32]) -> Wall {
    let mut wall = Wall {
        amp: 0.75,
        freq: 0.22,
        seed: 11,
        lean: -0.03,
        curve: 0.05,
        ridged: 0.35,
        ybase: top * 0.5,
        calm: 0.85,
        ..Wall::default()
    };
    for (k, &ly) in ledges.iter().take(2).enumerate() {
        wall.step_y[k] = ly;
        wall.step = LEDGE_OUT;
        wall.step_w = 3.6;
    }
    wall
}

/// Granite Gold: a sunlit granite wall over a pine valley, early morning.
pub fn granite(ctx: &mut Ctx, top: f32, render_scale: f32, ledges: &[f32]) -> Place {
    let to_sun = Vec3::new(0.62, 0.32, 0.72).normalize();
    look(
        ctx,
        c(0xf3d8b0),
        (c(0xa8b8d8), 380.0),
        (c(0xffe2bc), 10_000.0, -to_sun),
        Fog::Exp {
            color: c(0xd8dde2),
            density: 0.0016,
        },
        Some((Color::srgba(1.0, 0.85, 0.6, 0.7), 10.0)),
        Post {
            bloom: 0.14,
            exposure_ev: 0.1,
            ..Post::default()
        },
        Grade {
            saturation: 1.08,
            contrast: 1.06,
            vignette: 0.3,
            vignette_softness: 0.55,
            lift: Vec3::new(0.01, 0.0, 0.02),
            ..Grade::default()
        },
        render_scale,
    );
    // The card's deeper sky (sky=1|2, renders only): a richer blue
    // overhead and a little less haze at the horizon.
    let deep = sky_depth(ctx) * 0.5;
    let mut env = Env { ctx };
    env.sky(
        c(0xbfc8cf),
        mix(c(0xf8dfb8), c(0xdfe6ee), deep),
        mix(c(0x4f86d0), c(0x1260d0), deep),
        to_sun,
        Color::srgba(1.0, 0.85, 0.55, 0.9),
        10.0,
    );
    let sun = env.ctx.material3d(&Pbr {
        fog: false,
        ..Pbr::glow(c(0xfff0d0), 18.0)
    });
    let m = env.ctx.mesh3d(&Mesh3::sphere(1.0, 16, 8));
    env.ctx.spawn3d_with(
        Some(m),
        Some(sun),
        None,
        Tf3::at_v(to_sun * 800.0).scaled(22.0),
        op::NODEF_VISIBLE,
        1,
    );
    let wall = granite_wall(top, ledges);
    let rock = rock_mat(
        &mut env,
        (1.6, 0.2),
        (c(0xa3a86e), 0.3),
        1.2,
        (c(0x3a3734), 0.75),
        0.85,
        0.55,
        (c(0x6d7d48), 0.25),
    );
    let col = |q: Vec3, _n: Vec3| mix(c(0x7e7c7a), c(0xbdb8b0), fbm(q * 0.12, 3, 5));
    env.put(
        &wall_mesh(
            &wall,
            -18.0,
            18.0,
            -70.0,
            top,
            100,
            110,
            top * 0.4,
            false,
            &col,
        ),
        rock,
        Tf3::IDENTITY,
    );
    // The ledges' shelves: sills flush with the face below (never a roof
    // over the lane: nothing of them stands out over the holds), a flat top
    // from the set-back face out to the edge, a short front under it.
    for &ly in ledges.iter().take(2) {
        let mut lm = Mesh3::new();
        let n = 40;
        let (x0, x1) = (-wall.step_w * 1.15, wall.step_w * 1.15);
        for i in 0..=n {
            let x = x0 + (x1 - x0) * i as f32 / n as f32;
            // (Thinning out at the ends into the face.)
            let w = 1.0 - ((x / (wall.step_w * 1.15)).abs().powi(6));
            let back = wall.z(x, ly + 0.08) - 0.05;
            let edge = wall.z(x, ly - 0.08);
            let edge = back + (edge - back) * w.max(0.0);
            let rough = 0.03 * (x * 5.3).sin();
            // (Read square on: a dark front edge in shadow under a pale,
            // sunlit top.)
            let shade = [c(0x3a3631), c(0xd6cdb9), c(0xc7bea9)];
            for (n, q) in [
                Vec3::new(x, ly - 0.16 + rough * 0.3, edge - 0.03),
                Vec3::new(x, ly + 0.005, edge - 0.005),
                Vec3::new(x, ly, back),
            ]
            .into_iter()
            .enumerate()
            {
                lm.vertex(
                    q,
                    Vec3::Y,
                    Some(Vec2::new(x, q.z)),
                    Some(mix(shade[n], col(q, Vec3::Y), 0.25)),
                );
            }
            if i > 0 {
                let b = (i * 3) as u32;
                for k in 0..2u32 {
                    let (a0, a1, b0, b1) = (b - 3 + k, b - 3 + k + 1, b + k, b + k + 1);
                    lm.idx.extend([a0, b0, b1, a0, b1, a1]);
                }
            }
        }
        lm.compute_normals();
        env.put(&lm, rock, Tf3::IDENTITY);
    }
    // The summit: a plateau strip back from the face's top edge.
    let mut pm = Mesh3::new();
    let n = 64;
    for i in 0..=n {
        let x = -18.0 + 36.0 * i as f32 / n as f32;
        let zf = wall.z(x, top) + 0.02;
        for z in [zf, zf - 1.5, -30.0] {
            let q = Vec3::new(x, top, z);
            pm.vertex(q, Vec3::Y, Some(Vec2::new(x, z)), Some(col(q, Vec3::Y)));
        }
        if i > 0 {
            let b = (i * 3) as u32;
            for k in 0..2u32 {
                let (a0, a1, b0, b1) = (b - 3 + k, b - 3 + k + 1, b + k, b + k + 1);
                pm.idx.extend([a0, b0, b1, a0, b1, a1]);
            }
        }
    }
    pm.compute_normals();
    env.put(&pm, rock, Tf3::IDENTITY);
    let pole = env.pbr(c(0x6a5a4a), 0.8);
    let flag = env.ctx.material3d(&Pbr {
        base: c(0xffc83a),
        emissive: Vec3::new(0.5, 0.35, 0.05),
        double_sided: true,
        ..Pbr::default()
    });
    env.put(
        &Mesh3::cylinder(0.025, 1.6, 8),
        pole,
        Tf3::at(-1.5, top, wall.z(-1.5, top) - 1.4),
    );
    let mut tri = Mesh3::new();
    tri.vertex(Vec3::ZERO, Vec3::Z, None, None);
    tri.vertex(Vec3::new(0.6, -0.2, 0.0), Vec3::Z, None, None);
    tri.vertex(Vec3::new(0.0, -0.42, 0.0), Vec3::Z, None, None);
    tri.tri(0, 2, 1);
    env.put(
        &tri,
        flag,
        Tf3::at(-1.5, top + 1.6, wall.z(-1.5, top) - 1.4),
    );
    // The valley: forest and ridges.
    let g = env.pbr(c(0x56703f), 1.0);
    env.put(&Mesh3::plane(4000.0, 4000.0), g, Tf3::at(0.0, -70.0, 0.0));
    let mut rng = Rng(7);
    let mut pine = cone(1.0, 3.2, 7);
    pine.extend(&Mesh3::cylinder(0.12, 0.6, 5), &Tf3::at(0.0, -0.5, 0.0));
    let pine = tint(pine, c(0x2f4a2c));
    let pm = env.vcol(0.9);
    let items: Vec<Tf3> = (0..700)
        .map(|_| {
            let s = rng.range(5.0, 9.0);
            Tf3 {
                pos: Vec3::new(
                    rng.range(-260.0, 260.0),
                    -70.0 + 0.5 * s,
                    rng.range(12.0, 400.0),
                ),
                rot: Quat::from_rotation_y(rng.range(0.0, 6.0)),
                scale: Vec3::new(s * 0.8, s, s * 0.8),
            }
        })
        .collect();
    env.scatter(&pine, pm, &items, false);
    let rm = env.vcol(1.0);
    for (i, &(r, base, h, top_c, low)) in [
        (700.0f32, -60.0f32, 120.0f32, c(0x6e86a0), c(0x8aa0b0)),
        (1100.0, -50.0, 260.0, c(0x9db0c6), c(0xb8c6d2)),
    ]
    .iter()
    .enumerate()
    {
        let m = ridge(
            r,
            -20.0,
            200.0,
            base,
            h,
            1.0,
            3 + i as u32 * 7,
            top_c,
            low,
            160,
        );
        let id = env.ctx.mesh3d(&m);
        env.ctx.spawn3d_with(
            Some(id),
            Some(rm),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );
    }
    // Natural features off the lanes, sunk in, in the rock's material.
    let feature = tint(lump(17, 0.55, false), c(0xa29c92));
    let items: Vec<Tf3> = (0..140)
        .filter_map(|_| {
            let (x, y) = (rng.range(-9.0, 9.0), rng.range(-6.0, top - 0.2));
            if x.abs() < 2.6 {
                return None;
            }
            let s = rng.range(0.07, 0.17);
            Some(Tf3 {
                pos: Vec3::new(x, y, wall.z(x, y) - s * 0.2),
                rot: Quat::from_rotation_x(rng.range(-0.6, 0.6))
                    * Quat::from_rotation_z(rng.range(0.0, 6.0)),
                scale: Vec3::new(s * 1.3, s * 0.8, s * 0.5),
            })
        })
        .collect();
    env.scatter(&feature, rock, &items, true);
    // Rock forms off the lanes: flakes, ribs and bulges at a bigger scale
    // (the face reads as granite, not a flat texture), sunk in.
    let forms: Vec<Tf3> = (0..70)
        .filter_map(|_| {
            let (x, y) = (rng.range(-8.0, 8.0), rng.range(-2.0, top - 0.6));
            if x.abs() < 2.9 {
                return None;
            }
            let s = rng.range(0.25, 0.7);
            let tall = rng.range(1.0, 2.8);
            Some(Tf3 {
                pos: Vec3::new(x, y, wall.z(x, y) - s * 0.12),
                rot: Quat::from_rotation_z(rng.range(-0.35, 0.35)),
                scale: Vec3::new(s, s * tall, s * 0.28),
            })
        })
        .collect();
    // (A rougher, faceted shape than the small features, in the rock's own
    // grain: not smooth clay.)
    let form = tint(lump(29, 0.9, true), c(0x9c968c));
    env.scatter(&form, rock, &forms, false);
    // Route holds: rock-coloured with chalk; the harder line's darker.
    let hold_mats = vec![
        env.pbr(c(0xe6dcc6), 0.9),
        env.pbr(c(0xb8b1a4), 0.9),
        env.pbr(c(0xc9c2b5), 0.9),
        env.pbr(c(0x8e887e), 0.9),
    ];
    let foot_mat = env.pbr(c(0xa59e92), 0.95);
    Place {
        wall,
        top,
        summit: true,
        rock,
        hold_mats,
        foot_mat,
        natural: true,
    }
}

/// Sea Cliff Sunset (style #2). (Blockout: Granite's place for now.)
pub fn sea_cliff(ctx: &mut Ctx, top: f32, render_scale: f32, ledges: &[f32]) -> Place {
    granite(ctx, top, render_scale, ledges)
}

/// Ink Karst Mist (style #7). (Blockout: Granite's place for now.)
pub fn karst(ctx: &mut Ctx, top: f32, render_scale: f32, ledges: &[f32]) -> Place {
    granite(ctx, top, render_scale, ledges)
}
