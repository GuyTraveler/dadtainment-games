//! The zombie's other looks (the `zlook` start option), built in code
//! like the party zombie (art.rs) and dressed by the ragged zombie shader
//! (shaders.rs `ZOMBIE_RAGGED`):
//! 1. the classic shambler: grey-green blotchy skin, sunken dark eyes,
//!    pale cloudy eyes, thin messy hair, a slack jaw with its teeth, a
//!    torn jacket with a sleeve gone, a patch, a stitched scar; hunched;
//! 2. ragged townsfolk: the same reading, each one somebody from the
//!    town by what it wears (the postman, the chef, a granny in her
//!    cardigan, a businessman with his tie loose), pallid, bruise-dark
//!    rings round the eyes;
//! 3. the frightful one: gaunt and bony, blue-grey, heavy brow and
//!    cheekbones, black sockets with small glowing eyes, ribs through a
//!    torn shirt, long bony fingers, a long tattered coat. Spooky, never
//!    gory.
//!
//! Human faces all: a skull with a brow ridge over sunken eyes, a nose,
//! ears, cheekbones and a jaw that hangs open. Each part's vertices: red
//! the baked shading, green the awake blush, blue a mask (skin: how dark
//! round the eyes and in the hollows; cloth: grime towards a torn hem;
//! eyes: 1 for a tooth; trim: 1 for a dull button), alpha the class;
//! uv1 (a seed, the cloth's pattern: 0 plain, 1 checks, 2 knit, 3
//! pinstripes).
//!
//! The parts hang from the same joints as the party zombie's, so the
//! poses (zombie.rs) fit every look.

use std::f32::consts::{PI, TAU};

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mesh3, Quat, Vec3};

use crate::art::{self, FOREARM, HEAD, Mb, NECK, UPPER_ARM, class, head_tilt_for, smooth};

/// How many looks there are (0 is the party zombie).
pub const LOOKS: u32 = 9;
/// The other creatures' looks (creature.rs).
pub const SKELETONS: u32 = 5;
pub const GHOSTS: u32 = 6;
pub const MUMMIES: u32 = 7;
pub const MONSTERS: u32 = 8;
/// The party zombie (look 0: round head, sleepy eyes, a party hat): the
/// family look, and the default.
pub const PARTY: u32 = 0;
/// The shambler's zombie reading on the townsfolk's
/// outfits (look 4).
pub const MIX: u32 = 4;
/// Where the party hat sits on these heads (smaller than the party
/// zombie's), from the head's middle.
pub const HAT_ON: Vec3 = Vec3::new(0.008, 0.112 + DROP.y, -0.018 + DROP.z);
/// These heads (more life-sized than the party zombie's) sit lower on a
/// shorter neck and a little forward: their middle is HEAD + DROP.
const DROP: Vec3 = Vec3::new(0.0, -0.06, 0.018);

/// The cloth's patterns (uv1.y).
const PLAIN: f32 = 0.0;
const CHECKS: f32 = 1.0;
const KNIT: f32 = 2.0;
const PINSTRIPE: f32 = 3.0;
/// The skull's face (uv: face coordinates): the sugar-skull paint.
const SKULL: f32 = 5.0;
/// Embroidered flowers in bands; a rebozo's woven stripes.
const EMBROIDERY: f32 = 6.0;
const REBOZO: f32 = 7.0;
/// Fur (the wolf), linen bandages (the mummies), patched skin with its
/// stitches (the giant).
const FUR: f32 = 8.0;
const LINEN: f32 = 9.0;
const PATCHWORK: f32 = 10.0;

/// The people a look has (each zombie is one of them by its seed).
pub fn kinds(look: u32) -> u32 {
    match look {
        1 => 2,
        2 => 4,
        3 => 2,
        4 => 6,
        SKELETONS => 5,
        GHOSTS => 4,
        MUMMIES => 4,
        MONSTERS => 4,
        _ => 1,
    }
}

/// The band leader's person in a look (the mariachi with the
/// guitarrón), if it has one of its own.
pub fn leader_kind(look: u32) -> Option<u32> {
    match look {
        SKELETONS => Some(3),
        // (The Monster Ball's host: the patchwork giant.)
        MONSTERS => Some(2),
        // (The tomb's: the one in a headcloth and pearls.)
        MUMMIES => Some(2),
        GHOSTS => Some(0),
        _ => None,
    }
}

/// Which of its look's people a zombie is.
pub fn kind_of(look: u32, seed: u32) -> u32 {
    (seed >> 7 ^ seed >> 21) % kinds(look)
}

/// One person's parts: the body (sleepy, awake), the upper arms and the
/// forearms (its -X side first), the legs.
pub struct Parts {
    pub body: [Mesh3; 2],
    pub upper: [Mesh3; 2],
    pub fore: [Mesh3; 2],
    pub legs: [Mesh3; 2],
}

/// The parts of `look`'s person `kind`.
pub fn parts(look: u32, kind: u32) -> Parts {
    if look == 0 {
        let fore = art::forearm();
        let up = art::upper_arm();
        let leg = art::leg();
        return Parts {
            body: [art::body(false), art::body(true)],
            upper: [up.clone(), up],
            fore: [art::mirrored(&fore), fore],
            legs: [leg.clone(), leg],
        };
    }
    let p = Person::of(look, kind);
    // Arms are built for the +X side, then mirrored for the -X side.
    let upper = [
        art::mirrored(&upper_arm(&p, p.bare[0])),
        upper_arm(&p, p.bare[1]),
    ];
    let fore = [
        art::mirrored(&forearm(&p, p.bare[0])),
        forearm(&p, p.bare[1]),
    ];
    let legs = [
        leg(&p, p.torn_leg == Some(0)),
        leg(&p, p.torn_leg == Some(1)),
    ];
    Parts {
        body: [body(&p, false), body(&p, true)],
        upper,
        fore,
        legs,
    }
}

