//! How a zombie moves: its pose each frame, from what it is doing (the
//! rules' state), as transforms for its parts (art.rs: the body with the
//! head, two upper arms, two forearms with their hands, two legs, the
//! hat, the band leader's tuba).
//!
//! Comic slow motion: a sleepy zombie slumps, its head droops to one side,
//! its arms dangle and swing as it shuffles. Asking, it holds out what it
//! wants: a hand raised at shoulder height with the elbow bent (a high
//! five), both hands up in front, a hand low out to the side palm up, arms
//! open wide for a hug, a silly dance, a conga. Woken, it straightens up,
//! its hat pops up off its head and lands perky, and it celebrates.
//!
//! No pose is ever salute-like: no straight arm raised up (tested). Arms
//! that go up are bent at the elbow, or both go up together.

use dadtainment_sdk::Vec2;
use dadtainment_sdk::scene3d::{Mat3, Quat, Tf3, Vec3};

use crate::art::{
    FOREARM, HEAD, HIP_HEIGHT, HIP_JOINT, NECK, SHOULDER, UPPER_ARM, hat_on, head_tilt,
};
use crate::creature::Creature;
use crate::gesture::{Move, Side};
use crate::party::{FREEZE_CUE, Glyph, State, Want, Zombie};

/// A zombie's parts this frame.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// In the world: where it stands, facing, its size.
    pub root: Tf3,
    /// From the root: the body (hips up), slumped or upright, swaying.
    pub body: Tf3,
    /// From the body: each upper arm at its shoulder (0: its -X side).
    pub upper: [Tf3; 2],
    /// From its upper arm: each forearm at the elbow.
    pub fore: [Tf3; 2],
    /// From the root: each leg at its hip.
    pub legs: [Tf3; 2],
    /// From the body: the hat on the head.
    pub hat: Tf3,
    /// The awake face (and perky hat) instead of the sleepy one.
    pub awake: bool,
}

/// An arm's pose: the upper arm's and the forearm's directions, and which
/// way the palm faces (all in the body's frame: +Z forward, +X to its -X
/// side's opposite... i.e. the body's own axes).
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub upper: Vec3,
    pub fore: Vec3,
    pub palm: Vec3,
}

impl Arm {
    /// For the arm on side `s` (-1: the body's -X side), written as if on
    /// the +X side (x is outward).
    fn side(s: f32, upper: Vec3, fore: Vec3, palm: Vec3) -> Arm {
        let m = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        Arm {
            upper: m(upper).normalize(),
            fore: m(fore).normalize(),
            palm: m(palm).normalize_or(Vec3::Z),
        }
    }

