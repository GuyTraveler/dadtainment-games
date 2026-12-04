//! The words that pop up on screen, stacked so two never sit on top of
//! each other. An announcement and a reveal's words can come in the same
//! moment (the bats as a cracked wall gives way, "Find the treasure!" as
//! the first discovery wakes): each takes the height asked for if it's
//! free, or the nearest free height above it, and keeps it until it's
//! gone. A reveal's words follow one another at the same height: the new
//! line waits for the last to fade.

use dadtainment_sdk::ui::z;
use dadtainment_sdk::{Color, Ctx, Node, Tf, Vec2};

/// The height words of a size take each side of their middle, per unit of
/// size (with the outline, and the announcer's swell as they pop in).
const HALF: f32 = 0.8;
/// Between two lines.
const GAP: f32 = 8.0;
/// A reveal's words fade this fast when the next comes.
pub const GIVE_WAY: f32 = 0.35;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Announcement,
    Whisper,
    /// A reveal's words fading as the next comes (only announcements keep
    /// clear of it: the next words wait for it at the same height).
    Fading,
}

#[derive(Clone, Copy, Debug)]
struct Held {
    y: f32,
    half: f32,
    until: f32,
    what: What,
}

/// One word on screen: its node(s) (two when the screen is split: one in
/// each half), where, its scale to fit, its age and life.
struct Item {
    nodes: Vec<(Node, Vec2)>,
    fit: f32,
    age: f32,
    life: f32,
}

#[derive(Default)]
pub struct Pops {
    items: Vec<Item>,
    held: Vec<Held>,
    clock: f32,
    /// Split in two: each half's middle (x), and its width.
    halves: Option<(f32, f32)>,
}

/// Roughly how wide a line of words is (per unit of size, with the
/// outline): a line is scaled down to fit its half.
const CHAR_W: f32 = 0.52;

impl Pops {
    /// An announcement (dadtainment_sdk::ui::Announcer) at `y`, or the nearest
    /// free height above.
    pub fn say(&mut self, ctx: &mut Ctx, text: &str, color: Color, size: f32, y: f32, life: f32) {
        let y = self.place(y, size, life, What::Announcement);
        let xs: Vec<f32> = match self.halves {
            Some((x, _)) => vec![-x, x],
            None => vec![0.0],
        };
        let width = text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32
            * size
            * CHAR_W
            * 1.15;
        let fit = self
            .halves
            .map_or(1.0, |(_, w)| (w * 0.92 / width).clamp(0.7, 1.0));
        let nodes = xs
            .into_iter()
            .map(|x| {
                (
                    ctx.spawn_text(
                        text,
                        size,
                        color,
                        7.0,
                        None,
                        Tf::at(x, y, z::OVERLAY).scaled(1.6 * fit),
                    ),
                    Vec2::new(x, y),
                )
            })
            .collect();
        self.items.push(Item {
            nodes,
            fit,
            age: 0.0,
            life,
        });
    }

    /// Split in two (each half's middle x and width) or one picture. Words
    /// spawned while split show in both halves, each fitting its half,
    /// never across the divider.
    pub fn set_halves(&mut self, halves: Option<(f32, f32)>) {
        self.halves = halves;
    }

    /// Where a reveal's words go across: the middle, or each half's.
    pub fn columns(&self) -> Vec<f32> {
        match self.halves {
            Some((x, _)) => vec![-x, x],
            None => vec![0.0],
        }
    }

    /// A reveal's words' scale to fit a half (1 when one picture).
    pub fn fit(&self, text: &str, size: f32) -> f32 {
        let width = text.chars().count() as f32 * size * CHAR_W;
        self.halves
            .map_or(1.0, |(_, w)| (w * 0.92 / width).clamp(0.7, 1.0))
    }

    /// A height for a reveal's words (`size`, on screen for `life`): `y`,
    /// or the nearest free one above. The words before give way: they fade
    /// over [`GIVE_WAY`], and the new ones should wait that long.
    pub fn whisper(&mut self, y: f32, size: f32, life: f32) -> f32 {
        for h in &mut self.held {
            if h.what == What::Whisper {
                h.what = What::Fading;
                h.until = h.until.min(self.clock + GIVE_WAY);
            }
        }
        self.place(y, size, life, What::Whisper)
    }