// ---------------------------------------------------------------- people

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hair {
    /// Thin, messy, balding: wisps standing off a bare scalp.
    Wisps,
    /// Long lank strands hanging down to the shoulders.
    Long,
    /// A grey bun at the back.
    Bun,
    /// Short, under a cap.
    Short,
    /// Combed over a receding hairline.
    CombOver,
    /// Two long braids with ribbons.
    Braids,
    /// Slicked back to a widow's peak.
    Slick,
    /// A heavy black fringe straight across the brow.
    Fringe,
    /// None at all.
    Bald,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wear {
    /// A jacket, buttoned, its hem torn.
    Jacket,
    /// The chef's white double-breasted jacket and an apron.
    Chef,
    /// A cardigan open over a blouse, and a long skirt.
    Cardigan,
    /// A suit: lapels, the shirt, the tie pulled loose.
    Suit,
    /// A long coat open at the front, its tails in tatters, a torn
    /// shirt showing the ribs.
    Coat,
    /// The gardener's dungarees over a check shirt.
    Overalls,
    /// La Catrina's period gown: a fitted high-necked bodice, a long full
    /// embroidered skirt, a rebozo round the shoulders.
    Gown,
    /// An embroidered blouse, a long ribboned skirt, a rebozo.
    Huipil,
    /// A mummy's linen wrapping, loose ends hanging.
    Wrapped,
    /// A charro suit: a short embroidered jacket with silver buttons, a
    /// white shirt, a big bow (moño), a belt, fitted trousers with silver
    /// buttons down the leg.
    Charro,
    /// A dad's knitted cardigan over a shirt and tie, slacks.
    Sweater,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Headwear {
    None,
    PostCap,
    Toque,
    /// The gardener's floppy sun hat.
    SunHat,
    /// La Catrina's wide hat with flowers and plumes.
    Catrina,
    /// A crown of marigolds and roses.
    FlowerCrown,
    /// The charro's sombrero: a tall crown, a wide brim turned up at its
    /// edge, embroidered.
    Sombrero,
    /// El Catrín's top hat with a flower in its band.
    TopHat,
    /// A striped linen headcloth falling to the shoulders.
    Headcloth,
}

#[derive(Clone, Copy, Debug)]
struct Person {
    look: u32,
    seed: u32,
    gaunt: bool,
    hair: Hair,
    wear: Wear,
    headwear: Headwear,
    /// A sleeve gone on that side (0: -X, 1: +X).
    bare: [bool; 2],
    /// A trouser leg torn off at the shin.
    torn_leg: Option<usize>,
    /// A stitched scar: on the forehead, or the cheek.
    scar: Option<bool>,
    glasses: bool,
    /// The postman's bag, the granny's pearls.
    bag: bool,
    pearls: bool,
    patch: bool,
    /// A skull for a face (the Day of the Dead).
    skull: bool,
    /// Torn and grimy (the zombies), or kept fine (the rest).
    tattered: bool,
    /// A bow tie (El Catrín).
    bowtie: bool,
    /// A ghost: no legs, a wisp of a tail.
    ghost: bool,
    /// A mummy: wrapped in linen from head to foot.
    wrapped: bool,
    /// The monsters: a wolf's muzzle and ears; fangs; a flat-topped
    /// patchwork head; a high-collared cape.
    snout: bool,
    fangs: bool,
    flat_head: bool,
    cape: bool,
}

impl Person {
    fn of(look: u32, kind: u32) -> Person {
        let base = Person {
            look,
            seed: look * 31 + kind * 7 + 3,
            gaunt: false,
            hair: Hair::Wisps,
            wear: Wear::Jacket,
            headwear: Headwear::None,
            bare: [false; 2],
            torn_leg: None,
            scar: None,
            glasses: false,
            bag: false,
            pearls: false,
            patch: false,
            skull: look == SKELETONS,
            tattered: look <= MIX,
            bowtie: false,
            ghost: look == GHOSTS,
            wrapped: look == MUMMIES,
            snout: false,
            fangs: false,
            flat_head: false,
            cape: false,
        };
        match (look, kind) {
            (1, 0) => Person {
                bare: [true, false],
                torn_leg: Some(1),
                scar: Some(true),
                patch: true,
                ..base
            },
            (1, _) => Person {
                hair: Hair::Long,
                bare: [false, true],
                torn_leg: Some(0),
                scar: Some(false),
                ..base
            },
            (2, 0) => Person {
                hair: Hair::Short,
                headwear: Headwear::PostCap,
                bag: true,
                torn_leg: Some(0),
                ..base
            },
            (2, 1) => Person {
                hair: Hair::Short,
                wear: Wear::Chef,
                headwear: Headwear::Toque,
                bare: [false, true],
                ..base
            },
            (2, 2) => Person {
                hair: Hair::Bun,
                wear: Wear::Cardigan,
                glasses: true,
                pearls: true,
                ..base
            },
            (2, _) => Person {
                hair: Hair::CombOver,
                wear: Wear::Suit,
                torn_leg: Some(1),
                scar: Some(false),
                ..base
            },
            // The mix: the shambler's face, scars and tatters on the
            // townsfolk's clothes.
            (4, 0) => Person {
                hair: Hair::Wisps,
                headwear: Headwear::PostCap,
                bag: true,
                bare: [true, false],
                torn_leg: Some(0),
                scar: Some(true),
                ..base
            },
            (4, 1) => Person {
                hair: Hair::Wisps,
                wear: Wear::Chef,
                headwear: Headwear::Toque,
                bare: [false, true],
                scar: Some(false),
                ..base
            },
            (4, 2) => Person {
                hair: Hair::Bun,
                wear: Wear::Cardigan,
                glasses: true,
                pearls: true,
                bare: [false, true],
                ..base
            },
            (4, 3) => Person {
                hair: Hair::CombOver,
                wear: Wear::Suit,
                torn_leg: Some(1),
                scar: Some(true),
                ..base
            },
            (4, 4) => Person {
                hair: Hair::Long,
                wear: Wear::Overalls,
                headwear: Headwear::SunHat,
                bare: [true, false],
                patch: true,
                ..base
            },
            (4, _) => Person {
                hair: Hair::Wisps,
                wear: Wear::Sweater,
                glasses: true,
                torn_leg: Some(0),
                scar: Some(false),
                ..base
            },
            // The Day of the Dead: two Catrinas, El Catrín, two mariachis.
            (SKELETONS, 0) => Person {
                hair: Hair::Bun,
                wear: Wear::Gown,
                headwear: Headwear::Catrina,
                pearls: true,
                ..base
            },
            (SKELETONS, 1) => Person {
                hair: Hair::Braids,
                wear: Wear::Huipil,
                headwear: Headwear::FlowerCrown,
                ..base
            },
            (SKELETONS, 2) => Person {
                hair: Hair::Bald,
                wear: Wear::Suit,
                headwear: Headwear::TopHat,
                bowtie: true,
                ..base
            },
            (SKELETONS, _) => Person {
                hair: Hair::Bald,
                wear: Wear::Charro,
                headwear: Headwear::Sombrero,
                ..base
            },
            // The ghosts: a lady, a gentleman, a maid, an old sea captain,
            // in the clothes of long ago.
            (GHOSTS, 0) => Person {
                hair: Hair::Bun,
                wear: Wear::Gown,
                pearls: true,
                ..base
            },
            (GHOSTS, 1) => Person {
                hair: Hair::CombOver,
                wear: Wear::Suit,
                headwear: Headwear::TopHat,
                bowtie: true,
                ..base
            },
            (GHOSTS, 2) => Person {
                hair: Hair::Braids,
                wear: Wear::Gown,
                ..base
            },
            (GHOSTS, _) => Person {
                hair: Hair::Short,
                wear: Wear::Suit,
                headwear: Headwear::PostCap,
                glasses: true,
                ..base
            },
            // The mummies: wrapped from head to foot, some with a broad
            // collar, a striped headcloth, or tall and lean.
            (MUMMIES, 0) => Person {
                hair: Hair::Bald,
                wear: Wear::Wrapped,
                ..base
            },
            (MUMMIES, 1) => Person {
                hair: Hair::Bald,
                wear: Wear::Wrapped,
                pearls: true,
                ..base
            },
            (MUMMIES, 2) => Person {
                hair: Hair::Bald,
                wear: Wear::Wrapped,
                headwear: Headwear::Headcloth,
                pearls: true,
                ..base
            },
            (MUMMIES, _) => Person {
                hair: Hair::Bald,
                wear: Wear::Wrapped,
                ..base
            },
            // The monsters: a wolf in a check shirt, a vampire in his
            // cape, a patchwork giant, a vampire lady.
            (MONSTERS, 0) => Person {
                hair: Hair::Short,
                wear: Wear::Jacket,
                snout: true,
                tattered: true,
                torn_leg: Some(0),
                bare: [false, false],
                ..base
            },
            (MONSTERS, 1) => Person {
                hair: Hair::Slick,
                wear: Wear::Suit,
                bowtie: true,
                fangs: true,
                cape: true,
                ..base
            },
            (MONSTERS, 2) => Person {
                hair: Hair::Fringe,
                wear: Wear::Jacket,
                flat_head: true,
                scar: Some(true),
                patch: true,
                ..base
            },
            (MONSTERS, _) => Person {
                hair: Hair::Bun,
                wear: Wear::Gown,
                fangs: true,
                cape: true,
                ..base
            },
            (_, 0) => Person {
                gaunt: true,
                hair: Hair::Long,
                wear: Wear::Coat,
                bare: [false, false],
                torn_leg: Some(0),
                ..base
            },
            (_, _) => Person {
                gaunt: true,
                hair: Hair::Wisps,
                wear: Wear::Coat,
                torn_leg: Some(1),
                scar: Some(true),
                ..base
            },
        }
    }
}

// ---------------------------------------------------------------- helpers

/// A vertex colour: shading, blush, mask, class.
fn zc(ao: f32, blush: f32, mask: f32, class: f32) -> [f32; 4] {
    [ao, blush, mask, class]
}

fn hash(k: u32) -> f32 {
    let mut x = k.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Gives the vertices from `from` on a seed and a cloth pattern (uv1).
fn tag(m: &mut Mb, from: usize, seed: f32, pattern: f32) {
    for uv in &mut m.m.uv1[from..] {
        *uv = [seed, pattern];
    }
}

/// A plain blob in one colour.
fn blob(m: &mut Mb, c: Vec3, r: Vec3, rot: Quat, seg: u32, rings: u32, col: [f32; 4]) {
    m.blob(c, r, rot, seg, rings, &move |_, n| {
        [
            col[0] * (0.85 + 0.15 * n.y.max(0.0)),
            col[1],
            col[2],
            col[3],
        ]
    });
}

/// A garment's surface round +Y, ring by ring from the top: each ring is
/// (height, x radius, z radius, z offset). It goes round from angle
/// `arc.0` to `arc.1` (0 is +X, PI/2 the front), open at both ends, and
/// its last ring is torn into a jagged hem up to `jag` long, grimy
/// towards it.
#[allow(clippy::too_many_arguments)]
fn rag(
    m: &mut Mb,
    rings: &[(f32, f32, f32, f32)],
    arc: (f32, f32),
    seg: u32,
    ao: f32,
    class: f32,
    jag: f32,
    seed: u32,
) {
    let base = m.m.pos.len() as u32;
    let n = rings.len();
    let full = (arc.1 - arc.0 - TAU).abs() < 1e-3;
    for (j, &(y, rx, rz, zo)) in rings.iter().enumerate() {
        let t = j as f32 / (n - 1).max(1) as f32;
        for i in 0..=seg {
            let th = arc.0 + (arc.1 - arc.0) * i as f32 / seg as f32;
            let d = Vec3::new(th.cos(), 0.0, th.sin());
            let k = if full { i % seg } else { i };
            let h = hash(seed.wrapping_mul(131).wrapping_add(k));
            let (mut yy, mut grow) = (y, 1.0);
            if j == n - 1 && jag > 0.0 {
                // Teeth of torn cloth, some long, flaring out a little.
                let spike = if k % 2 == 0 { 0.3 + 0.7 * h } else { 0.08 * h };
                yy -= jag * spike;
                grow += 0.12 * spike;
            } else if j == n - 2 && jag > 0.0 {
                yy -= jag * 0.15 * h;
            }
            let p = Vec3::new(d.x * rx * grow, yy, d.z * rz * grow + zo);
            // The normal leans with the profile's slope.
            let (a, b) = (rings[j.saturating_sub(1)], rings[(j + 1).min(n - 1)]);
            let rad = |r: (f32, f32, f32, f32)| (d.x * r.1).hypot(d.z * r.2);
            let slope = if (a.0 - b.0).abs() > 1e-4 {
                (rad(a) - rad(b)) / (a.0 - b.0)
            } else {
                0.0
            };
            let radial = Vec3::new(d.x / rx, 0.0, d.z / rz).normalize_or(d);
            let nrm = radial - Vec3::Y * slope;
            let (grime, shade) = if jag > 0.0 {
                (smooth(0.3, 1.0, t) * 0.8, 0.85 + 0.15 * (1.0 - t))
            } else {
                (0.1, 1.0)
            };
            m.v(
                p,
                nrm,
                Vec2::new(i as f32 / seg as f32, t),
                Vec2::ZERO,
                zc(ao * shade, 0.0, grime, class),
            );
        }
    }
    m.grid(base, seg + 1, n as u32);
}

/// A mummy's linen bands round a part: `count` strips wound round the
/// axis from `a` to `b` (its radius at each end), each tilted a little,
/// wide or narrow, not quite closing (the gaps between them dark), each
/// its own shade of old linen (uv1.x, the shader's), layered thick.
#[allow(clippy::too_many_arguments)]
fn bands(
    m: &mut Mb,
    a: Vec3,
    b: Vec3,
    ra: Vec2,
    rb: Vec2,
    count: u32,
    seed: u32,
    skip: Option<(f32, f32)>,
) {
    let axis = (b - a).normalize_or(Vec3::NEG_Y);
    let base_rot = Quat::from_rotation_arc(Vec3::NEG_Y, axis);
    let len = a.distance(b);
    for k in 0..count {
        let h0 = hash(seed * 17 + k);
        let t = (k as f32 + 0.5 + (h0 - 0.5) * 0.5) / count as f32;
        if let Some((s0, s1)) = skip {
            if t > s0 && t < s1 {
                continue;
            }
        }
        let width = len / count as f32 * (0.9 + 0.7 * hash(seed * 29 + k));
        let r = ra.lerp(rb, t) * (1.05 + 0.05 * hash(seed * 7 + k));
        let tilt = Quat::from_rotation_x((hash(seed * 31 + k) - 0.5) * 0.55)
            * Quat::from_rotation_z((hash(seed * 37 + k) - 0.5) * 0.35);
        let start = hash(seed * 41 + k) * TAU;
        let span = TAU * (0.8 + 0.2 * hash(seed * 43 + k));
        let seg = 14u32;
        let shade = 0.15 + 0.8 * hash(seed * 47 + k);
        let base = m.m.pos.len() as u32;
        for row in 0..2 {
            for i in 0..=seg {
                let th = start + span * i as f32 / seg as f32;
                let d = Vec3::new(th.cos() * r.x, 0.0, th.sin() * r.y);
                let y = (row as f32 - 0.5) * width;
                let local = tilt * (d + Vec3::new(0.0, -y, 0.0));
                let p = a + base_rot * (local + Vec3::NEG_Y * (t * len));
                let n = base_rot
                    * (tilt * Vec3::new(th.cos() / r.x, 0.0, th.sin() / r.y)).normalize_or(Vec3::Z);
                m.v(
                    p,
                    n,
                    Vec2::new(i as f32 / seg as f32, row as f32),
                    Vec2::new(shade, LINEN),
                    zc(0.9 - 0.15 * row as f32 * 0.0, 0.0, 0.0, class::SKIN),
                );
            }
        }
        m.grid(base, seg + 1, 2);
    }
}

/// A flower at `c` facing +Y: a ring of petals round a heart, in a
/// flower colour (TRIM's mask picks it: 0.2 marigold, 0.3 magenta, 0.4
/// red, 0.45 yellow).
fn flower(m: &mut Mb, c: Vec3, r: f32, colour: f32) {
    let col = zc(0.95, 0.0, colour, class::TRIM);
    let n = if colour == 0.2 { 9 } else { 6 };
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        blob(
            m,
            c + d * r * 0.55 + Vec3::Y * r * 0.15,
            Vec3::new(r * 0.45, r * 0.22, r * 0.32),
            Quat::from_rotation_y(-a),
            5,
            3,
            col,
        );
    }
    blob(
        m,
        c + Vec3::Y * r * 0.3,
        Vec3::splat(r * 0.38),
        Quat::IDENTITY,
        5,
        3,
        col,
    );
}

/// A thin strand through `pts` (hair, a rib, a stitch), cheap: a few
/// sides, no caps but at the joints.
fn strand(m: &mut Mb, pts: &[Vec3], r0: f32, r1: f32, sides: u32, col: [f32; 4]) {
    for k in 0..pts.len() - 1 {
        let t0 = k as f32 / (pts.len() - 1) as f32;
        let t1 = (k + 1) as f32 / (pts.len() - 1) as f32;
        let (a, b) = (pts[k], pts[k + 1]);
        let axis = (b - a).normalize_or(Vec3::Y);
        let rot = Quat::from_rotation_arc(Vec3::Y, axis);
        let base = m.m.pos.len() as u32;
        for (p, t) in [(a, t0), (b, t1)] {
            let r = r0 + (r1 - r0) * t;
            for i in 0..=sides {
                let th = i as f32 / sides as f32 * TAU;
                let n = rot * Vec3::new(th.cos(), 0.0, th.sin());
                m.v(
                    p + n * r,
                    n,
                    Vec2::new(i as f32 / sides as f32, t),
                    Vec2::ZERO,
                    col,
                );
            }
        }
        m.grid(base, sides + 1, 2);
    }
}

/// The point on an ellipsoid (centre `c`, radii `r`) nearest along the
/// way out from its centre through `q`, lifted `lift` off it.
fn on_ellipsoid(q: Vec3, c: Vec3, r: Vec3, lift: f32) -> Vec3 {
    let d = ((q - c) / r).normalize_or(Vec3::Z);
    let p = c + d * r;
    let n = (d / r).normalize_or(Vec3::Z);
    p + n * lift
}

// ---------------------------------------------------------------- the head

/// The skull: its cranium (in head space, from HEAD).
const CRANIUM: (Vec3, Vec3) = (Vec3::new(0.0, 0.03, -0.012), Vec3::new(0.092, 0.103, 0.106));
/// The eyes' middles (the +X one; mirrored for the other).
const EYE: Vec3 = Vec3::new(0.033, 0.008, 0.08);

/// The head on the neck: skull, brow, cheekbones, nose, ears, eyes deep
/// in their sockets, the jaw hanging open with its teeth; hair, a scar,
/// glasses, a cap or a chef's hat.
fn head(m: &mut Mb, p: &Person, awake: bool) {
    let tilt = head_tilt_for(p.look, awake);
    let h = HEAD + DROP;
    let at = move |q: Vec3| NECK + tilt * (h + q - NECK);
    let rot = move |q: Quat| tilt * q;
    let local = move |w: Vec3| tilt.inverse() * (w - NECK) + NECK - h;
    let gaunt = p.gaunt;
    let bruise = p.look == 2;
    // The skin's mask: dark sunken sockets (bruise-dark rings in look 2),
    // and in the gaunt ones hollow cheeks and temples.
    let mask = move |q: Vec3| -> f32 {
        let mut k = 0.0f32;
        for s in [-1.0f32, 1.0] {
            let e = Vec3::new(s * EYE.x, EYE.y - 0.004, EYE.z);
            let d = ((q - e) * Vec3::new(0.95, 1.0, 0.45)).length();
            let (a, b) = if bruise {
                (0.026, 0.05)
            } else if gaunt {
                (0.03, 0.055)
            } else {
                (0.026, 0.05)
            };
            // (Not on the nose's bridge between the eyes.)
            k = k.max((1.0 - smooth(a, b, d)) * smooth(0.006, 0.02, q.x.abs()));
            if gaunt {
                let c =
                    ((q - Vec3::new(s * 0.054, -0.052, 0.058)) * Vec3::new(1.0, 0.8, 1.0)).length();
                k = k.max(0.7 * (1.0 - smooth(0.004, 0.034, c)));
                let t = (q - Vec3::new(s * 0.08, 0.04, 0.045)).length();
                k = k.max(0.45 * (1.0 - smooth(0.0, 0.03, t)));
            }
        }
        k
    };
    let cheeks = [Vec3::new(-0.05, -0.03, 0.08), Vec3::new(0.05, -0.03, 0.08)];
    let skin = move |w: Vec3, n: Vec3| {
        let q = local(w);
        let blush = if awake {
            cheeks
                .iter()
                .map(|c| 1.0 - smooth(0.012, 0.04, q.distance(*c)))
                .fold(0.0, f32::max)
        } else {
            0.0
        };
        zc(
            0.78 + 0.22 * n.y.max(0.0).sqrt(),
            blush,
            mask(q),
            class::SKIN,
        )
    };
    let from = m.m.pos.len();
    if p.skull {
        skull(m, p, awake, &at, &rot, &local);
    } else {
        // The neck: thin, with cords in the gaunt ones.
        // (The monsters' sturdier: never a long thin neck seen from behind.)
        let nr = if gaunt {
            0.037
        } else if p.flat_head || p.snout {
            0.062
        } else {
            0.046
        };
        m.tube(
            Vec3::new(0.0, 0.44, -0.005),
            NECK + Vec3::new(0.0, 0.03, 0.01),
            nr * 1.1,
            nr,
            10,
            zc(0.78, 0.0, 0.25, class::SKIN),
        );
        if gaunt {
            for s in [-1.0f32, 1.0] {
                strand(
                    m,
                    &[
                        Vec3::new(s * 0.022, 0.455, 0.035),
                        Vec3::new(s * 0.02, 0.55, 0.035),
                    ],
                    0.007,
                    0.006,
                    5,
                    zc(0.85, 0.0, 0.1, class::SKIN),
                );
            }
        }
        // The skull, narrower and longer in the gaunt ones.
        let (cc, cr) = CRANIUM;
        let cr = if gaunt {
            cr * Vec3::new(0.95, 1.02, 1.0)
        } else {
            cr
        };
        if p.flat_head {
            // The patchwork giant: a big square-topped skull, a heavy brow.
            m.blob(
                at(cc + Vec3::new(0.0, -0.005, 0.0)),
                cr * Vec3::new(1.12, 0.92, 1.08),
                rot(Quat::IDENTITY),
                18,
                12,
                &skin,
            );
            m.blob(
                at(cc + Vec3::new(0.0, 0.06, -0.005)),
                Vec3::new(0.1, 0.045, 0.11),
                rot(Quat::IDENTITY),
                14,
                6,
                &skin,
            );
            m.blob(
                at(Vec3::new(0.0, 0.036, 0.074)),
                Vec3::new(0.078, 0.016, 0.022),
                rot(Quat::IDENTITY),
                14,
                6,
                &skin,
            );
        } else {
            m.blob(at(cc), cr, rot(Quat::IDENTITY), 18, 12, &skin);
        }
        if p.snout {
            // The wolf: a long muzzle with its black nose, pointed ears,
            // a ruff of fur at the cheeks.
            m.blob(
                at(Vec3::new(0.0, -0.04, 0.095)),
                Vec3::new(0.042, 0.036, 0.065),
                rot(Quat::from_rotation_x(0.08)),
                14,
                8,
                &skin,
            );
            m.blob(
                at(Vec3::new(0.0, -0.022, 0.158)),
                Vec3::new(0.02, 0.014, 0.014),
                rot(Quat::IDENTITY),
                8,
                6,
                &|_, _| zc(0.7, 0.0, 0.0, class::MOUTH),
            );
            for sd in [-1.0f32, 1.0] {
                m.blob(
                    at(Vec3::new(sd * 0.06, 0.12, -0.01)),
                    Vec3::new(0.022, 0.05, 0.014),
                    rot(Quat::from_rotation_z(sd * -0.35)),
                    8,
                    6,
                    &skin,
                );
                for k in 0..3 {
                    let y = -0.02 - k as f32 * 0.03;
                    m.blob(
                        at(Vec3::new(sd * (0.075 - k as f32 * 0.008), y, 0.02)),
                        Vec3::new(0.03, 0.022, 0.03),
                        rot(Quat::from_rotation_z(sd * 0.6)),
                        8,
                        5,
                        &|_, _| zc(0.85, 0.0, 0.0, class::HAIR),
                    );
                }
            }
        }
        // The middle of the face: behind the eyes, so they sit in sockets.
        let fw = if gaunt { 0.07 } else { 0.077 };
        // (Finely divided, so the sockets' dark lands round the eyes.)
        m.blob(
            at(Vec3::new(0.0, -0.028, 0.026)),
            Vec3::new(fw, 0.068, 0.074),
            rot(Quat::IDENTITY),
            22,
            16,
            &skin,
        );
        // One arch over each eye, merging into the forehead (heavier in the
        // gaunt ones).
        let (bz, bt) = if gaunt { (0.074, 0.01) } else { (0.07, 0.009) };
        for s in [-1.0f32, 1.0] {
            m.blob(
                at(Vec3::new(s * 0.032, 0.03, bz)),
                Vec3::new(0.03, bt, 0.013),
                rot(Quat::from_rotation_z(s * 0.18)),
                10,
                6,
                &skin,
            );
        }
        for s in [-1.0f32, 1.0] {
            // Cheekbones under the eyes, sharper in the gaunt ones.
            let (cz, cy) = if gaunt { (0.056, 0.009) } else { (0.05, 0.008) };
            m.blob(
                at(Vec3::new(s * 0.046, -0.02, cz)),
                Vec3::new(0.022, cy, 0.014),
                rot(Quat::from_rotation_z(s * -0.25)),
                10,
                6,
                &skin,
            );
            // Ears (not the wolf's, nor under a mummy's wrapping).
            if !p.snout && !p.wrapped {
                m.blob(
                    at(Vec3::new(s * 0.09, -0.004, -0.008)),
                    Vec3::new(0.011, 0.029, 0.019),
                    rot(Quat::from_rotation_y(s * 0.35)),
                    8,
                    6,
                    &skin,
                );
            }
        }
        // The nose: the bridge, the tip, the wings.
        if !p.wrapped {
            m.blob(
                at(Vec3::new(0.0, 0.0, 0.096)),
                Vec3::new(0.012, 0.03, 0.013),
                rot(Quat::from_rotation_x(-0.32)),
                8,
                6,
                &skin,
            );
            m.blob(
                at(Vec3::new(0.0, -0.028, 0.105)),
                Vec3::new(0.0115, 0.011, 0.012),
                rot(Quat::IDENTITY),
                8,
                6,
                &skin,
            );
            for s in [-1.0f32, 1.0] {
                m.blob(
                    at(Vec3::new(s * 0.011, -0.032, 0.096)),
                    Vec3::new(0.008, 0.007, 0.008),
                    rot(Quat::IDENTITY),
                    6,
                    4,
                    &skin,
                );
            }
        }
        // The upper lip, and the open mouth behind it.
        m.blob(
            at(Vec3::new(0.0, -0.056, 0.064)),
            Vec3::new(0.031, 0.014, 0.032),
            rot(Quat::IDENTITY),
            12,
            6,
            &skin,
        );
        // The jaw hangs open (sleepy), or closes to a toothy grin (awake),
        // turning about its hinge.
        let open = if p.ghost || p.wrapped || p.cape {
            if awake { 0.05 } else { 0.1 }
        } else if awake {
            0.1
        } else if gaunt {
            0.3
        } else {
            0.24
        };
        let hinge = Vec3::new(0.0, -0.035, 0.0);
        let jaw = Quat::from_rotation_x(open);
        let jat = move |q: Vec3| at(hinge + jaw * (q - hinge));
        let jrot = move |q: Quat| rot(jaw * q);
        let mouth = |m: &mut Mb, c: Vec3, r: Vec3| {
            m.blob(c, r, rot(Quat::IDENTITY), 10, 6, &|_, _| {
                zc(0.6, 0.0, 0.0, class::MOUTH)
            })
        };
        let mw = if awake { 0.031 } else { 0.026 };
        mouth(
            m,
            at(Vec3::new(0.0, -0.074 - open * 0.04, 0.066)),
            Vec3::new(mw, 0.012 + open * 0.05, 0.02),
        );
        let jw = if gaunt { 0.058 } else { 0.064 };
        m.blob(
            jat(Vec3::new(0.0, -0.083, 0.032)),
            Vec3::new(jw, 0.034, 0.06),
            jrot(Quat::IDENTITY),
            14,
            8,
            &skin,
        );
        m.blob(
            jat(Vec3::new(0.0, -0.106, 0.07)),
            Vec3::new(0.026, 0.02, 0.022),
            jrot(Quat::IDENTITY),
            8,
            6,
            &skin,
        );
        m.blob(
            jat(Vec3::new(0.0, -0.086, 0.079)),
            Vec3::new(0.029, 0.009, 0.016),
            jrot(Quat::IDENTITY),
            10,
            4,
            &skin,
        );
        // Teeth: an upper row, and a lower one with a gap (none to see on
        // a ghost or under a mummy's wrapping); the vampires' two fangs.
        let tooth = zc(0.95, 0.0, 1.0, class::EYE);
        if p.fangs || p.snout {
            for sd in [-1.0f32, 1.0] {
                let c = if p.snout {
                    Vec3::new(sd * 0.022, -0.07, 0.12)
                } else {
                    Vec3::new(sd * 0.016, -0.074, 0.088)
                };
                m.blob(
                    at(c),
                    Vec3::new(0.0035, 0.011, 0.003),
                    rot(Quat::from_rotation_z(sd * 0.1)),
                    6,
                    4,
                    &move |_, _| tooth,
                );
            }
        }
        let teeth = if p.ghost || p.wrapped || p.cape { 0 } else { 2 };
        for k in -teeth..=teeth {
            let x = k as f32 * 0.0105;
            let c = Vec3::new(x, -0.068, 0.092 - x * x * 9.0);
            m.blob(
                at(c),
                Vec3::new(0.0052, 0.0075, 0.0035),
                rot(Quat::from_rotation_y(x * 6.0)),
                6,
                4,
                &move |_, _| tooth,
            );
        }
        for k in [-2i32, -1, 1, 2].into_iter().filter(|_| teeth > 0) {
            let x = k as f32 * 0.0095;
            let c = Vec3::new(x, -0.077, 0.086 - x * x * 9.0);
            m.blob(
                jat(c),
                Vec3::new(0.0048, 0.0065, 0.0033),
                jrot(Quat::from_rotation_y(x * 6.0)),
                6,
                4,
                &move |_, _| tooth,
            );
        }
        // The eyes, deep in their sockets: pale and cloudy (1), dull (2), or
        // black with a small glow at the back (3); lids half down asleep.
        for s in [-1.0f32, 1.0] {
            // (The gaunt ones' eyes sit a little lower and further out, so
            // their glow shows under the heavy brow from above.)
            let e = if gaunt {
                Vec3::new(s * EYE.x, EYE.y - 0.004, EYE.z + 0.006)
            } else {
                Vec3::new(s * EYE.x, EYE.y, EYE.z)
            };
            let er = if gaunt { 0.0165 } else { 0.0175 };
            m.blob(
                at(e),
                Vec3::splat(er),
                rot(Quat::IDENTITY),
                10,
                8,
                &|_, _| zc(0.95, 0.0, 0.0, class::EYE),
            );
            let (ir, iz) = if gaunt {
                (0.0055, er - 0.0004)
            } else {
                (0.0078, er - 0.0015)
            };
            let look_up = if awake { 0.002 } else { -0.001 };
            m.blob(
                at(e + Vec3::new(-s * 0.001, look_up, iz)),
                Vec3::new(ir, ir, 0.003),
                rot(Quat::IDENTITY),
                8,
                4,
                &|_, _| zc(1.0, 0.0, 0.0, class::PUPIL),
            );
            let lid = if awake || gaunt {
                (
                    Vec3::new(0.0, 0.013, -0.002),
                    Vec3::new(0.0195, 0.008, 0.017),
                )
            } else {
                (
                    Vec3::new(0.0, 0.0075, 0.0015),
                    Vec3::new(0.0195, 0.012, 0.0175),
                )
            };
            m.blob(at(e + lid.0), lid.1, rot(Quat::IDENTITY), 10, 6, &|_, _| {
                zc(0.8, 0.0, 0.85, class::LID)
            });
            // Brows: thin, sad and droopy asleep, up awake (none in the gaunt).
            if !gaunt && !p.wrapped {
                let (b0, b1) = if awake {
                    (
                        Vec3::new(s * 0.016, 0.05, 0.1),
                        Vec3::new(s * 0.058, 0.055, 0.088),
                    )
                } else {
                    (
                        Vec3::new(s * 0.016, 0.051, 0.1),
                        Vec3::new(s * 0.06, 0.04, 0.088),
                    )
                };
                strand(
                    m,
                    &[at(b0), at(b0.lerp(b1, 0.5) + Vec3::Y * 0.003), at(b1)],
                    0.0045,
                    0.003,
                    4,
                    zc(0.9, 0.0, 0.0, class::HAIR),
                );
            }
        }
        // A scar with its stitches, on the forehead or down a cheek.
        if let Some(forehead) = p.scar {
            let (a, b) = if forehead {
                (Vec3::new(-0.055, 0.07, 0.07), Vec3::new(0.03, 0.098, 0.06))
            } else {
                (Vec3::new(0.06, 0.0, 0.07), Vec3::new(0.05, -0.06, 0.07))
            };
            let surf = |q: Vec3| {
                if forehead {
                    on_ellipsoid(q, cc, cr, 0.001)
                } else {
                    on_ellipsoid(
                        q,
                        Vec3::new(0.0, -0.028, 0.026),
                        Vec3::new(fw, 0.068, 0.074),
                        0.001,
                    )
                }
            };
            let pts: Vec<Vec3> = (0..=4)
                .map(|k| at(surf(a.lerp(b, k as f32 / 4.0))))
                .collect();
            strand(m, &pts, 0.0032, 0.0032, 4, zc(0.65, 0.0, 0.6, class::LID));
            let along = (b - a).normalize();
            for k in 1..6 {
                let c = a.lerp(b, k as f32 / 6.0);
                let across = along.cross(Vec3::Z).normalize() * 0.008;
                strand(
                    m,
                    &[at(surf(c - across)), at(surf(c + across) + Vec3::Z * 0.002)],
                    0.0016,
                    0.0016,
                    3,
                    zc(0.7, 0.0, 0.0, class::HAIR),
                );
            }
        }
    }
    if !p.skull {
        tag(
            m,
            from,
            0.3,
            if p.snout {
                FUR
            } else if p.flat_head {
                PATCHWORK
            } else if p.wrapped {
                LINEN
            } else {
                PLAIN
            },
        );
        if p.wrapped {
            // Bands wound round the head, a dark slit left at the eyes.
            let mut hb = Mb::new();
            bands(
                &mut hb,
                Vec3::new(0.0, 0.13, -0.012),
                Vec3::new(0.0, 0.036, 0.0),
                Vec2::new(0.06, 0.07),
                Vec2::new(0.094, 0.11),
                4,
                p.seed + 3,
                None,
            );
            bands(
                &mut hb,
                Vec3::new(0.0, 0.03, 0.0),
                Vec3::new(0.0, -0.13, 0.025),
                Vec2::new(0.094, 0.112),
                Vec2::new(0.066, 0.078),
                6,
                p.seed + 5,
                Some((0.05, 0.26)),
            );
            for v in hb.m.pos.iter_mut() {
                *v = at(Vec3::from(*v)).to_array();
            }
            for nrm in hb.m.nrm.iter_mut() {
                *nrm = (rot(Quat::IDENTITY) * Vec3::from(*nrm)).to_array();
            }
            m.append(&hb);
            // The dark gap at the eyes, two warm eyes glowing in it.
            m.blob(
                at(Vec3::new(0.0, 0.008, 0.1)),
                Vec3::new(0.068, 0.017, 0.022),
                rot(Quat::IDENTITY),
                12,
                6,
                &|_, _| zc(0.5, 0.0, 0.0, class::MOUTH),
            );
            for sd in [-1.0f32, 1.0] {
                m.blob(
                    at(Vec3::new(sd * 0.031, 0.008, 0.119)),
                    Vec3::new(0.0075, 0.0065, 0.003),
                    rot(Quat::IDENTITY),
                    8,
                    4,
                    &|_, _| zc(1.0, 0.0, 0.0, class::PUPIL),
                );
            }
            // Loose ends of linen hanging from the wrapping.
            for (a, b, c) in [
                (
                    Vec3::new(0.07, 0.05, 0.06),
                    Vec3::new(0.1, -0.02, 0.07),
                    Vec3::new(0.105, -0.09, 0.05),
                ),
                (
                    Vec3::new(-0.08, 0.09, -0.02),
                    Vec3::new(-0.11, 0.0, -0.03),
                    Vec3::new(-0.1, -0.08, -0.06),
                ),
            ] {
                for (u, v) in [(a, b), (b, c)] {
                    blob(
                        m,
                        at((u + v) * 0.5),
                        Vec3::new(0.014, u.distance(v) * 0.55, 0.003),
                        rot(Quat::from_rotation_arc(Vec3::Y, (u - v).normalize())),
                        6,
                        4,
                        zc(0.85, 0.0, 0.0, class::SKIN),
                    );
                }
            }
        }
    }
    hair(m, p, &at, &rot);
    if p.glasses {
        // Round wire glasses, a little askew.
        let wire = zc(1.0, 0.0, 1.0, class::TRIM);
        for s in [-1.0f32, 1.0] {
            let c = Vec3::new(s * 0.034, 0.008 + s * 0.002, 0.108);
            let ring: Vec<Vec3> = (0..=10)
                .map(|k| {
                    at(c + Vec3::new(
                        (k as f32 / 10.0 * TAU).cos() * 0.022,
                        (k as f32 / 10.0 * TAU).sin() * 0.019,
                        0.0,
                    ))
                })
                .collect();
            strand(m, &ring, 0.0018, 0.0018, 3, wire);
            strand(
                m,
                &[
                    at(c + Vec3::new(s * 0.022, 0.0, 0.0)),
                    at(Vec3::new(s * 0.088, 0.012, 0.03)),
                    at(Vec3::new(s * 0.093, 0.0, -0.02)),
                ],
                0.0016,
                0.0016,
                3,
                wire,
            );
        }
        strand(
            m,
            &[
                at(Vec3::new(-0.012, 0.012, 0.11)),
                at(Vec3::new(0.0, 0.016, 0.112)),
                at(Vec3::new(0.012, 0.012, 0.11)),
            ],
            0.0016,
            0.0016,
            3,
            wire,
        );
    }
    // Headwear (the zombies' asleep: awake the party hat takes its
    // place; the others keep theirs on).
    if !awake || !p.tattered {
        let from = m.m.pos.len();
        match p.headwear {
            Headwear::None => {}
            Headwear::PostCap => {
                // A peaked cap, pushed back and askew, with its badge.
                let cap = tilt * Quat::from_rotation_x(-0.18) * Quat::from_rotation_z(0.12);
                let o = at(Vec3::new(0.0, 0.085, -0.01));
                let col = zc(0.9, 0.0, 0.3, class::JACKET);
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, 0.0),
                        (0.1, 0.0),
                        (0.102, 0.02),
                        (0.112, 0.06),
                        (0.104, 0.075),
                        (0.0, 0.078),
                    ],
                    16,
                    col,
                );
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    m.m.pos[k] = (o + cap * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (cap * n).to_array();
                }
                blob(
                    m,
                    o + cap * Vec3::new(0.0, 0.005, 0.1),
                    Vec3::new(0.085, 0.008, 0.05),
                    cap * Quat::from_rotation_x(0.2),
                    10,
                    4,
                    zc(0.6, 0.0, 0.0, class::SHOE),
                );
                blob(
                    m,
                    o + cap * Vec3::new(0.0, 0.045, 0.105),
                    Vec3::new(0.016, 0.014, 0.005),
                    cap,
                    6,
                    4,
                    zc(1.0, 0.0, 1.0, class::TRIM),
                );
            }
            Headwear::Toque => {
                // A tall chef's hat, crumpled and leaning.
                let lean = tilt * Quat::from_rotation_z(-0.22) * Quat::from_rotation_x(-0.15);
                let o = at(Vec3::new(0.0, 0.07, -0.01));
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, -0.005),
                        (0.096, 0.0),
                        (0.098, 0.045),
                        (0.105, 0.09),
                        (0.13, 0.14),
                        (0.125, 0.19),
                        (0.08, 0.215),
                        (0.0, 0.22),
                    ],
                    16,
                    zc(0.9, 0.0, 0.35, class::SHIRT),
                );
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    // Puffs round the top.
                    let a = v.z.atan2(v.x);
                    let puff = 1.0 + 0.08 * (a * 5.0).sin() * smooth(0.08, 0.16, v.y);
                    let v = Vec3::new(v.x * puff, v.y, v.z * puff);
                    m.m.pos[k] = (o + lean * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (lean * n).to_array();
                }
            }
            Headwear::Catrina => {
                // A very wide hat tilted to one side: its brim, a low
                // crown with a band, roses and marigolds heaped on it, and
                // three long plumes curling back.
                let tip = tilt * Quat::from_rotation_z(0.22) * Quat::from_rotation_x(-0.12);
                let o = at(Vec3::new(0.0, 0.07, -0.01));
                let put = |m: &mut Mb, base: usize| {
                    for k in base..m.m.pos.len() {
                        let v = Vec3::from(m.m.pos[k]);
                        m.m.pos[k] = (o + tip * v).to_array();
                        let n = Vec3::from(m.m.nrm[k]);
                        m.m.nrm[k] = (tip * n).to_array();
                    }
                };
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, 0.075),
                        (0.08, 0.07),
                        (0.098, 0.04),
                        (0.1, 0.0),
                        (0.2, -0.004),
                        (0.3, 0.004),
                        (0.315, 0.014),
                    ],
                    24,
                    zc(0.85, 0.0, 0.2, class::SHOE),
                );
                m.lathe(
                    Vec3::ZERO,
                    &[(0.101, 0.006), (0.1, 0.03)],
                    20,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
                put(m, base);
                let colours = [0.2f32, 0.3, 0.4, 0.2, 0.45, 0.3, 0.2];
                for (k, &c) in colours.iter().enumerate() {
                    let a = 0.6 + k as f32 * 0.32;
                    let p = Vec3::new(a.cos() * 0.11, 0.03 + 0.03 * (k % 2) as f32, a.sin() * 0.11);
                    let base = m.m.pos.len();
                    flower(m, p, 0.026, c);
                    put(m, base);
                }
                for k in 0..3 {
                    let base = m.m.pos.len();
                    let a = 2.6 + k as f32 * 0.35;
                    let root = Vec3::new(a.cos() * 0.09, 0.05, a.sin() * 0.09);
                    let pts: Vec<Vec3> = (0..6)
                        .map(|j| {
                            let t = j as f32 / 5.0;
                            root + Vec3::new(
                                a.cos() * 0.12 * t,
                                0.12 * (t * 3.0).sin() * (1.0 - t * 0.4),
                                a.sin() * 0.16 * t,
                            )
                        })
                        .collect();
                    for w in pts.windows(2) {
                        m.blob(
                            (w[0] + w[1]) * 0.5,
                            Vec3::new(0.02, w[0].distance(w[1]) * 0.6, 0.006),
                            Quat::from_rotation_arc(Vec3::Y, (w[1] - w[0]).normalize()),
                            8,
                            4,
                            &|_, _| zc(0.95, 0.0, 0.0, class::TRIM),
                        );
                    }
                    put(m, base);
                }
            }
            Headwear::FlowerCrown => {
                // Marigolds and roses round the head, leaves between.
                let colours = [0.2f32, 0.3, 0.2, 0.4, 0.2, 0.45, 0.3, 0.2, 0.4, 0.2];
                for (k, &c) in colours.iter().enumerate() {
                    let a = k as f32 / colours.len() as f32 * TAU;
                    let d = Vec3::new(a.cos(), 0.0, a.sin());
                    let p = on_ellipsoid(
                        CRANIUM.0 + Vec3::new(d.x, 0.55, d.z),
                        CRANIUM.0,
                        CRANIUM.1,
                        0.012,
                    );
                    let base = m.m.pos.len();
                    flower(m, Vec3::ZERO, if c == 0.2 { 0.024 } else { 0.019 }, c);
                    let q = tilt * Quat::from_rotation_arc(Vec3::Y, (p - CRANIUM.0).normalize());
                    for i in base..m.m.pos.len() {
                        let v = Vec3::from(m.m.pos[i]);
                        m.m.pos[i] = (at(p) + q * v).to_array();
                        let n = Vec3::from(m.m.nrm[i]);
                        m.m.nrm[i] = (q * n).to_array();
                    }
                    let b = a + 0.3;
                    let lp = on_ellipsoid(
                        CRANIUM.0 + Vec3::new(b.cos(), 0.5, b.sin()),
                        CRANIUM.0,
                        CRANIUM.1,
                        0.006,
                    );
                    m.blob(
                        at(lp),
                        Vec3::new(0.018, 0.006, 0.01),
                        rot(Quat::from_rotation_y(-b)),
                        6,
                        4,
                        &|_, _| zc(0.9, 0.0, 0.5, class::TRIM),
                    );
                }
            }
            Headwear::Sombrero => {
                // The charro's sombrero: a tall rounded crown, a wide
                // brim rolling up at its edge, embroidered in silver.
                let tip = tilt * Quat::from_rotation_x(-0.06);
                let o = at(Vec3::new(0.0, 0.07, -0.01));
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, 0.19),
                        (0.05, 0.185),
                        (0.085, 0.16),
                        (0.1, 0.09),
                        (0.104, 0.0),
                        (0.2, -0.008),
                        (0.29, 0.0),
                        (0.325, 0.03),
                        (0.33, 0.055),
                    ],
                    26,
                    zc(0.85, 0.0, 0.2, class::JACKET),
                );
                m.lathe(
                    Vec3::ZERO,
                    &[(0.105, 0.01), (0.104, 0.045)],
                    22,
                    zc(1.0, 0.0, 1.0, class::TRIM),
                );
                m.lathe(
                    Vec3::ZERO,
                    &[(0.24, -0.002), (0.27, 0.004)],
                    26,
                    zc(1.0, 0.0, 1.0, class::TRIM),
                );
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    m.m.pos[k] = (o + tip * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (tip * n).to_array();
                }
            }
            Headwear::TopHat => {
                // A tall top hat, a little tilted, a marigold in its band.
                let tip = tilt * Quat::from_rotation_z(-0.1);
                let o = at(Vec3::new(0.0, 0.075, -0.012));
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, 0.2),
                        (0.088, 0.2),
                        (0.084, 0.04),
                        (0.095, 0.0),
                        (0.14, -0.004),
                        (0.15, 0.01),
                    ],
                    20,
                    zc(0.8, 0.0, 0.1, class::SHOE),
                );
                m.lathe(
                    Vec3::ZERO,
                    &[(0.0872, 0.02), (0.0862, 0.05)],
                    20,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
                flower(m, Vec3::new(0.075, 0.035, 0.045), 0.02, 0.2);
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    m.m.pos[k] = (o + tip * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (tip * n).to_array();
                }
            }
            Headwear::Headcloth => {
                // A striped linen headcloth over the crown, its two lappets
                // falling in front of the shoulders.
                let cloth = zc(0.9, 0.0, 0.0, class::BOW);
                let base = m.m.pos.len();
                m.blob(
                    at(CRANIUM.0 + Vec3::new(0.0, 0.01, -0.01)),
                    CRANIUM.1 * Vec3::new(1.08, 1.04, 1.06),
                    rot(Quat::IDENTITY),
                    16,
                    10,
                    &move |_, _| cloth,
                );
                for sd in [-1.0f32, 1.0] {
                    blob(
                        m,
                        at(Vec3::new(sd * 0.1, -0.08, 0.0)),
                        Vec3::new(0.02, 0.1, 0.045),
                        rot(Quat::from_rotation_z(sd * 0.1)),
                        8,
                        6,
                        cloth,
                    );
                }
                m.blob(
                    at(CRANIUM.0 + Vec3::new(0.0, -0.01, -0.1)),
                    Vec3::new(0.07, 0.11, 0.04),
                    rot(Quat::IDENTITY),
                    10,
                    6,
                    &move |_, _| cloth,
                );
                tag(m, base, 0.2, REBOZO);
            }
            Headwear::SunHat => {
                // A floppy old sun hat, its wide brim drooping and frayed.
                let tip = tilt * Quat::from_rotation_z(0.1) * Quat::from_rotation_x(-0.08);
                let o = at(Vec3::new(0.0, 0.06, -0.012));
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[
                        (0.0, 0.085),
                        (0.06, 0.082),
                        (0.094, 0.06),
                        (0.1, 0.0),
                        (0.15, -0.006),
                        (0.19, -0.02),
                        (0.205, -0.038),
                    ],
                    18,
                    zc(0.9, 0.0, 0.3, class::BOW),
                );
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    let a = v.z.atan2(v.x);
                    let r = (v.x * v.x + v.z * v.z).sqrt();
                    // The brim waves up and down, more towards its edge.
                    let wave = (0.018 * (a * 3.0).sin() + 0.008 * hash((a * 5.0) as u32 + 7))
                        * smooth(0.11, 0.2, r);
                    let v = v + Vec3::Y * wave;
                    m.m.pos[k] = (o + tip * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (tip * n).to_array();
                }
                // A band round the crown.
                let base = m.m.pos.len();
                m.lathe(
                    Vec3::ZERO,
                    &[(0.101, 0.008), (0.099, 0.028)],
                    18,
                    zc(0.8, 0.0, 0.2, class::TROUSERS),
                );
                for k in base..m.m.pos.len() {
                    let v = Vec3::from(m.m.pos[k]);
                    m.m.pos[k] = (o + tip * v).to_array();
                    let n = Vec3::from(m.m.nrm[k]);
                    m.m.nrm[k] = (tip * n).to_array();
                }
            }
        }
        tag(m, from, 0.7, PLAIN);
    }
}

