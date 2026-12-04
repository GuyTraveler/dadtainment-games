//! The city and its rules (no drawing here: world.rs shows what this says).
//!
//! A district of 4 x 4 blocks between five streets each way. Every lot holds
//! a building made of stacked floors. The old grey ones are condemned: the
//! mechs knock them down, and a bright new building rises in their place,
//! so the city never runs out and ends up made over. The old mill and its
//! grain silo in the middle are the co-op set piece, a mismatched pair: a round
//! weathered-concrete grain silo with a cone roof, and the long, low
//! sawtooth-roofed mill with a brick chimney. With two pilots they
//! only give way to both mechs punching together.
//!
//! Damage, per part (a block's floors; the silo's stages; the mill's roof
//! bays and its chimney):
//! - every part has hit points; a hit takes some off the part it touched
//!   (and a little off the parts next to it);
//! - a part shows as intact, cracked (below 80 %) or holed (below 45 %),
//!   the hole on the side that was hit;
//! - when any part gives out, or the building has lost half its strength,
//!   it comes down part by part: a block floor by floor from the top; the
//!   silo sinks in stages, its top stage sliding down into the one below,
//!   then the whole silo down into its footing; the mill caves in
//!   bay by bay from its far end, and its chimney tips over last;
//! - the lot is cleared, and a new building rises floor by floor.
//!
//! Streets have small props (toy-like empty cars, lamp posts, trees,
//! billboards) that a mech's feet, body or slam knock over or flatten.
//! Nobody is in the city: it's a demolition site.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::Vec3;

pub const FLOOR_H: f32 = 4.0;
pub const MAX_FLOORS: usize = 10;
/// Street centre lines at -140, -70, 0, 70, 140 (each way); blocks between.
pub const PITCH: f32 = 70.0;
pub const BLOCKS: usize = 4;
pub const BLOCK_HALF: f32 = 23.0;
/// How far the mechs may walk (the district's outer streets).
pub const BOUNDS: f32 = 150.0;

/// A floor's strength (condemned), and a part of the old works'.
pub const FLOOR_HP: f32 = 2.5;
pub const OLD_WORKS_HP: f32 = 3.0;
/// The silo's stages are weaker: punches spread over two or three of them
/// (each one floor tall), where the mill's land on one bay.
pub const SILO_STAGE_HP: f32 = 2.2;
/// The silo: stages one floor tall each, each a little narrower than the
/// one below (so it sinks into itself), on a round footing of this radius;
/// with its cone roof, this tall.
pub const SILO_STAGES: usize = 5;
pub const SILO_R: f32 = 12.0;
pub const SILO_H: f32 = 25.0;
/// The mill: long along x, roof bays across it, its chimney at the +x end
/// (part 0; bays are parts 1.., numbered from the chimney end).
pub const HALL_HALF: Vec2 = Vec2::new(20.0, 9.5);
pub const HALL_BAYS: usize = 6;
pub const HALL_WALL_H: f32 = 7.5;
pub const HALL_TOOTH_H: f32 = 4.0;
pub const CHIMNEY_H: f32 = 26.0;
/// The chimney's centre, in from the mill's +x end.
pub const CHIMNEY_INSET: f32 = 2.4;
/// Either old works' lot, once cleared, takes a new building this size
/// (inside both old footprints, so the mechs that were punching them stand
/// clear of it and it can rise at once).
pub const OLD_WORKS_LOT: f32 = 8.0;
/// A building gives out after losing this share of its strength.
const GIVE_OUT: f32 = 0.5;
/// Seconds between floors falling, rubble lying, floors rising.
pub const COLLAPSE_STEP: f32 = 0.28;
pub const RUBBLE_SECS: f32 = 2.2;
pub const RISE_STEP: f32 = 0.32;
/// The old works come down slower, every part its own beat: a silo stage
/// sliding down, a bay caving in; and the last (the whole silo sinking
/// into its footing, the chimney tipping over) slower still.
const SILO_STEP: f32 = 0.55;
const HALL_STEP: f32 = 0.45;
const WORKS_LAST_STEP: f32 = 1.4;
/// Co-op old works: both mechs' hits within this window count fully.
pub const TOGETHER_WINDOW: f32 = 2.0;
/// A lone hit on the old works with two pilots (they hold, mostly), and a
/// solo pilot's hits (the old works are tougher, never impossible).
const OLD_WORKS_ALONE: f32 = 0.2;
const OLD_WORKS_SOLO: f32 = 0.55;
/// Walking into a building: a light knock, at most this often.
pub const BUMP_DAMAGE: f32 = 0.35;
const BUMP_COOLDOWN: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Old, grey, boarded up: to be knocked down.
    Condemned,
    /// The co-op landmark: the mill or its grain silo, which needs both mechs.
    OldWorks(Works),
    /// Freshly built (bright colours, lit windows): sturdy, just bounces.
    New,
}

/// The two old works, as different as can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Works {
    /// The round grain silo: it sinks into itself in stages.
    Silo,
    /// The long sawtooth-roofed mill: it caves in bay by bay, the
    /// chimney tipping over last.
    Mill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Standing,
    /// Floors falling from the top; `t` counts to the next one.
    Collapsing {
        t: f32,
    },
    Rubble {
        t: f32,
    },
    /// New floors rising; `t` counts to the next one.
    Rising {
        t: f32,
    },
}

/// How a floor looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Intact,
    Cracked,
    Holed,
}

