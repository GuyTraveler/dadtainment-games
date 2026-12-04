//! The discoveries, staged: every find wakes slowly, mysterious and calm,
//! never a party (docs/LOST-TEMPLE.md, *Discoveries*).
//!
//! A [`Stage`] is one reveal's light, built with the level (nothing is
//! built during play) and reused:
//! - **glints:** carved glyphs lighting one by one, running along the
//!   walls towards the find (one instanced draw);
//! - **a shaft of light** down onto it, with **dust** hanging and sifting
//!   in it;
//! - **a glow waking inside it** (a soft halo), and **motes** spiralling
//!   up from it;
//! - **one temporary light**, which comes down through the ceiling onto
//!   the find (a point light's range fades it in and out smoothly: it
//!   can't be dimmed).
//!
//! Everything else is additive particles and emissive surfaces, so a
//! reveal costs a few hundred triangles and one light. Each region has its
//! own colour: jade in the jungle, gold in the desert, ice blue in the
//! snow. The words (on screen, and the guide's voice) are here too.

use std::f32::consts::PI;

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, Node};

use crate::art::{self, Mb, smoothstep};
use crate::region::Region;
use crate::temple::Find;

/// Glints in one reveal, at most.
pub const GLINTS: usize = 40;
const MOTES: usize = 70;
const DUST: usize = 56;
const MOTE_SIZE: f32 = 0.035;
const DUST_SIZE: f32 = 0.03;
/// A glint wakes over this long.
const WAKE: f32 = 0.35;
/// Each part fades in and out over these.
const FADE_IN: f32 = 0.7;
const FADE_OUT: f32 = 0.9;
/// The temporary light: this high above the find once down, and this far
/// above when it starts (beyond its range, so it fades in by coming down).
const LIGHT_LOW: f32 = 2.4;
const LIGHT_HIGH: f32 = 13.0;

/// The region's light for its discoveries (linear): jade, gold, ice blue.
pub fn tint(region: Region) -> Vec3 {
    match region {
        Region::Jungle => Vec3::new(0.32, 1.0, 0.6),
        Region::Desert => Vec3::new(1.0, 0.7, 0.28),
        Region::Snow => Vec3::new(0.5, 0.78, 1.0),
    }
}

/// The region's colour for the words on screen.
pub fn word_colour(region: Region) -> Color {
    match region {
        Region::Jungle => Color::srgb(0.6, 1.0, 0.78),
        Region::Desert => Color::srgb(1.0, 0.85, 0.5),
        Region::Snow => Color::srgb(0.74, 0.9, 1.0),
    }
}

/// A part of a reveal that fades in from `from` and out by `until`.
fn env(t: f32, from: f32, until: f32) -> f32 {
    smoothstep(from, from + FADE_IN, t) * (1.0 - smoothstep(until - FADE_OUT, until, t))
}

/// A glyph on the run of light: where, the way its face looks, its size,
/// and when it wakes (seconds into the reveal).
#[derive(Clone, Copy, Debug)]
pub struct Glint {
    pub pos: Vec3,
    pub face: Vec3,
    pub size: f32,
    pub at: f32,
}

/// One reveal's staging. Times are seconds into it; every part is
/// optional.
#[derive(Clone, Debug, Default)]
pub struct Show {
    /// How long it lasts (everything has faded by then).
    pub secs: f32,
    /// The find: the halo and the motes rise here; the light comes down
    /// onto it.
    pub focus: Vec3,
    pub glints: Vec<Glint>,
    /// The glints fade out by then (0: at the end).
    pub glints_until: f32,
    /// A soft glow waking inside the find: size (m), from, until.
    pub halo: Option<(f32, f32, f32)>,
    /// The glow somewhere else than the find (a switch, a door's gem).
    pub halo_at: Option<Vec3>,
    /// Motes spiralling up from the find: radius, height, from, until.
    pub motes: Option<(f32, f32, f32, f32)>,
    /// A shaft of light down onto the find from this high above it: from,
    /// until.
    pub shaft: Option<(f32, f32, f32)>,
    /// Dust sifting down from a ledge: where, how wide, how far it falls,
    /// from, until.
    pub dust: Option<(Vec3, f32, f32, f32, f32)>,
    /// The light coming down onto the find: from, until.
    pub light: Option<(f32, f32)>,
    /// The motes' and the dust's size (0: as built, 1).
    pub scale: f32,
}

