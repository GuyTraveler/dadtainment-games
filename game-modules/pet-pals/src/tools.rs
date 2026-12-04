//! What's drawn over the 3D scene, in 2D: the players' hands (a soft open
//! hand in their colour, right at the animal), the tool or treat in the
//! hand (the painted tools of gear.rs and props.rs), each step's picture
//! of its move (a little figure doing it, a ring filling round it) and
//! soft sparkles.

use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2, mix, shade};

use crate::gear;
use crate::gesture::{Gesture, demo};
use crate::paint::rgb;
use crate::props;

/// Food, held the right way, the end towards the mouth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Food {
    Biscuit,
    Cracker,
    Greens,
    Carrot,
    Pepper,
}

/// The things a player holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Stethoscope,
    Otoscope,
    PenLight,
    Scanner,
    Tweezers,
    Bandage,
    Drops,
    Food(Food),
    Shampoo,
    Sprayer,
    Towel,
    Slicker,
    Comb,
    Clippers,
    Cloth,
    Hay,
    Jug,
    Peas,
    Bandana,
    Ball,
    Wand,
}

/// The 2D meshes, built once (the first time they're needed).
#[derive(Default)]
pub struct Library {
    meshes: Vec<(&'static str, MeshId)>,
}

impl Library {
    pub fn get(
        &mut self,
        ctx: &mut Ctx,
        key: &'static str,
        make: impl FnOnce() -> Shape,
    ) -> MeshId {
        if let Some((_, m)) = self.meshes.iter().find(|(k, _)| *k == key) {
            return *m;
        }
        let m = ctx.mesh(&make(), false);
        self.meshes.push((key, m));
        m
    }
}

impl Tool {
    pub fn mesh(self, ctx: &mut Ctx, lib: &mut Library) -> MeshId {
        match self {
            Tool::Stethoscope => lib.get(ctx, "stethoscope", props::stethoscope),
            Tool::Otoscope => lib.get(ctx, "otoscope", gear::otoscope),
            Tool::PenLight => lib.get(ctx, "pen_light", gear::pen_light),
            Tool::Scanner => lib.get(ctx, "scanner", gear::scanner),
            Tool::Tweezers => lib.get(ctx, "tweezers", props::tweezers),
            Tool::Bandage => lib.get(ctx, "bandage", props::bandage_roll),
            Tool::Drops => lib.get(ctx, "ear_drops", props::ear_drops),
            Tool::Food(Food::Biscuit) => lib.get(ctx, "bone", props::treat_bone),
            Tool::Food(Food::Cracker) => lib.get(ctx, "fish", props::treat_fish),
            Tool::Food(Food::Greens) => lib.get(ctx, "greens", props::greens),
            Tool::Food(Food::Carrot) => lib.get(ctx, "carrot", props::carrot),
            Tool::Food(Food::Pepper) => lib.get(ctx, "pepper", gear::pepper),
            Tool::Shampoo => lib.get(ctx, "shampoo", gear::shampoo),
            Tool::Sprayer => lib.get(ctx, "sprayer", gear::sprayer),
            Tool::Towel => lib.get(ctx, "towel", props::towel),
            Tool::Slicker => lib.get(ctx, "slicker", gear::slicker),
            Tool::Comb => lib.get(ctx, "comb", gear::comb),
            Tool::Clippers => lib.get(ctx, "clippers", gear::clippers),
            Tool::Cloth => lib.get(ctx, "cloth", gear::cloth),
            Tool::Hay => lib.get(ctx, "hay", gear::hay),
            Tool::Jug => lib.get(ctx, "jug", gear::jug),
            Tool::Peas => lib.get(ctx, "pea_dish", gear::pea_dish),
            Tool::Bandana => lib.get(ctx, "bandana", props::bandana),
            Tool::Ball => lib.get(ctx, "ball", props::ball),
            Tool::Wand => lib.get(ctx, "wand", props::feather_wand),
        }
    }