    fn place(&mut self, y: f32, size: f32, life: f32, what: What) -> f32 {
        let half = size * HALF;
        let mut y = y;
        // Each step moves strictly above a line it would touch, so it ends.
        // The slack keeps float rounding from re-finding the line just
        // cleared (which spun forever), and the bound is a backstop.
        const SLACK: f32 = 1e-3;
        for _ in 0..=self.held.len() {
            let Some(top) = self
                .held
                .iter()
                .filter(|h| {
                    !(what == What::Whisper && h.what == What::Fading)
                        && (h.y - y).abs() < h.half + half + GAP - SLACK
                })
                .map(|h| h.y + h.half + half + GAP)
                .reduce(f32::max)
            else {
                break;
            };
            if top <= y {
                break;
            }
            y = top;
        }
        self.held.push(Held {
            y,
            half,
            until: self.clock + life,
            what,
        });
        y
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        self.clock += ctx.dt();
        let now = self.clock;
        self.held.retain(|h| h.until > now);
        // A pop in with a little swell, then a quick fade out (as the
        // SDK's announcer).
        let dt = ctx.dt();
        let halves = self.halves;
        self.items.retain_mut(|it| {
            it.age += dt;
            if it.age > it.life {
                for (n, _) in &it.nodes {
                    ctx.despawn(*n);
                }
                return false;
            }
            let s = if it.age < 0.25 {
                let k = it.age / 0.25;
                1.0 + (1.0 - k) * 0.6 - (k * core::f32::consts::PI).sin() * 0.15
            } else if it.age > it.life - 0.25 {
                ((it.life - it.age) / 0.25).max(0.01)
            } else {
                1.0
            };
            // Joined again: words from the split screen become one, in the
            // middle (no twin left behind).
            if halves.is_none() && it.nodes.len() > 1 {
                for (n, _) in it.nodes.drain(1..) {
                    ctx.despawn(n);
                }
                it.nodes[0].1.x = 0.0;
                it.fit = 1.0;
            }
            for (n, p) in &it.nodes {
                ctx.set_transform(*n, Tf::at_v(*p, z::OVERLAY).scaled(s * it.fit));
            }
            true
        });
    }

    /// Removes every announcement (changing screens).
    pub fn clear(&mut self, ctx: &mut Ctx) {
        self.held.clear();
        for it in self.items.drain(..) {
            for (n, _) in it.nodes {
                ctx.despawn(n);
            }
        }
    }

    /// Whether any two lines on screen now overlap (tests).
    #[cfg(test)]
    fn overlapping(&self) -> bool {
        let live: Vec<&Held> = self.held.iter().filter(|h| h.until > self.clock).collect();
        // (A reveal's new words wait for the fading ones: never both shown.)
        let waits = |a: &Held, b: &Held| {
            matches!(
                (a.what, b.what),
                (What::Fading, What::Whisper) | (What::Whisper, What::Fading)
            )
        };
        live.iter().enumerate().any(|(i, a)| {
            live[i + 1..]
                .iter()
                .any(|b| !waits(a, b) && (a.y - b.y).abs() < a.half + b.half)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_in_the_same_moment_stack_and_never_overlap() {
        let mut ctx = Ctx::new();
        let mut p = Pops::default();
        // The passage: "Find the treasure!", the bats, a cracked wall's
        // first words, then its payoff.
        p.say(
            &mut ctx,
            "Find the Crystal Lotus!",
            Color::WHITE,
            70.0,
            150.0,
            2.0,
        );
        p.say(
            &mut ctx,
            "Bats! They're just saying hello",
            Color::WHITE,
            50.0,
            240.0,
            1.8,
        );
        let first = p.whisper(150.0, 48.0, 1.7);
        assert!(!p.overlapping());
        assert!(first > 150.0);
        p.whisper(150.0, 60.0, 2.6 + GIVE_WAY);
        assert!(!p.overlapping());
        // Alone on screen, words keep the height asked for.
        let mut q = Pops::default();
        assert_eq!(q.whisper(150.0, 60.0, 2.6), 150.0);
    }

    /// Split, a line shows once in each half, fitted to it: never across
    /// the divider.
    #[test]
    fn split_words_stay_in_their_halves() {
        let mut ctx = Ctx::new();
        let mut p = Pops::default();
        p.set_halves(Some((480.0, 960.0)));
        p.say(
            &mut ctx,
            "A giant snowball! Keep going!",
            Color::WHITE,
            70.0,
            150.0,
            1.8,
        );
        let it = &p.items[0];
        assert_eq!(it.nodes.len(), 2);
        for (_, pos) in &it.nodes {
            let w = 29.0 * 70.0 * CHAR_W * 1.15 * it.fit;
            assert!(pos.x.abs() - w * 0.5 > 0.0, "it reaches over the divider");
        }
        p.set_halves(None);
        p.say(&mut ctx, "Together again!", Color::WHITE, 64.0, 300.0, 1.6);
        assert_eq!(p.items[1].nodes.len(), 1);
    }

    #[test]
    fn the_next_words_wait_where_the_last_fade() {
        let mut p = Pops::default();
        let a = p.whisper(150.0, 48.0, 2.0);
        let b = p.whisper(150.0, 60.0, 2.6);
        assert_eq!(a, b);
    }
}
