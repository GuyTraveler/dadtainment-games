//! What the mini-games share: a small random source, easing, the cameras
//! a frame shows (one, or a split), the friendly pop-up calls, and how a
//! mini-game reports what happened (sounds, words, speech) to lib.rs.

use dadtainment_sdk::scene3d::{Camera3, Vec3, look_rotation};
use dadtainment_sdk::ui::{cream, z};
use dadtainment_sdk::{Color, Ctx, Node, Tf, Vec2};

/// A tiny deterministic random source (tests repeat exactly).
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn gauss(&mut self, sigma: f32) -> f32 {
        let (u, v) = (self.f().max(1e-6), self.f());
        (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos() * sigma
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

pub fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Eases `cur` towards `want` with time constant `tau` (s).
pub fn ease(cur: f32, want: f32, tau: f32, dt: f32) -> f32 {
    cur + (want - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

pub fn ease3(cur: Vec3, want: Vec3, tau: f32, dt: f32) -> Vec3 {
    cur + (want - cur) * (1.0 - (-dt / tau.max(1e-4)).exp())
}

/// A camera looking from `pos` at `at`.
pub fn cam(pos: Vec3, at: Vec3, fov: f32) -> Camera3 {
    Camera3 {
        pos,
        rot: look_rotation(at - pos, Vec3::Y),
        fov_y_deg: fov,
        near: 0.1,
        far: 1400.0,
        layers: 1,
    }
}

/// What a frame shows: one camera full screen, or two side by side (the
/// right one's share of the screen, 0..0.5: a sliding divider).
#[derive(Clone, Copy, Debug)]
pub enum Cams {
    One(Camera3),
    Two(Camera3, Camera3, f32),
}

impl Cams {
    pub fn main(&self) -> Camera3 {
        match *self {
            Cams::One(c) | Cams::Two(c, _, _) => c,
        }
    }
}

/// Things a mini-game wants said or played this frame (lib.rs speaks and
/// plays them through `Talk`, so speech stays rare).
#[derive(Clone, Debug, Default)]
pub struct Out {
    pub sounds: Vec<(&'static str, f32)>,
    /// A line for the voice, if any: (words, bright, weight).
    pub line: Option<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// The bright voice (cheers), else the guide's.
    pub bright: bool,
    pub weight: Weight,
}

impl Out {
    pub fn sound(&mut self, s: &'static str, v: f32) {
        self.sounds.push((s, v));
    }

    /// Something worth a word in play (a first hit, a present): said only
    /// if the voice has been quiet a good while (Talk::GAP).
    pub fn moment(&mut self, text: &'static str, bright: bool) {
        if self.line.is_none() {
            self.line = Some(Line {
                text: text.into(),
                bright,
                weight: Weight::Moment,
            });
        }
    }

    /// A real moment of the round (the last seconds, the star's call, the
    /// snowmen waking): always said, after a breath if a line just played.
    pub fn key(&mut self, text: &'static str, bright: bool) {
        if self
            .line
            .as_ref()
            .is_none_or(|l| l.weight == Weight::Moment)
        {
            self.line = Some(Line {
                text: text.into(),
                bright,
                weight: Weight::Key,
            });
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// Dropped unless the voice has been quiet for Talk::GAP.
    Moment,
    /// Always said (waiting out Talk::BREATH), once a round.
    Key,
    /// The start and the finish: said at once, even a second time.
    Must,
}

/// The voice, kept sparing (2026-11-18: canned lines played back to back
/// are what make a game's voice annoying): in play
/// only real moments; at least GAP between in-play lines and BREATH between
/// any two (a key line waits for it); never the same line twice in a round.
/// Routine hits are left to sounds and pop-up words.
#[derive(Clone, Debug)]
pub struct Talk {
    last_at: f32,
    said: Vec<String>,
    /// A key line waiting for the breath.
    waiting: Option<Line>,
}

impl Default for Talk {
    fn default() -> Self {
        Talk {
            last_at: -99.0,
            said: Vec::new(),
            waiting: None,
        }
    }
}

impl Talk {
    /// Between in-play lines (s).
    pub const GAP: f32 = 22.0;
    /// Between any two lines (s): none back to back.
    pub const BREATH: f32 = 5.0;

    /// A new round: its lines may be said again.
    pub fn new_round(&mut self) {
        self.said.clear();
        self.waiting = None;
    }

    /// Offers a line at `now`; returns the line to speak now, if any (this
    /// one, or a key line that was waiting).
    pub fn offer(&mut self, now: f32, line: Option<Line>) -> Option<Line> {
        if let Some(l) = line.filter(|l| !l.text.is_empty()) {
            let fresh = !self.said.contains(&l.text);
            match l.weight {
                // (The start or the finish: over anything waiting.)
                Weight::Must => self.waiting = Some(l),
                Weight::Key if fresh && self.waiting.is_none() => self.waiting = Some(l),
                Weight::Moment
                    if fresh && self.waiting.is_none() && now - self.last_at >= Self::GAP =>
                {
                    return self.speak(now, l);
                }
                _ => {}
            }
        }
        match self.waiting.take() {
            Some(w) if now - self.last_at >= Self::BREATH => self.speak(now, w),
            w => {
                self.waiting = w;
                None
            }
        }
    }

    fn speak(&mut self, now: f32, l: Line) -> Option<Line> {
        self.last_at = now;
        self.said.push(l.text.clone());
        Some(l)
    }
}

#[cfg(test)]
pub mod talk_check {
    use super::*;

    /// Checks what a round said: (time, line).
    pub fn check(spoken: &[(f32, Line)], most: usize) {
        assert!(spoken.len() <= most, "{} lines: {spoken:?}", spoken.len());
        for w in spoken.windows(2) {
            let gap = w[1].0 - w[0].0;
            assert!(gap >= Talk::BREATH - 1e-3, "back to back: {w:?}");
            assert!(
                w[0].1.text != w[1].1.text,
                "the same line twice running: {w:?}"
            );
        }
        for (i, a) in spoken.iter().enumerate() {
            if a.1.weight == Weight::Moment {
                // An in-play line comes a good while after any line before it.
                if let Some(b) = spoken[..i].last() {
                    assert!(a.0 - b.0 >= Talk::GAP - 1e-3, "too soon: {b:?} then {a:?}");
                }
            }
        }
        let mut texts: Vec<&str> = spoken
            .iter()
            .filter(|s| s.1.weight != Weight::Must)
            .map(|s| s.1.text.as_str())
            .collect();
        let n = texts.len();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), n, "a line twice in the round: {spoken:?}");
    }

    #[test]
    fn talk_keeps_gaps_and_never_repeats() {
        let mut talk = Talk::default();
        let mut spoken = Vec::new();
        let mut t = 0.0;
        let line = |text, weight| {
            Some(Line {
                text: String::from(text),
                bright: false,
                weight,
            })
        };
        if let Some(l) = talk.offer(t, line("Go!", Weight::Must)) {
            spoken.push((t, l));
        }
        // A hit every two seconds, a key line at 60 s.
        while t < 90.0 {
            t += 1.0 / 30.0;
            let l = if (t % 2.0) < 1.0 / 30.0 {
                line(
                    ["Great throw!", "What a dodge!"][(t as usize / 2) % 2],
                    Weight::Moment,
                )
            } else if (t - 60.0).abs() < 1.0 / 60.0 {
                line("Ten more seconds!", Weight::Key)
            } else {
                None
            };
            if let Some(l) = talk.offer(t, l) {
                spoken.push((t, l));
            }
        }
        check(&spoken, 5);
        assert!(spoken.iter().any(|s| s.1.text == "Ten more seconds!"));
    }
}

/// How far apart stacked pop-up words sit (2D units).
pub const STACK: f32 = 80.0;

/// Where a new pop-up word goes, given those still showing: at `pos`, or
/// stacked above whichever are there (up to three deep).
pub fn stack_at(showing: &[Vec2], pos: Vec2) -> Vec2 {
    let mut pos = pos;
    for _ in 0..3 {
        if !showing
            .iter()
            .any(|p| (p.x - pos.x).abs() < 300.0 && (p.y - pos.y).abs() < STACK)
        {
            break;
        }
        pos.y += STACK;
    }
    pos
}

/// Pop-up words: big, friendly, they scale in, hold and fade away (never
/// a flash). Each at its own place (a half's middle in split screen).
pub struct Calls {
    pool: Vec<Pop>,
    next: usize,
}

struct Pop {
    node: Node,
    age: f32,
    life: f32,
    pos: Vec2,
    color: Color,
    size: f32,
}

impl Calls {
    pub fn spawn(ctx: &mut Ctx, n: usize) -> Calls {
        let pool = (0..n)
            .map(|_| Pop {
                node: ctx.spawn_text(
                    "",
                    64.0,
                    cream(),
                    6.0,
                    None,
                    Tf::at(0.0, -3000.0, z::OVERLAY - 2.0),
                ),
                age: 99.0,
                life: 1.0,
                pos: Vec2::ZERO,
                color: cream(),
                size: 1.0,
            })
            .collect();
        Calls { pool, next: 0 }
    }

    /// `text` at `pos` (2D layer), `size` scale (1 normal), `life` s.
    pub fn pop(
        &mut self,
        ctx: &mut Ctx,
        text: &str,
        pos: Vec2,
        color: Color,
        size: f32,
        life: f32,
    ) {
        // A call still showing (or fading) near that place: the new one
        // stacks just above it, so two words never print over each other.
        let showing: Vec<Vec2> = self
            .pool
            .iter()
            .filter(|p| p.age < p.life + 0.4)
            .map(|p| p.pos)
            .collect();
        let pos = stack_at(&showing, pos);
        let k = self.next;
        self.next = (self.next + 1) % self.pool.len();
        let p = &mut self.pool[k];
        ctx.set_text(p.node, text);
        ctx.set_text_color(p.node, color);
        p.age = 0.0;
        p.life = life;
        p.pos = pos;
        p.color = color;
        p.size = size;
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for p in &mut self.pool {
            if p.age >= p.life + 0.4 {
                continue;
            }
            p.age += dt;
            let grow = if p.age < 0.25 {
                0.6 + 0.4 * smooth(p.age / 0.25)
                    + 0.12 * (p.age / 0.25 * std::f32::consts::PI).sin()
            } else {
                1.0
            };
            let fade = if p.age < p.life {
                1.0
            } else {
                1.0 - ((p.age - p.life) / 0.4).min(1.0)
            };
            let rise = p.age.min(p.life) * 8.0;
            let gone = if fade <= 0.0 { -3000.0 } else { 0.0 };
            ctx.set_transform(
                p.node,
                Tf::at(p.pos.x, p.pos.y + rise + gone, z::OVERLAY - 2.0).scaled(grow * p.size),
            );
            ctx.set_text_color(p.node, p.color.with_alpha(fade));
        }
    }

    pub fn clear(&mut self, ctx: &mut Ctx) {
        for p in &mut self.pool {
            p.age = 99.0;
            ctx.set_transform(p.node, Tf::at(0.0, -3000.0, z::OVERLAY - 2.0));
        }
    }
}

/// Two invisible 2D markers the desktop's simulated players reach for.
pub struct BotHands(pub [Node; 2]);

impl BotHands {
    pub fn spawn(ctx: &mut Ctx) -> BotHands {
        BotHands([0, 1].map(|_| ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0))))
    }

    /// Autoplay on the desktop: the simulated player in `slot` reaches
    /// with each hand given to a point of their own reach (torso lengths
    /// from the middle of their shoulders, x to the screen's right, y up;
    /// [left, right]), so their figure shows what the bot is doing.
    pub fn reach(&self, ctx: &mut Ctx, slot: usize, hands: [Option<Vec2>; 2]) {
        use dadtainment_sdk::landmark as lm;
        let Some(b) = ctx.player(slot) else { return };
        let mid = (b.joint_raw(lm::LEFT_SHOULDER).0 + b.joint_raw(lm::RIGHT_SHOULDER).0) * 0.5;
        let hips = (b.joint_raw(lm::LEFT_HIP).0 + b.joint_raw(lm::RIGHT_HIP).0) * 0.5;
        let tl = mid.distance(hips).max(40.0);
        for (k, h) in hands.iter().enumerate() {
            if let Some(r) = h {
                let p = mid + *r * tl;
                ctx.set_transform(self.0[k], Tf::at(p.x, p.y, 0.0));
                ctx.bot_reach(self.0[k], k == 1, ctx.time() + 0.1);
            }
        }
    }
}

/// The 2D centre of a player's half (two players) or the screen (one).
pub fn half_centre(field: Vec2, side: usize, two: bool) -> f32 {
    if !two {
        0.0
    } else if side == 0 {
        -field.x * 0.25
    } else {
        field.x * 0.25
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pop_up_words_stack_and_never_overlap() {
        let at = Vec2::new(0.0, 160.0);
        assert_eq!(stack_at(&[], at), at);
        // "A present!" while "Superstar!" still shows there: just above it.
        let second = stack_at(&[at], at);
        assert!(second.y - at.y >= STACK - 0.1);
        let third = stack_at(&[at, second], at);
        assert!(third.y - second.y >= STACK - 0.1);
        // The other half of a split screen is its own place.
        assert_eq!(
            stack_at(&[at], Vec2::new(480.0, 160.0)),
            Vec2::new(480.0, 160.0)
        );
    }

    #[test]
    fn rng_is_uniformish_and_repeatable() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        let xs: Vec<f32> = (0..2000).map(|_| a.f()).collect();
        assert!(xs.iter().all(|x| (0.0..1.0).contains(x)));
        let mean = xs.iter().sum::<f32>() / xs.len() as f32;
        assert!((mean - 0.5).abs() < 0.03);
        assert_eq!(xs[10], {
            for _ in 0..10 {
                b.f();
            }
            b.f()
        });
    }
}