    /// Its working end, from where it's held (the drawing's units).
    pub fn tip(self) -> Vec2 {
        match self {
            Tool::Stethoscope => props::STETHO_TIP,
            Tool::Otoscope => gear::OTOSCOPE_TIP,
            Tool::PenLight => gear::PENLIGHT_TIP,
            Tool::Scanner => gear::SCANNER_TIP,
            Tool::Tweezers => props::TWEEZERS_TIP,
            Tool::Drops => props::DROPS_TIP,
            Tool::Clippers => gear::CLIPPERS_TIP,
            Tool::Shampoo => gear::SHAMPOO_TIP,
            Tool::Sprayer => gear::SPRAYER_TIP,
            Tool::Jug => gear::JUG_TIP,
            Tool::Hay => gear::HAY_TIP,
            Tool::Peas => gear::PEAS_TIP,
            Tool::Wand => props::WAND_TIP,
            Tool::Food(Food::Biscuit) => Vec2::new(-34.0, 0.0),
            Tool::Food(Food::Cracker) => Vec2::new(-30.0, 0.0),
            Tool::Food(Food::Greens) => Vec2::new(0.0, 44.0),
            Tool::Food(Food::Carrot) => Vec2::new(4.0, -44.0),
            Tool::Food(Food::Pepper) => Vec2::new(0.0, -40.0),
            _ => Vec2::ZERO,
        }
    }
}

// ---- the hands ---------------------------------------------------------------------

/// A soft open hand, palm towards us, in a player's colour with a white
/// rim (the right hand; mirrored for the left): about 110 tall.
pub fn hand(c: Color, left: bool) -> Shape {
    let mut s = Shape::new();
    let fingers = [
        (Vec2::new(-20.0, 22.0), Vec2::new(-27.0, 56.0)),
        (Vec2::new(-6.0, 26.0), Vec2::new(-7.0, 66.0)),
        (Vec2::new(8.0, 26.0), Vec2::new(11.0, 63.0)),
        (Vec2::new(21.0, 20.0), Vec2::new(28.0, 50.0)),
    ];
    let thumb = (Vec2::new(-24.0, -6.0), Vec2::new(-48.0, 18.0));
    let rim = Color::srgb(1.0, 1.0, 1.0);
    let (light, dark) = (mix(c, Color::WHITE, 0.45), shade(c, 0.85));
    s.glow(
        Vec2::new(0.0, 6.0),
        Vec2::new(78.0, 84.0),
        c.with_alpha(0.35),
        c.with_alpha(0.0),
    );
    for (a, b) in fingers.iter().chain([&thumb]) {
        s.capsule(*a, *b, 26.0, rim);
    }
    s.rounded_rect(Vec2::new(0.0, -2.0), Vec2::new(64.0, 66.0), 26.0, rim, rim);
    for (a, b) in fingers.iter().chain([&thumb]) {
        s.capsule(*a, *b, 17.0, light);
    }
    s.rounded_rect(
        Vec2::new(0.0, -2.0),
        Vec2::new(55.0, 57.0),
        22.0,
        light,
        dark,
    );
    s.ellipse(
        Vec2::new(-8.0, 8.0),
        Vec2::new(14.0, 10.0),
        Color::srgba(1.0, 1.0, 1.0, 0.35),
    );
    if left {
        s.transform(Vec2::ZERO, 0.0, Vec2::new(-1.0, 1.0));
    }
    s
}

pub fn hand_mesh(ctx: &mut Ctx, lib: &mut Library, slot: usize, left: bool) -> MeshId {
    const KEYS: [[&str; 2]; 4] = [
        ["hand0r", "hand0l"],
        ["hand1r", "hand1l"],
        ["hand2r", "hand2l"],
        ["hand3r", "hand3l"],
    ];
    let c = PLAYER_COLORS[slot % 4];
    lib.get(ctx, KEYS[slot % 4][left as usize], || hand(c, left))
}

// ---- sparkles ----------------------------------------------------------------------

/// A soft four-point twinkle (muted: no banners, just a glint).
pub fn twinkle() -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::splat(22.0),
        Color::srgba(1.0, 0.97, 0.8, 0.55),
        Color::srgba(1.0, 0.95, 0.8, 0.0),
    );
    let pts: Vec<Vec2> = (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            let r = if i % 4 == 0 {
                18.0
            } else if i % 2 == 0 {
                4.0
            } else {
                5.5
            };
            Vec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    s.poly(&pts, Color::srgb(1.0, 0.98, 0.88));
    s
}

/// A little heart (a happy animal, a heartbeat).
pub fn heart() -> Shape {
    let mut s = Shape::new();
    props::heart(&mut s, Vec2::ZERO, 20.0, rgb(250, 110, 140));
    s
}

