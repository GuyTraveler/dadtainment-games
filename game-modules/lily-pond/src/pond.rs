//! The ponds: three of them, each a course of lily pads in rows, from the
//! near bank to the frog family's home lily at the far end. Forward is -z
//! (away from the camera); x is across the pond.
//!
//! - **Rows.** A normal row is about 3.1 m on from the last: one hop. A
//!   *wide-water* row is 6.5 m on: only a big leap clears it (a hop lands
//!   in the water: a splash, a bob, and the frog swims to the pad). A
//!   *meeting* row is one big lily for everyone; the *home* row is the
//!   family's giant lily.
//! - **Lanes.** Alone, the frog has the whole pond: rows of one, two or
//!   three pads to choose between, about 35 degrees apart, so a turn of
//!   the body picks one. With two frogs each has their own lane (Red on the
//!   left, Blue on the right), with one or two pads a row, and they meet
//!   on the big lilies, which wait for both.
//! - **Reach.** A hop reaches 5 m, a big leap 8.3 m (two rows, or over
//!   wide water). From a pad at one side the far pad at the other side is
//!   out of a hop's reach: a splash and a swim, never a dead end.
//! - **What's on them.** Most pads carry a flower bud that blooms when a
//!   frog lands (in that frog's colour); wide water leads to a golden
//!   lotus; on the evening ponds fireflies hover over pads and over the
//!   wide water, along a big leap's arc.
//!
//! The rows are fixed for each pond and each count of lanes; the buds,
//! fireflies and the small wiggles of each pad change from round to round.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

/// Row spacing: a hop, wide water, a meeting lily, the home lily.
pub const ROW: f32 = 3.1;
pub const WIDE: f32 = 6.5;
/// Pads in rows next to each other keep at least this much water between
/// them (the big lilies push their neighbours further away).
const ROW_ROOM: f32 = 0.45;
/// How far a hop and a big leap reach (to a pad's centre; a pad's rim
/// counts a little further).
pub const HOP_REACH: f32 = 5.0;
pub const LEAP_REACH: f32 = 8.3;
/// The lanes' centres off the course's middle (two frogs).
pub const LANE_X: f32 = 3.3;
/// The course winds gently: this far either way, this often (rad/m).
const MEANDER: f32 = 1.4;
const MEANDER_K: f32 = 0.05;
/// Pads that drift on a current (the creek): how far each way, how fast.
pub const DRIFT: f32 = 0.75;
pub const DRIFT_W: f32 = 0.8;
/// The big lilies' radii.
pub const MEET_R: f32 = 2.5;
pub const HOME_R: f32 = 3.9;
/// A pad's lane when every frog may land on it.
pub const SHARED: u8 = 255;
/// A bloom's colour when frogs bloomed it together (gold).
pub const GOLD: u8 = 254;
/// Fireflies hover this high over a pad.
pub const FIREFLY_Y: f32 = 0.95;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sunny,
    Creek,
    Night,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Sunny, Kind::Creek, Kind::Night];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Sunny => "Sunny Pond",
            Kind::Creek => "Sunset Creek",
            Kind::Night => "Firefly Night",
        }
    }

    /// The pond's card picture: key art captured from a hop across it.
    pub fn card_image(self) -> &'static str {
        match self {
            Kind::Sunny => "cards/sunny.jpg",
            Kind::Creek => "cards/creek.jpg",
            Kind::Night => "cards/night.jpg",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Sunny => "Hop the lilies in the golden sun",
            Kind::Creek => "Drifting pads on a sunset stream",
            Kind::Night => "Fireflies light the way home",
        }
    }

    /// The pond's id (the `pond=` start option, the Play Card's answer).
    pub fn id(self) -> &'static str {
        match self {
            Kind::Sunny => "sunny",
            Kind::Creek => "creek",
            Kind::Night => "night",
        }
    }

    pub fn from_arg(s: &str) -> Option<Kind> {
        match s {
            "sunny" => Some(Kind::Sunny),
            "creek" => Some(Kind::Creek),
            "night" => Some(Kind::Night),
            _ => None,
        }
    }

    fn seed(self) -> u32 {
        [17, 41, 73][self.index()]
    }

    /// The rows, first to last.
    fn plan(self) -> &'static [Spec] {
        use Spec::*;
        match self {
            Kind::Sunny => &[
                Start, One, One, One, Two, Three, Two, Three, Meet, Wide, Three, Two, Three, Two,
                Three, Meet, Two, Three, Wide, Two, Three, Two, Three, Meet, Three, Two, One, Home,
            ],
            Kind::Creek => &[
                Start, One, One, Two, Three, Two, Meet, Wide, Three, Two, Three, Two, Three, Two,
                Meet, Three, Wide, Two, Three, Two, Three, Meet, Two, Three, Two, One, Home,
            ],
            Kind::Night => &[
                Start, One, One, Two, Three, Two, Three, Meet, Wide, Two, Three, Two, Three, Two,
                Meet, Three, Two, Wide, Three, Two, Three, Two, Meet, Wide, Three, Two, One, Home,
            ],
        }
    }

    /// Fireflies over the pads from this share of the way on (1: none).
    fn fireflies_from(self) -> f32 {
        match self {
            Kind::Sunny => 1.0,
            Kind::Creek => 0.45,
            Kind::Night => 0.0,
        }
    }
}