/// A calavera's face for the Day of the Dead: the skull (bone) with its
/// vertebrae, big round sockets with a small warm glow deep in each, the
/// heart-shaped nose, cheekbones, rows of teeth on a jaw that hangs a
/// little open (a smile awake). Its skin carries face coordinates in uv
/// (pattern SKULL): the shader paints the sugar-skull decoration there.
fn skull(
    m: &mut Mb,
    p: &Person,
    awake: bool,
    at: &dyn Fn(Vec3) -> Vec3,
    rot: &dyn Fn(Quat) -> Quat,
    local: &dyn Fn(Vec3) -> Vec3,
) {
    let from = m.m.pos.len();
    let bone = |ao: f32| {
        move |_: Vec3, n: Vec3| {
            zc(
                ao * (0.82 + 0.18 * n.y.max(0.0).sqrt()),
                0.0,
                0.0,
                class::SKIN,
            )
        }
    };
    // The neck: a stack of vertebrae round a thin spine.
    m.tube(
        Vec3::new(0.0, 0.44, -0.01),
        NECK + Vec3::new(0.0, 0.0, -0.005),
        0.016,
        0.014,
        6,
        zc(0.8, 0.0, 0.0, class::SKIN),
    );
    for k in 0..4 {
        let y = 0.47 + k as f32 * 0.035;
        m.blob(
            Vec3::new(0.0, y, -0.008),
            Vec3::new(0.026, 0.012, 0.022),
            Quat::IDENTITY,
            8,
            4,
            &bone(0.85),
        );
    }
    // The skull: a round cranium, the face below it, cheekbones.
    let (cc, cr) = CRANIUM;
    let socket_mask = move |q: Vec3| -> f32 {
        let mut k = 0.0f32;
        for s in [-1.0f32, 1.0] {
            let d = ((q - Vec3::new(s * 0.034, 0.006, 0.07)) * Vec3::new(1.0, 1.0, 0.5)).length();
            k = k.max(1.0 - smooth(0.022, 0.028, d));
        }
        k
    };
    let skin = move |w: Vec3, n: Vec3| {
        let q = local(w);
        zc(
            0.8 + 0.2 * n.y.max(0.0).sqrt(),
            0.0,
            socket_mask(q),
            class::SKIN,
        )
    };
    m.blob(
        at(cc),
        cr * Vec3::new(1.03, 1.0, 1.0),
        rot(Quat::IDENTITY),
        20,
        14,
        &skin,
    );
    m.blob(
        at(Vec3::new(0.0, -0.026, 0.024)),
        Vec3::new(0.074, 0.064, 0.07),
        rot(Quat::IDENTITY),
        22,
        16,
        &skin,
    );
    for s in [-1.0f32, 1.0] {
        m.blob(
            at(Vec3::new(s * 0.05, -0.024, 0.056)),
            Vec3::new(0.024, 0.011, 0.016),
            rot(Quat::from_rotation_z(s * -0.2)),
            10,
            6,
            &skin,
        );
        // The brow over each socket.
        m.blob(
            at(Vec3::new(s * 0.034, 0.032, 0.07)),
            Vec3::new(0.03, 0.008, 0.014),
            rot(Quat::from_rotation_z(s * 0.15)),
            10,
            6,
            &skin,
        );
        // The sockets: deep and dark, a small warm glow far in.
        m.blob(
            at(Vec3::new(s * 0.034, 0.006, 0.066)),
            Vec3::splat(0.021),
            rot(Quat::IDENTITY),
            10,
            8,
            &|_, _| zc(0.9, 0.0, 0.0, class::EYE),
        );
        m.blob(
            at(Vec3::new(s * 0.034, 0.004, 0.086)),
            Vec3::splat(0.0045),
            rot(Quat::IDENTITY),
            6,
            4,
            &|_, _| zc(1.0, 0.0, 0.0, class::PUPIL),
        );
        // The nose: a heart upside down, dark.
        m.blob(
            at(Vec3::new(s * 0.0065, -0.027, 0.092)),
            Vec3::new(0.0075, 0.012, 0.006),
            rot(Quat::from_rotation_z(s * 0.35)),
            8,
            4,
            &|_, _| zc(0.6, 0.0, 0.0, class::MOUTH),
        );
    }
    // The upper jaw and its teeth; the lower jaw (a little open asleep,
    // a smile awake) with its own.
    m.blob(
        at(Vec3::new(0.0, -0.056, 0.056)),
        Vec3::new(0.042, 0.017, 0.036),
        rot(Quat::IDENTITY),
        12,
        6,
        &skin,
    );
    let open = if awake { 0.03 } else { 0.1 };
    let hinge = Vec3::new(0.0, -0.035, 0.0);
    let jaw = Quat::from_rotation_x(open);
    let jat = |q: Vec3| at(hinge + jaw * (q - hinge));
    m.blob(
        at(Vec3::new(0.0, -0.075, 0.07)),
        Vec3::new(0.03, 0.01, 0.018),
        rot(Quat::IDENTITY),
        10,
        6,
        &|_, _| zc(0.6, 0.0, 0.0, class::MOUTH),
    );
    m.blob(
        jat(Vec3::new(0.0, -0.088, 0.03)),
        Vec3::new(0.058, 0.026, 0.055),
        rot(jaw),
        14,
        8,
        &skin,
    );
    m.blob(
        jat(Vec3::new(0.0, -0.1, 0.066)),
        Vec3::new(0.024, 0.016, 0.02),
        rot(jaw),
        8,
        6,
        &skin,
    );
    let tooth = zc(0.95, 0.0, 1.0, class::EYE);
    for k in 0..8 {
        let x = (k as f32 - 3.5) * 0.0082;
        let z = 0.088 - x * x * 7.0;
        m.blob(
            at(Vec3::new(x, -0.067, z)),
            Vec3::new(0.0038, 0.0068, 0.003),
            rot(Quat::from_rotation_y(x * 7.0)),
            6,
            4,
            &move |_, _| tooth,
        );
        m.blob(
            jat(Vec3::new(x, -0.081, z - 0.003)),
            Vec3::new(0.0036, 0.0062, 0.003),
            rot(jaw * Quat::from_rotation_y(x * 7.0)),
            6,
            4,
            &move |_, _| tooth,
        );
    }
    // Face coordinates for the paint (on the bone only).
    for k in from..m.m.pos.len() {
        if (m.m.col[k][3] - class::SKIN).abs() < 0.01 {
            let q = local(Vec3::from(m.m.pos[k]));
            m.m.uv[k] = [q.x, q.y];
            m.m.uv1[k] = [p.seed as f32 * 0.01 % 1.0, SKULL];
        }
    }
}