impl Show {
    pub fn new(secs: f32, focus: Vec3) -> Show {
        Show {
            secs,
            focus,
            ..Show::default()
        }
    }
}

/// The rotation that turns a glint (facing +Z) to face `face`.
pub fn facing(face: Vec3) -> Quat {
    let up = if face.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    look_rotation(-face, up)
}

/// A run of glints along a straight line, waking one after the other.
pub fn run(
    from: Vec3,
    to: Vec3,
    face: Vec3,
    n: usize,
    size: f32,
    t0: f32,
    step: f32,
) -> Vec<Glint> {
    (0..n)
        .map(|k| {
            let u = if n > 1 {
                k as f32 / (n - 1) as f32
            } else {
                0.0
            };
            Glint {
                pos: from.lerp(to, u),
                face,
                size,
                at: t0 + k as f32 * step,
            }
        })
        .collect()
}

/// A carved glyph that lights: a diamond frame with a dot inside (in the
/// XY plane, facing +Z, 1 m across; both sides).
fn glint_mesh() -> Mb {
    let mut m = Mb::new();
    let c = Vec3::ONE;
    let ring = |r: f32| {
        [
            Vec3::new(0.0, -r, 0.0),
            Vec3::new(r, 0.0, 0.0),
            Vec3::new(0.0, r, 0.0),
            Vec3::new(-r, 0.0, 0.0),
        ]
    };
    let (outer, inner) = (ring(0.5), ring(0.36));
    for k in 0..4 {
        let (a, b, ia, ib) = (outer[k], outer[(k + 1) % 4], inner[k], inner[(k + 1) % 4]);
        m.quad(a, b, ib, ia, c, 1.0);
        m.quad(a, ia, ib, b, c, 1.0);
    }
    let d = ring(0.16);
    m.quad(d[0], d[1], d[2], d[3], c * 1.3, 1.0);
    m.quad(d[0], d[3], d[2], d[1], c * 1.3, 1.0);
    m
}

/// The reveal particles' material (assets/shaders/reveal.wgsl).
fn reveal_mat(alpha: Alpha, params: &[[f32; 4]]) -> ShaderMat<'_> {
    ShaderMat {
        alpha,
        vertex: true,
        double_sided: true,
        depth_write: false,
        params,
        ..ShaderMat::new(ShaderSrc::Asset("shaders/reveal.wgsl"))
    }
}

pub struct Stage {
    colour: Vec3,
    glints: Node,
    glint_mat: MaterialId,
    motes: Node,
    motes_mat: MaterialId,
    dust: Node,
    dust_mat: MaterialId,
    halo: Node,
    halo_mat: MaterialId,
    shaft: Node,
    shaft_mat: MaterialId,
    light: Node,
    show: Option<Show>,
    t: f32,
    /// Triangles drawn while it plays.
    tris: usize,
    all: Vec<Node>,
}