    /// Hanging, a little forward, the elbow soft, swinging by `swing`.
    fn hang(s: f32, swing: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.14, -1.0, 0.05 + swing),
            Vec3::new(0.06, -1.0, 0.28 + swing * 1.4),
            Vec3::new(-1.0, 0.0, 0.3),
        )
    }

    /// A high five: the hand up at shoulder height, out a little, the
    /// elbow bent, the palm to the front.
    fn high(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.85, -0.32, 0.42),
            Vec3::new(0.18, 1.0, 0.18),
            Vec3::Z,
        )
    }

    /// Both hands up in front (a double high five): elbows bent.
    fn front(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.42, -0.5, 0.75),
            Vec3::new(0.1, 1.0, 0.28),
            Vec3::Z,
        )
    }

    /// A low five: the hand out low to the side, palm up.
    fn low(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.5, -0.85, 0.32),
            Vec3::new(0.62, -0.22, 0.75),
            Vec3::Y,
        )
    }

    /// Arms open wide for a hug (`close` 0..1 wraps them round).
    fn hug(s: f32, close: f32) -> Arm {
        let upper = Vec3::new(0.95, 0.02, 0.25).lerp(Vec3::new(0.42, -0.25, 0.9), close);
        let fore = Vec3::new(0.6, 0.12, 0.8).lerp(Vec3::new(-0.85, -0.05, 0.5), close);
        Arm::side(s, upper, fore, Vec3::new(-1.0, 0.0, 0.3))
    }

    /// Both arms up and out, elbows bent (a cheer), bouncing by `b`.
    fn cheer(s: f32, b: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.8, 0.35 + 0.2 * b, 0.15),
            Vec3::new(-0.12, 1.0, 0.1),
            Vec3::Z,
        )
    }

    /// The forearms up in front of the chest, wiggling in turn.
    fn wiggle(s: f32, w: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.38, -0.8, 0.5),
            Vec3::new(0.15 + 0.2 * w, 0.55 + 0.55 * w, 0.85),
            Vec3::new(-0.6, 0.0, 0.8),
        )
    }

    /// Chicken wings: hands tucked by the chest, elbows flapping (`f`
    /// -1..1).
    fn chicken(s: f32, f: f32) -> Arm {
        let up = 0.5 + 0.5 * f;
        Arm::side(
            s,
            Vec3::new(0.55 + 0.4 * up, -0.85 + 0.75 * up, -0.08),
            Vec3::new(-0.85, 0.35, 0.4),
            Vec3::new(0.0, 0.0, 1.0),
        )
    }

    /// Jiving: forearms forward, swinging (`w` -1..1).
    fn jive(s: f32, w: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.3, -0.92, 0.15 + 0.2 * w),
            Vec3::new(0.25, 0.15, 1.0),
            Vec3::new(-1.0, 0.0, 0.0),
        )
    }

    /// A conga: hands forward on the shoulders of the one in front, the
    /// elbows bent and low.
    fn conga(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.22, -0.35, 1.0),
            Vec3::new(-0.18, -0.4, 0.9),
            Vec3::new(0.0, -1.0, 0.0),
        )
    }

    /// Hands on the hips, elbows out.
    fn hips(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.75, -0.65, -0.05),
            Vec3::new(-0.55, -0.65, 0.35),
            Vec3::new(-1.0, 0.0, 0.0),
        )
    }

    /// Clapping in front of the chest (`c` 0 apart .. 1 together).
    fn clap(s: f32, c: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.3, -0.7, 0.65),
            Vec3::new(0.35 - 0.75 * c, 0.15, 0.9),
            Vec3::new(-1.0, 0.0, 0.2),
        )
    }

    /// Holding the tuba in front.
    fn tuba(s: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.38, -0.85, 0.42),
            Vec3::new(-0.6, 0.15, 0.8),
            Vec3::new(-1.0, 0.0, 0.0),
        )
    }

    /// A wave goodbye: the hand up at the side, the elbow bent, waving.
    fn wave(s: f32, w: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.9, -0.2, 0.25),
            Vec3::new(0.15 + 0.4 * w, 1.0, 0.15),
            Vec3::Z,
        )
    }

    /// Mirroring a player's hand: `w` the player's wrist from its
    /// shoulder (torso lengths, x out, y up), reached for with the elbow
    /// always well bent (never a straight arm raised), and a little in
    /// front of the body.
    fn mirror(s: f32, w: Vec2) -> Arm {
        let reach = Vec2::new(w.x.clamp(-0.4, 1.3), w.y.clamp(-1.2, 1.1)) * 0.36;
        let len = reach.length();
        let fwd = 0.16 + 0.14 * (1.0 - (len / 0.42).min(1.0));
        let mut h = Vec3::new(reach.x, reach.y, fwd);
        // At most 0.44 m from the shoulder (bones 0.27 + 0.295): the elbow
        // bends at least 60 degrees; at least 0.16 m (not into the chest).
        let d = h.length().clamp(0.16, 0.44);
        h = h.normalize() * d;
        let (a, b) = (UPPER_ARM, FOREARM + 0.045);
        let cos_a = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
        let dir = h / d;
        // The elbow out and down, a little back.
        let pole = Vec3::new(0.7, -0.7, -0.15);
        let perp = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
        let elbow = (dir * cos_a + perp * (1.0 - cos_a * cos_a).sqrt()) * a;
        Arm::side(s, elbow, h - elbow, Vec3::Z)
    }

    /// The leaders' instruments (art.rs): the violin under the chin on
    /// the left, the bow in the right hand.
    fn violin(s: f32) -> Arm {
        if s > 0.0 {
            Arm::side(
                s,
                Vec3::new(0.45, -0.55, 0.7),
                Vec3::new(-0.55, 0.5, 0.65),
                Vec3::new(-1.0, 0.0, 0.0),
            )
        } else {
            Arm::side(
                s,
                Vec3::new(0.35, -0.75, 0.55),
                Vec3::new(-0.85, 0.2, 0.5),
                Vec3::new(0.0, -1.0, 0.0),
            )
        }
    }

    /// Plucking the harp's strings, the hands either side of them.
    fn harp(s: f32, w: f32) -> Arm {
        Arm::side(
            s,
            Vec3::new(0.3, -0.85, 0.45),
            Vec3::new(-0.35 + 0.08 * w, 0.35, 0.85),
            Vec3::new(-1.0, 0.0, 0.0),
        )
    }
}