/// A drop of water.
pub fn drop() -> Shape {
    let mut s = Shape::new();
    let pts: Vec<Vec2> = (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            let r = 7.0 * (1.0 + 0.6 * (1.0 - a.sin()).powi(3) * 0.12);
            Vec2::new(
                a.cos() * r * 0.8,
                a.sin() * r + if a.sin() > 0.0 { a.sin() * 6.0 } else { 0.0 },
            )
        })
        .collect();
    s.poly(&pts, Color::srgba(0.6, 0.85, 1.0, 0.85));
    s.ellipse(
        Vec2::new(-2.0, -1.0),
        Vec2::new(2.0, 3.0),
        Color::srgba(1.0, 1.0, 1.0, 0.8),
    );
    s
}

/// A wisp of hay.
pub fn straw() -> Shape {
    let mut s = Shape::new();
    s.capsule(
        Vec2::new(-14.0, -3.0),
        Vec2::new(14.0, 3.0),
        3.0,
        rgb(226, 196, 110),
    );
    s.capsule(
        Vec2::new(-10.0, 4.0),
        Vec2::new(12.0, -2.0),
        2.5,
        rgb(200, 170, 90),
    );
    s
}

/// A pea.
pub fn pea() -> Shape {
    let mut s = Shape::new();
    s.ball(Vec2::ZERO, 7.0, rgb(150, 210, 90), rgb(70, 140, 50));
    s
}

/// The thorn, pulled out.
pub fn thorn() -> Shape {
    let mut s = Shape::new();
    s.poly(
        &[
            Vec2::new(-3.0, -8.0),
            Vec2::new(3.0, -8.0),
            Vec2::new(0.0, 10.0),
        ],
        rgb(120, 90, 60),
    );
    s
}

/// A soft round light (the pen light's or the otoscope's on its spot).
pub fn glow() -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::ZERO,
        Vec2::splat(46.0),
        Color::srgba(1.0, 0.98, 0.85, 0.5),
        Color::srgba(1.0, 0.98, 0.85, 0.0),
    );
    s
}

// ---- the pictures of the moves -----------------------------------------------------

/// The picture's size: its badge's radius.
pub const BADGE: f32 = 92.0;
/// Shoulders to hips in the picture's little figure.
const FIG_TL: f32 = 56.0;
const FIG_SHOULDERS: Vec2 = Vec2::new(0.0, 16.0);
const RING_DOTS: usize = 20;

fn badge(c: Color) -> Shape {
    let mut s = Shape::new();
    s.glow(
        Vec2::new(0.0, -6.0),
        Vec2::splat(BADGE + 22.0),
        Color::srgba(0.0, 0.0, 0.0, 0.18),
        Color::srgba(0.0, 0.0, 0.0, 0.0),
    );
    s.circle(Vec2::ZERO, BADGE + 5.0, Color::WHITE);
    s.circle(Vec2::ZERO, BADGE, mix(c, Color::WHITE, 0.82));
    // The little figure: a head and a body (the arms are moved).
    let ink = rgb(110, 96, 120);
    s.circle(FIG_SHOULDERS + Vec2::new(0.0, 22.0), 13.0, ink);
    s.rounded_rect(
        FIG_SHOULDERS + Vec2::new(0.0, -FIG_TL * 0.5),
        Vec2::new(36.0, FIG_TL + 8.0),
        12.0,
        ink,
        ink,
    );
    s
}