/// The hair, by its kind (in head space through `at`).
fn hair(m: &mut Mb, p: &Person, at: &dyn Fn(Vec3) -> Vec3, rot: &dyn Fn(Quat) -> Quat) {
    let (cc, cr) = CRANIUM;
    let cr = if p.gaunt {
        cr * Vec3::new(0.95, 1.02, 1.0)
    } else {
        cr
    };
    let col = zc(0.9, 0.0, 0.0, class::HAIR);
    let from = m.m.pos.len();
    // A cap of hair over the skull, tipped back (the hairline), down to
    // `phi` from the crown.
    let cap = |m: &mut Mb, back: f32, phi: f32, grow: f32| {
        let base = m.m.pos.len() as u32;
        let (seg, rings) = (16u32, 6u32);
        let q = Quat::from_rotation_x(-back);
        for j in 0..=rings {
            let ph = j as f32 / rings as f32 * phi;
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let d = Vec3::new(ph.sin() * th.cos(), ph.cos(), ph.sin() * th.sin());
                let dir = q * d;
                let w = cc + dir * cr * grow;
                let n = (dir / cr).normalize();
                m.v(
                    at(w),
                    rot(Quat::IDENTITY) * n,
                    Vec2::new(i as f32 / seg as f32, j as f32 / rings as f32),
                    Vec2::ZERO,
                    col,
                );
            }
        }
        m.grid(base, seg + 1, rings + 1);
    };
    let seed = p.seed;
    match p.hair {
        Hair::Wisps => {
            // Thin wisps standing off a mostly bare scalp, a few patches.
            for k in 0..26 {
                let a = hash(seed * 97 + k) * TAU;
                let up = 0.25 + 0.75 * hash(seed * 89 + k * 3);
                let d = Vec3::new(
                    a.cos() * (1.0 - up * 0.6),
                    up * 0.7 + 0.1,
                    a.sin() * (1.0 - up * 0.6) - 0.35,
                )
                .normalize();
                if d.z > 0.55 {
                    continue;
                }
                let root = cc + d * cr * 0.98;
                // Lank: off the scalp a little, then hanging down.
                let len = 0.03 + 0.045 * hash(seed * 71 + k);
                let flat = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::NEG_Z);
                let out = (flat * 0.5
                    + Vec3::new(hash(seed + k * 5) - 0.5, -1.4, hash(seed + k * 11) - 0.5) * 0.6)
                    .normalize();
                let mid = root + d * 0.008 + out * len * 0.45;
                let tip = root + d * 0.012 + out * len - Vec3::Y * len * 0.3;
                strand(m, &[at(root), at(mid), at(tip)], 0.003, 0.0012, 3, col);
            }
            for (x, y, z) in [
                (-0.07, 0.03, -0.05),
                (0.072, 0.025, -0.045),
                (0.0, 0.02, -0.1),
            ] {
                let c = on_ellipsoid(Vec3::new(x, y, z), cc, cr, -0.006);
                m.blob(
                    at(c),
                    Vec3::new(0.032, 0.03, 0.03),
                    rot(Quat::IDENTITY),
                    8,
                    5,
                    &|_, _| col,
                );
            }
        }
        Hair::Long => {
            // Lank, thinning strands (no solid cap: the scalp shows
            // between them): each from a root on the upper skull, along
            // the skull's curve, then hanging to the shoulders; parted
            // off the face.
            let on = |d: Vec3, lift: f32| on_ellipsoid(cc + d, cc, cr, lift);
            for k in 0..64u32 {
                // Roots spread over the crown (a golden-angle spiral).
                let t = (k as f32 + 0.5) / 64.0;
                let a = k as f32 * 2.399_963 + hash(seed * 13 + k) * 0.2;
                let up = 1.0 - 0.75 * t;
                let rr = (1.0 - up * up).max(0.0).sqrt();
                let (ca, sa) = (a.cos(), a.sin());
                // Off the face: those over the forehead fall to the sides.
                let (ca, sa) = if sa > 0.35 {
                    (if ca >= 0.0 { 0.9 } else { -0.9 }, 0.35)
                } else {
                    (ca, sa)
                };
                let root = on(Vec3::new(ca * rr, up, sa * rr - 0.15 * (1.0 - up)), 0.002);
                let side = on(Vec3::new(ca, 0.0, sa), 0.006 + 0.004 * hash(seed + k * 3));
                let mid = (root + side) * 0.5;
                let mid = on(mid - cc, 0.006);
                let len = 0.13 + 0.14 * hash(seed * 7 + k);
                let sway = (hash(seed * 3 + k) - 0.5) * 0.035;
                let out = Vec3::new(ca, 0.0, sa) * 0.012;
                let pts = [
                    root,
                    mid,
                    side,
                    side + out + Vec3::new(sway, -len * 0.5, 0.0),
                    side + out * 0.5 + Vec3::new(sway * 2.0, -len, 0.006),
                ];
                let w: Vec<Vec3> = pts.iter().map(|&q| at(q)).collect();
                strand(m, &w, 0.0042, 0.0016, 4, col);
            }
        }
        Hair::Bun => {
            cap(m, 0.25, 1.6, 1.035);
            m.blob(
                at(cc + Vec3::new(0.0, 0.07, -0.085)),
                Vec3::new(0.045, 0.04, 0.04),
                rot(Quat::IDENTITY),
                12,
                8,
                &|_, _| col,
            );
            // Stray wisps hanging by the ears.
            for s in [-1.0f32, 1.0] {
                let root = on_ellipsoid(cc + Vec3::new(s * 0.09, 0.0, 0.0), cc, cr, 0.001);
                strand(
                    m,
                    &[
                        at(root),
                        at(root + Vec3::new(s * 0.008, -0.04, 0.006)),
                        at(root + Vec3::new(s * 0.004, -0.07, 0.012)),
                    ],
                    0.0025,
                    0.0012,
                    3,
                    col,
                );
            }
        }
        Hair::Short => cap(m, 0.45, 1.75, 1.03),
        Hair::Bald => {}
        Hair::Slick => {
            // Slicked back, glossy, to a widow's peak.
            cap(m, 0.45, 1.75, 1.035);
            m.blob(
                at(on_ellipsoid(cc + Vec3::new(0.0, 0.5, 1.0), cc, cr, 0.0)),
                Vec3::new(0.022, 0.03, 0.012),
                rot(Quat::from_rotation_x(-0.6)),
                8,
                5,
                &|_, _| col,
            );
        }
        Hair::Fringe => {
            // A heavy black fringe cut straight across the brow, the hair
            // thick over the back of the head (never a bare seam behind).
            cap(m, 0.2, 1.7, 1.06);
            cap(m, 0.6, 1.9, 1.07);
            m.blob(
                at(cc + Vec3::new(0.0, 0.035, 0.085)),
                Vec3::new(0.085, 0.025, 0.03),
                rot(Quat::IDENTITY),
                12,
                6,
                &|_, _| col,
            );
        }
        Hair::Braids => {
            // Parted hair over the skull, two long braids over the
            // shoulders with ribbons at their ends.
            cap(m, 0.3, 1.75, 1.04);
            for sd in [-1.0f32, 1.0] {
                let mut c = cc + Vec3::new(sd * 0.085, -0.03, -0.03);
                for k in 0..7 {
                    let next = c + Vec3::new(sd * 0.006, -0.032, 0.018 - k as f32 * 0.001);
                    m.blob(
                        at((c + next) * 0.5),
                        Vec3::new(0.016, 0.022, 0.016),
                        rot(Quat::from_rotation_z(0.25 * (k % 2) as f32 - 0.12)),
                        8,
                        5,
                        &|_, _| col,
                    );
                    c = next;
                }
                m.blob(
                    at(c + Vec3::new(0.0, -0.015, 0.0)),
                    Vec3::new(0.022, 0.012, 0.012),
                    rot(Quat::IDENTITY),
                    8,
                    4,
                    &|_, _| zc(0.9, 0.0, 0.3, class::TRIM),
                );
            }
        }
        Hair::CombOver => {
            // Receding: hair round the sides and back, a few strands combed
            // over the bare top, coming loose.
            cap(m, 1.15, 1.5, 1.03);
            for k in 0..9 {
                let x = -0.05 + k as f32 * 0.012;
                let a = on_ellipsoid(cc + Vec3::new(-0.09, 0.05, x), cc, cr, 0.002);
                let mid = on_ellipsoid(cc + Vec3::new(0.0, 0.11, x + 0.01), cc, cr, 0.003);
                let b = on_ellipsoid(cc + Vec3::new(0.07, 0.07, x), cc, cr, 0.003);
                let loose = if k % 3 == 0 {
                    Vec3::new(0.03, 0.03, 0.01)
                } else {
                    Vec3::ZERO
                };
                strand(m, &[at(a), at(mid), at(b + loose)], 0.0025, 0.0018, 3, col);
            }
        }
    }
    tag(m, from, 0.5, PLAIN);
}

