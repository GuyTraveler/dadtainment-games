//! The city on screen: materials, the pre-built meshes and nodes, and each
//! frame's changes (what the rules in city.rs and mech.rs say happened).
//!
//! Everything is built once, on the title screen: every building's floor
//! nodes up to its tallest (hidden until needed), its far stand-in and its
//! rubble pile, the props as instanced groups, the debris, dust and
//! sparkle pools at their largest. Play only moves, shows, hides and swaps
//! (SET_MESH3D) what's there: no mesh is built and no texture allocated
//! mid-play.
//!
//! Draws (see docs/MECH-CITY.md): a building near the camera is a node per
//! floor (identical floors share a mesh and material, so the engine can
//! batch them); further than the tier's detail distance, an undamaged
//! building is one stand-in node. Props are 8 instanced groups; debris,
//! dust and sparkles one each.

use std::f32::consts::FRAC_PI_2;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Vec2};

use crate::art::{self, DIMS, Mb};
use crate::city::{
    Building, CHIMNEY_INSET, City, Event, FLOOR_H, HALL_BAYS, HALL_HALF, Kind, Look, MAX_FLOORS,
    OLD_WORKS_LOT, PropKind, Rand, SILO_R, Stage, Works,
};
use crate::debris::{self, Pool};
use crate::mech::{KICK_ANIM, KICK_LAND, MAX_SPEED, Mech, PUNCH_ANIM, SLAM_ANIM, SLAM_LAND};
use crate::quality::{MAX_DEBRIS, MAX_DUST, Tier};
use crate::rig::UpperPose;

const MAX_SPARKS: usize = 40;
/// The old works' own debris (half the tier's cap at most).
const MAX_WORKS_DEBRIS: usize = MAX_DEBRIS / 2;
/// The old works' grain chaff puffs.
const MAX_CHAFF: usize = 24;
/// The render layer of Red's way-pointer (Blue's is the next): a split
/// half draws only its own pilot's; the shared camera both.
pub const POINTER_LAYER: u32 = 2;
const LOOKS: [Look; 3] = [Look::Intact, Look::Cracked, Look::Holed];
/// The sun: low over the far end of the city (the mechs face it at the
/// start, so it rims them).
pub fn sun_dir() -> Vec3 {
    Vec3::new(-0.35, -0.22, -0.91).normalize()
}

/// New buildings' wall colours: teal, coral, sunflower, sky.
fn new_walls() -> [Vec3; 4] {
    [
        art::lin(0.45, 0.85, 0.80),
        art::lin(1.0, 0.62, 0.52),
        art::lin(1.0, 0.86, 0.45),
        art::lin(0.60, 0.80, 1.0),
    ]
}

/// What a floor node shows now (to send only changes).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shown {
    visible: bool,
    mesh: u32,
    mat: u32,
    tf: [f32; 5],
}

struct BNodes {
    fp: usize,
    floors: Vec<Node>,
    shown: Vec<Option<Shown>>,
    proxy: Node,
    proxy_shown: Option<(bool, u32, u32)>,
    rubble: Node,
    rubble_shown: bool,
    /// When each floor started rising (the newest grows into place).
    rise: [f32; MAX_FLOORS],
}

/// A mesh and its triangles (for the stats line).
type Piece = (MeshId, usize);

/// The old works' meshes, built once.
struct WorksMeshes {
    /// Per silo stage, per look.
    stage: Vec<[Piece; 3]>,
    base: Piece,
    silo_remains: Piece,
    /// Per end (0 a middle bay, 1 closing the far -x end, 2 closing the
    /// chimney's +x end), per look, per side (+z, -z).
    bay: [[[Piece; 2]; 3]; 3],
    caved: [Piece; 2],
    chimney: [Piece; 3],
    chimney_fallen: Piece,
}

/// What a piece of the old works shows: its mesh, and where (x, y, z, a
/// rotation, a vertical scale); None when hidden.
type Want = Option<(u32, usize, [f32; 8])>;

/// One of the old works' nodes on screen. The silo: its stages, then its
/// footing, the remains. The mill: the chimney, its bays (from the chimney
/// end), the fallen chimney.
struct WorksNodes {
    works: Works,
    nodes: Vec<Node>,
    shown: Vec<Want>,
    /// The silo's top stage sitting down a notch (m) and tilting (rad) with
    /// each stage of damage, eased.
    notch: (f32, f32),
    /// The material each node shows (it changes with the fade).
    mat: Vec<u32>,
}

/// The silo's nodes after its stages: the footing, the remains.
const SILO_BASE: usize = crate::city::SILO_STAGES;
const SILO_REMAINS: usize = SILO_BASE + 1;
/// How far the top stage sits down, and tilts, per stage of damage.
const NOTCH_M: f32 = 2.5;
const NOTCH_TILT: f32 = 0.105;
const HALL_FALLEN: usize = HALL_BAYS + 1;