/// What a row is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spec {
    Start,
    One,
    Two,
    Three,
    Wide,
    Meet,
    Home,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadKind {
    Start,
    Plain,
    Bud,
    /// Across wide water: a golden lotus bud.
    Golden,
    Meet,
    Home,
}

#[derive(Clone, Debug)]
pub struct Pad {
    pub row: usize,
    /// Its lane (0 left, 1 right; 0 alone), or SHARED.
    pub lane: u8,
    /// Where it floats at rest (x, z).
    pub at: Vec2,
    pub r: f32,
    pub kind: PadKind,
    /// Drifting on the current: how far each way (0: still), its phase.
    pub drift: f32,
    pub phase: f32,
    /// Its own turn (where the notch points), radians.
    pub spin: f32,
    /// Bloomed, and for whom (a player slot, or GOLD).
    pub bloom: Option<u8>,
    /// A firefly hovers over it (until a frog lands).
    pub firefly: Option<usize>,
}

impl Pad {
    /// Where it is at time `t` (s).
    pub fn pos(&self, t: f32) -> Vec2 {
        self.at + Vec2::new(self.drift * (t * DRIFT_W + self.phase).sin(), 0.0)
    }

    /// It has a bud still to bloom.
    pub fn bud(&self) -> bool {
        self.bloom.is_none()
            && matches!(
                self.kind,
                PadKind::Bud | PadKind::Golden | PadKind::Meet | PadKind::Home
            )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub z: f32,
    pub spec: Spec,
}

/// A firefly: over a pad (caught by landing there) or in the air over
/// wide water (caught by leaping through it).
#[derive(Clone, Copy, Debug)]
pub struct Firefly {
    pub at: Vec3,
    pub pad: Option<usize>,
    pub caught: bool,
}

/// A small lily pad for looks (not to land on), maybe with a flower.
#[derive(Clone, Copy, Debug)]
pub struct Decor {
    pub at: Vec2,
    pub r: f32,
    pub spin: f32,
    pub flower: bool,
}

/// A small seeded random source (the same pond every time for a seed).
#[derive(Clone, Debug)]
pub struct Rand(u32);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(seed.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9) | 1)
    }
    /// 0..1.
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    /// a..b.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

#[derive(Clone, Debug)]
pub struct Pond {
    pub kind: Kind,
    /// 1 (one frog, or a pair sharing it) or 2 (a lane each).
    pub lanes: usize,
    pub rows: Vec<Row>,
    pub pads: Vec<Pad>,
    pub fireflies: Vec<Firefly>,
    pub decor: Vec<Decor>,
    /// The home lily (a pad index) and its z.
    pub home: usize,
    /// How far the home lily is from the start (m, positive).
    pub length: f32,
}

/// A choice pad's radius (before its own few percent either way).
fn pad_r(lanes: usize) -> f32 {
    if lanes == 1 { 1.15 } else { 1.0 }
}

/// The widest pad a row can have (its radius, m).
fn widest(spec: Spec, lanes: usize) -> f32 {
    match spec {
        Spec::Start => 1.25,
        Spec::One | Spec::Two | Spec::Three => pad_r(lanes) * 1.04,
        Spec::Wide => 1.3,
        Spec::Meet => MEET_R,
        Spec::Home => HOME_R,
    }
}

/// The course's middle at `z`.
pub fn centre_x(z: f32) -> f32 {
    MEANDER * (z * MEANDER_K).sin()
}