// ---------------------------------------------------------------- the body

/// The torso's rings from the neck down (height, x and z radii, z offset).
fn torso_rings(gaunt: bool) -> Vec<(f32, f32, f32, f32)> {
    let rings = [
        (0.478, 0.03, 0.03, 0.0),
        (0.47, 0.075, 0.06, 0.0),
        (0.452, 0.135, 0.085, -0.006),
        (0.425, 0.185, 0.105, -0.008),
        (0.38, 0.198, 0.118, -0.008),
        (0.3, 0.19, 0.12, 0.002),
        (0.2, 0.172, 0.12, 0.01),
        (0.1, 0.163, 0.122, 0.012),
        (0.02, 0.165, 0.124, 0.01),
    ];
    rings
        .iter()
        .map(|&(y, rx, rz, zo): &(f32, f32, f32, f32)| {
            if gaunt {
                let waist = 1.0 - 0.1 * (1.0 - ((y - 0.15) / 0.12).abs()).max(0.0);
                (y, rx * 0.86 * waist, rz * 0.9 * waist, zo)
            } else {
                (y, rx, rz, zo)
            }
        })
        .collect()
}

/// The point on the torso's front at height `y`, `x` to the side, lifted
/// `lift` off it.
fn torso_front(rings: &[(f32, f32, f32, f32)], x: f32, y: f32, lift: f32) -> Vec3 {
    let k = rings
        .iter()
        .position(|r| r.0 <= y)
        .unwrap_or(rings.len() - 1)
        .max(1);
    let (a, b) = (rings[k - 1], rings[k]);
    let t = ((a.0 - y) / (a.0 - b.0).max(1e-4)).clamp(0.0, 1.0);
    let (rx, rz, zo) = (
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
        a.3 + (b.3 - a.3) * t,
    );
    let z = zo + rz * (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
    Vec3::new(x, y, z + lift)
}

/// The body (hips up) with the head.
fn body(p: &Person, awake: bool) -> Mesh3 {
    let mut m = Mb::new();
    let ao = |w: Vec3, n: Vec3| 0.72 + 0.2 * n.y.max(0.0) + 0.08 * smooth(-0.1, 0.5, w.y);
    let paint = |class: f32| move |w: Vec3, n: Vec3| zc(ao(w, n), 0.0, 0.15, class);
    let s = p.seed;
    let g = p.gaunt;
    let (jacket_pattern, trouser_pattern) = match p.wear {
        Wear::Cardigan => (KNIT, CHECKS),
        Wear::Suit => (PINSTRIPE, PINSTRIPE),
        Wear::Chef => (PLAIN, CHECKS),
        Wear::Overalls => (CHECKS, PLAIN),
        Wear::Gown if p.look == SKELETONS => (PLAIN, EMBROIDERY),
        Wear::Gown => (PLAIN, PLAIN),
        Wear::Charro => (EMBROIDERY, PLAIN),
        Wear::Wrapped => (LINEN, LINEN),
        Wear::Jacket if p.snout => (CHECKS, PLAIN),
        Wear::Sweater => (KNIT, PLAIN),
        _ => (PLAIN, PLAIN),
    };
    let from = m.m.pos.len();
    // Hips.
    let hips = if g {
        Vec3::new(0.145, 0.1, 0.11)
    } else {
        Vec3::new(0.165, 0.115, 0.125)
    };
    m.blob(
        Vec3::new(0.0, 0.03, 0.0),
        hips,
        Quat::IDENTITY,
        16,
        8,
        &paint(if p.wrapped {
            class::SKIN
        } else {
            class::TROUSERS
        }),
    );
    tag(&mut m, from, 0.2, trouser_pattern);
    // The torso: the outer garment (a jacket's class) or the shirt.
    let outer = match p.wear {
        Wear::Coat | Wear::Huipil | Wear::Charro => class::SHIRT,
        Wear::Wrapped => class::SKIN,
        _ => class::JACKET,
    };
    let from = m.m.pos.len();
    // A tapered human torso, ring by ring, its upper back rounded.
    let torso: Vec<(f32, f32, f32, f32)> = torso_rings(g)
        .into_iter()
        .map(|(y, rx, rz, zo)| {
            if p.wrapped {
                (y, rx * 1.08, rz * 1.12, zo)
            } else {
                (y, rx, rz, zo)
            }
        })
        .collect();
    if p.wear == Wear::Coat {
        // The shirt torn open down the front: a closed belly, an open chest.
        let split = torso
            .iter()
            .position(|r| r.0 < 0.2)
            .unwrap_or(torso.len() - 1);
        rag(
            &mut m,
            &torso[..=split],
            (PI / 2.0 + 0.5, PI / 2.0 + TAU - 0.5),
            22,
            0.85,
            outer,
            0.0,
            s,
        );
        rag(&mut m, &torso[split..], (0.0, TAU), 22, 0.85, outer, 0.0, s);
    } else {
        rag(&mut m, &torso, (0.0, TAU), 24, 0.85, outer, 0.0, s);
    }
    // Shoulders, rounded forward (bony in the gaunt ones).
    for sd in [-1.0f32, 1.0] {
        let (c, r) = if g {
            (
                Vec3::new(sd * 0.168, 0.43, 0.0),
                Vec3::new(0.062, 0.055, 0.062),
            )
        } else {
            (
                Vec3::new(sd * 0.178, 0.42, -0.002),
                Vec3::new(0.066, 0.06, 0.066),
            )
        };
        m.blob(
            c,
            r,
            Quat::IDENTITY,
            10,
            6,
            &paint(if p.wear == Wear::Coat {
                class::JACKET
            } else {
                outer
            }),
        );
    }
    tag(
        &mut m,
        from,
        0.4,
        if outer == class::JACKET || p.wrapped {
            jacket_pattern
        } else {
            PLAIN
        },
    );
    let from = m.m.pos.len();
    match p.wear {
        Wear::Jacket | Wear::Suit => {
            // The shirt's front in the jacket's opening, its collar, the
            // jacket's torn hem, buttons (one gone).
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            // A flat strip from each side of the collar down to the
            // breastbone (the V of the shirt), the jacket's lapel outside it.
            let flat = |m: &mut Mb, a: Vec3, b: Vec3, w: f32, col: [f32; 4]| {
                let up = (a - b).normalize();
                blob(
                    m,
                    (a + b) * 0.5,
                    Vec3::new(w, a.distance(b) * 0.55, 0.006),
                    Quat::from_rotation_arc(Vec3::Y, up),
                    8,
                    4,
                    col,
                );
            };
            for sd in [-1.0f32, 1.0] {
                flat(
                    &mut m,
                    f(sd * 0.032, 0.452, 0.0),
                    f(sd * 0.01, 0.3, 0.0),
                    0.026,
                    zc(0.85, 0.0, 0.35, class::SHIRT),
                );
                flat(
                    &mut m,
                    f(sd * 0.06, 0.44, 0.004),
                    f(sd * 0.03, 0.27, 0.004),
                    0.014,
                    zc(0.7, 0.0, 0.3, class::JACKET),
                );
            }
            for (y, gone) in [(0.1, false), (0.17, p.tattered), (0.24, false)] {
                if !gone {
                    blob(
                        &mut m,
                        f(0.03, y, 0.004),
                        Vec3::splat(0.01),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(0.9, 0.0, 1.0, class::TRIM),
                    );
                }
            }
            let jag = if p.tattered { 0.07 } else { 0.0 };
            rag(
                &mut m,
                &[
                    (0.1, 0.168, 0.128, 0.013),
                    (0.02, 0.171, 0.131, 0.011),
                    (-0.07, 0.177, 0.136, 0.008),
                ],
                (0.0, TAU),
                20,
                0.85,
                class::JACKET,
                jag,
                s,
            );
            if p.bowtie {
                // A neat bow tie at the collar.
                let c = f(0.0, 0.44, 0.012);
                for sd in [-1.0f32, 1.0] {
                    blob(
                        &mut m,
                        c + Vec3::new(sd * 0.024, 0.0, 0.0),
                        Vec3::new(0.024, 0.016, 0.01),
                        Quat::from_rotation_z(sd * 0.2),
                        8,
                        5,
                        zc(0.9, 0.0, 0.1, class::BOW),
                    );
                }
                blob(
                    &mut m,
                    c + Vec3::Z * 0.004,
                    Vec3::splat(0.009),
                    Quat::IDENTITY,
                    6,
                    4,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
            } else if p.wear == Wear::Suit {
                // The tie, pulled loose: the knot down from the collar,
                // the blade hanging askew out of the jacket.
                let knot = f(0.008, 0.415, 0.008);
                blob(
                    &mut m,
                    knot,
                    Vec3::new(0.015, 0.018, 0.011),
                    Quat::from_rotation_z(0.3),
                    8,
                    6,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
                let pts = [
                    knot,
                    f(0.018, 0.34, 0.012),
                    f(0.03, 0.26, 0.016),
                    f(0.045, 0.18, 0.02),
                ];
                for k in 0..3 {
                    let (a, b) = (pts[k], pts[k + 1]);
                    let w = 0.016 + 0.006 * k as f32;
                    blob(
                        &mut m,
                        (a + b) * 0.5,
                        Vec3::new(w, a.distance(b) * 0.55, 0.005),
                        Quat::from_rotation_arc(Vec3::Y, (a - b).normalize()),
                        8,
                        4,
                        zc(0.9, 0.0, 0.1, class::BOW),
                    );
                }
            }
        }
        Wear::Chef => {
            // Double-breasted: two rows of buttons; a neckerchief; the
            // apron, torn at its hem; the jacket's hem.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            for x in [-0.065f32, 0.065] {
                for y in [0.16, 0.25, 0.34] {
                    blob(
                        &mut m,
                        f(x, y, 0.004),
                        Vec3::splat(0.0095),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(0.8, 0.0, 1.0, class::TRIM),
                    );
                }
            }
            for sd in [-1.0f32, 1.0] {
                blob(
                    &mut m,
                    f(sd * 0.03, 0.45, 0.0),
                    Vec3::new(0.038, 0.02, 0.03),
                    Quat::from_rotation_z(sd * 0.4),
                    8,
                    4,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
            }
            blob(
                &mut m,
                f(0.0, 0.425, 0.008),
                Vec3::new(0.02, 0.028, 0.014),
                Quat::IDENTITY,
                8,
                5,
                zc(0.9, 0.0, 0.1, class::BOW),
            );
            rag(
                &mut m,
                &[
                    (0.08, 0.168, 0.128, 0.013),
                    (0.0, 0.171, 0.131, 0.011),
                    (-0.05, 0.175, 0.134, 0.009),
                ],
                (0.0, TAU),
                20,
                0.85,
                class::JACKET,
                0.05,
                s,
            );
            // The apron: in front, from the waist to the knees, torn.
            rag(
                &mut m,
                &[
                    (0.14, 0.17, 0.132, 0.016),
                    (0.0, 0.18, 0.14, 0.012),
                    (-0.2, 0.19, 0.15, 0.012),
                    (-0.36, 0.196, 0.156, 0.012),
                ],
                (0.55, PI - 0.55),
                10,
                0.9,
                class::SHIRT,
                0.08,
                s + 1,
            );
            strand(
                &mut m,
                &[
                    f(-0.15, 0.14, 0.004),
                    f(-0.08, 0.14, 0.006),
                    f(0.0, 0.14, 0.007),
                    f(0.08, 0.14, 0.006),
                    f(0.15, 0.14, 0.004),
                ],
                0.007,
                0.007,
                4,
                zc(0.9, 0.0, 0.2, class::SHIRT),
            );
        }
        Wear::Cardigan => {
            // The blouse in front with its pearls, the cardigan's open
            // fronts, the long skirt.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            m.blob(
                f(0.0, 0.34, -0.014),
                Vec3::new(0.07, 0.12, 0.021),
                Quat::from_rotation_x(-0.1),
                10,
                8,
                &paint(class::SHIRT),
            );
            for sd in [-1.0f32, 1.0] {
                strand(
                    &mut m,
                    &[
                        f(sd * 0.05, 0.45, 0.004),
                        f(sd * 0.075, 0.35, 0.006),
                        f(sd * 0.07, 0.2, 0.006),
                        f(sd * 0.068, 0.05, 0.006),
                    ],
                    0.012,
                    0.011,
                    6,
                    zc(0.85, 0.0, 0.3, class::JACKET),
                );
            }
            if p.pearls {
                for k in 0..13 {
                    let a = (k as f32 / 12.0 - 0.5) * 2.2;
                    blob(
                        &mut m,
                        f(a.sin() * 0.06, 0.45 - 0.05 * a.cos(), 0.007),
                        Vec3::splat(0.0072),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(1.0, 0.0, 0.0, class::EYE),
                    );
                }
            }
            rag(
                &mut m,
                &[
                    (0.1, 0.168, 0.128, 0.013),
                    (0.03, 0.171, 0.131, 0.011),
                    (-0.03, 0.175, 0.134, 0.009),
                ],
                (0.0, TAU),
                20,
                0.85,
                class::JACKET,
                0.05,
                s,
            );
            tag(&mut m, from, 0.6, KNIT);
            let skirt = m.m.pos.len();
            rag(
                &mut m,
                &[
                    (0.06, 0.17, 0.135, 0.0),
                    (-0.1, 0.19, 0.155, 0.0),
                    (-0.3, 0.215, 0.18, 0.0),
                    (-0.5, 0.235, 0.2, 0.0),
                ],
                (0.0, TAU),
                22,
                0.8,
                class::TROUSERS,
                0.07,
                s + 2,
            );
            tag(&mut m, skirt, 0.8, CHECKS);
        }
        Wear::Overalls => {
            // The check shirt's collar; the dungarees' bib with its straps
            // over the shoulders and two buttons; the waist; a trowel in
            // the bib pocket.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            for sd in [-1.0f32, 1.0] {
                blob(
                    &mut m,
                    f(sd * 0.032, 0.45, 0.0),
                    Vec3::new(0.03, 0.012, 0.02),
                    Quat::from_rotation_z(sd * 0.5),
                    8,
                    4,
                    zc(0.85, 0.0, 0.2, class::JACKET),
                );
                strand(
                    &mut m,
                    &[
                        f(sd * 0.06, 0.33, 0.006),
                        f(sd * 0.085, 0.42, 0.006),
                        Vec3::new(sd * 0.12, 0.47, -0.02),
                        Vec3::new(sd * 0.09, 0.42, -0.12),
                        Vec3::new(sd * 0.05, 0.2, -0.13),
                    ],
                    0.013,
                    0.013,
                    4,
                    zc(0.85, 0.0, 0.3, class::TROUSERS),
                );
                blob(
                    &mut m,
                    f(sd * 0.06, 0.32, 0.012),
                    Vec3::splat(0.009),
                    Quat::IDENTITY,
                    6,
                    4,
                    zc(0.9, 0.0, 1.0, class::TRIM),
                );
            }
            // The bib: a square-cut panel following the chest.
            let base = m.m.pos.len() as u32;
            for j in 0..=4 {
                for i in 0..=4 {
                    let (x, y) = (-0.075 + i as f32 * 0.0375, 0.15 + j as f32 * 0.05);
                    let p = f(x, y, 0.007);
                    let n = (f(x, y, 0.017) - p).normalize_or(Vec3::Z);
                    m.v(
                        p,
                        n,
                        Vec2::new(i as f32 / 4.0, j as f32 / 4.0),
                        Vec2::ZERO,
                        zc(0.85, 0.0, 0.3, class::TROUSERS),
                    );
                }
            }
            m.grid(base, 5, 5);
            blob(
                &mut m,
                f(0.0, 0.27, 0.011),
                Vec3::new(0.035, 0.025, 0.003),
                Quat::IDENTITY,
                8,
                4,
                zc(0.7, 0.0, 0.5, class::TROUSERS),
            );
            strand(
                &mut m,
                &[f(0.015, 0.27, 0.018), f(0.02, 0.33, 0.02)],
                0.004,
                0.003,
                4,
                zc(0.9, 0.0, 1.0, class::TRIM),
            );
            rag(
                &mut m,
                &[
                    (0.16, 0.168, 0.128, 0.012),
                    (0.05, 0.168, 0.13, 0.011),
                    (-0.04, 0.17, 0.132, 0.009),
                ],
                (0.0, TAU),
                20,
                0.85,
                class::TROUSERS,
                0.0,
                s,
            );
        }
        Wear::Sweater => {
            // A cardigan buttoned low over a shirt and a neat tie (askew),
            // its knitted hem frayed.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            for sd in [-1.0f32, 1.0] {
                blob(
                    &mut m,
                    (f(sd * 0.03, 0.452, 0.0) + f(sd * 0.008, 0.33, 0.0)) * 0.5,
                    Vec3::new(0.026, 0.07, 0.006),
                    Quat::from_rotation_z(sd * -0.2),
                    8,
                    4,
                    zc(0.85, 0.0, 0.3, class::SHIRT),
                );
                blob(
                    &mut m,
                    f(sd * 0.032, 0.452, 0.0),
                    Vec3::new(0.03, 0.012, 0.02),
                    Quat::from_rotation_z(sd * 0.5),
                    8,
                    4,
                    zc(0.85, 0.0, 0.2, class::SHIRT),
                );
                strand(
                    &mut m,
                    &[
                        f(sd * 0.045, 0.45, 0.004),
                        f(sd * 0.04, 0.33, 0.006),
                        f(sd * 0.012, 0.25, 0.006),
                    ],
                    0.012,
                    0.011,
                    5,
                    zc(0.85, 0.0, 0.3, class::JACKET),
                );
            }
            let knot = f(-0.006, 0.425, 0.01);
            blob(
                &mut m,
                knot,
                Vec3::new(0.012, 0.015, 0.009),
                Quat::IDENTITY,
                8,
                5,
                zc(0.9, 0.0, 0.1, class::BOW),
            );
            blob(
                &mut m,
                (knot + f(-0.012, 0.33, 0.012)) * 0.5,
                Vec3::new(0.014, 0.05, 0.004),
                Quat::from_rotation_z(0.08),
                8,
                4,
                zc(0.9, 0.0, 0.1, class::BOW),
            );
            for y in [0.12, 0.19, 0.26] {
                blob(
                    &mut m,
                    f(0.0, y, 0.004),
                    Vec3::splat(0.009),
                    Quat::IDENTITY,
                    6,
                    4,
                    zc(0.9, 0.0, 1.0, class::TRIM),
                );
            }
            rag(
                &mut m,
                &[
                    (0.1, 0.168, 0.128, 0.013),
                    (0.03, 0.171, 0.131, 0.011),
                    (-0.03, 0.175, 0.134, 0.009),
                ],
                (0.0, TAU),
                20,
                0.85,
                class::JACKET,
                0.05,
                s,
            );
        }
        Wear::Gown | Wear::Huipil => {
            // La Catrina: a high-necked bodice (or an embroidered blouse)
            // with a lace collar and buttons; a long full skirt to the
            // ankle, embroidered at its hem; a rebozo round the shoulders
            // falling to the elbows, fringed.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            let gown = p.wear == Wear::Gown;
            if gown {
                for y in [0.2f32, 0.26, 0.32, 0.38] {
                    blob(
                        &mut m,
                        f(0.0, y, 0.004),
                        Vec3::splat(0.007),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(1.0, 0.0, 1.0, class::TRIM),
                    );
                }
                m.lathe(
                    Vec3::ZERO,
                    &[(0.06, 0.442), (0.075, 0.47), (0.07, 0.49)],
                    16,
                    zc(0.95, 0.0, 0.0, class::SHIRT),
                );
            } else {
                // The blouse's embroidered yoke, a square of flowers.
                let from = m.m.pos.len();
                rag(
                    &mut m,
                    &[
                        (0.46, 0.08, 0.065, 0.0),
                        (0.44, 0.15, 0.1, -0.004),
                        (0.4, 0.192, 0.114, -0.006),
                        (0.34, 0.194, 0.122, -0.002),
                    ],
                    (0.0, TAU),
                    22,
                    0.95,
                    class::SHIRT,
                    0.0,
                    s,
                );
                tag(&mut m, from, 0.3, EMBROIDERY);
            }
            if p.pearls {
                for k in 0..11 {
                    let a = (k as f32 / 10.0 - 0.5) * 2.0;
                    blob(
                        &mut m,
                        f(a.sin() * 0.05, 0.415 - 0.04 * a.cos(), 0.006),
                        Vec3::splat(0.0065),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(1.0, 0.0, 0.0, class::EYE),
                    );
                }
            }
            // The skirt: a waistband, then full to the ankle.
            let skirt = m.m.pos.len();
            rag(
                &mut m,
                &[
                    (0.1, 0.168, 0.128, 0.01),
                    (0.02, 0.19, 0.15, 0.0),
                    (-0.15, 0.24, 0.2, 0.0),
                    (-0.4, 0.29, 0.25, 0.0),
                    (-0.62, 0.32, 0.28, 0.0),
                    (-0.8, 0.34, 0.3, 0.0),
                ],
                (0.0, TAU),
                30,
                0.85,
                class::TROUSERS,
                0.0,
                s + 2,
            );
            // A ruffle at the hem.
            rag(
                &mut m,
                &[
                    (-0.74, 0.335, 0.295, 0.0),
                    (-0.8, 0.355, 0.315, 0.0),
                    (-0.82, 0.36, 0.32, 0.0),
                ],
                (0.0, TAU),
                36,
                0.8,
                class::TROUSERS,
                0.0,
                s + 3,
            );
            tag(&mut m, skirt, 0.8, EMBROIDERY);
            // The rebozo: round the back and over the shoulders, its ends
            // falling to the elbows, fringed.
            let rebozo = m.m.pos.len();
            rag(
                &mut m,
                &[
                    (0.475, 0.11, 0.08, -0.01),
                    (0.44, 0.205, 0.13, -0.015),
                    (0.36, 0.235, 0.15, -0.012),
                    (0.24, 0.24, 0.16, -0.01),
                    (0.16, 0.245, 0.165, -0.01),
                ],
                (PI / 2.0 + 0.75, PI / 2.0 + TAU - 0.75),
                26,
                0.9,
                class::BOW,
                0.035,
                s + 5,
            );
            tag(&mut m, rebozo, 0.4, REBOZO);
        }
        Wear::Charro => {
            // The white shirt; a short embroidered jacket open at the
            // front with silver buttons down each edge; the big moño at
            // the collar; a belt with a silver buckle.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            let jacket = m.m.pos.len();
            rag(
                &mut m,
                &[
                    (0.478, 0.08, 0.065, 0.0),
                    (0.455, 0.145, 0.095, -0.006),
                    (0.425, 0.195, 0.115, -0.008),
                    (0.38, 0.208, 0.128, -0.008),
                    (0.3, 0.198, 0.13, 0.002),
                    (0.22, 0.182, 0.132, 0.01),
                ],
                (PI / 2.0 + 0.38, PI / 2.0 + TAU - 0.38),
                26,
                0.85,
                class::JACKET,
                0.0,
                s,
            );
            tag(&mut m, jacket, 0.6, EMBROIDERY);
            for sd in [-1.0f32, 1.0] {
                for k in 0..4 {
                    let y = 0.4 - k as f32 * 0.05;
                    blob(
                        &mut m,
                        f(sd * 0.075, y, 0.012),
                        Vec3::splat(0.0075),
                        Quat::IDENTITY,
                        6,
                        4,
                        zc(1.0, 0.0, 1.0, class::TRIM),
                    );
                }
                // The moño: a big soft bow.
                blob(
                    &mut m,
                    f(sd * 0.04, 0.43, 0.022),
                    Vec3::new(0.042, 0.026, 0.012),
                    Quat::from_rotation_z(sd * -0.25),
                    10,
                    6,
                    zc(0.9, 0.0, 0.1, class::BOW),
                );
                blob(
                    &mut m,
                    f(sd * 0.025, 0.385, 0.02),
                    Vec3::new(0.014, 0.04, 0.006),
                    Quat::from_rotation_z(sd * 0.3),
                    8,
                    4,
                    zc(0.85, 0.0, 0.1, class::BOW),
                );
            }
            blob(
                &mut m,
                f(0.0, 0.43, 0.026),
                Vec3::new(0.014, 0.017, 0.01),
                Quat::IDENTITY,
                8,
                5,
                zc(0.9, 0.0, 0.1, class::BOW),
            );
            rag(
                &mut m,
                &[(0.12, 0.168, 0.128, 0.012), (0.075, 0.17, 0.13, 0.012)],
                (0.0, TAU),
                22,
                0.8,
                class::SHOE,
                0.0,
                s,
            );
            blob(
                &mut m,
                f(0.0, 0.098, 0.006),
                Vec3::new(0.028, 0.02, 0.006),
                Quat::IDENTITY,
                8,
                4,
                zc(1.0, 0.0, 1.0, class::TRIM),
            );
        }
        Wear::Wrapped => {
            // Linen bands round and round (the shader's), loose ends
            // hanging from the chest and the hips; some wear a broad
            // collar of gold and blue beads.
            let f = |x: f32, y: f32, lift: f32| torso_front(&torso, x, y, lift);
            let linen = zc(0.85, 0.0, 0.0, class::SKIN);
            for (a, b) in [
                (f(0.06, 0.3, 0.003), f(0.1, 0.12, 0.02)),
                (f(-0.08, 0.1, 0.003), f(-0.11, -0.12, 0.03)),
                (Vec3::new(0.14, -0.02, 0.06), Vec3::new(0.16, -0.25, 0.05)),
            ] {
                let mid = (a + b) * 0.5;
                blob(
                    &mut m,
                    mid,
                    Vec3::new(0.018, a.distance(b) * 0.55, 0.004),
                    Quat::from_rotation_arc(Vec3::Y, (a - b).normalize()),
                    6,
                    4,
                    linen,
                );
            }
            if p.pearls {
                for k in 0..3 {
                    let r = 0.11 + k as f32 * 0.02;
                    let pts: Vec<Vec3> = (0..=14)
                        .map(|j| {
                            let a = (j as f32 / 14.0 - 0.5) * 2.4;
                            f(
                                a.sin() * r,
                                0.47 - a.cos() * r * 0.75,
                                0.006 + 0.002 * k as f32,
                            )
                        })
                        .collect();
                    let col = if k % 2 == 0 {
                        zc(1.0, 0.0, 1.0, class::TRIM)
                    } else {
                        zc(0.9, 0.0, 0.1, class::BOW)
                    };
                    strand(&mut m, &pts, 0.009, 0.009, 4, col);
                }
            }
            tag(&mut m, from, 0.5, LINEN);
            // Thick bands wound round the body, layered.
            let mut b = Mb::new();
            bands(
                &mut b,
                Vec3::new(0.0, 0.47, 0.0),
                Vec3::new(0.0, -0.08, 0.012),
                Vec2::new(0.17, 0.11),
                Vec2::new(0.19, 0.15),
                12,
                p.seed,
                None,
            );
            m.append(&b);
        }
        Wear::Coat => {
            // The torn shirt open down the front: the chest's skin with
            // its ribs and breastbone. The long coat over it, open, its
            // tails in tatters to the knees.
            let (cc, cr) = (Vec3::new(0.0, 0.31, 0.0), Vec3::new(0.15, 0.14, 0.104));
            let front = |x: f32, y: f32, lift: f32| {
                Vec3::new(
                    x,
                    y,
                    cc.z + cr.z
                        * (1.0 - (x / cr.x).powi(2) - ((y - cc.y) / cr.y).powi(2))
                            .max(0.0)
                            .sqrt()
                        + lift,
                )
            };
            m.blob(cc, cr, Quat::IDENTITY, 14, 12, &|w: Vec3, n: Vec3| {
                let rib = 0.5 + 0.5 * ((w.y - 0.37) / 0.034 * TAU).cos();
                zc(
                    (0.72 + 0.2 * n.y.max(0.0)) * (0.82 + 0.18 * rib),
                    0.0,
                    0.4 * (1.0 - rib),
                    class::SKIN,
                )
            });
            for k in 0..5 {
                let y = 0.4 - k as f32 * 0.034;
                for sd in [-1.0f32, 1.0] {
                    // Each rib from the breastbone out and down round the
                    // chest.
                    let pts: Vec<Vec3> = (0..=4)
                        .map(|j| {
                            front(
                                sd * (0.008 + j as f32 * 0.018),
                                y - (j as f32 * 0.018).powi(2) * 3.0,
                                0.003,
                            )
                        })
                        .collect();
                    strand(
                        &mut m,
                        &pts,
                        0.0055,
                        0.004,
                        4,
                        zc(0.95, 0.0, 0.0, class::SKIN),
                    );
                }
            }
            strand(
                &mut m,
                &[
                    front(0.0, 0.42, 0.002),
                    front(0.0, 0.33, 0.004),
                    front(0.0, 0.25, 0.002),
                ],
                0.0065,
                0.005,
                4,
                zc(0.95, 0.0, 0.0, class::SKIN),
            );
            tag(&mut m, from, 0.6, PLAIN);
            let from_shirt = m.m.pos.len();
            // The shirt's torn edges either side of the opening.
            for sd in [-1.0f32, 1.0] {
                let pts: Vec<Vec3> = [0.45, 0.38, 0.3, 0.22]
                    .iter()
                    .map(|&y| torso_front(&torso, sd * 0.082, y, 0.0))
                    .collect();
                strand(
                    &mut m,
                    &pts,
                    0.007,
                    0.006,
                    5,
                    zc(0.75, 0.0, 0.6, class::SHIRT),
                );
            }
            tag(&mut m, from_shirt, 0.6, PLAIN);
            let coat = m.m.pos.len();
            let rings = [
                (0.45, 0.15, 0.095, -0.012),
                (0.38, 0.185, 0.122, -0.012),
                (0.22, 0.17, 0.122, 0.0),
                (0.06, 0.155, 0.13, 0.008),
                (-0.1, 0.18, 0.15, 0.0),
                (-0.3, 0.205, 0.17, -0.01),
                (-0.5, 0.22, 0.18, -0.02),
            ];
            rag(
                &mut m,
                &rings,
                (PI / 2.0 + 0.55, PI / 2.0 + TAU - 0.55),
                26,
                0.8,
                class::JACKET,
                0.16,
                s,
            );
            // Its lapels along the open edges.
            for sd in [-1.0f32, 1.0] {
                let pts: Vec<Vec3> = rings[..4]
                    .iter()
                    .map(|&(y, rx, rz, zo)| {
                        Vec3::new(
                            sd * rx * 0.55f32.sin() * 1.02,
                            y,
                            rz * 0.55f32.cos() * 1.02 + zo,
                        )
                    })
                    .collect();
                strand(
                    &mut m,
                    &pts,
                    0.008,
                    0.007,
                    5,
                    zc(0.75, 0.0, 0.3, class::JACKET),
                );
            }
            tag(&mut m, coat, 0.9, PLAIN);
        }
    }
    if matches!(p.wear, Wear::Jacket | Wear::Suit | Wear::Chef) {
        tag(&mut m, from, 0.6, jacket_pattern);
    }
    if p.ghost && p.wear != Wear::Gown {
        // A ghost's coat-tails become a wisp: no legs, a tapering tail.
        let tail = m.m.pos.len();
        rag(
            &mut m,
            &[
                (0.1, 0.168, 0.128, 0.01),
                (-0.15, 0.16, 0.125, -0.01),
                (-0.45, 0.11, 0.09, -0.04),
                (-0.68, 0.05, 0.045, -0.08),
                (-0.78, 0.02, 0.02, -0.1),
            ],
            (0.0, TAU),
            20,
            0.85,
            class::JACKET,
            0.06,
            s + 7,
        );
        tag(&mut m, tail, 0.6, PLAIN);
    }
    if p.cape {
        // A vampire's cape from the shoulders to the knees (its lining
        // red, the shader's inside), and its high collar standing up
        // behind the head.
        let cape = m.m.pos.len();
        rag(
            &mut m,
            &[
                (0.47, 0.16, 0.11, -0.01),
                (0.42, 0.235, 0.15, -0.02),
                (0.2, 0.26, 0.19, -0.03),
                (-0.1, 0.3, 0.22, -0.04),
                (-0.45, 0.34, 0.25, -0.05),
            ],
            (PI / 2.0 + 0.6, PI / 2.0 + TAU - 0.6),
            26,
            0.85,
            class::BOW,
            0.0,
            s + 9,
        );
        rag(
            &mut m,
            &[
                (0.64, 0.17, 0.12, -0.02),
                (0.55, 0.13, 0.1, -0.02),
                (0.47, 0.1, 0.08, -0.01),
            ],
            (PI / 2.0 + 0.9, PI / 2.0 + TAU - 0.9),
            18,
            0.85,
            class::BOW,
            0.0,
            s + 10,
        );
        tag(&mut m, cape, 0.2, PLAIN);
    }
    if p.bag {
        // The postman's bag: a strap across the chest, the bag at the hip.
        let from = m.m.pos.len();
        let strap = [
            Vec3::new(-0.15, 0.44, 0.03),
            Vec3::new(-0.09, 0.38, 0.14),
            Vec3::new(0.0, 0.27, 0.168),
            Vec3::new(0.09, 0.15, 0.17),
            Vec3::new(0.17, 0.06, 0.1),
        ];
        strand(
            &mut m,
            &strap,
            0.012,
            0.012,
            4,
            zc(0.85, 0.0, 0.3, class::BOW),
        );
        strand(
            &mut m,
            &[
                Vec3::new(-0.15, 0.44, 0.03),
                Vec3::new(-0.1, 0.43, -0.12),
                Vec3::new(0.05, 0.25, -0.17),
                Vec3::new(0.17, 0.06, 0.1),
            ],
            0.012,
            0.012,
            4,
            zc(0.75, 0.0, 0.3, class::BOW),
        );
        blob(
            &mut m,
            Vec3::new(0.19, -0.02, 0.07),
            Vec3::new(0.04, 0.085, 0.11),
            Quat::from_rotation_z(0.08),
            10,
            6,
            zc(0.85, 0.0, 0.4, class::BOW),
        );
        blob(
            &mut m,
            Vec3::new(0.225, 0.04, 0.07),
            Vec3::new(0.012, 0.035, 0.1),
            Quat::from_rotation_z(0.08),
            8,
            4,
            zc(0.8, 0.0, 0.5, class::BOW),
        );
        tag(&mut m, from, 0.3, PLAIN);
    }
    head(&mut m, p, awake);
    m.m
}