#[derive(Clone, Debug)]
pub struct Building {
    /// Centre of the footprint (x, z) and its half size (x, z); a round
    /// footprint (the silo) has the radius in both.
    pub pos: Vec2,
    pub half: Vec2,
    pub round: bool,
    pub kind: Kind,
    pub stage: Stage,
    /// Floors standing now.
    pub floors: usize,
    /// Floors it has when complete (a new building's are chosen when it rises).
    pub full: usize,
    pub hp: [f32; MAX_FLOORS],
    pub max_hp: f32,
    /// The side each floor was hit on (0 +z, 1 +x, 2 -z, 3 -x).
    pub side: [u8; MAX_FLOORS],
    /// A new building's colour scheme (0..4).
    pub palette: u8,
    bump_cool: f32,
    /// The co-op old works: when each pilot last hit it.
    last_hit: [f32; 2],
}

impl Building {
    fn new(pos: Vec2, half: Vec2, round: bool, kind: Kind, floors: usize, palette: u8) -> Building {
        let max_hp = match kind {
            Kind::OldWorks(Works::Silo) => SILO_STAGE_HP,
            Kind::OldWorks(Works::Mill) => OLD_WORKS_HP,
            _ => FLOOR_HP,
        };
        Building {
            pos,
            half,
            round,
            kind,
            stage: Stage::Standing,
            floors,
            full: floors,
            hp: [max_hp; MAX_FLOORS],
            max_hp,
            side: [0; MAX_FLOORS],
            palette,
            bump_cool: 0.0,
            last_hit: [-99.0; 2],
        }
    }

    pub fn old_works(&self) -> Option<Works> {
        match self.kind {
            Kind::OldWorks(w) => Some(w),
            _ => None,
        }
    }

    /// How tall it stands now (what can hide a mech from the camera).
    pub fn height(&self) -> f32 {
        match self.old_works() {
            Some(_) if self.floors == 0 => 0.0,
            Some(Works::Silo) => SILO_H,
            Some(Works::Mill) => HALL_WALL_H + HALL_TOOTH_H,
            None => self.floors as f32 * FLOOR_H,
        }
    }

    /// Seconds for the next part to come down.
    pub fn collapse_step(&self) -> f32 {
        match self.old_works() {
            Some(_) if self.floors <= 1 => WORKS_LAST_STEP,
            Some(Works::Silo) => SILO_STEP,
            Some(Works::Mill) => HALL_STEP,
            None => COLLAPSE_STEP,
        }
    }

    /// The part a hit at `at` touches: a floor or silo stage by its height; on
    /// the mill, the chimney above the roof at its end, else the bay along
    /// its length.
    pub fn part_at(&self, at: Vec3) -> usize {
        let part = match self.old_works() {
            Some(Works::Mill) => {
                let x = at.x - self.pos.x;
                if at.y > HALL_WALL_H + 1.0 && (x - (self.half.x - CHIMNEY_INSET)).abs() < 3.0 {
                    0
                } else {
                    let bay = 2.0 * self.half.x / HALL_BAYS as f32;
                    1 + (((self.half.x - x) / bay).floor().max(0.0) as usize).min(HALL_BAYS - 1)
                }
            }
            _ => (at.y / FLOOR_H).floor().max(0.0) as usize,
        };
        part.min(self.floors.max(1) - 1)
    }

    pub fn look(&self, floor: usize) -> Look {
        let k = self.hp[floor] / self.max_hp;
        if k > 0.8 {
            Look::Intact
        } else if k > 0.45 {
            Look::Cracked
        } else {
            Look::Holed
        }
    }

    pub fn damaged(&self) -> bool {
        (0..self.floors).any(|f| self.hp[f] < self.max_hp)
    }

    /// Can be knocked down now.
    pub fn breakable(&self) -> bool {
        self.kind != Kind::New && self.stage == Stage::Standing
    }

    /// The share of strength lost.
    fn lost(&self) -> f32 {
        let n = self.floors.max(1) as f32;
        (0..self.floors)
            .map(|f| (self.max_hp - self.hp[f].max(0.0)) / self.max_hp)
            .sum::<f32>()
            / n
    }

    /// Distance from a point (x, z) to the footprint (0 inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        if self.round {
            return ((p - self.pos).length() - self.half.x).max(0.0);
        }
        let d = (p - self.pos).abs() - self.half;
        d.max(Vec2::ZERO).length()
    }

    /// The point of the footprint nearest (x, z) (itself when inside).
    pub fn closest(&self, p: Vec2) -> Vec2 {
        let d = p - self.pos;
        if self.round {
            return if d.length() <= self.half.x {
                p
            } else {
                self.pos + d.normalize() * self.half.x
            };
        }
        d.clamp(-self.half, self.half) + self.pos
    }

    /// How far a circle of `radius` at `p` overlaps the footprint, as the
    /// push that takes it out (None when clear).
    fn push_out(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        if self.round {
            let d = p - self.pos;
            let gap = d.length() - self.half.x;
            return (gap < radius).then(|| d.normalize_or(Vec2::Y) * (radius - gap));
        }
        let d = (p - self.pos).abs() - self.half;
        if d.x >= radius || d.y >= radius {
            return None;
        }
        // Out along the shallowest axis.
        let depth = Vec2::new(radius - d.x, radius - d.y);
        let s = (p - self.pos).signum();
        Some(if depth.x < depth.y {
            Vec2::new(s.x * depth.x, 0.0)
        } else {
            Vec2::new(0.0, s.y * depth.y)
        })
    }

    fn side_of(&self, p: Vec2) -> u8 {
        let d = p - self.pos;
        if self.old_works() == Some(Works::Mill) {
            // The mill's bays show their damage on a long side.
            return if d.y >= 0.0 { 0 } else { 2 };
        }
        if d.x.abs() > d.y.abs() {
            if d.x > 0.0 { 1 } else { 3 }
        } else if d.y > 0.0 {
            0
        } else {
            2
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Car,
    Lamp,
    Tree,
    Billboard,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub kind: PropKind,
    pub pos: Vec2,
    pub yaw: f32,
    /// Knocked over: which way it fell (a yaw) and how long ago.
    pub knocked: Option<(f32, f32)>,
    pub tint: u8,
}

impl Prop {
    fn reach(&self) -> f32 {
        match self.kind {
            PropKind::Car => 2.6,
            PropKind::Lamp => 0.8,
            PropKind::Tree => 1.6,
            PropKind::Billboard => 2.5,
        }
    }
}

/// What happened, for the screen and the sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A floor (a part) was hit: where, how hard, and by whom.
    Hit {
        b: usize,
        floor: usize,
        at: Vec3,
        strength: f32,
        slot: usize,
    },
    /// A floor's look changed (swap its mesh).
    FloorLook {
        b: usize,
        floor: usize,
    },
    /// A hit on something that won't give: a sparkle, a bounce.
    Sturdy {
        b: usize,
        at: Vec3,
    },
    /// The old works hit by both mechs together.
    Together {
        b: usize,
        at: Vec3,
    },
    CollapseStart {
        b: usize,
    },
    /// The top floor came down (it had `floor` floors below it); on the old
    /// works, part `floor` finished coming down (a silo stage slid home, a bay
    /// caved in; part 0 last: the silo sank away, the chimney landed).
    FloorFell {
        b: usize,
        floor: usize,
    },
    /// The rubble is cleared: one block cleared.
    Cleared {
        b: usize,
    },
    RiseStart {
        b: usize,
    },
    FloorRose {
        b: usize,
        floor: usize,
    },
    /// The new building is complete: one block rebuilt.
    Rebuilt {
        b: usize,
    },
    PropKnocked {
        p: usize,
        dir: f32,
    },
}