impl Stage {
    /// A stage in the region's colour. `dust`: the colour of its dust;
    /// `lumens`: its light.
    pub fn new(ctx: &mut Ctx, region: Region, lumens: f32) -> Stage {
        let col = tint(region);
        let gm = glint_mesh();
        let mut tris = gm.tris() * GLINTS;
        let gmesh = ctx.mesh3d(&gm.m);
        let glint_mat = ctx.material3d(&Pbr {
            base: Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
            unlit: true,
            double_sided: true,
            ..Pbr::default()
        });
        // (Spawned real-sized, then hidden: a group of all-empty items
        // may never draw.)
        let items = vec![Tf3::at_v(Vec3::new(0.0, -500.0, 0.0)); GLINTS];
        let glints = ctx.instances3d(
            gmesh,
            glint_mat,
            None,
            &items,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let pm = art::particles(MOTES, 1.0, &[Vec3::ONE]);
        tris += pm.tris();
        let pmesh = ctx.mesh3d(&pm.m);
        let motes_mat = ctx.shader_material(&reveal_mat(
            Alpha::Add,
            &[
                [0.6, 2.2, 1.2, 1.0],
                [0.035, 0.0, 0.0, 0.0],
                [col.x * 3.0, col.y * 3.0, col.z * 3.0, 0.0],
            ],
        ));
        let motes = ctx.spawn3d_with(
            Some(pmesh),
            Some(motes_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let dm = art::particles(DUST, 1.0, &[Vec3::ONE]);
        tris += dm.tris();
        let dmesh = ctx.mesh3d(&dm.m);
        let dust_col = if region == Region::Snow {
            [0.85, 0.9, 1.0]
        } else {
            [0.78, 0.7, 0.56]
        };
        let dust_mat = ctx.shader_material(&reveal_mat(
            Alpha::Blend,
            &[
                [1.2, -3.0, 0.0, 1.0],
                [0.03, 1.0, 0.0, 0.0],
                [dust_col[0], dust_col[1], dust_col[2], 0.0],
            ],
        ));
        let dust = ctx.spawn3d_with(
            Some(dmesh),
            Some(dust_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let hm = art::particles(1, 1.0, &[Vec3::ONE]);
        tris += hm.tris();
        let hmesh = ctx.mesh3d(&hm.m);
        let halo_mat = ctx.shader_material(&reveal_mat(
            Alpha::Add,
            &[
                [0.0; 4],
                [0.6, 2.0, 0.0, 0.0],
                [col.x * 2.0, col.y * 2.0, col.z * 2.0, 0.0],
            ],
        ));
        let halo = ctx.spawn3d_with(
            Some(hmesh),
            Some(halo_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let sm = art::shaft_cone();
        tris += sm.tris();
        let smesh = ctx.mesh3d(&sm.m);
        let shaft_params = [
            [col.x * 0.6 + 0.4, col.y * 0.6 + 0.4, col.z * 0.6 + 0.4, 0.0],
            [1.5, 40.0, 0.0, 0.0],
        ];
        let shaft_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Add,
            double_sided: true,
            depth_write: false,
            fog: false,
            params: &shaft_params,
            ..ShaderMat::new(ShaderSrc::Asset("shaders/shaft.wgsl"))
        });
        let shaft = ctx.spawn3d_with(
            Some(smesh),
            Some(shaft_mat),
            None,
            Tf3::IDENTITY,
            op::NODEF_VISIBLE | op::NODEF_NO_CULL,
            1,
        );
        let lc = col * 0.55 + Vec3::splat(0.45);
        let light = ctx.light3d(
            &Light::point(Color::linear_rgba(lc.x, lc.y, lc.z, 1.0), lumens, 8.0),
            None,
            Tf3::at(0.0, -500.0, 0.0),
        );
        let all = vec![glints, motes, dust, halo, shaft, light];
        for &n in &all {
            ctx.set_visible(n, false);
        }
        Stage {
            colour: col,
            glints,
            glint_mat,
            motes,
            motes_mat,
            dust,
            dust_mat,
            halo,
            halo_mat,
            shaft,
            shaft_mat,
            light,
            show: None,
            t: 0.0,
            tris,
            all,
        }
    }

    pub fn playing(&self) -> bool {
        self.show.is_some()
    }

    /// How far through its reveal (1 when idle: the one to reuse first).
    pub fn progress(&self) -> f32 {
        self.show
            .as_ref()
            .map_or(1.0, |s| self.t / s.secs.max(0.01))
    }

    /// Triangles drawn while playing.
    pub fn max_tris(&self) -> usize {
        self.tris
    }

    /// Triangles drawn now.
    pub fn tris(&self) -> usize {
        if self.show.is_some() { self.tris } else { 0 }
    }

    /// Starts a reveal (stopping one still playing).
    pub fn start(&mut self, ctx: &mut Ctx, show: Show) {
        self.t = 0.0;
        let f = show.focus;
        ctx.set_transform3d(self.motes, Tf3::at_v(f));
        ctx.set_transform3d(self.halo, Tf3::at_v(show.halo_at.unwrap_or(f)));
        if let Some((h, ..)) = show.shaft {
            // The cone's top ring (radius 1) at the ceiling, widening to
            // its foot (1.9) at the find.
            ctx.set_transform3d(
                self.shaft,
                Tf3 {
                    pos: f + Vec3::Y * h,
                    rot: Quat::IDENTITY,
                    scale: Vec3::new(0.32, h + 0.4, 0.32),
                },
            );
        }
        if let Some((at, ..)) = show.dust {
            ctx.set_transform3d(self.dust, Tf3::at_v(at));
        }
        let k = if show.scale > 0.0 { show.scale } else { 1.0 };
        ctx.set_params(self.motes_mat, 1, &[[MOTE_SIZE * k, 0.0, 0.0, 0.0]]);
        ctx.set_params(self.dust_mat, 1, &[[DUST_SIZE * k, 1.0, 0.0, 0.0]]);
        let hidden = vec![
            Tf3 {
                scale: Vec3::ZERO,
                ..Tf3::IDENTITY
            };
            GLINTS
        ];
        ctx.set_instances3d(self.glints, 0, &hidden);
        ctx.set_visible(self.glints, !show.glints.is_empty());
        ctx.set_visible(self.motes, show.motes.is_some());
        ctx.set_visible(self.halo, show.halo.is_some());
        ctx.set_visible(self.shaft, show.shaft.is_some());
        ctx.set_visible(self.dust, show.dust.is_some());
        ctx.set_visible(self.light, false);
        self.show = Some(show);
        self.update(ctx, 0.0);
    }

    /// Stops at once (leaving the temple, a new round).
    pub fn stop(&mut self, ctx: &mut Ctx) {
        self.show = None;
        for &n in &self.all {
            ctx.set_visible(n, false);
        }
    }

    /// One frame.
    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(s) = self.show.as_ref() else { return };
        self.t += dt;
        let t = self.t;
        if t > s.secs {
            self.stop(ctx);
            return;
        }
        let col = self.colour;
        // The glints wake one by one, then glow on until they fade.
        if !s.glints.is_empty() {
            let until = if s.glints_until > 0.0 {
                s.glints_until
            } else {
                s.secs
            };
            let last = s.glints.iter().map(|g| g.at).fold(0.0, f32::max) + WAKE;
            if t < last + dt * 2.0 {
                let items: Vec<Tf3> = s
                    .glints
                    .iter()
                    .take(GLINTS)
                    .map(|g| {
                        let k = smoothstep(g.at, g.at + WAKE, t);
                        Tf3 {
                            pos: g.pos,
                            rot: facing(g.face),
                            scale: Vec3::splat(g.size * k),
                        }
                    })
                    .collect();
                ctx.set_instances3d(self.glints, 0, &items);
            }
            let k = 1.0 - smoothstep(until - FADE_OUT, until, t);
            let g = col * 3.2 * k;
            ctx.set_params(self.glint_mat, 0, &[[g.x, g.y, g.z, 1.0]]);
            if t > until {
                ctx.set_visible(self.glints, false);
            }
        }
        if let Some((size, from, until)) = s.halo {
            let k = env(t, from, until);
            // It swells a little as it wakes.
            ctx.set_params(
                self.halo_mat,
                1,
                &[
                    [size * (0.7 + 0.3 * k), 2.0, 0.0, 0.0],
                    [col.x * 1.5, col.y * 1.5, col.z * 1.5, k * 0.85],
                ],
            );
        }
        if let Some((radius, height, from, until)) = s.motes {
            let k = env(t, from, until);
            ctx.set_params(self.motes_mat, 0, &[[radius, height, 1.2, 1.0]]);
            ctx.set_params(
                self.motes_mat,
                2,
                &[[col.x * 3.0, col.y * 3.0, col.z * 3.0, k]],
            );
        }
        if let Some((_, spread, fall, from, until)) = s.dust {
            let k = env(t, from, until);
            ctx.set_params(self.dust_mat, 0, &[[spread, -fall, 0.0, 1.0]]);
            let d = if col.z > col.x {
                [0.85, 0.9, 1.0]
            } else {
                [0.78, 0.7, 0.56]
            };
            ctx.set_params(self.dust_mat, 2, &[[d[0], d[1], d[2], 0.55 * k]]);
        }
        if let Some((_, from, until)) = s.shaft {
            let k = env(t, from, until);
            let c = col * 0.6 + Vec3::splat(0.4);
            ctx.set_params(self.shaft_mat, 0, &[[c.x, c.y, c.z, 0.9 * k]]);
        }
        if let Some((from, until)) = s.light {
            let k = env(t, from, until);
            let on = k > 0.002;
            ctx.set_visible(self.light, on);
            if on {
                // Down from beyond its range: it brightens as it comes.
                let y = LIGHT_LOW + (LIGHT_HIGH - LIGHT_LOW) * (1.0 - k);
                ctx.set_transform3d(self.light, Tf3::at_v(s.focus + Vec3::Y * y));
            }
        }
    }

    pub fn destroy(&mut self, ctx: &mut Ctx) {
        self.show = None;
        for n in self.all.drain(..) {
            ctx.despawn(n);
        }
    }
}

/// A few stages to share (a torch can light a room's carvings and find a
/// cracked wall in the same moment; two players apart can each find
/// something).
pub struct Stages {
    pub list: Vec<Stage>,
}

impl Stages {
    pub fn new(ctx: &mut Ctx, region: Region, n: usize, lumens: f32) -> Stages {
        Stages {
            list: (0..n).map(|_| Stage::new(ctx, region, lumens)).collect(),
        }
    }

    /// Plays a reveal on a free stage (or the one furthest through).
    pub fn play(&mut self, ctx: &mut Ctx, show: Show) {
        if let Some(s) = self
            .list
            .iter_mut()
            .max_by(|a, b| a.progress().total_cmp(&b.progress()))
        {
            s.start(ctx, show);
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for s in &mut self.list {
            s.update(ctx, dt);
        }
    }

    pub fn stop(&mut self, ctx: &mut Ctx) {
        for s in &mut self.list {
            s.stop(ctx);
        }
    }

    pub fn tris(&self) -> usize {
        self.list.iter().map(|s| s.tris()).sum()
    }

    pub fn destroy(&mut self, ctx: &mut Ctx) {
        for mut s in self.list.drain(..) {
            s.destroy(ctx);
        }
    }
}

/// An arc of glints on a wall round a point (`across`: along the wall),
/// from both sides up to the top, waking from the ends inwards.
pub fn arc(
    centre: Vec3,
    across: Vec3,
    face: Vec3,
    r: f32,
    n: usize,
    size: f32,
    t0: f32,
    step: f32,
) -> Vec<Glint> {
    let mut out = Vec::new();
    for k in 0..n {
        let a = PI * (0.08 + 0.42 * k as f32 / (n.max(2) - 1) as f32);
        for s in [-1.0f32, 1.0] {
            let p = centre + across * (s * a.cos() * r) + Vec3::Y * (a.sin() * r);
            out.push(Glint {
                pos: p,
                face,
                size,
                at: t0 + k as f32 * step,
            });
        }
    }
    out
}

// ---------------------------------------------------------------- words

/// What kind of discovery a reveal is (for its words and sounds).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Find(Find),
    /// A cracked wall in the temple gives way: a secret passage.
    Passage,
    /// The trail's cracked wall: a hidden alcove.
    Alcove,
    /// The torch lights a room's hidden carvings.
    Carvings,
    /// The switch found in the dark.
    Switch,
    /// The sunbeam on the gem.
    Mirror,
    /// The temple's seal.
    Seal,
    Treasure,
}

/// A region's animal stone (`Find::Idol` in the rules): carved in the
/// region's own stone, it wakes in character.
pub fn stone_name(region: Region) -> &'static str {
    match region {
        Region::Jungle => "The Parrot Stone",
        Region::Desert => "The Fox Stone",
        Region::Snow => "The Owl Stone",
    }
}

/// A reveal's words: the first, as it stirs (none for a small one), and
/// the payoff as it wakes. Short, calm and kind.
pub fn words(kind: Kind, region: Region) -> (Option<&'static str>, String) {
    match kind {
        Kind::Find(Find::Idol) => (
            Some("Something stirs in the stone..."),
            format!("{} awakens", stone_name(region)),
        ),
        Kind::Find(Find::Mural) => (
            Some("The old walls remember..."),
            "The mural tells its story".into(),
        ),
        Kind::Find(Find::Map) => (Some("An old map unrolls..."), "It shows the way on".into()),
        Kind::Find(Find::Cache) => (
            Some("Something glints in the dark..."),
            "A secret cache of relics".into(),
        ),
        Kind::Passage => (
            Some("The cracks begin to glow..."),
            "A secret passage opens".into(),
        ),
        Kind::Alcove => (
            Some("The cracks begin to glow..."),
            "A hidden alcove".into(),
        ),
        Kind::Carvings => (None, "Carvings wake in the torchlight".into()),
        Kind::Switch => (Some("The switch glows..."), "The door opens".into()),
        Kind::Mirror => (
            Some("The gem drinks the sunlight..."),
            "The way to the treasure opens".into(),
        ),
        Kind::Seal => (Some("The carvings wake..."), "The seal opens".into()),
        Kind::Treasure => (
            Some("Something shines in the dark..."),
            format!("{} awakens", capital(region.treasure())),
        ),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// Whether the guide speaks the payoff (the bigger moments; the small ones
/// are only words on screen, so it never chatters).
pub fn spoken(kind: Kind) -> bool {
    !matches!(kind, Kind::Carvings | Kind::Switch | Kind::Alcove)
}

/// Every line the guide can speak, for DadTainment's tools/tts.
pub fn all_spoken() -> Vec<String> {
    let kinds = [
        Kind::Find(Find::Idol),
        Kind::Find(Find::Mural),
        Kind::Find(Find::Map),
        Kind::Find(Find::Cache),
        Kind::Passage,
        Kind::Alcove,
        Kind::Carvings,
        Kind::Switch,
        Kind::Mirror,
        Kind::Seal,
        Kind::Treasure,
    ];
    let mut out: Vec<String> = Vec::new();
    for region in Region::ALL {
        for k in kinds {
            let line = words(k, region).1;
            if spoken(k) && !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// A slow eased 0..1 between two times.
pub fn ease(t: f32, from: f32, to: f32) -> f32 {
    smoothstep(from, to, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_short_calm_and_kind() {
        for region in Region::ALL {
            for k in [
                Kind::Find(Find::Idol),
                Kind::Find(Find::Mural),
                Kind::Find(Find::Map),
                Kind::Find(Find::Cache),
                Kind::Passage,
                Kind::Alcove,
                Kind::Carvings,
                Kind::Switch,
                Kind::Mirror,
                Kind::Seal,
                Kind::Treasure,
            ] {
                let (a, b) = words(k, region);
                for l in a.into_iter().map(str::to_string).chain([b]) {
                    assert!(l.len() <= 34, "{l}");
                    let lower = l.to_lowercase();
                    for w in [
                        "scary",
                        "dark magic",
                        "monster",
                        "danger",
                        "fail",
                        "miss",
                        "lose",
                        "wrong",
                        "!",
                    ] {
                        assert!(!lower.contains(w), "{l}");
                    }
                }
            }
        }
    }

    /// The list for the pre-rendered voice clips (`SAY_LINES=1 cargo test
    /// -p lost-temple write_say_lines` rewrites it) matches what the game
    /// can say.
    #[test]
    fn write_say_lines() {
        let mut text = String::from(
            "# Lost Temple's spoken lines (reveal.rs all_spoken), for DadTainment's tools/tts.\n",
        );
        for l in all_spoken() {
            text.push_str(&l);
            text.push('\n');
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/say-lines.txt");
        if std::env::var("SAY_LINES").is_ok() {
            std::fs::write(path, &text).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .replace("\r\n", "\n"),
            text,
            "say-lines.txt is out of date: SAY_LINES=1 cargo test -p lost-temple write_say_lines"
        );
    }

    /// Every spoken line has its pre-rendered clip (DadTainment's tools/tts:
    /// say-lines.txt assets), so the phone's own text-to-speech never reads one.
    #[test]
    fn every_spoken_line_has_a_clip() {
        for l in all_spoken() {
            let name = dadtainment_sdk::speech::clip_name(&l, dadtainment_sdk::Voice::Guide);
            let path = format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"));
            assert!(
                std::path::Path::new(&path).exists(),
                "no clip for {l:?} ({name}): cargo run --release --manifest-path <dadtainment>/tools/tts/Cargo.toml -- say-lines.txt assets"
            );
        }
    }

    #[test]
    fn a_stage_plays_then_ends_on_its_own() {
        let mut ctx = Ctx::new();
        let mut st = Stage::new(&mut ctx, Region::Desert, 3.0e5);
        let mut show = Show::new(4.0, Vec3::new(0.0, 1.0, 0.0));
        show.glints = run(Vec3::ZERO, Vec3::X * 3.0, Vec3::Z, 8, 0.2, 0.2, 0.1);
        show.halo = Some((0.6, 1.0, 4.0));
        show.motes = Some((0.5, 2.0, 1.5, 4.0));
        show.shaft = Some((4.0, 0.0, 4.0));
        show.dust = Some((Vec3::Y * 4.0, 1.0, 3.5, 0.0, 3.0));
        show.light = Some((0.2, 4.0));
        st.start(&mut ctx, show);
        let mut t = 0.0;
        while st.playing() {
            st.update(&mut ctx, 1.0 / 30.0);
            t += 1.0 / 30.0;
            assert!(t < 4.2, "still playing at {t} s");
        }
        assert!(t > 3.9);
        assert_eq!(st.tris(), 0);
    }

    #[test]
    fn a_part_fades_in_and_out() {
        assert_eq!(env(0.0, 0.5, 3.0), 0.0);
        assert!((env(2.0, 0.5, 3.0) - 1.0).abs() < 1e-5);
        assert_eq!(env(3.0, 0.5, 3.0), 0.0);
    }
}