// ---------------------------------------------------------------- arms, legs

/// The skin's colour for a limb (shading by the normal).
fn skin_col(ao: f32) -> impl Fn(Vec3, Vec3) -> [f32; 4] {
    move |_, n: Vec3| zc(ao * (0.85 + 0.15 * n.z.abs()), 0.0, 0.1, class::SKIN)
}

/// An upper arm from the shoulder down -Y: the sleeve, or (the sleeve
/// gone) a thin bare arm with a torn stub of it.
fn upper_arm(p: &Person, bare: bool) -> Mesh3 {
    let mut m = Mb::new();
    let thin = if p.gaunt { 0.75 } else { 1.0 };
    let sleeve = match p.wear {
        Wear::Huipil => class::SHIRT,
        Wear::Wrapped => class::SKIN,
        _ => class::JACKET,
    };
    let pattern = match p.wear {
        Wear::Cardigan | Wear::Sweater => KNIT,
        Wear::Suit => PINSTRIPE,
        Wear::Overalls => CHECKS,
        Wear::Charro => EMBROIDERY,
        Wear::Wrapped => LINEN,
        Wear::Jacket if p.snout => CHECKS,
        _ => PLAIN,
    };
    if p.wrapped {
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -UPPER_ARM, 0.0),
            0.064,
            0.055,
            12,
            zc(0.85, 0.0, 0.0, class::SKIN),
        );
        tag(&mut m, 0, 0.45, LINEN);
        bands(
            &mut m,
            Vec3::ZERO,
            Vec3::new(0.0, -UPPER_ARM, 0.0),
            Vec2::splat(0.064),
            Vec2::splat(0.055),
            5,
            p.seed + 21,
            None,
        );
        return m.m;
    }
    if bare {
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -UPPER_ARM, 0.0),
            0.042 * thin,
            0.034 * thin,
            10,
            zc(0.8, 0.0, 0.1, class::SKIN),
        );
        rag(
            &mut m,
            &[
                (0.03, 0.068, 0.068, 0.0),
                (-0.03, 0.062, 0.062, 0.0),
                (-0.07, 0.058, 0.058, 0.0),
            ],
            (0.0, TAU),
            14,
            0.85,
            sleeve,
            0.05,
            p.seed + 11,
        );
    } else {
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -UPPER_ARM, 0.0),
            0.056 * thin.max(0.85),
            0.048 * thin.max(0.85),
            12,
            zc(0.85, 0.0, 0.2, sleeve),
        );
    }
    tag(&mut m, 0, 0.45, pattern);
    m.m
}