impl Pond {
    /// The pond of `kind` for `lanes` lanes (1 or 2), round `round`.
    pub fn new(kind: Kind, lanes: usize, round: u32) -> Pond {
        let lanes = lanes.clamp(1, 2);
        let mut rng = Rand::new(kind.seed() * 7919 + round * 104_729 + lanes as u32);
        let plan = kind.plan();
        let mut rows = Vec::with_capacity(plan.len());
        let mut z = 0.0;
        for (i, &spec) in plan.iter().enumerate() {
            if i > 0 {
                let step = if spec == Spec::Wide {
                    WIDE
                } else {
                    ROW + rng.range(-0.1, 0.1)
                };
                z -= step.max(widest(plan[i - 1], lanes) + widest(spec, lanes) + ROW_ROOM);
            }
            rows.push(Row { z, spec });
        }
        let length = -z;
        let lane_xs: Vec<f32> = if lanes == 1 {
            vec![0.0]
        } else {
            vec![-LANE_X, LANE_X]
        };
        let mut pads: Vec<Pad> = Vec::new();
        let n = rows.len();
        // The creek's current: the middle stretch drifts (not the row just
        // after a big lily or wide water: those stay put to land on).
        let drifting = |row: usize| {
            kind == Kind::Creek
                && row > 3
                && row + 4 < n
                && !matches!(plan[row - 1], Spec::Meet | Spec::Wide)
        };
        for (ri, row) in rows.iter().enumerate() {
            let cx = centre_x(row.z);
            let add =
                |pads: &mut Vec<Pad>, lane: u8, x: f32, r: f32, kind: PadKind, rng: &mut Rand| {
                    let dz = if matches!(kind, PadKind::Plain | PadKind::Bud) {
                        rng.range(-0.12, 0.12)
                    } else {
                        0.0
                    };
                    pads.push(Pad {
                        row: ri,
                        lane,
                        at: Vec2::new(cx + x, row.z + dz),
                        r,
                        kind,
                        drift: 0.0,
                        phase: 0.0,
                        spin: rng.range(0.0, std::f32::consts::TAU),
                        bloom: None,
                        firefly: None,
                    });
                };
            match row.spec {
                Spec::Start => {
                    for (l, &lx) in lane_xs.iter().enumerate() {
                        add(&mut pads, l as u8, lx, 1.25, PadKind::Start, &mut rng);
                    }
                }
                Spec::Meet => add(&mut pads, SHARED, 0.0, MEET_R, PadKind::Meet, &mut rng),
                Spec::Home => add(&mut pads, SHARED, 0.0, HOME_R, PadKind::Home, &mut rng),
                Spec::Wide => {
                    for (l, &lx) in lane_xs.iter().enumerate() {
                        add(&mut pads, l as u8, lx, 1.3, PadKind::Golden, &mut rng);
                    }
                }
                Spec::One | Spec::Two | Spec::Three => {
                    for (l, &lx) in lane_xs.iter().enumerate() {
                        // Offsets across the lane: three only alone (two
                        // lanes keep two a row, far enough apart).
                        let offs: &[f32] = match (row.spec, lanes) {
                            (Spec::One, _) => &[0.0],
                            (Spec::Two, 1) => &[-1.9, 1.9],
                            (Spec::Three, 1) => &[-2.75, 0.0, 2.75],
                            _ => &[-1.35, 1.35],
                        };
                        let first = pads.len();
                        let base_r = pad_r(lanes);
                        for &o in offs {
                            let jitter = if offs.len() == 1 {
                                rng.range(-0.5, 0.5)
                            } else {
                                rng.range(-0.12, 0.12)
                            };
                            let kind = if rng.f() < 0.62 {
                                PadKind::Bud
                            } else {
                                PadKind::Plain
                            };
                            add(
                                &mut pads,
                                l as u8,
                                lx + o + jitter,
                                base_r * rng.range(0.95, 1.04),
                                kind,
                                &mut rng,
                            );
                        }
                        // Every choice has a bud on a side pad, so a turn
                        // is always worth it.
                        if offs.len() > 1
                            && !pads[first..]
                                .iter()
                                .any(|p| p.kind == PadKind::Bud && (p.at.x - cx - lx).abs() > 0.8)
                        {
                            let k = first + if rng.f() < 0.5 { 0 } else { offs.len() - 1 };
                            pads[k].kind = PadKind::Bud;
                        }
                        if drifting(ri) && offs.len() > 1 {
                            let phase = ri as f32 * 1.7;
                            for p in &mut pads[first..] {
                                p.drift = DRIFT;
                                p.phase = phase;
                            }
                        }
                    }
                }
            }
        }
        let home = pads.len() - 1;
        let mut pond = Pond {
            kind,
            lanes,
            rows,
            pads,
            fireflies: Vec::new(),
            decor: Vec::new(),
            home,
            length,
        };
        pond.place_fireflies(&mut rng);
        pond.place_decor(&mut rng);
        pond
    }