/// A tiny deterministic random source (the same city every round seed).
#[derive(Clone, Debug)]
pub struct Rand(u32);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453) | 1)
    }
    pub fn u(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.u()
    }
    pub fn pick(&mut self, n: usize) -> usize {
        ((self.u() * n as f32) as usize).min(n - 1)
    }
}

pub fn street(i: usize) -> f32 {
    -2.0 * PITCH + i as f32 * PITCH
}

pub fn block_centre(i: usize) -> f32 {
    street(i) + PITCH * 0.5
}

#[derive(Clone, Debug)]
pub struct City {
    pub buildings: Vec<Building>,
    pub props: Vec<Prop>,
    pub clock: f32,
    pub cleared: u32,
    pub rebuilt: u32,
    /// Pilots playing (the old works need everyone when there are two).
    pub pilots: usize,
    /// Where the mechs stand (x, z), set each frame: a new building waits
    /// to rise until its lot is clear.
    pub occupied: Vec<Vec2>,
    /// The set piece's last seconds: the old works give way at the next
    /// hit, so pilots who reached them always see them come down.
    pub give_way: bool,
    rand: Rand,
}

impl City {
    /// The district: the same layout every round (props and buildings are
    /// pre-built for it), its old and new buildings chosen by the seed.
    pub fn new(seed: u32, pilots: usize) -> City {
        let mut layout = Rand::new(7);
        let mut rand = Rand::new(seed);
        let mut buildings = Vec::new();
        for bx in 0..BLOCKS {
            for bz in 0..BLOCKS {
                let c = Vec2::new(block_centre(bx), block_centre(bz));
                // The two middle blocks on a diagonal hold the old works,
                // a mismatched pair: the round grain silo and the long
                // sawtooth mill (never a matched pair of blocks coming down
                // together: the 2026-11-28 look-alike review).
                if (bx, bz) == (1, 1) {
                    // (Its footprint takes in its footing and ladder, with a
                    // margin: a mech's arms never pass into it.)
                    buildings.push(Building::new(
                        c,
                        Vec2::splat(SILO_R + 1.0),
                        true,
                        Kind::OldWorks(Works::Silo),
                        SILO_STAGES,
                        0,
                    ));
                    continue;
                }
                if (bx, bz) == (2, 2) {
                    buildings.push(Building::new(
                        c,
                        HALL_HALF,
                        false,
                        Kind::OldWorks(Works::Mill),
                        HALL_BAYS + 1,
                        0,
                    ));
                    continue;
                }
                for (lx, lz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let half = Vec2::splat([7.0, 8.0, 9.0][layout.pick(3)]);
                    let pos = c + Vec2::new(lx, lz) * 11.5;
                    // About a quarter are already new (bright), the rest old.
                    let new = rand.u() < 0.22;
                    let floors = if new {
                        4 + rand.pick(4)
                    } else {
                        3 + rand.pick(4)
                    };
                    let kind = if new { Kind::New } else { Kind::Condemned };
                    buildings.push(Building::new(
                        pos,
                        half,
                        false,
                        kind,
                        floors,
                        rand.pick(4) as u8,
                    ));
                }
            }
        }
        City {
            buildings,
            props: Self::props(),
            clock: 0.0,
            cleared: 0,
            rebuilt: 0,
            pilots: pilots.max(1),
            occupied: Vec::new(),
            give_way: false,
            rand,
        }
    }