/// A forearm from the elbow down -Y: the sleeve torn off short of the
/// wrist (or gone), the bare forearm, and a human hand, its palm facing
/// +Z and its thumb to +X: thin fingers hanging limp and curled (long and
/// bony in the gaunt ones).
fn forearm(p: &Person, bare: bool) -> Mesh3 {
    let mut m = Mb::new();
    let g = p.gaunt;
    let thin = if g { 0.72 } else { 1.0 };
    let pattern = match p.wear {
        Wear::Cardigan | Wear::Sweater => KNIT,
        Wear::Suit => PINSTRIPE,
        Wear::Overalls => CHECKS,
        Wear::Charro => EMBROIDERY,
        _ => PLAIN,
    };
    if !p.tattered {
        // Kept fine: the sleeve to the wrist, a cuff (lace on La
        // Catrina's), and a skeleton's hand.
        let sleeve = match p.wear {
            Wear::Huipil => class::SHIRT,
            Wear::Wrapped => class::SKIN,
            _ => class::JACKET,
        };
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -FOREARM + 0.02, 0.0),
            0.05,
            0.042,
            12,
            zc(0.85, 0.0, 0.1, sleeve),
        );
        if !p.wrapped {
            let cuff = if matches!(p.wear, Wear::Gown | Wear::Huipil) {
                0.056
            } else {
                0.044
            };
            m.lathe(
                Vec3::new(0.0, -FOREARM - 0.004, 0.0),
                &[(cuff, 0.0), (cuff * 0.9, 0.03)],
                12,
                zc(0.95, 0.0, 0.0, class::SHIRT),
            );
        }
        let wrist = if p.skull { 0.012 } else { 0.026 };
        m.tube(
            Vec3::new(0.0, -FOREARM + 0.02, 0.0),
            Vec3::new(0.0, -FOREARM - 0.01, 0.0),
            wrist,
            wrist * 0.9,
            6,
            zc(0.85, 0.0, 0.0, class::SKIN),
        );
        hand(&mut m, p.skull);
        tag(&mut m, 0, 0.55, pattern);
        if p.wrapped {
            bands(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, -FOREARM, 0.0),
                Vec2::splat(0.054),
                Vec2::splat(0.046),
                5,
                p.seed + 23,
                None,
            );
            // A loose end trailing from the wrist.
            blob(
                &mut m,
                Vec3::new(0.03, -FOREARM - 0.06, 0.03),
                Vec3::new(0.016, 0.07, 0.004),
                Quat::from_rotation_z(0.25),
                6,
                4,
                zc(0.85, 0.0, 0.0, class::SKIN),
            );
        }
        return m.m;
    }
    // The bare forearm to the wrist.
    m.tube(
        Vec3::new(0.0, -0.02, 0.0),
        Vec3::new(0.0, -FOREARM, 0.0),
        0.036 * thin,
        0.025 * thin.max(0.85),
        10,
        zc(0.8, 0.0, 0.1, class::SKIN),
    );
    if g {
        // A bony wrist.
        m.blob(
            Vec3::new(0.012, -FOREARM + 0.01, 0.0),
            Vec3::splat(0.011),
            Quat::IDENTITY,
            6,
            4,
            &skin_col(0.9),
        );
    }
    if !bare {
        let (len, jag) = if g {
            (0.14, 0.1)
        } else if p.wear == Wear::Chef {
            (0.06, 0.04)
        } else {
            (0.11, 0.06)
        };
        let from = m.m.pos.len();
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -len * 0.5, 0.0),
            0.05,
            0.048,
            12,
            zc(0.85, 0.0, 0.2, class::JACKET),
        );
        rag(
            &mut m,
            &[
                (0.0, 0.05, 0.05, 0.0),
                (-len * 0.6, 0.049, 0.049, 0.0),
                (-len, 0.051, 0.051, 0.0),
            ],
            (0.0, TAU),
            14,
            0.85,
            class::JACKET,
            jag,
            p.seed + 5,
        );
        tag(&mut m, from, 0.55, pattern);
    }
    hand(&mut m, g || p.snout);
    if p.snout {
        // The wolf's arms and hands are fur.
        for k in 0..m.m.pos.len() {
            if (m.m.col[k][3] - class::SKIN).abs() < 0.01 {
                m.m.uv1[k] = [0.4, FUR];
            }
        }
    }
    m.m
}