    fn place_fireflies(&mut self, rng: &mut Rand) {
        let from = self.kind.fireflies_from();
        if from >= 1.0 {
            return;
        }
        // Over the pads.
        for i in 0..self.pads.len() {
            let p = &self.pads[i];
            let share = -p.at.y / self.length.max(1.0);
            if share < from || !matches!(p.kind, PadKind::Plain | PadKind::Bud) || rng.f() > 0.6 {
                continue;
            }
            let at = Vec3::new(p.at.x, FIREFLY_Y, p.at.y);
            self.pads[i].firefly = Some(self.fireflies.len());
            self.fireflies.push(Firefly {
                at,
                pad: Some(i),
                caught: false,
            });
        }
        // Over wide water, along each lane's leap: three in a gentle arc.
        for ri in 1..self.rows.len() {
            if self.rows[ri].spec != Spec::Wide || -self.rows[ri].z / self.length < from {
                continue;
            }
            for lane in 0..self.lanes as u8 {
                let Some(to) = self
                    .pads
                    .iter()
                    .find(|p| p.row == ri && p.lane == lane)
                    .map(|p| p.at)
                else {
                    continue;
                };
                let back = self
                    .pads
                    .iter()
                    .filter(|p| p.row == ri - 1 && (p.lane == lane || p.lane == SHARED))
                    .map(|p| p.at)
                    .min_by(|a, b| (a.x - to.x).abs().total_cmp(&(b.x - to.x).abs()));
                let Some(mut from_at) = back else { continue };
                // From a shared lily, from that frog's side of it.
                if self.lanes == 2
                    && self
                        .pads
                        .iter()
                        .any(|p| p.row == ri - 1 && p.lane == SHARED)
                {
                    from_at.x += crate::frog::MEET_SPOT * if lane == 0 { -0.5 } else { 0.5 };
                }
                for f in [0.35, 0.5, 0.65] {
                    let xz = from_at.lerp(to, f);
                    let y = 4.0 * crate::frog::LEAP_HEIGHT * f * (1.0 - f) + 0.35;
                    self.fireflies.push(Firefly {
                        at: Vec3::new(xz.x, y, xz.y),
                        pad: None,
                        caught: false,
                    });
                }
            }
        }
    }

    fn place_decor(&mut self, rng: &mut Rand) {
        let mut z = 1.5;
        let end = -self.length - 4.0;
        while z > end {
            let w = self.half_width(z) - 1.0;
            let x = centre_x(z) + rng.range(-w, w);
            let r = rng.range(0.32, 0.8);
            let at = Vec2::new(x, z + rng.range(-0.4, 0.4));
            let clear = self
                .pads
                .iter()
                .all(|p| p.at.distance(at) > p.r + r + p.drift + 0.55);
            let decor_clear = self.decor.iter().all(|d| d.at.distance(at) > d.r + r + 0.1);
            if clear && decor_clear {
                self.decor.push(Decor {
                    at,
                    r,
                    spin: rng.range(0.0, std::f32::consts::TAU),
                    flower: rng.f() < 0.22,
                });
            }
            z -= rng.range(0.25, 0.55);
        }
    }

    /// The pond's half width at `z` (to the water's edge from the course's
    /// middle). Fixed for each pond: its banks are the same every round.
    pub fn half_width(&self, z: f32) -> f32 {
        bank_half_width(self.kind, z)
    }

    /// The first meeting or home row after `row` (a big leap never skips
    /// one).
    pub fn next_stop(&self, row: usize) -> usize {
        (row + 1..self.rows.len())
            .find(|&r| matches!(self.rows[r].spec, Spec::Meet | Spec::Home))
            .unwrap_or(self.rows.len() - 1)
    }