/// A motion hint drawn behind the figure: arrows showing which way.
fn hint(g: Gesture) -> Shape {
    let mut s = Shape::new();
    let c = Color::srgba(1.0, 1.0, 1.0, 0.95);
    let arrow = |s: &mut Shape, a: Vec2, b: Vec2| {
        s.capsule(a, b, 5.0, c);
        let d = (b - a).normalize_or_zero();
        let n = Vec2::new(-d.y, d.x);
        s.poly(
            &[b + d * 9.0, b - d * 3.0 + n * 8.0, b - d * 3.0 - n * 8.0],
            c,
        );
    };
    let at = FIG_SHOULDERS + Vec2::new(26.0, -22.0);
    let arc = |s: &mut Shape, c0: Vec2, r: f32, from: f32, to: f32, w: f32| {
        let pts: Vec<Vec2> = (0..=14)
            .map(|i| c0 + Vec2::from_angle(from + (to - from) * i as f32 / 14.0) * r)
            .collect();
        for p in pts.windows(2) {
            s.capsule(p[0], p[1], w, c);
        }
        pts
    };
    let zig = |s: &mut Shape, a: Vec2, d: Vec2, n: usize, w: f32| {
        let perp = Vec2::new(-d.y, d.x).normalize_or_zero() * 6.0;
        let pts: Vec<Vec2> = (0..=n)
            .map(|i| a + d * (i as f32 / n as f32) + if i % 2 == 0 { perp } else { -perp })
            .collect();
        for p in pts.windows(2) {
            s.capsule(p[0], p[1], w, c);
        }
    };
    match g {
        // Hold out: little rings spreading from the hand, towards the screen.
        Gesture::Offer => {
            for (i, r) in [10.0f32, 17.0, 24.0].into_iter().enumerate() {
                arc(
                    &mut s,
                    at + Vec2::new(6.0, 0.0),
                    r,
                    -0.9,
                    0.9,
                    3.5 - i as f32 * 0.6,
                );
            }
        }
        // A pat: short bounces down.
        Gesture::Pat => {
            arrow(
                &mut s,
                at + Vec2::new(14.0, 16.0),
                at + Vec2::new(14.0, -6.0),
            );
            arc(&mut s, at + Vec2::new(14.0, -16.0), 9.0, 0.3, 2.84, 3.5);
        }
        // A stroke: a long sweep, and back.
        Gesture::Stroke => {
            arrow(
                &mut s,
                at + Vec2::new(-30.0, 14.0),
                at + Vec2::new(22.0, 14.0),
            );
            arrow(
                &mut s,
                at + Vec2::new(22.0, -2.0),
                at + Vec2::new(-30.0, -2.0),
            );
        }
        // A scrub: a small circle round and round.
        Gesture::Scrub => {
            let pts = arc(&mut s, at + Vec2::new(8.0, 0.0), 12.0, 0.0, 5.4, 4.0);
            arrow(&mut s, pts[13], pts[14]);
        }
        // Wrapping: a big circle round.
        Gesture::Stir => {
            let pts = arc(
                &mut s,
                FIG_SHOULDERS + Vec2::new(4.0, -26.0),
                34.0,
                0.4,
                5.6,
                4.5,
            );
            arrow(&mut s, pts[13], pts[14]);
        }
        // Drying: both hands side to side together.
        Gesture::Towel => {
            for y in [-12.0f32, -34.0] {
                arrow(
                    &mut s,
                    FIG_SHOULDERS + Vec2::new(-24.0, y),
                    FIG_SHOULDERS + Vec2::new(30.0, y),
                );
            }
        }
        // A scoop: both hands up from low.
        Gesture::Scoop => {
            for x in [-1.0f32, 1.0] {
                arrow(
                    &mut s,
                    FIG_SHOULDERS + Vec2::new(x * 34.0, -46.0),
                    FIG_SHOULDERS + Vec2::new(x * 34.0, -6.0),
                );
            }
        }
        Gesture::Throw => {
            let pts: Vec<Vec2> = (0..12)
                .map(|i| {
                    FIG_SHOULDERS
                        + Vec2::new(14.0, 0.0)
                        + Vec2::from_angle(1.4 - i as f32 / 11.0 * 2.2) * 36.0
                })
                .collect();
            for w in pts.windows(2) {
                s.capsule(w[0], w[1], 5.0, c);
            }
            let (a, b) = (pts[10], pts[11]);
            arrow(&mut s, a, b);
        }
        // A wiggle: quick little shakes up by the shoulder.
        Gesture::Wiggle => {
            let at = FIG_SHOULDERS + Vec2::new(16.0, 4.0);
            for i in 0..3 {
                let r = 12.0 + i as f32 * 7.0;
                s.capsule(
                    at + Vec2::new(r, -6.0),
                    at + Vec2::new(r + 3.0, 6.0),
                    3.5,
                    c,
                );
            }
        }
        // A hug: both arms curling in round the chest.
        Gesture::Hug => {
            for x in [-1.0f32, 1.0] {
                let (from, to) = if x < 0.0 { (2.6, 3.7) } else { (0.55, -0.55) };
                let pts = arc(
                    &mut s,
                    FIG_SHOULDERS + Vec2::new(0.0, -18.0),
                    36.0,
                    from,
                    to,
                    4.0,
                );
                arrow(&mut s, pts[13], pts[14]);
            }
        }
        // Tickles: little flutters, low.
        Gesture::Tickle => {
            for x in [-1.0f32, 1.0] {
                zig(
                    &mut s,
                    FIG_SHOULDERS + Vec2::new(x * 34.0 - 10.0, -44.0),
                    Vec2::new(20.0, 0.0),
                    5,
                    3.0,
                );
            }
        }
        // Rocking: a gentle sway, both ways.
        Gesture::Rock => {
            let pts = arc(
                &mut s,
                FIG_SHOULDERS + Vec2::new(0.0, 4.0),
                44.0,
                -2.2,
                -0.94,
                4.0,
            );
            arrow(&mut s, pts[13], pts[14]);
            arrow(&mut s, pts[1], pts[0]);
        }
        _ => {
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                if i % 2 == 0 {
                    s.capsule(
                        at + Vec2::new(a.cos(), a.sin()) * 17.0,
                        at + Vec2::new(a.cos(), a.sin()) * 21.0,
                        4.0,
                        c,
                    );
                }
            }
        }
    }
    s
}