    /// The street props (the same every round): lamps and trees along the
    /// sidewalks, toy cars parked along the kerbs, a billboard per block.
    fn props() -> Vec<Prop> {
        let mut r = Rand::new(31);
        let mut props = Vec::new();
        let add = |kind: PropKind, pos: Vec2, yaw: f32, tint: u8, props: &mut Vec<Prop>| {
            props.push(Prop {
                kind,
                pos,
                yaw,
                knocked: None,
                tint,
            })
        };
        for bx in 0..BLOCKS {
            for bz in 0..BLOCKS {
                let c = Vec2::new(block_centre(bx), block_centre(bz));
                let e = BLOCK_HALF - 1.6;
                for (i, t) in [-0.75f32, 0.0, 0.75].into_iter().enumerate() {
                    for (dir, yaw) in [
                        (Vec2::new(t, -1.0), 0.0),
                        (Vec2::new(t, 1.0), std::f32::consts::PI),
                        (Vec2::new(-1.0, t), std::f32::consts::FRAC_PI_2),
                        (Vec2::new(1.0, t), -std::f32::consts::FRAC_PI_2),
                    ] {
                        let p = c + dir * e;
                        if i == 1 {
                            add(
                                PropKind::Tree,
                                p,
                                r.r(0.0, std::f32::consts::TAU),
                                r.pick(3) as u8,
                                &mut props,
                            );
                        } else {
                            add(PropKind::Lamp, p, yaw, 0, &mut props);
                        }
                    }
                }
                add(
                    PropKind::Billboard,
                    c + Vec2::new(-e + 2.0, -e + 2.0),
                    0.785,
                    r.pick(4) as u8,
                    &mut props,
                );
            }
        }
        // Cars along the kerbs of the streets (both ways), clear of the
        // crossings.
        for i in 0..=BLOCKS {
            for j in 0..BLOCKS {
                for _ in 0..2 {
                    let along = block_centre(j) + r.r(-14.0, 14.0);
                    let kerb = street(i) + if r.u() < 0.5 { -8.5 } else { 8.5 };
                    let tint = r.pick(5) as u8;
                    if r.u() < 0.5 {
                        add(PropKind::Car, Vec2::new(kerb, along), 0.0, tint, &mut props);
                    } else {
                        add(
                            PropKind::Car,
                            Vec2::new(along, kerb),
                            std::f32::consts::FRAC_PI_2,
                            tint,
                            &mut props,
                        );
                    }
                }
            }
        }
        props
    }

    pub fn left_to_clear(&self) -> usize {
        self.buildings
            .iter()
            .filter(|b| b.kind != Kind::New && b.stage == Stage::Standing)
            .count()
    }