    /// The start pad of a lane.
    pub fn start(&self, lane: u8) -> usize {
        self.pads
            .iter()
            .position(|p| p.row == 0 && p.lane == lane.min(self.lanes as u8 - 1))
            .unwrap_or(0)
    }

    /// A lane's middle at `z`.
    pub fn lane_x(&self, lane: u8, z: f32) -> f32 {
        let off = if self.lanes == 1 || lane == SHARED {
            0.0
        } else if lane == 0 {
            -LANE_X
        } else {
            LANE_X
        };
        centre_x(z) + off
    }

    /// A frog in `lane` may land on this pad.
    pub fn lands(&self, pad: usize, lane: u8) -> bool {
        let p = &self.pads[pad];
        p.lane == SHARED || self.lanes == 1 || p.lane == lane
    }
}

/// The pond's half width at `z` for `kind` (the banks).
pub fn bank_half_width(kind: Kind, z: f32) -> f32 {
    let s = kind.seed() as f32;
    10.5 + 1.6 * (z * 0.07 + s).sin() + 0.9 * (z * 0.19 + s * 2.3).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Pond> {
        let mut v = Vec::new();
        for k in Kind::ALL {
            for lanes in [1, 2] {
                for round in 0..4 {
                    v.push(Pond::new(k, lanes, round));
                }
            }
        }
        v
    }

    #[test]
    fn the_same_round_is_the_same_pond() {
        let (a, b) = (Pond::new(Kind::Creek, 2, 3), Pond::new(Kind::Creek, 2, 3));
        assert_eq!(a.pads.len(), b.pads.len());
        assert!(
            a.pads
                .iter()
                .zip(&b.pads)
                .all(|(p, q)| p.at == q.at && p.kind == q.kind)
        );
        let c = Pond::new(Kind::Creek, 2, 4);
        assert!(
            a.pads
                .iter()
                .zip(&c.pads)
                .any(|(p, q)| p.at != q.at || p.kind != q.kind),
            "rounds differ"
        );
    }

    #[test]
    fn every_pad_is_reachable_from_the_row_before() {
        for pond in all() {
            for (i, p) in pond.pads.iter().enumerate() {
                if p.row == 0 {
                    continue;
                }
                let lanes: Vec<u8> = if p.lane == SHARED {
                    (0..pond.lanes as u8).collect()
                } else {
                    vec![p.lane]
                };
                let wide = pond.rows[p.row].spec == Spec::Wide;
                for lane in lanes {
                    // The nearest pad of the row before (from this lane's
                    // side of a shared lily), at the worst of both pads'
                    // drifts.
                    let side = if pond.lanes == 2 {
                        crate::frog::MEET_SPOT * if lane == 0 { -0.5 } else { 0.5 }
                    } else {
                        0.0
                    };
                    let from = |q: &Pad| {
                        if q.lane == SHARED {
                            q.at + Vec2::new(side, 0.0)
                        } else {
                            q.at
                        }
                    };
                    let back = pond
                        .pads
                        .iter()
                        .filter(|q| q.row == p.row - 1 && (q.lane == lane || q.lane == SHARED));
                    let span = |q: &Pad, k: f32| {
                        let d = p.at - from(q);
                        Vec2::new((d.x.abs() + k * (p.drift + q.drift)).max(0.0), d.y).length()
                    };
                    let near = back.clone().map(|q| span(q, -1.0)).fold(f32::MAX, f32::min);
                    let far = back.map(|q| span(q, 1.0)).fold(f32::MAX, f32::min);
                    if wide {
                        assert!(
                            near > HOP_REACH + p.r * 0.5 + 0.3,
                            "{:?} pad {i}: wide water is a hop ({near})",
                            pond.kind
                        );
                        assert!(
                            far < LEAP_REACH,
                            "{:?} pad {i}: out of a leap ({far})",
                            pond.kind
                        );
                    } else {
                        assert!(
                            far < HOP_REACH + p.r * 0.5,
                            "{:?} lanes {} pad {i} row {}: out of a hop ({far})",
                            pond.kind,
                            pond.lanes,
                            p.row
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lanes_keep_apart_and_pads_never_overlap() {
        for pond in all() {
            for (i, p) in pond.pads.iter().enumerate() {
                for q in &pond.pads[i + 1..] {
                    // Pads in one row drift together; in different rows,
                    // as close as their drifts can bring them.
                    let d = q.at - p.at;
                    let near = if p.row == q.row {
                        d.length()
                    } else {
                        Vec2::new((d.x.abs() - p.drift - q.drift).max(0.0), d.y.abs()).length()
                    };
                    let gap = near - p.r - q.r;
                    let room = if p.lane != q.lane && p.lane != SHARED && q.lane != SHARED {
                        0.5
                    } else {
                        0.1
                    };
                    assert!(
                        gap > room,
                        "{:?} lanes {}: rows {} and {} overlap ({gap})",
                        pond.kind,
                        pond.lanes,
                        p.row,
                        q.row
                    );
                }
            }
        }
    }

    #[test]
    fn every_choice_has_a_bud_off_the_middle() {
        for pond in all() {
            for (ri, row) in pond.rows.iter().enumerate() {
                if !matches!(row.spec, Spec::Two | Spec::Three) {
                    continue;
                }
                for lane in 0..pond.lanes as u8 {
                    let lx = pond.lane_x(lane, row.z);
                    assert!(
                        pond.pads.iter().any(|p| p.row == ri
                            && p.lane == lane
                            && p.kind == PadKind::Bud
                            && (p.at.x - lx).abs() > 0.8),
                        "{:?} row {ri}",
                        pond.kind
                    );
                }
            }
        }
    }

    #[test]
    fn the_big_lilies_are_shared_and_the_home_is_last() {
        for pond in all() {
            let home = &pond.pads[pond.home];
            assert_eq!(home.kind, PadKind::Home);
            assert_eq!(home.row, pond.rows.len() - 1);
            for p in &pond.pads {
                if matches!(p.kind, PadKind::Meet | PadKind::Home) {
                    assert_eq!(p.lane, SHARED);
                }
            }
            assert!(pond.rows.iter().filter(|r| r.spec == Spec::Meet).count() >= 3);
            assert!(pond.rows.iter().filter(|r| r.spec == Spec::Wide).count() >= 2);
            // About 100 m: two and a half minutes for a small child.
            assert!(
                (85.0..115.0).contains(&pond.length),
                "{:?}: {}",
                pond.kind,
                pond.length
            );
        }
    }

    #[test]
    fn everything_floats_inside_the_banks() {
        for pond in all() {
            for p in &pond.pads {
                let edge =
                    pond.half_width(p.at.y) - (p.at.x - centre_x(p.at.y)).abs() - p.r - p.drift;
                assert!(edge > 1.5, "{:?}: a pad near the bank ({edge})", pond.kind);
            }
            for d in &pond.decor {
                assert!(
                    pond.pads
                        .iter()
                        .all(|p| p.at.distance(d.at) > p.r + d.r + p.drift + 0.5)
                );
            }
            assert!(pond.decor.len() > 60, "{}", pond.decor.len());
        }
    }

    #[test]
    fn evening_ponds_have_fireflies_over_pads_and_wide_water() {
        assert!(Pond::new(Kind::Sunny, 1, 0).fireflies.is_empty());
        for k in [Kind::Creek, Kind::Night] {
            let pond = Pond::new(k, 1, 0);
            assert!(
                pond.fireflies.iter().filter(|f| f.pad.is_some()).count() >= 6,
                "{k:?}"
            );
            assert!(
                pond.fireflies.iter().filter(|f| f.pad.is_none()).count() >= 3,
                "{k:?}"
            );
            for f in &pond.fireflies {
                if let Some(p) = f.pad {
                    assert_eq!(
                        pond.pads[p].firefly.map(|i| pond.fireflies[i].pad),
                        Some(Some(p))
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_creek_drifts() {
        assert!(
            Pond::new(Kind::Sunny, 1, 0)
                .pads
                .iter()
                .all(|p| p.drift == 0.0)
        );
        assert!(
            Pond::new(Kind::Creek, 1, 0)
                .pads
                .iter()
                .filter(|p| p.drift > 0.0)
                .count()
                > 10
        );
        let p = Pond::new(Kind::Creek, 1, 0);
        let d = p.pads.iter().find(|p| p.drift > 0.0).unwrap();
        let moved = (0..40)
            .map(|k| (d.pos(k as f32 * 0.25) - d.pos(0.0)).length())
            .fold(0.0, f32::max);
        assert!(moved > 1.0, "{moved}");
    }
}