fn smooth(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

fn want(m: Piece, pos: Vec3, rot: Quat, sy: f32) -> Want {
    Some((
        m.0.0,
        m.1,
        [pos.x, pos.y, pos.z, rot.x, rot.y, rot.z, rot.w, sy],
    ))
}

/// The x of the mill's bay `k` (1 at the chimney end), from its centre.
fn bay_x(k: usize) -> f32 {
    HALL_HALF.x - (k as f32 - 0.5) * art::bay_width()
}

pub struct World {
    mech_mats: Vec<MaterialId>,
    /// Building materials, each plain and at three fade levels.
    condemned: [MaterialId; 4],
    works_mat: [MaterialId; 4],
    works_mesh: WorksMeshes,
    works: Vec<Option<WorksNodes>>,
    fresh: [[MaterialId; 4]; 4],
    /// Each building's see-through fade (0: solid, 1: as faded as it goes),
    /// easing toward whether it stands in a camera's way.
    fade: Vec<f32>,
    /// Whether each building is wanted see-through, and for how long that
    /// has held (the hysteresis).
    fade_want: Vec<(bool, f32)>,
    floor_mesh: Vec<[[MeshId; 2]; 3]>,
    whole_mesh: Vec<Vec<MeshId>>,
    buildings: Vec<BNodes>,
    pub mech_nodes: Vec<[Node; art::PARTS]>,
    /// Each mech's way-pointer to the next old block, and how far it has
    /// faded in (0..1).
    pointers: [(Node, f32, Tf3); 2],
    prop_groups: Vec<Node>,
    /// prop index -> (group, instance, its standing transform)
    prop_slot: Vec<(usize, usize, Tf3)>,
    debris_group: Node,
    /// The old works' brick-and-concrete debris (its own pool and colour).
    works_debris_group: Node,
    pub works_debris: Pool,
    dust_group: Node,
    /// The old works' grain chaff (golden puffs).
    chaff_group: Node,
    pub chaff: Pool,
    spark_group: Node,
    spark_mat: MaterialId,
    pub debris: Pool,
    pub dust: Pool,
    pub sparks: Pool,
    sun: Option<Node>,
    rand: Rand,
    clock: f32,
    /// Triangles and draws a frame (counted from what's shown), for
    /// stats=1 and the budget in docs/MECH-CITY.md.
    pub tris: usize,
    pub draws: usize,
    floor_tris: [usize; 4],
    whole_tris: Vec<Vec<usize>>,
    mech_tris: usize,
}

fn mesh(ctx: &mut Ctx, m: &Mb) -> MeshId {
    ctx.mesh3d(&m.m)
}

impl World {
    /// Builds everything (the title screen's job).
    pub fn new(ctx: &mut Ctx, city: &City, tier: &Tier) -> World {
        // ---- the look: dusk sky, low sun, purple haze
        ctx.scene3d(&Scene3d {
            msaa: tier.msaa,
            render_scale: tier.render_scale,
            sharpen: 0.4,
            clear: Color::linear_rgba(0.02, 0.02, 0.05, 1.0),
        });
        ctx.ambient3d(Color::srgb(0.55, 0.52, 0.85), 700.0);
        ctx.fog3d(
            &Fog::Exp {
                color: Color::srgb(0.55, 0.30, 0.42),
                density: 0.0042,
            },
            Some((Color::srgba(1.0, 0.55, 0.25, 0.35), 12.0)),
        );
        ctx.post3d(&Post {
            tonemap: op::TONEMAP_TONY,
            exposure_ev: 0.3,
            bloom: 0.22,
            ..Post::default()
        });
        ctx.grade3d(&Grade {
            lift: Vec3::new(0.02, 0.01, 0.04),
            gamma: Vec3::new(1.0, 1.0, 0.97),
            gain: Vec3::new(1.05, 1.0, 0.95),
            contrast: 1.08,
            saturation: 1.12,
            vignette: 0.35,
            ..Grade::default()
        });
        let sky_mat = ctx.shader_material(&ShaderMat {
            double_sided: true,
            fog: false,
            params: &[[-sun_dir().x, -sun_dir().y, -sun_dir().z, 0.0]],
            ..ShaderMat::new(ShaderSrc::Inline(art::SKY_WGSL))
        });
        let sky = ctx.mesh3d(&art::sky());
        ctx.spawn3d_with(
            Some(sky),
            Some(sky_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let ground_mat = ctx.shader_material(&ShaderMat::new(ShaderSrc::Inline(art::GROUND_WGSL)));
        let ground = ctx.mesh3d(&art::ground());
        ctx.spawn3d_with(
            Some(ground),
            Some(ground_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_RECEIVE_SHADOW,
            1,
        );

        // ---- materials
        let mech_mats = (0..2)
            .map(|s| {
                let c = PLAYER_COLORS[s].to_linear_array();
                ctx.shader_material(&ShaderMat {
                    params: &[[c[0] * 2.0 + 0.2, c[1] * 2.0 + 0.2, c[2] * 2.0 + 0.2, 1.0]],
                    ..ShaderMat::new(ShaderSrc::Inline(art::MECH_WGSL))
                })
            })
            .collect::<Vec<_>>();
        let prop_mat = ctx.shader_material(&ShaderMat {
            params: &[[0.0; 4]],
            ..ShaderMat::new(ShaderSrc::Inline(art::MECH_WGSL))
        });
        // Each building material comes plain (level 0) and as faded copies
        // (levels 1..=3, art::FADE_KEEP), for buildings in a camera's way.
        let building_src = [art::building_wgsl(false), art::building_wgsl(true)];
        let works_src = [art::works_wgsl(false), art::works_wgsl(true)];
        let keep = |level: usize| {
            if level == 0 {
                1.0
            } else {
                art::FADE_KEEP[level - 1]
            }
        };
        // (The grey argument: how far the lit colour goes to grey.)
        let bmat = |ctx: &mut Ctx,
                    wall: Vec3,
                    lit: f32,
                    boarded: f32,
                    glow: f32,
                    seed: f32,
                    grey: f32|
         -> [MaterialId; 4] {
            std::array::from_fn(|l| {
                ctx.shader_material(&ShaderMat {
                    params: &[
                        [wall.x, wall.y, wall.z, grey],
                        [lit, boarded, glow, seed],
                        [keep(l), 0.0, 0.0, 0.0],
                    ],
                    ..ShaderMat::new(ShaderSrc::Inline(&building_src[(l > 0) as usize]))
                })
            })
        };
        let condemned = bmat(ctx, art::lin(0.50, 0.50, 0.52), 0.06, 0.35, 1.5, 1.0, 0.72);
        let works_mat: [MaterialId; 4] = std::array::from_fn(|l| {
            ctx.shader_material(&ShaderMat {
                params: &[[keep(l), 0.0, 0.0, 0.0]],
                ..ShaderMat::new(ShaderSrc::Inline(&works_src[(l > 0) as usize]))
            })
        });
        let nw = new_walls();
        let fresh = [0, 1, 2, 3].map(|i| bmat(ctx, nw[i], 0.55, 0.0, 3.5, 9.0 + i as f32, 0.0));

        // ---- building meshes
        let mut floor_mesh = Vec::new();
        let mut floor_tris = [0usize; 4];
        let mut whole_mesh = Vec::new();
        let mut whole_tris = Vec::new();
        let mut rubble_mesh = Vec::new();
        for (fi, &h) in art::FOOTPRINTS.iter().enumerate() {
            let mut per = [[MeshId(0); 2]; 3];
            for (li, &look) in LOOKS.iter().enumerate() {
                for top in 0..2usize {
                    let m = art::floor(
                        h,
                        look,
                        top == 1,
                        fi as u32 * 31 + li as u32 * 7 + top as u32,
                    );
                    floor_tris[fi] = floor_tris[fi].max(m.tris());
                    per[li][top] = mesh(ctx, &m);
                }
            }
            floor_mesh.push(per);
            let mut w = vec![MeshId(0)];
            let mut wt = vec![0];
            for n in 1..=MAX_FLOORS {
                let m = art::whole(h, n, fi as u32 * 13 + n as u32);
                wt.push(m.tris());
                w.push(mesh(ctx, &m));
            }
            whole_mesh.push(w);
            whole_tris.push(wt);
            rubble_mesh.push(mesh(ctx, &art::rubble(h, 77 + fi as u32)));
        }

        // ---- the old works' meshes
        let pc = |ctx: &mut Ctx, m: Mb| (mesh(ctx, &m), m.tris());
        let stage = (0..crate::city::SILO_STAGES)
            .map(|i| {
                [0, 1, 2].map(|li| {
                    pc(
                        ctx,
                        art::silo_stage(i, LOOKS[li], 11 + i as u32 * 5 + li as u32),
                    )
                })
            })
            .collect();
        let bay = [0u8, 1, 2].map(|ends| {
            [0, 1, 2].map(|li| {
                [1.0f32, -1.0].map(|side| {
                    pc(
                        ctx,
                        art::hall_bay(LOOKS[li], ends, side, 21 + ends as u32 * 7 + li as u32 * 3),
                    )
                })
            })
        });
        let works_mesh = WorksMeshes {
            stage,
            base: pc(ctx, art::silo_base()),
            silo_remains: pc(ctx, art::silo_remains(5)),
            bay,
            caved: [pc(ctx, art::hall_caved(41)), pc(ctx, art::hall_caved(47))],
            chimney: [0, 1, 2].map(|li| pc(ctx, art::chimney(LOOKS[li], 61 + li as u32))),
            chimney_fallen: pc(ctx, art::chimney_fallen(71)),
        };

        // ---- building nodes (all floors any building can have)
        let solid = op::NODEF_DEFAULT;
        let mut buildings = Vec::new();
        let mut works = Vec::new();
        for b in &city.buildings {
            // An old works' lot keeps nodes for the new building it gets.
            let fp = art::footprint_index(if b.old_works().is_some() {
                OLD_WORKS_LOT
            } else {
                b.half.x
            });
            works.push(b.old_works().map(|w| {
                let n = match w {
                    Works::Silo => SILO_REMAINS + 1,
                    Works::Mill => HALL_FALLEN + 1,
                };
                let nodes = (0..n)
                    .map(|_| {
                        ctx.spawn3d_with(
                            Some(works_mesh.base.0),
                            Some(works_mat[0]),
                            None,
                            Tf3::at(b.pos.x, 0.0, b.pos.y),
                            solid & !op::NODEF_VISIBLE,
                            1,
                        )
                    })
                    .collect();
                WorksNodes {
                    works: w,
                    nodes,
                    shown: vec![None; n],
                    notch: (0.0, 0.0),
                    mat: vec![u32::MAX; n],
                }
            }));
            let max = 8;
            let floors = (0..max)
                .map(|f| {
                    ctx.spawn3d_with(
                        Some(floor_mesh[fp][0][0]),
                        Some(condemned[0]),
                        None,
                        Tf3::at(b.pos.x, f as f32 * FLOOR_H, b.pos.y),
                        solid & !op::NODEF_VISIBLE,
                        1,
                    )
                })
                .collect::<Vec<_>>();
            let proxy = ctx.spawn3d_with(
                Some(whole_mesh[fp][b.floors.max(1)]),
                Some(condemned[0]),
                None,
                Tf3::at(b.pos.x, 0.0, b.pos.y),
                solid & !op::NODEF_VISIBLE,
                1,
            );
            let rubble = ctx.spawn3d_with(
                Some(rubble_mesh[fp]),
                Some(condemned[0]),
                None,
                Tf3::at(b.pos.x, 0.0, b.pos.y),
                solid & !op::NODEF_VISIBLE,
                1,
            );
            buildings.push(BNodes {
                fp,
                shown: vec![None; floors.len()],
                floors,
                proxy,
                proxy_shown: None,
                rubble,
                rubble_shown: false,
                rise: [-99.0; MAX_FLOORS],
            });
        }

        // ---- the far skyline (one draw)
        let sk = ctx.mesh3d(&art::skyline(3).m);
        ctx.spawn3d_with(
            Some(sk),
            Some(fresh[3][0]),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE,
            1,
        );

        // ---- the mechs (13 part nodes each)
        let mut mech_tris = 0;
        let mut mech_nodes = Vec::new();
        for s in 0..2 {
            let c = PLAYER_COLORS[s].to_linear_array();
            let parts = art::mech_parts(Vec3::new(c[0], c[1], c[2]));
            mech_tris = parts.iter().map(|m| m.tris()).sum();
            let nodes: [Node; art::PARTS] = std::array::from_fn(|i| {
                let m = mesh(ctx, &parts[i]);
                ctx.spawn3d_with(
                    Some(m),
                    Some(mech_mats[s]),
                    None,
                    Tf3::IDENTITY,
                    solid & !op::NODEF_VISIBLE,
                    1,
                )
            });
            mech_nodes.push(nodes);
        }

        // ---- the way-pointers (glowing chevrons on the street)
        let pmesh = mesh(ctx, &art::pointer());
        let pointers = [0u32, 1].map(|s| {
            (
                ctx.spawn3d_with(
                    Some(pmesh),
                    Some(prop_mat),
                    None,
                    Tf3::IDENTITY,
                    0,
                    POINTER_LAYER << s,
                ),
                0.0,
                Tf3::IDENTITY,
            )
        });

        // ---- props: one instanced group per kind (and car colour)
        let cars = art::car_colors();
        let mut groups: Vec<(PropKind, u8, MeshId)> = (0..cars.len())
            .map(|i| (PropKind::Car, i as u8, mesh(ctx, &art::car(cars[i]))))
            .collect();
        groups.push((PropKind::Lamp, 0, mesh(ctx, &art::lamp())));
        groups.push((PropKind::Tree, 0, mesh(ctx, &art::tree())));
        groups.push((PropKind::Billboard, 0, mesh(ctx, &art::billboard())));
        let mut items: Vec<Vec<Tf3>> = vec![Vec::new(); groups.len()];
        let mut prop_slot = Vec::new();
        for p in &city.props {
            let g = groups
                .iter()
                .position(|&(k, t, _)| k == p.kind && (k != PropKind::Car || t == p.tint))
                .unwrap();
            let tf = Tf3 {
                pos: Vec3::new(p.pos.x, 0.0, p.pos.y),
                rot: Quat::from_rotation_y(p.yaw),
                scale: Vec3::ONE,
            };
            prop_slot.push((g, items[g].len(), tf));
            items[g].push(tf);
        }
        let prop_groups = groups
            .iter()
            .zip(&items)
            .map(|(&(_, _, m), it)| ctx.instances3d(m, prop_mat, None, it, op::NODEF_DEFAULT, 1))
            .collect();

        // ---- pools: debris, dust, sparkles (built at their largest)
        let hidden = |n: usize| {
            vec![
                Tf3 {
                    scale: Vec3::ZERO,
                    ..Tf3::IDENTITY
                };
                n
            ]
        };
        let chunk = mesh(ctx, &art::chunk());
        let chunk_mat = ctx.shader_material(&ShaderMat {
            params: &[[0.0; 4]],
            ..ShaderMat::new(ShaderSrc::Inline(art::MECH_WGSL))
        });
        let debris_group = ctx.instances3d(
            chunk,
            chunk_mat,
            None,
            &hidden(MAX_DEBRIS),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let wchunk = mesh(ctx, &art::works_chunk());
        let works_debris_group = ctx.instances3d(
            wchunk,
            works_mat[0],
            None,
            &hidden(MAX_WORKS_DEBRIS),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let quad = ctx.mesh3d(&art::puff_quad());
        let dust_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            params: &[[0.62, 0.52, 0.52, 0.55]],
            ..ShaderMat::new(ShaderSrc::Inline(art::DUST_WGSL))
        });
        let dust_group = ctx.instances3d(
            quad,
            dust_mat,
            None,
            &hidden(MAX_DUST),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let spark_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            depth_write: false,
            fog: false,
            params: &[[6.0, 4.5, 1.6, 1.0]],
            ..ShaderMat::new(ShaderSrc::Inline(art::SPARK_WGSL))
        });
        let spark_group = ctx.instances3d(
            quad,
            spark_mat,
            None,
            &hidden(MAX_SPARKS),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        // Grain chaff: soft golden puffs (the old works' own dust).
        let chaff_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Blend,
            depth_write: false,
            params: &[[0.70, 0.64, 0.52, 0.5]],
            ..ShaderMat::new(ShaderSrc::Inline(art::DUST_WGSL))
        });
        let chaff_group = ctx.instances3d(
            quad,
            chaff_mat,
            None,
            &hidden(MAX_CHAFF),
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );

        let mut w = World {
            mech_mats,
            condemned,
            works_mat,
            works_mesh,
            works,
            fresh,
            fade: vec![0.0; city.buildings.len()],
            fade_want: vec![(false, 99.0); city.buildings.len()],
            floor_mesh,
            whole_mesh,
            buildings,
            mech_nodes,
            pointers,
            prop_groups,
            prop_slot,
            debris_group,
            works_debris_group,
            works_debris: Pool::new(MAX_WORKS_DEBRIS),
            dust_group,
            chaff_group,
            chaff: Pool::new(MAX_CHAFF),
            spark_group,
            spark_mat,
            debris: Pool::new(MAX_DEBRIS),
            dust: Pool::new(MAX_DUST),
            sparks: Pool::new(MAX_SPARKS),
            sun: None,
            rand: Rand::new(17),
            clock: 0.0,
            tris: 0,
            draws: 0,
            floor_tris,
            whole_tris,
            mech_tris,
        };
        w.apply_tier(ctx, tier);
        w
    }

    /// A quality tier: render scale, the sun's shadow, the pools' caps.
    pub fn apply_tier(&mut self, ctx: &mut Ctx, t: &Tier) {
        ctx.scene3d(&Scene3d {
            msaa: t.msaa,
            render_scale: t.render_scale,
            sharpen: 0.4,
            clear: Color::linear_rgba(0.02, 0.02, 0.05, 1.0),
        });
        if let Some(s) = self.sun.take() {
            ctx.despawn(s);
        }
        let mut sun = Light::sun(Color::srgb(1.0, 0.66, 0.42), 9_000.0, t.shadows);
        sun.shadow_distance = t.shadow_distance;
        self.sun = Some(ctx.light3d(&sun, None, Tf3::looking_dir(sun_dir())));
        self.debris.set_cap(t.debris);
        self.works_debris.set_cap(t.debris / 2);
        self.chaff.set_cap((t.dust / 2 + 4).min(MAX_CHAFF));
        self.dust.set_cap(t.dust);
    }

    /// Back to the start of a round: props standing, pools empty (the
    /// buildings follow the city on the next sync).
    pub fn reset(&mut self, ctx: &mut Ctx) {
        let mut per: Vec<Vec<Tf3>> = vec![Vec::new(); self.prop_groups.len()];
        for &(g, _, tf) in &self.prop_slot {
            per[g].push(tf);
        }
        for (g, items) in per.iter().enumerate() {
            ctx.set_instances3d(self.prop_groups[g], 0, items);
        }
        for pool in [
            &mut self.debris,
            &mut self.works_debris,
            &mut self.dust,
            &mut self.chaff,
            &mut self.sparks,
        ] {
            let cap = pool.cap;
            pool.set_cap(0);
            pool.set_cap(cap);
        }
        for b in &mut self.buildings {
            b.rise = [-99.0; MAX_FLOORS];
        }
    }

    /// Mech `slot`'s way-pointer: shown ahead of it at `from` pointing along
    /// `dir` (None: fading away). It grows in and out over ~0.4 s and never
    /// blinks or bounces.
    pub fn pointer(&mut self, ctx: &mut Ctx, slot: usize, way: Option<(Vec2, Vec2)>, dt: f32) {
        let Some((node, a, tf)) = self.pointers.get_mut(slot) else {
            return;
        };
        let before = *a;
        *a = if way.is_some() {
            (*a + dt / 0.4).min(1.0)
        } else {
            (*a - dt / 0.4).max(0.0)
        };
        if before == 0.0 && *a == 0.0 {
            return;
        }
        if *a == 0.0 {
            ctx.set_visible(*node, false);
            return;
        }
        if before == 0.0 {
            ctx.set_visible(*node, true);
        }
        // (Fading away, it keeps its last place and heading.)
        if let Some((from, dir)) = way {
            let d = dir.normalize_or(Vec2::Y);
            let at = from + d * 20.0;
            *tf = Tf3 {
                pos: Vec3::new(at.x, 0.05, at.y),
                rot: Quat::from_rotation_y(-d.x.atan2(-d.y)),
                scale: Vec3::ONE,
            };
        }
        let e = *a * *a * (3.0 - 2.0 * *a);
        ctx.set_transform3d(
            *node,
            Tf3 {
                scale: Vec3::splat(e.max(0.05)),
                ..*tf
            },
        );
    }

    pub fn show_mechs(&self, ctx: &mut Ctx, count: usize) {
        for (i, nodes) in self.mech_nodes.iter().enumerate() {
            for &n in nodes {
                ctx.set_visible(n, i < count);
            }
        }
    }

    // ---- events -----------------------------------------------------

    /// Shows what happened. Returns a camera shake (0..1).
    pub fn event(&mut self, e: &Event, city: &City, tier: &Tier) -> f32 {
        if let Some(shake) = self.works_event(e, city, tier) {
            return shake;
        }
        let r = &mut self.rand;
        match *e {
            Event::Hit {
                b, at, strength, ..
            } => {
                let bl = &city.buildings[b];
                let out = Vec3::new(at.x - bl.pos.x, 0.0, at.z - bl.pos.y).normalize_or(Vec3::Z)
                    + Vec3::Y * 0.3;
                let n = ((tier.burst as f32) * strength.clamp(0.3, 1.4)).round() as usize;
                let pool = if bl.old_works().is_some() {
                    &mut self.works_debris
                } else {
                    &mut self.debris
                };
                debris::burst(pool, r, at, out, n, 1.1);
                debris::puff(&mut self.dust, r, at, 2, 4.0, 0.0);
                0.25 * strength.min(1.0)
            }
            Event::Sturdy { at, .. } => {
                sparkle(&mut self.sparks, r, at, 4, 1.4);
                0.05
            }
            Event::Together { at, .. } => {
                // (On the mill and its silo: a burst of grain chaff, not sparkles.)
                debris::puff(&mut self.chaff, r, at, 4, 3.5, 3.0);
                0.3
            }
            Event::CollapseStart { b } => {
                let bl = &city.buildings[b];
                debris::puff(
                    &mut self.dust,
                    r,
                    Vec3::new(bl.pos.x, 0.5, bl.pos.y),
                    6,
                    6.0,
                    bl.half.x * 0.8,
                );
                0.35
            }
            Event::FloorFell { b, floor } => {
                let bl = &city.buildings[b];
                let half = bl.half.x;
                let y = floor as f32 * FLOOR_H + 2.0;
                for k in 0..4 {
                    let a = k as f32 * FRAC_PI_2 + 0.4;
                    let side = Vec3::new(a.cos(), 0.0, a.sin());
                    let at = Vec3::new(bl.pos.x, y, bl.pos.y) + side * half * 0.8;
                    debris::burst(
                        &mut self.debris,
                        r,
                        at,
                        side + Vec3::Y * 0.2,
                        tier.burst / 2 + 1,
                        1.6,
                    );
                }
                debris::puff(
                    &mut self.dust,
                    r,
                    Vec3::new(bl.pos.x, y * 0.5, bl.pos.y),
                    3,
                    half * 0.8,
                    half * 0.6,
                );
                0.3
            }
            Event::RiseStart { b } => {
                let bl = &city.buildings[b];
                sparkle(
                    &mut self.sparks,
                    r,
                    Vec3::new(bl.pos.x, 2.0, bl.pos.y),
                    6,
                    bl.half.max_element(),
                );
                0.0
            }
            Event::FloorRose { b, floor } => {
                self.buildings[b].rise[floor.min(MAX_FLOORS - 1)] = self.clock;
                0.0
            }
            Event::Rebuilt { b } => {
                let bl = &city.buildings[b];
                let top = Vec3::new(bl.pos.x, bl.height() + 2.0, bl.pos.y);
                sparkle(&mut self.sparks, r, top, 12, bl.half.max_element());
                0.0
            }
            Event::PropKnocked { p, .. } => {
                let pr = &city.props[p];
                if pr.kind == PropKind::Car {
                    debris::puff(
                        &mut self.dust,
                        r,
                        Vec3::new(pr.pos.x, 0.5, pr.pos.y),
                        1,
                        3.0,
                        0.0,
                    );
                }
                0.0
            }
            Event::FloorLook { .. } | Event::Cleared { .. } => 0.0,
        }
    }

    /// The old works coming down, beat by beat. None for anything else
    /// (and for their hits, which are like any building's).
    fn works_event(&mut self, e: &Event, city: &City, tier: &Tier) -> Option<f32> {
        let (b, floor) = match *e {
            Event::CollapseStart { b } => (b, None),
            Event::FloorFell { b, floor } => (b, Some(floor)),
            _ => return None,
        };
        let bl = &city.buildings[b];
        let works = bl.old_works()?;
        let c = Vec3::new(bl.pos.x, 0.0, bl.pos.y);
        let r = &mut self.rand;
        let burst = tier.burst / 2 + 1;
        Some(match (works, floor) {
            // The silo starts to give: dust bursts from round its footing.
            (Works::Silo, None) => {
                debris::ring(
                    &mut self.dust,
                    r,
                    c + Vec3::Y * 1.2,
                    SILO_R - 1.0,
                    8,
                    4.5,
                    3.0,
                );
                0.35
            }
            // A stage slid down into the one below: dust and spilt grain
            // puff from the joint, bits of concrete off its collar.
            (Works::Silo, Some(f)) if f > 0 => {
                let rim = art::stage_radius(f - 1);
                let y = f as f32 * FLOOR_H;
                debris::ring(&mut self.dust, r, c + Vec3::Y * y, rim, 5, 3.5, 2.0);
                debris::ring(&mut self.chaff, r, c + Vec3::Y * y, rim, 4, 2.5, 1.5);
                for k in 0..3 {
                    let a = r.r(0.0, std::f32::consts::TAU) + k as f32;
                    let d = Vec3::new(a.sin(), 0.0, a.cos());
                    debris::burst(
                        &mut self.works_debris,
                        r,
                        c + d * rim + Vec3::Y * y,
                        d + Vec3::Y * 0.4,
                        burst / 2 + 1,
                        0.8,
                    );
                }
                if f == 1 {
                    // All the stages are down in the bottom one: now the
                    // whole silo goes. Dust and chaff burst from round the
                    // footing; bits of concrete come off the roof's edge.
                    debris::ring(
                        &mut self.dust,
                        r,
                        c + Vec3::Y * 1.5,
                        SILO_R - 0.5,
                        8,
                        5.5,
                        4.0,
                    );
                    debris::ring(
                        &mut self.chaff,
                        r,
                        c + Vec3::Y * 2.0,
                        SILO_R - 1.5,
                        6,
                        3.5,
                        2.5,
                    );
                    for k in 0..4 {
                        let a = k as f32 * 1.57 + r.r(0.0, 1.0);
                        let d = Vec3::new(a.sin(), 0.0, a.cos());
                        debris::burst(
                            &mut self.works_debris,
                            r,
                            c + d * (SILO_R - 2.0) + Vec3::Y * 6.0,
                            d + Vec3::Y * 0.3,
                            burst / 2 + 1,
                            1.0,
                        );
                    }
                    return Some(0.45);
                }
                0.3
            }
            // The silo has sunk into its footing: a rolling ring of dust, a
            // cloud of grain chaff settling over the lot.
            (Works::Silo, Some(_)) => {
                debris::ring(
                    &mut self.dust,
                    r,
                    c + Vec3::Y * 0.8,
                    SILO_R + 1.0,
                    10,
                    6.5,
                    6.0,
                );
                debris::burst(
                    &mut self.works_debris,
                    r,
                    c + Vec3::Y * 1.0,
                    Vec3::Y,
                    burst + 2,
                    1.0,
                );
                debris::puff(&mut self.chaff, r, c + Vec3::Y * 3.0, 8, 5.0, 3.5);
                0.6
            }
            // The mill starts to go at its far end.
            (Works::Mill, None) => {
                let x = bay_x(HALL_BAYS);
                debris::puff(&mut self.dust, r, c + Vec3::new(x, 1.0, 0.0), 4, 5.0, 4.0);
                0.35
            }
            // A bay caved in: a plume over it, debris out of both long sides.
            (Works::Mill, Some(f)) if f > 0 => {
                let x = bay_x(f);
                for z in [-6.0f32, 0.0, 6.0] {
                    debris::puff(&mut self.dust, r, c + Vec3::new(x, 3.0, z), 1, 5.0, 0.0);
                }
                for s in [1.0f32, -1.0] {
                    debris::burst(
                        &mut self.works_debris,
                        r,
                        c + Vec3::new(x, 3.0, s * HALL_HALF.y),
                        Vec3::new(0.0, 0.3, s),
                        burst,
                        1.2,
                    );
                }
                0.32
            }
            // The chimney landed along the mill: a line of dust down its
            // length, a shower of brick, grain chaff from the mill floor.
            (Works::Mill, Some(_)) => {
                let base = c + Vec3::X * (HALL_HALF.x - CHIMNEY_INSET);
                for k in 0..7 {
                    let p = base - Vec3::X * (3.0 + k as f32 * 3.6) + Vec3::Y * 1.0;
                    debris::puff(&mut self.dust, r, p, 1, 5.5, 0.0);
                }
                for k in 0..3 {
                    let p = base - Vec3::X * (6.0 + k as f32 * 7.0) + Vec3::Y * 1.5;
                    debris::burst(
                        &mut self.works_debris,
                        r,
                        p,
                        Vec3::new(0.0, 0.6, if k % 2 == 0 { 1.0 } else { -1.0 }),
                        burst,
                        1.1,
                    );
                }
                debris::puff(
                    &mut self.chaff,
                    r,
                    base - Vec3::X * 12.0 + Vec3::Y * 2.0,
                    6,
                    4.5,
                    3.0,
                );
                0.6
            }
        })
    }

    /// A foot came down (a small puff when walking fast) or a slam (a big
    /// dust ring).
    pub fn stomp(&mut self, at: Vec2, weight: f32) {
        if weight > 0.6 {
            debris::puff(
                &mut self.dust,
                &mut self.rand,
                Vec3::new(at.x, 0.3, at.y),
                1,
                2.5,
                3.0,
            );
        }
    }

    pub fn slam(&mut self, at: Vec2) {
        debris::puff(
            &mut self.dust,
            &mut self.rand,
            Vec3::new(at.x, 0.4, at.y),
            10,
            5.0,
            14.0,
        );
        debris::burst(
            &mut self.debris,
            &mut self.rand,
            Vec3::new(at.x, 0.5, at.y),
            Vec3::Y,
            8,
            0.8,
        );
    }

    // ---- per frame ----------------------------------------------------

    /// Brings the screen up to date with the city, the pools and the
    /// props. `focus` is where the camera looks (detail distance); `views`
    /// each camera's eye and the mech chests it must see (buildings in the
    /// way, or right round an eye, turn see-through).
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        city: &City,
        cam: &Camera3,
        focus: Vec3,
        tier: &Tier,
        views: &[(Vec3, Vec<Vec3>)],
    ) {
        let dt = ctx.dt();
        self.clock += dt;
        // Fades ease in and out over about 0.3 s, with hysteresis.
        for (i, bl) in city.buildings.iter().enumerate() {
            let (was, held) = &mut self.fade_want[i];
            *held += dt;
            let margin = if *was { FADE_OUT_MARGIN } else { 0.0 };
            let now = views
                .iter()
                .any(|(eye, chests)| in_the_way(bl, *eye, chests, margin));
            if now != *was && *held >= FADE_HOLD {
                *was = now;
                *held = 0.0;
            }
            let want = *was;
            let f = &mut self.fade[i];
            *f = if want {
                (*f + dt / 0.3).min(1.0)
            } else {
                (*f - dt / 0.3).max(0.0)
            };
        }
        let (mut tris, mut draws) = (0, 0);
        for (i, bl) in city.buildings.iter().enumerate() {
            let (t, d) = self.sync_building(ctx, i, bl, focus, tier);
            tris += t;
            draws += d;
        }
        self.tris = tris + self.mech_tris * self.mech_nodes.len();
        // Sky, ground, skyline, the props' groups, the five pools, the
        // mechs' parts.
        self.draws = draws + 3 + self.prop_groups.len() + 5 + art::PARTS * self.mech_nodes.len();
        // Props falling over.
        for (i, p) in city.props.iter().enumerate() {
            let Some((dir, t)) = p.knocked else { continue };
            if t > 0.9 {
                continue;
            }
            let (g, j, base) = self.prop_slot[i];
            ctx.set_instances3d(self.prop_groups[g], j, &[knocked_tf(p.kind, base, dir, t)]);
        }
        // Pools.
        self.debris.step_debris(dt);
        self.works_debris.step_debris(dt);
        self.dust.step_dust(dt);
        self.sparks.step_dust(dt);
        if let Some((first, tfs)) = self.debris.transforms(MAX_DEBRIS, debris::debris_tf) {
            ctx.set_instances3d(self.debris_group, first, &tfs);
        }
        if let Some((first, tfs)) = self
            .works_debris
            .transforms(MAX_WORKS_DEBRIS, debris::debris_tf)
        {
            ctx.set_instances3d(self.works_debris_group, first, &tfs);
        }
        // Dust and sparkles face the camera: every live one is re-sent.
        let rot = cam.rot;
        if !self.dust.live.is_empty() || self.dust.dirty.is_some() {
            self.dust.dirty = Some((0, MAX_DUST - 1));
        }
        if let Some((first, tfs)) = self.dust.transforms(MAX_DUST, |p| debris::dust_tf(p, rot)) {
            ctx.set_instances3d(self.dust_group, first, &tfs);
        }
        self.chaff.step_dust(dt);
        if !self.chaff.live.is_empty() || self.chaff.dirty.is_some() {
            self.chaff.dirty = Some((0, MAX_CHAFF - 1));
        }
        if let Some((first, tfs)) = self
            .chaff
            .transforms(MAX_CHAFF, |p| debris::dust_tf(p, rot))
        {
            ctx.set_instances3d(self.chaff_group, first, &tfs);
        }
        if !self.sparks.live.is_empty() || self.sparks.dirty.is_some() {
            self.sparks.dirty = Some((0, MAX_SPARKS - 1));
        }
        if let Some((first, tfs)) = self.sparks.transforms(MAX_SPARKS, |p| {
            let f = p.age / p.life;
            Tf3 {
                pos: p.pos,
                rot: rot * Quat::from_rotation_z(p.spin.x + f * 3.0),
                scale: Vec3::splat(
                    p.size * (1.0 - f) * (0.6 + 0.4 * (p.age * 14.0 + p.spin.x).sin().abs()),
                ),
            }
        }) {
            ctx.set_instances3d(self.spark_group, first, &tfs);
        }
        let _ = self.spark_mat;
    }

    /// Building `i`'s fade level (0 solid .. 3 the most see-through).
    fn fade_level(&self, i: usize) -> usize {
        (self.fade[i] * 3.0).round() as usize
    }

    fn material(&self, i: usize, b: &Building) -> MaterialId {
        let l = self.fade_level(i);
        match b.kind {
            Kind::Condemned | Kind::OldWorks(_) => self.condemned[l],
            Kind::New => self.fresh[b.palette as usize % 4][l],
        }
    }

    /// One building's nodes. Returns its triangles and draws.
    fn sync_building(
        &mut self,
        ctx: &mut Ctx,
        i: usize,
        b: &Building,
        focus: Vec3,
        tier: &Tier,
    ) -> (usize, usize) {
        // The old works draw their own pieces until their lot is cleared;
        // then the new building's floors take over (and the pieces hide).
        let works = self.sync_works(ctx, i, b);
        if b.old_works().is_some() {
            return works;
        }
        let mat = self.material(i, b);
        let n = &mut self.buildings[i];
        let fp = n.fp;
        let far = Vec2::new(focus.x, focus.z).distance(b.pos) - b.half.max_element()
            > tier.detail_distance;
        let proxy = far && b.stage == Stage::Standing && !b.damaged() && b.floors > 0;
        let mut tris = 0;
        // The stand-in.
        let want = (
            proxy,
            self.whole_mesh[fp][b.floors.clamp(1, MAX_FLOORS)].0,
            mat.0,
        );
        if n.proxy_shown != Some(want) {
            if n.proxy_shown.map(|s| (s.1, s.2)) != Some((want.1, want.2)) {
                ctx.set_mesh3d(n.proxy, Some(MeshId(want.1)), Some(mat));
            }
            ctx.set_visible(n.proxy, proxy);
            n.proxy_shown = Some(want);
        }
        if proxy {
            tris += self.whole_tris[fp][b.floors.clamp(1, MAX_FLOORS)];
        }
        // The rubble pile.
        let rubble = matches!(b.stage, Stage::Rubble { .. })
            || (matches!(b.stage, Stage::Collapsing { .. }) && b.floors <= 1);
        if rubble != n.rubble_shown {
            ctx.set_visible(n.rubble, rubble);
            n.rubble_shown = rubble;
        }
        // The floors.
        let collapsing = matches!(b.stage, Stage::Collapsing { .. });
        let rising = matches!(b.stage, Stage::Rising { .. });
        for f in 0..n.floors.len() {
            let visible = !proxy && f < b.floors;
            let mut s = Shown {
                visible,
                mesh: 0,
                mat: mat.0,
                tf: [0.0; 5],
            };
            if visible {
                let look = b.look(f);
                let li = LOOKS.iter().position(|&l| l == look).unwrap();
                let top = f + 1 == b.floors && !collapsing;
                s.mesh = self.floor_mesh[fp][li][top as usize].0;
                let yaw = if look == Look::Intact {
                    0.0
                } else {
                    art::side_yaw(b.side[f])
                };
                // A collapsing building shudders; a new floor grows into place.
                let shake = if collapsing {
                    0.18 * (self.clock * 37.0 + f as f32).sin()
                } else {
                    0.0
                };
                let grow = if rising || n.rise[f] > -1.0 {
                    ((self.clock - n.rise[f]) / 0.3).clamp(0.05, 1.0)
                } else {
                    1.0
                };
                s.tf = [b.pos.x + shake, f as f32 * FLOOR_H, b.pos.y, yaw, grow];
                tris += self.floor_tris[fp];
            }
            if n.shown[f] == Some(s) {
                continue;
            }
            let old = n.shown[f];
            if visible {
                if old.map(|o| (o.mesh, o.mat)) != Some((s.mesh, s.mat)) {
                    ctx.set_mesh3d(n.floors[f], Some(MeshId(s.mesh)), Some(MaterialId(s.mat)));
                }
                let ease = s.tf[4] * s.tf[4] * (3.0 - 2.0 * s.tf[4]);
                ctx.set_transform3d(
                    n.floors[f],
                    Tf3 {
                        pos: Vec3::new(s.tf[0], s.tf[1], s.tf[2]),
                        rot: Quat::from_rotation_y(s.tf[3]),
                        scale: Vec3::new(1.0, ease.max(0.05), 1.0),
                    },
                );
            }
            if old.map(|o| o.visible) != Some(visible) {
                ctx.set_visible(n.floors[f], visible);
            }
            n.shown[f] = Some(s);
        }
        let draws = if proxy { 1 } else { b.floors } + rubble as usize;
        (tris, draws)
    }

    /// The old works' pieces, staged as they come down (all hidden once the
    /// lot is cleared). Returns their triangles and draws.
    fn sync_works(&mut self, ctx: &mut Ctx, i: usize, b: &Building) -> (usize, usize) {
        let wmat = self.works_mat[self.fade_level(i)];
        let Some(wn) = self.works[i].as_mut() else {
            return (0, 0);
        };
        let mut wants: Vec<Want> = vec![None; wn.nodes.len()];
        if b.old_works().is_some() {
            let wm = &self.works_mesh;
            let clock = self.clock;
            // How far into its current beat (a part coming down) it is.
            let beat = match b.stage {
                Stage::Collapsing { t } => Some((t / b.collapse_step()).clamp(0.0, 1.0)),
                _ => None,
            };
            let rubble = matches!(b.stage, Stage::Rubble { .. });
            // A building coming down shudders a little (as the blocks do).
            let shudder = |k: f32, amp: f32| {
                if beat.is_some() {
                    amp * (clock * 31.0 + k * 1.7).sin()
                } else {
                    0.0
                }
            };
            let look = |f: usize| LOOKS.iter().position(|&l| l == b.look(f)).unwrap();
            let c = Vec3::new(b.pos.x, 0.0, b.pos.y);
            match wn.works {
                Works::Silo => {
                    // The silo's level (in stages) and how far it has sunk:
                    // each beat the top stage slides down into the one below;
                    // the last, the whole nested silo sinks into its footing,
                    // leaning and rocking as it goes (heavy, never even).
                    let (level, sink, lean) = match beat {
                        None => (b.full as f32, 0.0, 0.0),
                        Some(p) if b.floors > 1 => (b.floors as f32 - smooth(p), 0.0, 0.0),
                        Some(p) => (
                            1.0,
                            smooth(p) * 13.0,
                            0.09 * smooth(p) + 0.035 * (p * 8.0).sin() * p,
                        ),
                    };
                    if !rubble {
                        // Damage you can see from afar: with each stage
                        // (the worst-hit stage cracked, then broken open) the
                        // top stage sits down a notch into the one below and
                        // tips toward where it was hit.
                        let (worst, side) = (0..b.full)
                            .map(|f| (look(f), b.side[f]))
                            .max_by_key(|&(l, _)| l)
                            .unwrap_or((0, 0));
                        let k = 1.0 - (-ctx.dt() / 0.35).exp();
                        wn.notch.0 += (worst as f32 * NOTCH_M - wn.notch.0) * k;
                        wn.notch.1 += (worst as f32 * NOTCH_TILT - wn.notch.1) * k;
                        let hit = art::side_yaw(side);
                        let axis = Vec3::Y
                            .cross(Vec3::new(hit.sin(), 0.0, hit.cos()))
                            .normalize_or(Vec3::X);
                        let tip = Quat::from_axis_angle(axis, wn.notch.1);
                        // The last beat's lean, toward where it was hit.
                        let stack = Quat::from_axis_angle(axis, lean);
                        let top = b.full - 1;
                        for f in 0..b.full {
                            let mut y = (f as f32).min(level - 1.0).max(0.0) * FLOOR_H;
                            let mut rot = Quat::IDENTITY;
                            if f == top {
                                // (Never below the stage it sits in.)
                                let below = ((f as f32 - 1.0).min(level - 1.0).max(0.0)) * FLOOR_H;
                                y = (y - wn.notch.0).max(below);
                                rot = tip;
                            }
                            if y - sink + FLOOR_H + 11.0 < 0.0 {
                                continue;
                            }
                            let li = look(f);
                            let yaw = if li == 0 {
                                0.0
                            } else {
                                art::side_yaw(b.side[f])
                            };
                            let at =
                                stack * Vec3::new(shudder(f as f32, 0.1), y, 0.0) - Vec3::Y * sink;
                            wants[f] = want(
                                wm.stage[f][li],
                                c + at,
                                stack * rot * Quat::from_rotation_y(yaw),
                                1.0,
                            );
                        }
                    } else {
                        wants[SILO_REMAINS] = want(wm.silo_remains, c, Quat::IDENTITY, 1.0);
                    }
                    wants[SILO_BASE] = want(wm.base, c, Quat::IDENTITY, 1.0);
                }
                Works::Mill => {
                    // Parts 0..floors stand; the one coming down this beat is
                    // floors - 1 (a bay caving in, then the chimney tipping).
                    let n = b.floors;
                    let falling = beat.map(|p| (n - 1, p));
                    for k in 1..=HALL_BAYS {
                        let at = c + Vec3::X * bay_x(k);
                        if k >= n {
                            let v = k % 2;
                            wants[k] = want(
                                wm.caved[v],
                                at,
                                Quat::from_rotation_y(v as f32 * std::f32::consts::PI),
                                1.0,
                            );
                            continue;
                        }
                        let ends = if k == HALL_BAYS {
                            1
                        } else if k == 1 {
                            2
                        } else {
                            0
                        };
                        let side = (b.side[k] == 2) as usize;
                        let m = wm.bay[ends][look(k)][side];
                        match falling {
                            Some((f, p)) if f == k => {
                                // Caving in: slow to start, then down it
                                // goes, the roof sagging toward the far end.
                                let e = p * p;
                                let rot = Quat::from_rotation_z(0.07 * e)
                                    * Quat::from_rotation_x(
                                        if k % 2 == 0 { 0.05 } else { -0.05 } * e,
                                    );
                                wants[k] = want(
                                    m,
                                    at + Vec3::X * shudder(k as f32, 0.12),
                                    rot,
                                    1.0 - 0.82 * e,
                                );
                            }
                            _ => {
                                wants[k] = want(
                                    m,
                                    at + Vec3::X * shudder(k as f32, 0.06),
                                    Quat::IDENTITY,
                                    1.0,
                                )
                            }
                        }
                    }
                    let base = c + Vec3::X * (HALL_HALF.x - CHIMNEY_INSET);
                    if n >= 1 {
                        // The chimney tips over toward the far end, gathering
                        // speed like anything tall going over.
                        let tip = match falling {
                            Some((0, p)) => p * p * std::f32::consts::FRAC_PI_2,
                            _ => 0.0,
                        };
                        wants[0] = want(
                            wm.chimney[look(0)],
                            base + Vec3::X * shudder(0.0, 0.05),
                            Quat::from_rotation_z(tip),
                            1.0,
                        );
                    } else {
                        wants[HALL_FALLEN] = want(wm.chimney_fallen, base, Quat::IDENTITY, 1.0);
                    }
                }
            }
        }
        let (mut tris, mut draws) = (0, 0);
        for (k, w) in wants.into_iter().enumerate() {
            if let Some((_, t, _)) = w {
                tris += t;
                draws += 1;
            }
            let old = wn.shown[k];
            let mat_changed = w.is_some() && wn.mat[k] != wmat.0;
            if old == w && !mat_changed {
                continue;
            }
            let node = wn.nodes[k];
            if let Some((m, _, tf)) = w {
                if old.map(|o| o.0) != Some(m) || mat_changed {
                    ctx.set_mesh3d(node, Some(MeshId(m)), Some(wmat));
                    wn.mat[k] = wmat.0;
                }
                ctx.set_transform3d(
                    node,
                    Tf3 {
                        pos: Vec3::new(tf[0], tf[1], tf[2]),
                        rot: Quat::from_xyzw(tf[3], tf[4], tf[5], tf[6]),
                        scale: Vec3::new(1.0, tf[7].max(0.05), 1.0),
                    },
                );
            }
            if old.is_some() != w.is_some() {
                ctx.set_visible(node, w.is_some());
            }
            wn.shown[k] = w;
        }
        (tris, draws)
    }

    pub fn rim(&self, ctx: &mut Ctx, slot: usize, boost: f32) {
        let c = PLAYER_COLORS[slot].to_linear_array();
        ctx.set_params(
            self.mech_mats[slot],
            0,
            &[[
                c[0] * 2.0 + 0.2,
                c[1] * 2.0 + 0.2,
                c[2] * 2.0 + 0.2,
                1.0 + boost,
            ]],
        );
    }
}

/// Whether building `b` stands in the way of a camera at `eye`: between
/// it and any of the mech `chests`, or right round the eye (its roof just
/// under or beside the camera would fill the picture). Never the building
/// a mech is standing at (what it's punching stays solid). `margin` widens
/// every test (one already faded stays so until it's clearly out of the
/// way: hysteresis).
pub fn in_the_way(b: &Building, eye: Vec3, chests: &[Vec3], margin: f32) -> bool {
    let h = b.height();
    if b.floors == 0 || h <= 0.0 {
        return false;
    }
    if chests
        .iter()
        .any(|c| b.distance(Vec2::new(c.x, c.z)) < 9.0 - margin)
    {
        return false;
    }
    if b.distance(Vec2::new(eye.x, eye.z)) < 8.0 + margin && eye.y < h + 10.0 + margin {
        return true;
    }
    chests.iter().any(|&c| {
        (1..12).any(|k| {
            let p = eye.lerp(c, k as f32 / 12.0);
            b.distance(Vec2::new(p.x, p.z)) < 0.5 + margin && p.y < h + 0.5 + margin
        })
    })
}

/// A building already turned see-through stays so until it's this far
/// (m) out of the way, and a fade's direction changes at most this often
/// (s): no flicker at the edge of a view.
const FADE_OUT_MARGIN: f32 = 1.5;
const FADE_HOLD: f32 = 0.6;

fn sparkle(pool: &mut Pool, r: &mut Rand, at: Vec3, n: usize, spread: f32) {
    for _ in 0..n {
        let d = Vec3::new(r.r(-1.0, 1.0), r.r(0.0, 1.0), r.r(-1.0, 1.0));
        pool.spawn(debris::Piece {
            pos: at + d * spread * 0.6,
            vel: d * 3.0 + Vec3::Y * 2.0,
            rot: Quat::IDENTITY,
            spin: Vec3::new(r.r(0.0, 6.0), 0.0, 0.0),
            size: r.r(1.2, 2.4),
            age: 0.0,
            life: r.r(0.9, 1.6),
            slot: 0,
        });
    }
}

/// A prop falling over (`t` seconds in): lamps, trees and billboards tip
/// away from what hit them, cars squash flat.
pub fn knocked_tf(kind: PropKind, base: Tf3, dir: f32, t: f32) -> Tf3 {
    let k = (t / 0.6).clamp(0.0, 1.0);
    let away = Vec3::new(dir.sin(), 0.0, dir.cos());
    match kind {
        PropKind::Car => {
            let e = 1.0 - (1.0 - k) * (1.0 - k);
            Tf3 {
                pos: base.pos + away * 1.2 * e,
                rot: base.rot * Quat::from_rotation_z(0.1 * e),
                scale: Vec3::new(1.08, 1.0 - 0.6 * e, 1.05),
            }
        }
        _ => {
            let fall = match kind {
                PropKind::Tree => 1.3,
                PropKind::Billboard => 1.5,
                _ => 1.45,
            };
            let axis = Vec3::Y.cross(away).normalize_or(Vec3::X);
            // Gravity: slow to start, quick at the end, a little bounce.
            let a = fall * k * k - if k >= 1.0 { 0.0 } else { 0.0 };
            Tf3 {
                pos: base.pos,
                rot: Quat::from_axis_angle(axis, a) * base.rot,
                scale: Vec3::ONE,
            }
        }
    }
}

/// Rotation whose local -Y points along `dir` (a limb), its back (+Z) kept
/// toward the mech's back.
fn limb_rot(dir: Vec3) -> Quat {
    let y = -dir.normalize_or(Vec3::NEG_Y);
    let hint = Vec3::new(0.0, 0.2, 1.0);
    let z = (hint - y * hint.dot(y)).normalize_or(Vec3::Z);
    let x = y.cross(z);
    Quat::from_mat3(&Mat3::from_cols(x, y, z))
}

fn body_rot(x: Vec3, up: Vec3) -> Quat {
    let x = x.normalize_or(Vec3::X);
    let y = (up - x * up.dot(x)).normalize_or(Vec3::Y);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

fn blend(a: Vec3, b: Vec3, w: f32) -> Vec3 {
    a.lerp(b, w.clamp(0.0, 1.0)).normalize_or(b)
}

/// The arm's directions during a punch (`t` into it, `h` its height):
/// a short wind-up, the strike forward, a hold, back to the pilot's pose.
fn punch_arm(upper: Vec3, fore: Vec3, side: f32, t: f32, h: f32) -> (Vec3, Vec3) {
    let back = Vec3::new(side * 0.35, -0.4, 0.85).normalize();
    let strike = Vec3::new(side * 0.12, 0.08 + h * 0.4, -1.0).normalize();
    if t < 0.08 {
        let w = t / 0.08;
        (
            blend(upper, back, w),
            blend(fore, Vec3::new(side * 0.1, 0.5, -0.8).normalize(), w),
        )
    } else if t < 0.3 {
        let w = ((t - 0.08) / 0.08).min(1.0);
        (
            blend(back, strike, w),
            blend(Vec3::new(side * 0.1, 0.5, -0.8).normalize(), strike, w),
        )
    } else {
        let w = 1.0 - (t - 0.3) / (PUNCH_ANIM - 0.3);
        (blend(upper, strike, w), blend(fore, strike, w))
    }
}

/// Both arms up, then down hard in front (the slam).
fn slam_arm(upper: Vec3, fore: Vec3, side: f32, t: f32) -> (Vec3, Vec3, f32) {
    let up = Vec3::new(side * 0.3, 1.0, -0.15).normalize();
    let down = Vec3::new(side * 0.25, -0.65, -0.75).normalize();
    if t < SLAM_LAND * 0.7 {
        let w = t / (SLAM_LAND * 0.7);
        (blend(upper, up, w), blend(fore, up, w), 0.0)
    } else if t < 0.5 {
        let w = ((t - SLAM_LAND * 0.7) / (SLAM_LAND * 0.3)).min(1.0);
        (blend(up, down, w), blend(up, down, w), w)
    } else {
        let w = 1.0 - (t - 0.5) / (SLAM_ANIM - 0.5);
        (blend(upper, down, w), blend(fore, down, w), w)
    }
}

/// The 13 parts' world transforms: legs on the stride clock, the upper body
/// from the pilot (or a punch or slam playing).
pub fn mech_pose(m: &Mech, up: &UpperPose) -> [Tf3; art::PARTS] {
    let d = &DIMS;
    let sp = (m.speed / MAX_SPEED).clamp(0.0, 1.0);
    let ph = m.stride * std::f32::consts::PI;
    let swing = 0.42 * sp;
    let th_l = swing * ph.sin();
    let th_r = -th_l;
    let k_l = 0.75 * sp * (ph + 1.2).sin().max(0.0);
    let k_r = 0.75 * sp * (-(ph + 1.2).sin()).max(0.0);
    let leg = |th: f32, k: f32| {
        (
            Vec3::new(0.0, -th.cos(), -th.sin()),
            Vec3::new(0.0, -(th - k).cos(), -(th - k).sin()),
        )
    };
    let (mut tl, mut sl) = leg(th_l, k_l);
    let (mut tr, mut sr) = leg(th_r, k_r);
    // A kick: the leg swings out straight, forward or to its own side (the
    // pilot's leg, mirrored), holds, and comes back down.
    for (leg_i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let Some((t, sideways)) = m.kick[leg_i] else {
            continue;
        };
        let w = if t < KICK_LAND {
            t / KICK_LAND
        } else if t < 0.38 {
            1.0
        } else {
            1.0 - (t - 0.38) / (KICK_ANIM - 0.38)
        };
        let w = w.clamp(0.0, 1.0);
        let w = w * w * (3.0 - 2.0 * w);
        let out = if sideways {
            Vec3::new(side * 1.05f32.sin(), -1.05f32.cos(), -0.15)
        } else {
            Vec3::new(side * 0.08, -1.25f32.cos(), -1.25f32.sin())
        }
        .normalize();
        if leg_i == 0 {
            (tl, sl) = (blend(tl, out, w), blend(sl, out, w));
        } else {
            (tr, sr) = (blend(tr, out, w), blend(sr, out, w));
        }
    }
    let ext = |t: Vec3, s: Vec3| -(t.y * d.thigh + s.y * d.shin);
    // The slam: a crouch as it lands.
    let mut crouch = 0.0;
    let (mut ul, mut fl, mut ur, mut fr) = (up.upper_l, up.fore_l, up.upper_r, up.fore_r);
    if let Some(t) = m.slam {
        let (a, b, c) = slam_arm(ul, fl, -1.0, t);
        let (e, f, _) = slam_arm(ur, fr, 1.0, t);
        (ul, fl, ur, fr) = (a, b, e, f);
        crouch = 1.4 * c;
    }
    if let Some((t, h)) = m.punch[0] {
        (ul, fl) = punch_arm(ul, fl, -1.0, t, h);
    }
    if let Some((t, h)) = m.punch[1] {
        (ur, fr) = punch_arm(ur, fr, 1.0, t, h);
    }
    let hip_h =
        d.foot_h + ext(tl, sl).max(ext(tr, sr)) - crouch - 0.25 * sp * (2.0 * ph).cos().abs();
    let sway = 0.06 * sp * ph.sin();
    let pelvis_rot = Quat::from_rotation_y(sway);
    let px = pelvis_rot * Vec3::X;
    let root = Vec3::new(0.0, hip_h, 0.0);
    let hl = root - px * d.hip_w * 0.5 - Vec3::Y * 0.4;
    let hr = root + px * d.hip_w * 0.5 - Vec3::Y * 0.4;
    let kl = hl + tl * d.thigh;
    let kr = hr + tr * d.thigh;
    let al = kl + sl * d.shin;
    let ar = kr + sr * d.shin;
    // The chest: the pilot's lean, a forward lean with speed, a crunch
    // into a slam, a counter-sway.
    let lean_fwd = 0.12 * sp + 0.25 * crouch / 1.4;
    let chest_up = (up.torso + Vec3::new(0.0, 0.0, -lean_fwd)).normalize();
    let chest_rot = body_rot(Quat::from_rotation_y(-sway * 0.6) * Vec3::X, chest_up);
    let cx = chest_rot * Vec3::X;
    let cy = chest_rot * Vec3::Y;
    let waist = root + Vec3::Y * d.waist;
    let top = waist + cy * d.torso;
    let shl = top - cx * d.shoulder_w * 0.5 - cy * 1.0;
    let shr = top + cx * d.shoulder_w * 0.5 - cy * 1.0;
    let el = shl + ul * d.upper;
    let er = shr + ur * d.upper;
    let local = [
        (root, pelvis_rot),
        (waist, chest_rot),
        (top - cy * 0.3, chest_rot),
        (shl, limb_rot(ul)),
        (el, limb_rot(fl)),
        (shr, limb_rot(ur)),
        (er, limb_rot(fr)),
        (hl, limb_rot(tl)),
        (kl, limb_rot(sl)),
        (Vec3::new(al.x, al.y.max(d.foot_h), al.z), pelvis_rot),
        (hr, limb_rot(tr)),
        (kr, limb_rot(sr)),
        (Vec3::new(ar.x, ar.y.max(d.foot_h), ar.z), pelvis_rot),
    ];
    let yaw = Quat::from_rotation_y(-m.yaw);
    let base = Vec3::new(m.pos.x, 0.0, m.pos.y);
    local.map(|(p, r)| Tf3 {
        pos: base + yaw * p,
        rot: yaw * r,
        scale: Vec3::ONE,
    })
}

/// Where the pilot's little figure stands: on a platform on the mech's
/// right shoulder, facing the way it walks.
pub fn pilot_spot(m: &Mech, pose: &[Tf3; art::PARTS]) -> (Vec3, Quat) {
    let shoulder = pose[art::UPPER_R];
    let chest = pose[art::CHEST];
    let up = chest.rot * Vec3::Y;
    (
        shoulder.pos + up * 2.0 + chest.rot * Vec3::new(0.4, 0.0, 0.6),
        Quat::from_rotation_y(-m.yaw),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standing_mech_stands_on_its_feet() {
        let m = Mech::new(0, Vec2::ZERO, 0.0);
        let p = mech_pose(&m, &UpperPose::default());
        for foot in [art::FOOT_L, art::FOOT_R] {
            assert!(
                (p[foot].pos.y - DIMS.foot_h).abs() < 0.05,
                "{:?}",
                p[foot].pos
            );
        }
        // About 16 m to the top of the head.
        assert!(
            (14.0..18.0).contains(&(p[art::HEAD].pos.y + 2.5)),
            "{:?}",
            p[art::HEAD].pos
        );
    }

    #[test]
    fn walking_keeps_a_foot_on_the_ground() {
        let mut m = Mech::new(0, Vec2::ZERO, 0.7);
        m.speed = MAX_SPEED;
        for i in 0..40 {
            m.stride = i as f32 * 0.05;
            let p = mech_pose(&m, &UpperPose::default());
            let low = p[art::FOOT_L].pos.y.min(p[art::FOOT_R].pos.y);
            assert!(
                (low - DIMS.foot_h).abs() < 0.06,
                "stride {}: {low}",
                m.stride
            );
        }
    }

    #[test]
    fn a_kicking_leg_reaches_out_while_the_other_stands() {
        let mut m = Mech::new(0, Vec2::ZERO, 0.0);
        m.kick[1] = Some((0.3, false));
        let p = mech_pose(&m, &UpperPose::default());
        // The right foot is out ahead (-z) and up; the left stays planted.
        assert!(
            p[art::FOOT_R].pos.z < -4.0 && p[art::FOOT_R].pos.y > 2.0,
            "{:?}",
            p[art::FOOT_R].pos
        );
        assert!((p[art::FOOT_L].pos.y - DIMS.foot_h).abs() < 0.06);
        m.kick[1] = Some((0.3, true));
        let p = mech_pose(&m, &UpperPose::default());
        assert!(
            p[art::FOOT_R].pos.x > 4.0,
            "a side kick goes out to its own side: {:?}",
            p[art::FOOT_R].pos
        );
    }

    #[test]
    fn only_buildings_in_a_cameras_way_turn_see_through() {
        let city = City::new(1, 1);
        let b = city
            .buildings
            .iter()
            .find(|b| b.kind == Kind::Condemned && b.floors >= 4)
            .unwrap();
        let chest = |p: Vec2| Vec3::new(p.x, 10.0, p.y);
        // A mech on the far side (+z), the camera low on the near side (-z):
        // the building is between them.
        let mech = b.pos + Vec2::new(0.0, b.half.y + 25.0);
        let eye = Vec3::new(b.pos.x, 8.0, b.pos.y - b.half.y - 20.0);
        assert!(in_the_way(b, eye, &[chest(mech)], 0.0));
        // Off to one side of that line: not in the way.
        let side = Vec3::new(b.pos.x + b.half.x + 30.0, 8.0, b.pos.y - b.half.y - 20.0);
        assert!(!in_the_way(
            b,
            side,
            &[chest(b.pos + Vec2::new(b.half.x + 30.0, b.half.y + 25.0))],
            0.0
        ));
        // The camera right over its roof: in the way.
        assert!(in_the_way(
            b,
            Vec3::new(b.pos.x, b.height() + 4.0, b.pos.y),
            &[chest(mech)],
            0.0
        ));
        // The building a mech is punching never fades.
        let at = b.pos + Vec2::new(0.0, b.half.y + 7.0);
        assert!(!in_the_way(
            b,
            Vec3::new(at.x, 20.0, at.y - 60.0),
            &[chest(at)],
            0.0
        ));
        // Just past its side wall (1 m clear of the line of sight): out of
        // the way for a solid building, still in it for one already faded
        // (it stays faded until clearly out: no flicker at the edge).
        let x = b.pos.x + b.half.x + 1.0;
        let (e, c) = (
            Vec3::new(x, 8.0, b.pos.y - b.half.y - 20.0),
            chest(Vec2::new(x, b.pos.y + b.half.y + 25.0)),
        );
        assert!(!in_the_way(b, e, &[c], 0.0));
        assert!(in_the_way(b, e, &[c], FADE_OUT_MARGIN));
    }

    #[test]
    fn a_knocked_lamp_ends_lying_down_away_from_the_hit() {
        let base = Tf3::IDENTITY;
        let tf = knocked_tf(PropKind::Lamp, base, 0.0, 2.0);
        let top = tf.rot * Vec3::Y;
        assert!(top.y < 0.3 && top.z > 0.9, "{top:?}");
        let car = knocked_tf(PropKind::Car, base, 1.0, 2.0);
        assert!(car.scale.y < 0.5);
    }
}