fn arm() -> Shape {
    let mut s = Shape::new();
    s.capsule(
        Vec2::ZERO,
        Vec2::new(1.0, 0.0) * 40.0,
        8.0,
        rgb(110, 96, 120),
    );
    s
}

fn dot(lit: bool, c: Color) -> Shape {
    let mut s = Shape::new();
    if lit {
        s.circle(Vec2::ZERO, 7.0, Color::WHITE);
        s.circle(Vec2::ZERO, 5.5, c);
    } else {
        s.circle(Vec2::ZERO, 4.5, Color::srgba(0.72, 0.66, 0.76, 0.8));
    }
    s
}

/// A step's picture: a badge with a little figure doing the move (its
/// arms moving as the move goes), arrows saying which way, the tool, a
/// ring of dots filling as it's done, and a short line under it.
pub struct Picture {
    pub node: Node,
    hint: Node,
    arms: [Node; 2],
    hands: [Node; 2],
    tool: Node,
    dots: Vec<Node>,
    dot_on: MeshId,
    dot_off: MeshId,
    lit: usize,
    pub line: Node,
    gesture: Option<Gesture>,
    t: f32,
}

impl Picture {
    pub fn spawn(ctx: &mut Ctx, lib: &mut Library, slot: usize, at: Vec2, z: f32) -> Picture {
        let c = PLAYER_COLORS[slot % 4];
        const BADGES: [&str; 4] = ["badge0", "badge1", "badge2", "badge3"];
        const ONS: [&str; 4] = ["dot0", "dot1", "dot2", "dot3"];
        let bm = lib.get(ctx, BADGES[slot % 4], || badge(c));
        let node = ctx.spawn_mesh(bm, None, Tf::at_v(at, z));
        let hint = ctx.spawn_empty(Some(node), Tf::at(0.0, 0.0, 0.1));
        let am = lib.get(ctx, "fig_arm", arm);
        let arms = [
            ctx.spawn_mesh(am, Some(node), Tf::at(0.0, 0.0, 0.2)),
            ctx.spawn_mesh(am, Some(node), Tf::at(0.0, 0.0, 0.2)),
        ];
        let hm = [
            hand_mesh(ctx, lib, slot, true),
            hand_mesh(ctx, lib, slot, false),
        ];
        let hands = [
            ctx.spawn_mesh(hm[0], Some(node), Tf::at(0.0, 0.0, 0.3).scaled(0.2)),
            ctx.spawn_mesh(hm[1], Some(node), Tf::at(0.0, 0.0, 0.3).scaled(0.2)),
        ];
        let tool = ctx.spawn_empty(Some(node), Tf::at(0.0, 0.0, 0.35));
        let dot_on = lib.get(ctx, ONS[slot % 4], || dot(true, c));
        let dot_off = lib.get(ctx, "dot_off", || dot(false, c));
        let dots = (0..RING_DOTS)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2
                    - i as f32 / RING_DOTS as f32 * std::f32::consts::TAU;
                ctx.spawn_mesh(
                    dot_off,
                    Some(node),
                    Tf::at_v(Vec2::from_angle(a) * (BADGE - 9.0), 0.4),
                )
            })
            .collect();
        let line = ctx.spawn_text(
            "",
            30.0,
            Color::WHITE,
            5.0,
            Some(node),
            Tf::at(0.0, -BADGE - 30.0, 0.5),
        );
        Picture {
            node,
            hint,
            arms,
            hands,
            tool,
            dots,
            dot_on,
            dot_off,
            lit: 0,
            line,
            gesture: None,
            t: 0.0,
        }
    }

    /// Shows a step: its move, its tool, its line.
    pub fn show(
        &mut self,
        ctx: &mut Ctx,
        lib: &mut Library,
        g: Gesture,
        tool: Option<Tool>,
        line: &str,
    ) {
        ctx.despawn(self.hint);
        let key: &'static str = match g {
            Gesture::Offer => "hint_offer",
            Gesture::Pat => "hint_pat",
            Gesture::Stroke => "hint_stroke",
            Gesture::Scrub => "hint_scrub",
            Gesture::Stir => "hint_stir",
            Gesture::Towel => "hint_towel",
            Gesture::Scoop => "hint_scoop",
            Gesture::Throw => "hint_throw",
            Gesture::Wiggle => "hint_wiggle",
            Gesture::Hug => "hint_hug",
            Gesture::Tickle => "hint_tickle",
            Gesture::Rock => "hint_rock",
            _ => "hint_other",
        };
        let hm = lib.get(ctx, key, || hint(g));
        self.hint = ctx.spawn_mesh(hm, Some(self.node), Tf::at(0.0, 0.0, 0.1));
        ctx.despawn(self.tool);
        self.tool = match tool {
            Some(t) => {
                let m = t.mesh(ctx, lib);
                ctx.spawn_mesh(
                    m,
                    Some(self.node),
                    Tf::at(BADGE * 0.62, BADGE * 0.5, 0.35).scaled(0.36),
                )
            }
            None => ctx.spawn_empty(Some(self.node), Tf::IDENTITY),
        };
        ctx.set_text(self.line, line);
        self.gesture = Some(g);
        self.t = 0.0;
        self.fill(ctx, 0.0);
        ctx.set_visible(self.node, true);
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.gesture = None;
        ctx.set_visible(self.node, false);
    }

    pub fn place(&self, ctx: &mut Ctx, at: Vec2, z: f32, scale: f32) {
        ctx.set_transform(self.node, Tf::at_v(at, z).scaled(scale));
    }

    /// How much of the step is done (0..1).
    pub fn fill(&mut self, ctx: &mut Ctx, done: f32) {
        let n = ((done.clamp(0.0, 1.0) * RING_DOTS as f32).round() as usize).min(RING_DOTS);
        if n == self.lit {
            return;
        }
        for (i, d) in self.dots.iter().enumerate() {
            if (i < n) != (i < self.lit) {
                ctx.set_mesh(*d, if i < n { self.dot_on } else { self.dot_off });
            }
        }
        self.lit = n;
    }

    /// Plays the figure's move.
    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(g) = self.gesture else { return };
        self.t += dt;
        let at = Vec2::new(0.12, -0.42);
        let hands = demo(g, self.t, at);
        for (k, (u, side)) in [(hands[0], -1.0f32), (hands[1], 1.0)]
            .into_iter()
            .enumerate()
        {
            let shoulder = FIG_SHOULDERS + Vec2::new(side * 16.0, 0.0);
            let p = FIG_SHOULDERS + u * FIG_TL;
            let d = p - shoulder;
            ctx.set_transform(
                self.arms[k],
                Tf::at_v(shoulder, 0.2)
                    .rotated(d.y.atan2(d.x))
                    .scaled_xy(Vec2::new(d.length() / 40.0, 1.0)),
            );
            ctx.set_transform(self.hands[k], Tf::at_v(p, 0.3).scaled(0.22));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_has_a_picture() {
        for g in crate::gesture::CARE {
            assert!(!hint(g).is_empty(), "{g:?}");
        }
    }

    #[test]
    fn the_hands_are_drawn() {
        assert!(!hand(PLAYER_COLORS[0], false).is_empty());
        assert!(!twinkle().is_empty() && !heart().is_empty() && !drop().is_empty());
    }
}