/// The rotation turning a part that hangs along -Y to point along `dir`,
/// its +Z (the palm's side) towards `face` as near as it can.
pub fn bone(dir: Vec3, face: Vec3) -> Quat {
    let y = -dir.normalize();
    let mut z = face - y * face.dot(y);
    if z.length_squared() < 1e-4 {
        z = Vec3::Z - y * y.z;
        if z.length_squared() < 1e-4 {
            z = Vec3::X - y * y.x;
        }
    }
    let z = z.normalize();
    let x = y.cross(z);
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

fn hash(k: u32) -> f32 {
    let mut x = k.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A zombie's size (a little variety; the band leader is the biggest).
pub fn size(z: &Zombie) -> f32 {
    if z.big {
        crate::wake::BIG_SIZE
    } else if z.leader {
        1.2
    } else {
        1.04 + 0.14 * hash(z.look)
    }
}

/// How far a look hunches forward (rad), by how sleepy it is: the party
/// zombie only slumps; the shambler and the townsfolk stoop; the
/// frightful one hunches most.
pub fn hunch(zlook: u32, sleepy: f32) -> f32 {
    match zlook {
        0 => 0.0,
        1 | 4 => 0.06 + 0.16 * sleepy,
        // The skeletons stand tall and elegant; the ghosts float; the
        // mummies and the monsters stoop a little.
        5 | 6 => 0.01 + 0.04 * sleepy,
        7 | 8 => 0.04 + 0.1 * sleepy,
        2 => 0.05 + 0.12 * sleepy,
        _ => 0.08 + 0.2 * sleepy,
    }
}

/// The arms for what it wants (asking, or just answered).
fn asking_arms(want: Want, ph: f32, t: f32) -> [Arm; 2] {
    match want {
        Want::High(side) => {
            // The side as the players see it: the zombie faces them, so
            // the screen's right is its +X.
            let s = side.sign();
            let other = Arm::hang(-s, 0.04 * (ph * 0.7).sin());
            if s < 0.0 {
                [Arm::high(-1.0), other]
            } else {
                [other, Arm::high(1.0)]
            }
        }
        Want::Low(side) => {
            let s = side.sign();
            let other = Arm::hang(-s, 0.04 * (ph * 0.7).sin());
            if s < 0.0 {
                [Arm::low(-1.0), other]
            } else {
                [other, Arm::low(1.0)]
            }
        }
        Want::Double | Want::Together => [Arm::front(-1.0), Arm::front(1.0)],
        Want::Hug => {
            // Opening wider now and then, inviting.
            let k = 0.1 + 0.1 * (t * 2.0).sin();
            [Arm::hug(-1.0, k), Arm::hug(1.0, k)]
        }
        Want::Dance(m) => dance_arms(m, ph),
        Want::Conga(_) => [Arm::conga(-1.0), Arm::conga(1.0)],
        // Stomping: hands on the hips (a folklórico dancer's), the legs
        // stamp (the pose's legs).
        Want::Stomp => [Arm::hips(-1.0), Arm::hips(1.0)],
        // Clapping in front, to show how.
        Want::Clap => {
            let c = (ph * 1.6).sin().abs();
            [Arm::clap(-1.0, c), Arm::clap(1.0, c)]
        }
        // Freeze: dancing while the music plays, then a statue, arms out
        // a little, perfectly still.
        Want::Freeze if t < FREEZE_CUE => dance_arms(Move::Hips, ph),
        Want::Freeze => [Arm::hug(-1.0, 0.35), Arm::hug(1.0, 0.35)],
        // Twisting: arms crossed over the chest, the body turning.
        Want::Twist => [Arm::hug(-1.0, 0.95), Arm::hug(1.0, 0.95)],
        // Pull: both hands held out in front, holding a loose bandage.
        Want::Pull => [Arm::front(-1.0), Arm::front(1.0)],
        // The wall's poses in turn: showing the one to strike now.
        Want::Wide => [Arm::hug(-1.0, 0.0), Arm::hug(1.0, 0.0)],
        // Catch: both hands up in front, pointing at its flying hat.
        Want::Catch => [Arm::front(-1.0), Arm::front(1.0)],
    }
}

/// The band leader playing (each creature's instrument, art.rs).
fn leader_arms(c: Creature, time: f32) -> [Arm; 2] {
    match c {
        Creature::Ghosts => [Arm::violin(-1.0), Arm::violin(1.0)],
        Creature::Mummies => {
            let w = (time * 6.0).sin();
            [Arm::harp(-1.0, w), Arm::harp(1.0, -w)]
        }
        _ => [Arm::tuba(-1.0), Arm::tuba(1.0)],
    }
}

fn dance_arms(m: Move, ph: f32) -> [Arm; 2] {
    let w = (ph * 2.0).sin();
    match m {
        Move::Wiggle => [Arm::wiggle(-1.0, w), Arm::wiggle(1.0, -w)],
        Move::Chicken => [Arm::chicken(-1.0, w), Arm::chicken(1.0, w)],
        Move::Hips => [Arm::jive(-1.0, w), Arm::jive(1.0, -w)],
    }
}

/// The body's sway for a dance: (hips to the side m, roll, bounce m).
fn dance_body(m: Move, ph: f32) -> (f32, f32, f32) {
    match m {
        Move::Hips => (
            0.07 * ph.sin(),
            -0.1 * ph.sin(),
            0.015 * (ph * 2.0).sin().abs(),
        ),
        Move::Wiggle => (
            0.02 * ph.sin(),
            0.05 * ph.sin(),
            0.03 * (ph * 2.0).sin().abs(),
        ),
        Move::Chicken => (0.0, 0.04 * (ph * 2.0).sin(), 0.04 * (ph * 2.0).sin().abs()),
    }
}

/// The pose of zombie `z` at `time` (s); `joy` 0..1 lifts the cheering
/// (a firework just burst). (The creature now, nobody to mirror.)
#[cfg(test)]
pub fn pose(z: &Zombie, time: f32, joy: f32) -> Pose {
    pose_in(z, time, joy, Creature::now(), None)
}

/// The pose for creature `c`'s figures; `crew`: the wrists of the player
/// it mirrors (a dancer in the zombies' crew, the ghost mirror), if that
/// player is moving their arms.
pub fn pose_in(z: &Zombie, time: f32, joy: f32, c: Creature, crew: Option<[Vec2; 2]>) -> Pose {
    let seed = hash(z.look.wrapping_add(17)) * 40.0;
    let ph = time * 3.4 + seed;
    let awake = z.wake > 0.5;
    let sleepy = 1.0 - z.wake;
    let walking = z.walking;
    // The shuffle (slow and comic) or a dance's step.
    let step = if walking {
        (time * if awake { 7.0 } else { 4.2 } + seed).sin()
    } else {
        0.0
    };
    let mut arms = [Arm::hang(-1.0, 0.05 * step), Arm::hang(1.0, -0.05 * step)];
    let mut sway = 0.0;
    let mut roll = 0.05 * sleepy * (time * 0.9 + seed).sin() + 0.06 * step * sleepy;
    let mut bounce = if walking { 0.02 * step.abs() } else { 0.0 };
    let mut slump = 0.14 * sleepy;
    let mut legs = [0.32 * step, -0.32 * step];
    let mut turn = 0.0;
    let mut lift = Vec3::ZERO;
    match z.state {
        State::Asking => {
            if let Some(w) = z.want {
                arms = asking_arms(w, ph, z.t);
                if w == Want::Wide {
                    // Showing the glyph to strike now.
                    if Glyph::at(z.meter).1 == Glyph::Front {
                        arms = [Arm::front(-1.0), Arm::front(1.0)];
                    }
                }
                if let (Want::Dance(_), Creature::Ghosts, Some(m)) = (w, c, crew) {
                    // The ghost mirror: it copies its player's arms.
                    arms = [Arm::mirror(-1.0, m[0]), Arm::mirror(1.0, m[1])];
                }
                if w == Want::Freeze && z.t < FREEZE_CUE {
                    let (s, r, b) = dance_body(Move::Hips, ph);
                    sway = s;
                    roll += r;
                    bounce += b;
                }
                if let Want::Dance(m) = w {
                    let (s, r, b) = dance_body(m, ph);
                    sway = s;
                    roll += r;
                    bounce += b;
                } else if w == Want::Stomp {
                    // Stamping: left, right, in turn.
                    let k = (z.t * 3.0).sin();
                    legs = [0.35 * k.max(0.0), 0.35 * (-k).max(0.0)];
                    bounce += 0.03 * k.abs();
                } else if w == Want::Twist {
                    turn = 0.5 * (z.t * 2.2).sin();
                } else if let Want::Conga(_) = w {
                    // Kicking in place: one, two, three, kick!
                    let beat = (z.t * 2.6).rem_euclid(4.0);
                    let kick = if beat > 3.0 {
                        (beat - 3.0) * std::f32::consts::PI
                    } else {
                        0.0
                    };
                    legs = [0.0, -0.6 * kick.sin()];
                    sway = 0.05 * (z.t * 2.6 * 1.57).sin();
                }
                // Eager: a little bob.
                bounce += 0.012 * (ph * 1.5).sin().abs();
            }
        }
        State::Woken => {
            // A jump for joy, then cheering arms (or a hug wrapping round).
            let k = z.t;
            bounce = 0.12 * (k * 7.0).sin().max(0.0) * (1.0 - k / 1.3).max(0.0);
            arms = [
                Arm::cheer(-1.0, (k * 7.0).sin()),
                Arm::cheer(1.0, (k * 7.0).sin()),
            ];
            slump = 0.0;
        }
        // The fiesta's musicians play what they woke with (wake.rs).
        State::Dancing | State::Cheering
            if awake
                && !z.leader
                && c == Creature::Skeletons
                && crate::wake::instrument(z).is_some()
                && !(z.state == State::Cheering && joy > 0.05) =>
        {
            let violin = crate::wake::instrument(z).is_some_and(|(k, _)| k == 1);
            arms = if violin {
                [Arm::violin(-1.0), Arm::violin(1.0)]
            } else {
                [Arm::tuba(-1.0), Arm::tuba(1.0)]
            };
            roll = 0.05 * (time * 2.4 + seed).sin();
            bounce += 0.02 * (time * 4.8 + seed).sin().abs();
            slump = 0.0;
        }
        State::Dancing | State::Cheering if !z.leader || !awake => {
            if z.state == State::Cheering && joy > 0.05 {
                arms = [Arm::cheer(-1.0, joy), Arm::cheer(1.0, joy)];
                bounce = 0.1 * joy * (ph * 2.0).sin().abs();
            } else if let (false, Some(m)) = (walking, crew) {
                // The dance crew copies its player's arms, bouncing.
                arms = [Arm::mirror(-1.0, m[0]), Arm::mirror(1.0, m[1])];
                bounce += 0.025 * (time * 6.0).sin().abs();
                legs = [0.08 * (time * 6.0).sin(), -0.08 * (time * 6.0).sin()];
            } else if !walking {
                arms = dance_arms(z.dance, ph);
                let (s, r, b) = dance_body(z.dance, ph);
                sway = s;
                roll += r;
                bounce += b;
                legs = [0.12 * (ph * 2.0).sin(), -0.12 * (ph * 2.0).sin()];
            } else if c == Creature::Skeletons {
                // The procession: a candle held up in front, in the right
                // hand (the elbow bent, below the shoulder).
                arms[0] = Arm::side(
                    -1.0,
                    Vec3::new(0.3, -0.8, 0.5),
                    Vec3::new(-0.2, 0.55, 0.8),
                    Vec3::new(1.0, 0.0, 0.0),
                );
            }
            slump = 0.0;
        }
        State::Dancing | State::Cheering => {
            // The band leader plays his instrument, swaying to the beat.
            arms = leader_arms(c, time);
            roll = 0.06 * (time * 2.4).sin();
            bounce = 0.02 * (time * 4.8).sin().abs();
            slump = 0.0;
            turn = 0.15 * (time * 1.2).sin();
        }
        State::Conga => {
            arms = [Arm::conga(-1.0), Arm::conga(1.0)];
            let beat = (time * 2.6 + z.conga as f32 * 0.4).rem_euclid(4.0);
            let kick = if beat > 3.0 {
                ((beat - 3.0) * std::f32::consts::PI).sin()
            } else {
                0.0
            };
            legs = [0.25 * step, -0.25 * step - 0.7 * kick];
            sway = 0.05 * (time * 4.1).sin();
            slump = 0.0;
        }
        State::Wandering => {
            // A happy wave back over the shoulder, then off it goes.
            if z.t < 2.2 {
                arms[1] = Arm::wave(1.0, (time * 8.0).sin());
            }
        }
        State::Sleeping | State::Waiting | State::Coming | State::Free => {}
    }
    // The ghosts hiding behind a topiary peek out now and then (and come
    // out as their player turns to them).
    let hiding = c == Creature::Ghosts
        && !z.awake
        && (matches!(z.want, Some(Want::Conga(_))) && z.state == State::Asking
            || z.conga > 0 && z.state == State::Waiting);
    if hiding {
        let side = if z.pos.x >= z.face.x { 1.0 } else { -1.0 };
        let k = (time * 0.42 + seed * 0.37 + z.conga as f32 * 0.31).fract();
        let peek = (smooth(0.0, 0.12, k) * (1.0 - smooth(0.42, 0.55, k))).max(z.meter);
        lift = Vec3::X * (-side * 0.8 * peek) + Vec3::Y * (0.08 * peek);
        roll += side * 0.22 * peek;
        arms = [Arm::hang(-1.0, 0.0), Arm::hang(1.0, 0.0)];
        // A little wave as it peeks.
        let i = if side > 0.0 { 0 } else { 1 };
        if peek > 0.6 {
            arms[i] = Arm::wave(if i == 0 { -1.0 } else { 1.0 }, (time * 7.0).sin());
        }
    }
    // A slap: the hands pushed back a moment.
    if z.slapped < 0.35 {
        let k = 1.0 - z.slapped / 0.35;
        for a in &mut arms {
            *a = Arm {
                upper: (a.upper - Vec3::Z * 0.25 * k).normalize(),
                ..*a
            };
        }
        bounce += 0.04 * k;
    }
    // The other looks hunch over (most asleep, a little still awake).
    slump += hunch(crate::art::zlook(), sleepy);
    // The fiesta's sleepers doze sitting on the ground (wake.rs): the hips
    // down, the legs out in front, leaning forward over them; one in a
    // lantern's light stirs (a slow stretch and sway).
    let mut sit_drop = 0.0;
    if z.sit > 0.001 {
        let k = z.sit;
        sit_drop = (HIP_HEIGHT - 0.13) * k;
        legs = [
            legs[0] * (1.0 - k) + 1.45 * k,
            legs[1] * (1.0 - k) + 1.38 * k,
        ];
        slump += 0.18 * k;
        if z.lit_by.is_some() {
            roll += 0.08 * (time * 2.1 + seed).sin() * k;
            slump -= 0.2 * k * (0.5 + 0.5 * (time * 1.3 + seed).sin());
        }
        // The hands rest on the knees (once down).
        if k > 0.5 {
            arms = [
                Arm::side(
                    -1.0,
                    Vec3::new(0.05, -0.75, 0.6),
                    Vec3::new(0.0, -0.3, 1.0),
                    Vec3::new(0.0, -1.0, 0.0),
                ),
                Arm::side(
                    1.0,
                    Vec3::new(0.05, -0.75, 0.6),
                    Vec3::new(0.0, -0.3, 1.0),
                    Vec3::new(0.0, -1.0, 0.0),
                ),
            ];
        }
    }
    // The wake: from slumped to upright over the wake's warming.
    let scale = size(z);
    let root = Tf3 {
        pos: z.pos + lift,
        rot: Quat::from_rotation_y(z.yaw + turn),
        scale: Vec3::splat(scale),
    };
    let body = Tf3 {
        pos: Vec3::new(sway, HIP_HEIGHT + bounce - sit_drop, 0.0),
        rot: Quat::from_rotation_z(roll) * Quat::from_rotation_x(slump),
        scale: Vec3::ONE,
    };
    let upper: [Tf3; 2] = std::array::from_fn(|i| {
        let s = if i == 0 { -1.0 } else { 1.0 };
        Tf3 {
            pos: Vec3::new(SHOULDER.x * s, SHOULDER.y, SHOULDER.z),
            rot: bone(arms[i].upper, arms[i].palm),
            scale: Vec3::ONE,
        }
    });
    let fore: [Tf3; 2] = std::array::from_fn(|i| {
        let world = bone(arms[i].fore, arms[i].palm);
        Tf3 {
            pos: Vec3::new(0.0, -UPPER_ARM, 0.0),
            rot: upper[i].rot.inverse() * world,
            scale: Vec3::ONE,
        }
    });
    let legs: [Tf3; 2] = std::array::from_fn(|i| {
        let s = if i == 0 { -1.0 } else { 1.0 };
        Tf3 {
            pos: Vec3::new(
                HIP_JOINT.x * s + sway,
                HIP_HEIGHT + bounce * 0.5 - sit_drop,
                0.0,
            ),
            rot: Quat::from_rotation_x(-legs[i]),
            scale: Vec3::ONE,
        }
    });
    // The hat: on the head (tilted with it); at the wake it pops up,
    // spins and lands back on, perky.
    let tilt = head_tilt(awake);
    let mut hat_pos = NECK + tilt * (HEAD + hat_on() - NECK);
    let mut hat_rot = tilt * Quat::from_rotation_z(if awake { -0.12 } else { 0.0 });
    if z.awake && z.state == State::Woken && z.t < 0.8 {
        let k = z.t / 0.8;
        hat_pos += Vec3::Y * (0.5 * 4.0 * k * (1.0 - k));
        hat_rot = Quat::from_rotation_y(k * std::f32::consts::TAU) * hat_rot;
    }
    Pose {
        root,
        body,
        upper,
        fore,
        legs,
        hat: Tf3 {
            pos: hat_pos,
            rot: hat_rot,
            scale: Vec3::ONE,
        },
        awake,
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where its hand is, in the world (for the slap's burst and the guide):
/// the arm on the screen side `side` (the zombie facing the players).
pub fn hand_world(p: &Pose, side: Side) -> Vec3 {
    let i = side.index();
    let s = if i == 0 { -1.0 } else { 1.0 };
    let sh = Vec3::new(SHOULDER.x * s, SHOULDER.y, SHOULDER.z);
    let upper = p.upper[i].rot * Vec3::NEG_Y * UPPER_ARM;
    let fore = p.upper[i].rot * p.fore[i].rot * Vec3::NEG_Y * (FOREARM + 0.045);
    let local = p.body.pos + p.body.rot * (sh + upper + fore);
    p.root.pos + p.root.rot * (local * p.root.scale)
}

/// The middle of its head, in the world (the thought bubble goes above).
pub fn head_world(p: &Pose) -> Vec3 {
    let tilt = head_tilt(p.awake);
    let local = p.body.pos + p.body.rot * (NECK + tilt * (HEAD - NECK));
    p.root.pos + p.root.rot * (local * p.root.scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::party::{State, Want};

    fn zombie(state: State, want: Option<Want>, awake: bool) -> Zombie {
        let mut z = crate::party::Party::new(0, &[0], Vec3::ZERO).zombies[0];
        z.state = state;
        z.want = want;
        z.awake = awake;
        z.wake = if awake { 1.0 } else { 0.0 };
        z.pos = Vec3::ZERO;
        z
    }

    /// Every arm of `p`: (upper, fore) in the body's frame, and the hand's
    /// height over its shoulder.
    fn arms(p: &Pose) -> [(Vec3, Vec3, f32); 2] {
        std::array::from_fn(|i| {
            let u = p.upper[i].rot * Vec3::NEG_Y;
            let f = p.upper[i].rot * p.fore[i].rot * Vec3::NEG_Y;
            let hand = u * UPPER_ARM + f * (FOREARM + 0.045);
            (u, f, hand.y)
        })
    }

    fn every_pose() -> Vec<(String, Pose)> {
        let mut v = Vec::new();
        let wants = [
            Want::High(Side::Left),
            Want::High(Side::Right),
            Want::Double,
            Want::Low(Side::Left),
            Want::Low(Side::Right),
            Want::Hug,
            Want::Dance(Move::Wiggle),
            Want::Dance(Move::Hips),
            Want::Dance(Move::Chicken),
            Want::Conga(Side::Left),
            Want::Together,
            Want::Stomp,
            Want::Clap,
            Want::Freeze,
            Want::Twist,
            Want::Pull,
            Want::Wide,
            Want::Catch,
        ];
        // Mirrored players' arms: down, out, forward, one up high, both up,
        // a slap, a hand on the head.
        let mirrors = [
            [Vec2::new(0.05, -1.0); 2],
            [Vec2::new(1.0, 0.0); 2],
            [Vec2::new(-0.1, 0.1); 2],
            [Vec2::new(0.05, -1.0), Vec2::new(0.1, 1.1)],
            [Vec2::new(0.2, 1.0); 2],
            [Vec2::new(0.05, -1.0), Vec2::new(0.24, 0.16)],
            [Vec2::new(-0.26, 0.6), Vec2::new(0.05, -1.0)],
        ];
        for k in 0..40 {
            let t = k as f32 * 0.137;
            for c in Creature::ALL {
                for w in wants {
                    let mut z = zombie(State::Asking, Some(w), false);
                    z.t = t;
                    z.meter = (t * 0.3).fract();
                    v.push((
                        format!("{c:?} asking {w:?} at {t:.2}"),
                        pose_in(&z, t, 0.0, c, None),
                    ));
                }
                for m in mirrors {
                    let mut z = zombie(State::Asking, Some(Want::Dance(Move::Wiggle)), false);
                    z.t = t;
                    v.push((
                        format!("{c:?} mirror {m:?}"),
                        pose_in(&z, t, 0.0, c, Some(m)),
                    ));
                    let mut z = zombie(State::Dancing, None, true);
                    z.t = t;
                    v.push((format!("{c:?} crew {m:?}"), pose_in(&z, t, 0.0, c, Some(m))));
                }
                let mut z = zombie(State::Dancing, None, true);
                z.leader = true;
                v.push((
                    format!("{c:?} leader at {t:.2}"),
                    pose_in(&z, t, 0.0, c, None),
                ));
                let mut z = zombie(State::Dancing, None, true);
                z.walking = true;
                v.push((
                    format!("{c:?} procession at {t:.2}"),
                    pose_in(&z, t, 0.0, c, None),
                ));
            }
            for (st, awake) in [
                (State::Sleeping, false),
                (State::Coming, false),
                (State::Woken, true),
                (State::Dancing, true),
                (State::Conga, true),
                (State::Wandering, false),
                (State::Cheering, true),
            ] {
                for dance in Move::ALL {
                    for walking in [false, true] {
                        for leader in [false, true] {
                            let mut z = zombie(st, None, awake);
                            z.t = t;
                            z.dance = dance;
                            z.walking = walking;
                            z.leader = leader;
                            z.slapped = t * 0.3;
                            v.push((
                                format!("{st:?} {dance:?} at {t:.2}"),
                                pose(&z, t, (t * 1.3).sin().abs()),
                            ));
                        }
                    }
                }
            }
        }
        v
    }

    #[test]
    fn no_pose_is_ever_salute_like() {
        // A hand raised over the shoulder is on an arm bent well at the
        // elbow (a high five, a wave), or both arms are up together (a
        // cheer). A straight arm is never raised on its own.
        for (what, p) in every_pose() {
            let a = arms(&p);
            for i in 0..2 {
                let (u, f, y) = a[i];
                let other_up = a[1 - i].2 > 0.15;
                let bend = u.angle_between(f).to_degrees();
                if bend < 35.0 && y > 0.05 {
                    assert!(
                        other_up,
                        "{what}: a straight arm raised alone ({bend:.0} deg, hand {y:.2} m up)"
                    );
                }
                if y > 0.15 {
                    assert!(
                        bend > 60.0 || other_up,
                        "{what}: one arm raised with the elbow only {bend:.0} deg bent"
                    );
                }
            }
        }
    }

    #[test]
    fn a_high_five_is_on_its_side_at_shoulder_height() {
        for side in Side::BOTH {
            let z = zombie(State::Asking, Some(Want::High(side)), false);
            let p = pose(&z, 1.0, 0.0);
            let h = hand_world(&p, side);
            let head = head_world(&p);
            // Out on that side, about shoulder to head height, in front.
            assert!(h.x * side.sign() > 0.3, "{side:?}: {h:?}");
            assert!(h.y > 1.25 && h.y < head.y + 0.1, "{side:?}: {h:?}");
            assert!(h.z > 0.05, "{side:?}: {h:?}");
            // The other hand hangs.
            let o = hand_world(&p, side.other());
            assert!(o.y < 1.0, "{o:?}");
        }
    }

    #[test]
    fn the_crew_mirrors_its_player_on_the_same_side_of_the_screen() {
        // The player's left hand out wide: the dancer facing them puts out
        // the hand on the same side of the screen (its -X side).
        let z = zombie(State::Dancing, None, true);
        let p = pose_in(
            &z,
            1.0,
            0.0,
            Creature::Zombies,
            Some([Vec2::new(1.1, 0.0), Vec2::new(0.05, -1.0)]),
        );
        let (l, r) = (hand_world(&p, Side::Left), hand_world(&p, Side::Right));
        assert!(l.x < -0.45 && l.y > 1.2, "{l:?}");
        assert!(r.x > -0.1 && r.y < 1.2, "{r:?}");
        // Without a player to mirror it dances its own dance.
        let own = pose_in(&z, 1.0, 0.0, Creature::Zombies, None);
        assert!(hand_world(&own, Side::Left).distance(l) > 0.1);
    }

    #[test]
    fn a_hiding_ghost_peeks_out_now_and_then() {
        let mut z = zombie(State::Asking, Some(Want::Conga(Side::Right)), false);
        z.pos = Vec3::new(4.6, 0.0, -3.7);
        z.face = Vec3::ZERO;
        let xs: Vec<f32> = (0..60)
            .map(|k| {
                pose_in(&z, k as f32 * 0.1, 0.0, Creature::Ghosts, None)
                    .root
                    .pos
                    .x
            })
            .collect();
        let (lo, hi) = xs
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        // Hidden at its place, then out towards the players' side.
        assert!(hi > 4.55 && lo < 4.0, "{lo} .. {hi}");
        // Found (turned to), it comes right out.
        z.meter = 1.0;
        assert!(pose_in(&z, 0.0, 0.0, Creature::Ghosts, None).root.pos.x < 4.0);
    }

    #[test]
    fn a_low_five_is_low_and_out() {
        let z = zombie(State::Asking, Some(Want::Low(Side::Left)), false);
        let p = pose(&z, 1.0, 0.0);
        let h = hand_world(&p, Side::Left);
        assert!(h.x < -0.35 && h.y < 1.15 && h.y > 0.6, "{h:?}");
    }

    #[test]
    fn bones_point_where_asked_with_the_palm_round() {
        for d in [
            Vec3::Y,
            -Vec3::Y,
            Vec3::X,
            Vec3::new(0.3, 0.9, 0.2).normalize(),
            Vec3::Z,
        ] {
            let q = bone(d, Vec3::Z);
            assert!((q * Vec3::NEG_Y - d).length() < 1e-4, "{d:?}");
        }
        let q = bone(Vec3::Y, Vec3::Z);
        assert!((q * Vec3::Z).z > 0.99);
    }

    #[test]
    fn waking_straightens_it_and_the_hat_pops() {
        let mut z = zombie(State::Woken, None, true);
        z.t = 0.4;
        let p = pose(&z, 3.0, 0.0);
        let rest = pose(&zombie(State::Dancing, None, true), 3.0, 0.0);
        assert!(p.hat.pos.y > rest.hat.pos.y + 0.3);
        assert!(p.awake);
        let sleepy = pose(&zombie(State::Sleeping, None, false), 3.0, 0.0);
        assert!(!sleepy.awake);
        // Sleepy, it slumps (the body tips forward).
        let fwd = sleepy.body.rot * Vec3::Y;
        assert!(fwd.z > 0.08, "{fwd:?}");
    }
}