    /// The old works (the mill and its silo) while they are old.
    pub fn old_works(&self) -> impl Iterator<Item = (usize, &Building)> {
        self.buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.old_works().is_some())
    }

    /// The nearest building (index) whose footprint is within `reach` of
    /// (x, z), standing.
    pub fn nearest(&self, p: Vec2, reach: f32) -> Option<usize> {
        self.buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.floors > 0 && matches!(b.stage, Stage::Standing | Stage::Rising { .. })
            })
            .map(|(i, b)| (i, b.distance(p)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// A hit on building `b` at `at` (world metres) with `strength` (a
    /// punch is 1), by `slot`. Damages the floor touched and a little the
    /// ones beside it.
    pub fn hit(&mut self, b: usize, at: Vec3, strength: f32, slot: usize, out: &mut Vec<Event>) {
        let clock = self.clock;
        let pilots = self.pilots;
        let give_way = self.give_way;
        let bl = &mut self.buildings[b];
        if bl.floors == 0 {
            return;
        }
        let floor = bl.part_at(at);
        if !bl.breakable() {
            out.push(Event::Sturdy { b, at });
            return;
        }
        let mut k = 1.0;
        if bl.old_works().is_some() {
            bl.last_hit[slot.min(1)] = clock;
            if pilots >= 2 {
                let other = bl.last_hit[1 - slot.min(1)];
                if clock - other <= TOGETHER_WINDOW {
                    out.push(Event::Together { b, at });
                } else {
                    k = OLD_WORKS_ALONE;
                }
            } else {
                k = OLD_WORKS_SOLO;
            }
        }
        let side = bl.side_of(Vec2::new(at.x, at.z));
        out.push(Event::Hit {
            b,
            floor,
            at,
            strength,
            slot,
        });
        let n = bl.floors;
        for (f, share) in [
            (floor as i32 - 1, 0.35),
            (floor as i32, 1.0),
            (floor as i32 + 1, 0.35),
        ] {
            if f < 0 || f as usize >= n {
                continue;
            }
            let f = f as usize;
            let before = bl.look(f);
            bl.hp[f] = (bl.hp[f] - strength * share * k).max(0.0);
            if share == 1.0 || bl.look(f) != before {
                bl.side[f] = side;
            }
            if bl.look(f) != before {
                out.push(Event::FloorLook { b, floor: f });
            }
        }
        if (0..n).any(|f| bl.hp[f] <= 0.0)
            || bl.lost() >= GIVE_OUT
            || (give_way && bl.old_works().is_some())
        {
            bl.stage = Stage::Collapsing { t: 0.0 };
            out.push(Event::CollapseStart { b });
        }
    }

    /// Something big walked into the city here: pushes it out of any
    /// building (returns the push), knocking the building lightly and the
    /// props it touches over.
    pub fn bump(
        &mut self,
        p: Vec2,
        radius: f32,
        moving: bool,
        slot: usize,
        out: &mut Vec<Event>,
    ) -> Vec2 {
        let mut push = Vec2::ZERO;
        let mut knocks = Vec::new();
        for (i, b) in self.buildings.iter_mut().enumerate() {
            if b.floors == 0 {
                continue;
            }
            let Some(away) = b.push_out(p, radius) else {
                continue;
            };
            push += away;
            if moving && b.bump_cool <= 0.0 {
                b.bump_cool = BUMP_COOLDOWN;
                knocks.push(i);
            }
        }
        for i in knocks {
            let b = &self.buildings[i];
            let toward = (b.pos - p).normalize_or_zero();
            let at = Vec3::new(
                p.x + toward.x * radius,
                FLOOR_H * 0.6,
                p.y + toward.y * radius,
            );
            self.hit(i, at, BUMP_DAMAGE, slot, out);
        }
        self.knock_props(p, radius, out);
        push
    }

    /// A foot coming down: props under it are knocked over or flattened.
    pub fn stomp(&mut self, foot: Vec2, radius: f32, out: &mut Vec<Event>) {
        self.knock_props(foot, radius, out);
    }

    /// A kick's foot landing at `at`: the nearest building within reach
    /// takes a hit on its ground floor (on the side the foot came from),
    /// and the props round the foot go over. Returns whether a building
    /// was hit.
    pub fn kick(
        &mut self,
        at: Vec2,
        radius: f32,
        strength: f32,
        slot: usize,
        out: &mut Vec<Event>,
    ) -> bool {
        let hit = self.nearest(at, radius).map(|b| {
            let edge = self.buildings[b].closest(at);
            self.hit(
                b,
                Vec3::new(edge.x, FLOOR_H * 0.5, edge.y),
                strength,
                slot,
                out,
            );
        });
        self.knock_props(at, radius, out);
        hit.is_some()
    }

    /// A ground slam: the lower floors of everything within `radius` take a
    /// hit (less further out), and every prop in it goes over.
    pub fn slam(&mut self, centre: Vec2, radius: f32, slot: usize, out: &mut Vec<Event>) {
        let near: Vec<(usize, f32)> = self
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.floors > 0)
            .map(|(i, b)| (i, b.distance(centre)))
            .filter(|&(_, d)| d < radius)
            .collect();
        for (i, d) in near {
            let edge = self.buildings[i].closest(centre);
            let strength = 1.4 * (1.0 - d / radius).max(0.25);
            self.hit(
                i,
                Vec3::new(edge.x, FLOOR_H * 0.5, edge.y),
                strength,
                slot,
                out,
            );
        }
        self.knock_props(centre, radius, out);
    }

    fn knock_props(&mut self, p: Vec2, radius: f32, out: &mut Vec<Event>) {
        for (i, pr) in self.props.iter_mut().enumerate() {
            if pr.knocked.is_some() {
                continue;
            }
            let d = pr.pos - p;
            if d.length() < radius + pr.reach() {
                let dir = d.x.atan2(d.y);
                pr.knocked = Some((dir, 0.0));
                out.push(Event::PropKnocked { p: i, dir });
            }
        }
    }

    /// Time passes: collapses fall, rubble clears, new buildings rise.
    pub fn step(&mut self, dt: f32, out: &mut Vec<Event>) {
        self.clock += dt;
        for p in &mut self.props {
            if let Some((d, t)) = p.knocked {
                p.knocked = Some((d, t + dt));
            }
        }
        for i in 0..self.buildings.len() {
            let b = &mut self.buildings[i];
            b.bump_cool = (b.bump_cool - dt).max(0.0);
            match b.stage {
                Stage::Standing => {}
                Stage::Collapsing { t } => {
                    let t = t + dt;
                    let step = b.collapse_step();
                    if t >= step {
                        b.floors -= 1;
                        out.push(Event::FloorFell {
                            b: i,
                            floor: b.floors,
                        });
                        if b.floors == 0 {
                            b.stage = Stage::Rubble { t: 0.0 };
                            if b.old_works().is_some() {
                                // The old works' lot takes a square new
                                // building (it waits for that lot to clear).
                                b.half = Vec2::splat(OLD_WORKS_LOT);
                                b.round = false;
                            }
                        } else {
                            // (The next part's beat starts afresh: the old
                            // works' last one is longer.)
                            b.stage = Stage::Collapsing {
                                t: if b.old_works().is_some() {
                                    0.0
                                } else {
                                    t - step
                                },
                            };
                        }
                    } else {
                        b.stage = Stage::Collapsing { t };
                    }
                }
                Stage::Rubble { t } => {
                    let t = t + dt;
                    let clear = self
                        .occupied
                        .iter()
                        .all(|&p| b.distance(p) > crate::mech::RADIUS + 1.0);
                    if t >= RUBBLE_SECS && clear {
                        self.cleared += 1;
                        out.push(Event::Cleared { b: i });
                        let b = &mut self.buildings[i];
                        // A new building in its place: bright, a little
                        // taller than the old one could be.
                        b.kind = Kind::New;
                        b.full = 4 + self.rand.pick(5);
                        b.palette = self.rand.pick(4) as u8;
                        b.max_hp = FLOOR_HP;
                        b.hp = [FLOOR_HP; MAX_FLOORS];
                        b.side = [0; MAX_FLOORS];
                        b.stage = Stage::Rising { t: 0.0 };
                        out.push(Event::RiseStart { b: i });
                    } else {
                        b.stage = Stage::Rubble {
                            t: t.min(RUBBLE_SECS),
                        };
                    }
                }
                Stage::Rising { t } => {
                    let t = t + dt;
                    if t >= RISE_STEP {
                        out.push(Event::FloorRose {
                            b: i,
                            floor: b.floors,
                        });
                        b.floors += 1;
                        if b.floors >= b.full {
                            b.stage = Stage::Standing;
                            self.rebuilt += 1;
                            out.push(Event::Rebuilt { b: i });
                        } else {
                            b.stage = Stage::Rising { t: t - RISE_STEP };
                        }
                    } else {
                        b.stage = Stage::Rising { t };
                    }
                }
            }
        }
    }

    /// The finale's grand makeover: every old building still standing comes
    /// down, and every lot in rubble clears at once, so new buildings rise.
    pub fn makeover(&mut self, out: &mut Vec<Event>) {
        for i in 0..self.buildings.len() {
            let b = &mut self.buildings[i];
            match b.stage {
                Stage::Standing if b.kind != Kind::New => {
                    b.stage = Stage::Collapsing { t: 0.0 };
                    out.push(Event::CollapseStart { b: i });
                }
                Stage::Rubble { .. } => b.stage = Stage::Rubble { t: RUBBLE_SECS },
                _ => {}
            }
        }
    }

    /// Keeps a point inside the district.
    pub fn clamp(p: Vec2) -> Vec2 {
        p.clamp(Vec2::splat(-BOUNDS), Vec2::splat(BOUNDS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_one(c: &City) -> usize {
        c.buildings
            .iter()
            .position(|b| b.kind == Kind::Condemned)
            .unwrap()
    }

    fn punch(c: &mut City, b: usize, y: f32, slot: usize) -> Vec<Event> {
        let p = c.buildings[b].pos;
        let half = c.buildings[b].half;
        let mut out = vec![];
        c.hit(b, Vec3::new(p.x, y, p.y + half.y), 1.0, slot, &mut out);
        out
    }

    fn works(c: &City, w: Works) -> usize {
        c.buildings
            .iter()
            .position(|b| b.kind == Kind::OldWorks(w))
            .unwrap()
    }

    fn fell(ev: &[Event]) -> Vec<usize> {
        ev.iter()
            .filter_map(|e| {
                if let Event::FloorFell { floor, .. } = e {
                    Some(*floor)
                } else {
                    None
                }
            })
            .collect()
    }

    fn run(c: &mut City, secs: f32) -> Vec<Event> {
        let mut out = vec![];
        for _ in 0..(secs * 30.0) as usize {
            c.step(1.0 / 30.0, &mut out);
        }
        out
    }

    #[test]
    fn the_district_has_old_new_and_the_old_works() {
        let c = City::new(1, 2);
        assert_eq!(c.buildings.len(), 14 * 4 + 2);
        assert_eq!(c.old_works().count(), 2);
        let old = c
            .buildings
            .iter()
            .filter(|b| b.kind == Kind::Condemned)
            .count();
        assert!(old > 30, "{old} old buildings: plenty to clear in a round");
        // Nothing overlaps the streets.
        for b in &c.buildings {
            for i in 0..=BLOCKS {
                assert!(
                    (b.pos.x - street(i)).abs()
                        >= b.half.x + (PITCH - 2.0 * BLOCK_HALF) * 0.5 - 0.01
                );
                assert!(
                    (b.pos.y - street(i)).abs()
                        >= b.half.y + (PITCH - 2.0 * BLOCK_HALF) * 0.5 - 0.01
                );
            }
        }
    }

    #[test]
    fn the_old_works_are_a_mismatched_pair() {
        // A round silo and a long low mill: never two matching blocks.
        let c = City::new(1, 2);
        let (h, l) = (
            &c.buildings[works(&c, Works::Silo)],
            &c.buildings[works(&c, Works::Mill)],
        );
        assert!(h.round && !l.round);
        assert!(l.half.x > 1.8 * l.half.y, "the mill is long: {:?}", l.half);
        assert!(
            h.height() > 1.8 * l.height(),
            "the silo stands taller than the mill"
        );
        assert_ne!(h.full, l.full);
        // The chimney stands inside the mill's footprint, and lands inside
        // it when it tips over (toward the mill's far end).
        assert!(CHIMNEY_H < 2.0 * HALL_HALF.x - CHIMNEY_INSET);
    }

    #[test]
    fn a_hit_on_the_hall_damages_the_bay_it_touched() {
        let mut c = City::new(1, 1);
        let b = works(&c, Works::Mill);
        let (p, half) = (c.buildings[b].pos, c.buildings[b].half);
        let bay = 2.0 * half.x / HALL_BAYS as f32;
        // The bay at the far (-x) end, from the front.
        let mut out = vec![];
        c.hit(
            b,
            Vec3::new(p.x - half.x + bay * 0.5, 9.0, p.y + half.y),
            1.0,
            0,
            &mut out,
        );
        assert!(
            out.iter()
                .any(|e| matches!(e, Event::Hit { floor, .. } if *floor == HALL_BAYS)),
            "{out:?}"
        );
        // High up beside the chimney: the chimney.
        let mut out = vec![];
        c.hit(
            b,
            Vec3::new(p.x + half.x - CHIMNEY_INSET, 14.0, p.y),
            1.0,
            0,
            &mut out,
        );
        assert!(
            out.iter().any(|e| matches!(e, Event::Hit { floor: 0, .. })),
            "{out:?}"
        );
        // Low at the chimney end: the first bay.
        assert_eq!(
            c.buildings[b].part_at(Vec3::new(p.x + half.x - 1.0, 2.0, p.y + half.y)),
            1
        );
    }

    #[test]
    fn the_hall_caves_in_bay_by_bay_and_its_chimney_tips_last() {
        let mut c = City::new(1, 1);
        let b = works(&c, Works::Mill);
        c.buildings[b].hp[3] = 0.1;
        let mut ev = vec![];
        c.hit(
            b,
            Vec3::new(
                c.buildings[b].pos.x,
                3.0,
                c.buildings[b].pos.y + HALL_HALF.y,
            ),
            1.0,
            0,
            &mut ev,
        );
        assert!(ev.iter().any(|e| matches!(e, Event::CollapseStart { .. })));
        let ev = run(&mut c, 8.0);
        assert_eq!(
            fell(&ev),
            (0..=HALL_BAYS).rev().collect::<Vec<_>>(),
            "far end first, along the mill, the chimney last"
        );
        // Each bay is its own beat, slower than a block's floor; the
        // chimney's tip-over slower still.
        let mut d = City::new(1, 1);
        let b2 = works(&d, Works::Mill);
        assert!(d.buildings[b2].collapse_step() > COLLAPSE_STEP);
        d.buildings[b2].floors = 1;
        assert!(d.buildings[b2].collapse_step() > 2.0 * COLLAPSE_STEP);
        assert!(
            ev.contains(&Event::Cleared { b }),
            "and then the lot is cleared"
        );
    }

    #[test]
    fn the_silo_sinks_stage_by_stage_from_the_top() {
        let mut c = City::new(1, 1);
        let b = works(&c, Works::Silo);
        for _ in 0..12 {
            punch(&mut c, b, 9.0, 0);
            if c.buildings[b].stage != Stage::Standing {
                break;
            }
        }
        assert!(matches!(c.buildings[b].stage, Stage::Collapsing { .. }));
        let ev = run(&mut c, 6.0);
        assert_eq!(fell(&ev), (0..SILO_STAGES).rev().collect::<Vec<_>>());
    }

    #[test]
    fn a_new_building_rises_on_each_old_works_lot() {
        let mut c = City::new(1, 1);
        for w in [Works::Silo, Works::Mill] {
            let b = works(&c, w);
            c.buildings[b].hp[1] = 0.1;
            punch(&mut c, b, 5.0, 0);
            if c.buildings[b].stage == Stage::Standing {
                let p = c.buildings[b].pos;
                let mut out = vec![];
                c.hit(
                    b,
                    Vec3::new(
                        p.x + c.buildings[b].half.x - 4.0,
                        4.0,
                        p.y + c.buildings[b].half.y,
                    ),
                    1.0,
                    0,
                    &mut out,
                );
            }
            assert!(
                matches!(c.buildings[b].stage, Stage::Collapsing { .. }),
                "{w:?}"
            );
        }
        let ev = run(&mut c, 14.0);
        for w in [Works::Silo, Works::Mill] {
            let b = c
                .buildings
                .iter()
                .position(|x| {
                    x.pos
                        == if w == Works::Silo {
                            Vec2::splat(block_centre(1))
                        } else {
                            Vec2::splat(block_centre(2))
                        }
                })
                .unwrap();
            assert!(ev.contains(&Event::Rebuilt { b }), "{w:?}");
            let bl = &c.buildings[b];
            assert_eq!(
                (bl.kind, bl.half, bl.round),
                (Kind::New, Vec2::splat(OLD_WORKS_LOT), false)
            );
        }
    }

    #[test]
    fn walking_into_the_round_silo_pushes_out_round_it() {
        let mut c = City::new(1, 1);
        let b = works(&c, Works::Silo);
        let (p, r) = (c.buildings[b].pos, c.buildings[b].half.x);
        // The footprint takes in the whole footing.
        assert!(r > SILO_R);
        // Diagonally at its edge: pushed straight out from the centre.
        let at = p + Vec2::new(1.0, 1.0).normalize() * (r + 2.0);
        let mut out = vec![];
        let push = c.bump(at, 4.0, false, 0, &mut out);
        assert!((push.length() - 2.0).abs() < 1e-3, "{push:?}");
        assert!((push.normalize() - Vec2::new(1.0, 1.0).normalize()).length() < 1e-3);
        assert!((c.buildings[b].distance(p + Vec2::new(r + 3.0, 0.0)) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn a_floor_cracks_then_holes_on_the_side_it_was_hit() {
        let mut c = City::new(1, 1);
        let b = old_one(&c);
        let ev = punch(&mut c, b, 1.0, 0);
        assert!(ev.iter().any(|e| matches!(e, Event::Hit { floor: 0, .. })));
        assert_eq!(c.buildings[b].look(0), Look::Cracked);
        assert_eq!(c.buildings[b].side[0], 0, "hit from +z");
        punch(&mut c, b, 1.0, 0);
        assert_eq!(c.buildings[b].look(0), Look::Holed);
        assert_eq!(
            c.buildings[b].look(2),
            Look::Intact,
            "two floors up is untouched"
        );
    }

    #[test]
    fn enough_damage_collapses_floor_by_floor_then_a_new_building_rises() {
        let mut c = City::new(1, 1);
        let b = old_one(&c);
        let floors = c.buildings[b].floors;
        let mut ev = vec![];
        for _ in 0..3 {
            ev.extend(punch(&mut c, b, 1.0, 0));
        }
        assert!(ev.iter().any(|e| matches!(e, Event::CollapseStart { .. })));
        let ev = run(&mut c, COLLAPSE_STEP * (floors as f32 + 0.5));
        let fell: Vec<usize> = ev
            .iter()
            .filter_map(|e| {
                if let Event::FloorFell { floor, .. } = e {
                    Some(*floor)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            fell,
            (0..floors).rev().collect::<Vec<_>>(),
            "from the top down"
        );
        let ev = run(&mut c, RUBBLE_SECS + 0.1);
        assert!(ev.contains(&Event::Cleared { b }) && ev.contains(&Event::RiseStart { b }));
        assert_eq!(c.cleared, 1);
        let full = c.buildings[b].full;
        let ev = run(&mut c, RISE_STEP * (full as f32 + 0.5));
        assert!(ev.contains(&Event::Rebuilt { b }));
        assert_eq!(
            (c.rebuilt, c.buildings[b].floors, c.buildings[b].kind),
            (1, full, Kind::New)
        );
    }

    #[test]
    fn new_buildings_are_sturdy() {
        let mut c = City::new(1, 1);
        let b = c
            .buildings
            .iter()
            .position(|b| b.kind == Kind::New)
            .unwrap();
        for _ in 0..10 {
            let ev = punch(&mut c, b, 5.0, 0);
            assert!(matches!(ev[..], [Event::Sturdy { .. }]));
        }
        assert!(!c.buildings[b].damaged());
    }

    #[test]
    fn with_two_pilots_the_old_works_need_both() {
        for w in [Works::Silo, Works::Mill] {
            let mut c = City::new(1, 2);
            let t = works(&c, w);
            // Red alone, punching again and again: it holds (a lone hit
            // counts a fifth).
            for _ in 0..9 {
                punch(&mut c, t, 9.0, 0);
                run(&mut c, 2.5);
            }
            assert_eq!(
                c.buildings[t].stage,
                Stage::Standing,
                "one mech alone can't bring the {w:?} down"
            );
            // Together: Red and Blue within the window.
            let mut together = false;
            for _ in 0..6 {
                together |= punch(&mut c, t, 9.0, 0)
                    .iter()
                    .any(|e| matches!(e, Event::Together { .. }));
                together |= punch(&mut c, t, 9.0, 1)
                    .iter()
                    .any(|e| matches!(e, Event::Together { .. }));
                run(&mut c, 0.5);
            }
            assert!(together);
            assert!(
                matches!(
                    c.buildings[t].stage,
                    Stage::Collapsing { .. } | Stage::Rubble { .. }
                ),
                "{w:?}"
            );
        }
    }

    #[test]
    fn in_the_last_seconds_the_old_works_give_way_at_the_next_hit() {
        for w in [Works::Silo, Works::Mill] {
            let mut c = City::new(1, 2);
            let t = works(&c, w);
            punch(&mut c, t, 9.0, 0);
            assert_eq!(c.buildings[t].stage, Stage::Standing);
            c.give_way = true;
            punch(&mut c, t, 9.0, 0);
            assert!(
                matches!(c.buildings[t].stage, Stage::Collapsing { .. }),
                "{w:?}"
            );
            // (Ordinary blocks keep their own strength.)
            let b = old_one(&c);
            punch(&mut c, b, 1.0, 0);
            assert_eq!(c.buildings[b].stage, Stage::Standing);
        }
    }

    #[test]
    fn a_solo_pilot_can_bring_the_old_works_down() {
        for w in [Works::Silo, Works::Mill] {
            let mut c = City::new(1, 1);
            let t = works(&c, w);
            let mut n = 0;
            while c.buildings[t].stage == Stage::Standing && n < 30 {
                punch(&mut c, t, 9.0, 0);
                n += 1;
            }
            assert!(n < 30, "the solo {w:?} takes {n} punches");
            // (An ordinary block takes three.)
            assert!(n > 3, "but more than an ordinary block: {n}");
        }
    }

    #[test]
    fn walking_into_a_building_pushes_out_and_knocks_it_lightly() {
        let mut c = City::new(1, 1);
        let b = old_one(&c);
        let (p, half) = (c.buildings[b].pos, c.buildings[b].half);
        let mut out = vec![];
        let push = c.bump(p + Vec2::new(0.0, half.y + 2.0), 4.0, true, 0, &mut out);
        assert!(push.y > 1.9 && push.x.abs() < 1e-3, "{push:?}");
        assert!(out.iter().any(|e| matches!(e, Event::Hit { .. })));
        // Leaning on it doesn't keep hitting every frame.
        let mut out = vec![];
        c.bump(p + Vec2::new(0.0, half.y + 2.0), 4.0, true, 0, &mut out);
        assert!(!out.iter().any(|e| matches!(e, Event::Hit { .. })));
    }

    #[test]
    fn props_go_over_once() {
        let mut c = City::new(1, 1);
        let p = c.props[0].pos;
        let mut out = vec![];
        c.stomp(p, 2.0, &mut out);
        assert_eq!(
            out.iter()
                .filter(|e| matches!(e, Event::PropKnocked { p: 0, .. }))
                .count(),
            1
        );
        let mut out = vec![];
        c.stomp(p, 2.0, &mut out);
        assert!(
            !out.iter()
                .any(|e| matches!(e, Event::PropKnocked { p: 0, .. }))
        );
    }

    #[test]
    fn a_slam_shakes_everything_near_and_nothing_far() {
        let mut c = City::new(1, 1);
        let b = old_one(&c);
        let centre = c.buildings[b].pos + Vec2::new(0.0, c.buildings[b].half.y + 6.0);
        let mut out = vec![];
        c.slam(centre, 20.0, 0, &mut out);
        assert!(
            out.iter()
                .any(|e| matches!(e, Event::Hit { b: x, .. } if *x == b))
        );
        for e in &out {
            if let Event::Hit { b, .. } = e {
                assert!(c.buildings[*b].distance(centre) < 20.0);
            }
        }
    }

    #[test]
    fn a_new_building_waits_for_its_lot_to_be_clear() {
        let mut c = City::new(1, 1);
        let b = old_one(&c);
        for _ in 0..3 {
            punch(&mut c, b, 1.0, 0);
        }
        // A mech walks onto the rubble and stands there.
        c.occupied = vec![c.buildings[b].pos];
        let ev = run(&mut c, 8.0);
        assert!(
            !ev.contains(&Event::RiseStart { b }),
            "never rises round a mech"
        );
        c.occupied.clear();
        let ev = run(&mut c, 0.2);
        assert!(ev.contains(&Event::RiseStart { b }));
    }

    #[test]
    fn the_makeover_turns_every_old_block_new() {
        let mut c = City::new(1, 2);
        let mut out = vec![];
        c.makeover(&mut out);
        run(&mut c, 12.0);
        assert!(
            c.buildings
                .iter()
                .all(|b| b.kind == Kind::New && b.stage == Stage::Standing)
        );
        assert_eq!(c.left_to_clear(), 0);
    }
}