/// A hand at the wrist (-FOREARM): the palm, four fingers in two joints
/// (three, long and knuckly, in the gaunt ones), the thumb.
fn hand(m: &mut Mb, bony: bool) {
    let w = Vec3::new(0.0, -FOREARM, 0.0);
    let skin = skin_col(0.92);
    let (pw, pl) = if bony { (0.034, 0.05) } else { (0.04, 0.046) };
    m.blob(
        w + Vec3::new(0.0, -0.042, 0.002),
        Vec3::new(pw, pl, 0.016),
        Quat::IDENTITY,
        10,
        8,
        &skin,
    );
    let lens: [f32; 4] = if bony {
        [0.075, 0.092, 0.088, 0.07]
    } else {
        [0.05, 0.058, 0.055, 0.045]
    };
    let joints = if bony { 3 } else { 2 };
    let curl = if bony { 0.42 } else { 0.32 };
    let r0 = if bony { 0.0068 } else { 0.0085 };
    for (k, &len) in lens.iter().enumerate() {
        let x = (k as f32 - 1.5) * (pw * 0.5);
        let mut at = w + Vec3::new(x, -0.084 + x.abs() * 0.25, 0.003);
        // Spread a little, curling towards the palm joint by joint.
        let spread = (k as f32 - 1.5) * 0.08;
        let seg = len / joints as f32;
        for j in 0..joints {
            let a = curl * (j as f32 + 0.5) + 0.05 * k as f32;
            let d = Quat::from_rotation_x(a) * Quat::from_rotation_z(spread) * Vec3::NEG_Y;
            let next = at + d * seg;
            let r = r0 * (1.0 - 0.15 * j as f32);
            m.tube(at, next, r, r * 0.9, 5, zc(0.9, 0.0, 0.1, class::SKIN));
            if bony {
                // Knuckles.
                m.blob(at, Vec3::splat(r * 1.3), Quat::IDENTITY, 5, 3, &skin);
            }
            at = next;
        }
        if bony {
            // Dark old nails at the tips.
            m.blob(
                at,
                Vec3::new(r0 * 0.8, r0 * 1.2, r0 * 0.7),
                Quat::IDENTITY,
                5,
                3,
                &|_, _| zc(0.7, 0.0, 0.9, class::LID),
            );
        }
    }
    // The thumb, from the palm's side.
    let t0 = w + Vec3::new(pw * 0.8, -0.03, 0.01);
    let t1 = t0 + Vec3::new(0.02, -0.03, 0.014) * if bony { 1.3 } else { 1.0 };
    let t2 = t1 + Vec3::new(0.004, -0.028, 0.016) * if bony { 1.3 } else { 1.0 };
    m.tube(
        t0,
        t1,
        r0 * 1.2,
        r0 * 1.05,
        5,
        zc(0.9, 0.0, 0.1, class::SKIN),
    );
    m.tube(
        t1,
        t2,
        r0 * 1.05,
        r0 * 0.9,
        5,
        zc(0.9, 0.0, 0.1, class::SKIN),
    );
}

/// A leg from the hip down -Y: the trousers (torn off at the shin, the
/// bare shin below) or, under a skirt, a bare leg; a worn shoe.
fn leg(p: &Person, torn: bool) -> Mesh3 {
    let mut m = Mb::new();
    let g = p.gaunt;
    let thin = if g { 0.82 } else { 1.0 };
    let pattern = match p.wear {
        Wear::Suit => PINSTRIPE,
        Wear::Chef => CHECKS,
        _ => PLAIN,
    };
    if p.ghost {
        // A ghost has no legs (a speck hidden in the tail).
        m.blob(
            Vec3::new(0.0, -0.1, 0.0),
            Vec3::splat(0.01),
            Quat::IDENTITY,
            4,
            2,
            &|_, _| zc(0.8, 0.0, 0.0, class::TROUSERS),
        );
        return m.m;
    }
    if p.wrapped {
        // Wrapped legs and feet.
        let lean = if p.gaunt { 0.82 } else { 1.0 };
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -0.74, 0.01),
            0.08 * lean,
            0.058 * lean,
            12,
            zc(0.85, 0.0, 0.0, class::SKIN),
        );
        m.blob(
            Vec3::new(0.0, -0.8, 0.04),
            Vec3::new(0.05, 0.045, 0.11),
            Quat::IDENTITY,
            10,
            6,
            &|_, n| zc(0.75 + 0.2 * n.y.max(0.0), 0.0, 0.0, class::SKIN),
        );
        tag(&mut m, 0, 0.3, LINEN);
        bands(
            &mut m,
            Vec3::ZERO,
            Vec3::new(0.0, -0.74, 0.01),
            Vec2::splat(0.08 * lean),
            Vec2::splat(0.058 * lean),
            9,
            p.seed + 25,
            None,
        );
        return m.m;
    }
    if matches!(p.wear, Wear::Gown | Wear::Huipil) {
        // Under La Catrina's skirt: thin bones, her heeled boots below.
        m.tube(
            Vec3::new(0.0, -0.05, 0.0),
            Vec3::new(0.0, -0.74, 0.01),
            0.022,
            0.016,
            6,
            zc(0.85, 0.0, 0.0, class::SKIN),
        );
    } else if p.wear == Wear::Charro {
        // Fitted trousers, a row of silver buttons down the outside.
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -0.72, 0.01),
            0.07,
            0.052,
            12,
            zc(0.85, 0.0, 0.1, class::TROUSERS),
        );
        for k in 0..9 {
            let y = -0.12 - k as f32 * 0.068;
            let r = 0.07 + (0.052 - 0.07) * (-y / 0.72);
            blob(
                &mut m,
                Vec3::new(r + 0.002, y, 0.004),
                Vec3::splat(0.0075),
                Quat::IDENTITY,
                6,
                4,
                zc(1.0, 0.0, 1.0, class::TRIM),
            );
        }
    } else if !p.tattered {
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -0.72, 0.01),
            0.072,
            0.056,
            12,
            zc(0.85, 0.0, 0.1, class::TROUSERS),
        );
    } else if p.wear == Wear::Cardigan {
        // Under the skirt: thin bare legs in wrinkled stockings.
        m.tube(
            Vec3::new(0.0, -0.05, 0.0),
            Vec3::new(0.0, -0.72, 0.01),
            0.06,
            0.038,
            10,
            zc(0.8, 0.0, 0.35, class::LID),
        );
    } else if torn {
        let cut = if g { 0.42 } else { 0.48 };
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -cut * 0.8, 0.005),
            0.075 * thin,
            0.066 * thin,
            12,
            zc(0.8, 0.0, 0.2, class::TROUSERS),
        );
        rag(
            &mut m,
            &[
                (-cut * 0.75, 0.067 * thin, 0.067 * thin, 0.005),
                (-cut * 0.9, 0.066 * thin, 0.066 * thin, 0.006),
                (-cut, 0.068 * thin, 0.068 * thin, 0.006),
            ],
            (0.0, TAU),
            14,
            0.8,
            class::TROUSERS,
            0.07,
            p.seed + 3,
        );
        let from = m.m.pos.len();
        m.tube(
            Vec3::new(0.0, -cut * 0.7, 0.005),
            Vec3::new(0.0, -0.73, 0.01),
            0.045 * thin,
            0.032 * thin,
            10,
            zc(0.8, 0.0, 0.15, class::SKIN),
        );
        if g {
            // The shin bone's edge.
            strand(
                &mut m,
                &[Vec3::new(0.0, -cut, 0.035), Vec3::new(0.0, -0.7, 0.03)],
                0.007,
                0.006,
                4,
                zc(0.9, 0.0, 0.0, class::SKIN),
            );
        }
        tag(&mut m, from, 0.1, if p.snout { FUR } else { PLAIN });
    } else {
        m.tube(
            Vec3::ZERO,
            Vec3::new(0.0, -0.72, 0.01),
            0.075 * thin,
            0.06 * thin,
            12,
            zc(0.8, 0.0, 0.2, class::TROUSERS),
        );
        // The trousers' hem, frayed over the shoe.
        rag(
            &mut m,
            &[
                (-0.62, 0.063 * thin, 0.063 * thin, 0.009),
                (-0.69, 0.064 * thin, 0.064 * thin, 0.01),
                (-0.73, 0.066 * thin, 0.066 * thin, 0.01),
            ],
            (0.0, TAU),
            14,
            0.8,
            class::TROUSERS,
            0.04,
            p.seed + 9,
        );
    }
    if p.patch && !torn {
        // A patch sewn on the knee.
        blob(
            &mut m,
            Vec3::new(0.0, -0.4, 0.062),
            Vec3::new(0.038, 0.042, 0.01),
            Quat::from_rotation_z(0.2),
            8,
            4,
            zc(0.85, 0.0, 0.3, class::BOW),
        );
    }
    tag(&mut m, 0, 0.35, pattern);
    // A worn shoe (a scuffed boot in the gaunt ones).
    let shoe = |_: Vec3, n: Vec3| zc(0.72 + 0.25 * n.y.max(0.0), 0.0, 0.0, class::SHOE);
    let (len, h) = if p.flat_head {
        (0.15, 0.075)
    } else if g {
        (0.12, 0.062)
    } else {
        (0.118, 0.05)
    };
    m.blob(
        Vec3::new(0.0, -0.79, 0.05),
        Vec3::new(0.06, h, len),
        Quat::from_rotation_x(-0.05),
        12,
        8,
        &shoe,
    );
    m.m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_builds_its_people_within_a_phone_budget() {
        for look in 0..LOOKS {
            for kind in 0..kinds(look) {
                let p = parts(look, kind);
                let tris = |m: &Mesh3| m.idx.len() / 3;
                let total = tris(&p.body[0])
                    + p.upper.iter().map(tris).sum::<usize>()
                    + p.fore.iter().map(tris).sum::<usize>()
                    + p.legs.iter().map(tris).sum::<usize>();
                assert!(total < 16_000, "look {look} kind {kind}: {total} triangles");
                for m in [&p.body[0], &p.body[1]] {
                    assert!(m.pos.len() == m.col.len() && m.pos.len() == m.uv1.len());
                    assert!(m.pos.iter().all(|v| v.iter().all(|c| c.is_finite())));
                    assert!(m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
                }
            }
        }
    }

    #[test]
    fn every_seed_is_one_of_its_looks_people() {
        for look in 0..LOOKS {
            let mut seen = vec![false; kinds(look) as usize];
            for seed in 0..4000u32 {
                seen[kind_of(look, seed.wrapping_mul(2_654_435_761)) as usize] = true;
            }
            assert!(seen.iter().all(|&s| s), "look {look}: {seen:?}");
        }
    }
}
