//! Picking things up without fingers. The camera sees wrists and elbows,
//! not grips, so every station uses one rule a child learns once:
//!
//! - **Pick up:** hold a free hand over a thing; a ring in your colour
//!   fills round it (about half a second), and then it's in that hand: it
//!   follows the hand wherever it goes.
//! - **Put down:** hold what you carry over where it goes (a bowl, a tray
//!   spot, the grill, a bun); a quicker ring fills and it drops in, snapped
//!   into place. Targets are big and forgiving.
//!
//! A hand that wanders off lets its ring empty again (slowly, so the jitter
//! of a real camera doesn't restart it). Bots (desktop autoplay) play the
//! same way: the game moves their simulated hands with `bot_reach`.

use dadtainment_sdk::ui::PLAYER_COLORS;
use dadtainment_sdk::{Body, Color, Ctx, Node, Shape, Tf, Vec2, landmark, mix};

use crate::stations::{Lane, Library};

/// Seconds of hovering to pick something up.
pub const GRAB_SECS: f32 = 0.5;
/// Seconds of holding something over its place to put it down.
pub const DROP_SECS: f32 = 0.22;
/// How near (world units, before a station's scale) a hand must be to
/// what it picks up.
pub const GRAB_REACH: f32 = 85.0;

const Z_RING: f32 = 44.0;

/// A hover filling towards a pick-up or a put-down: which target, by which
/// hand.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hover {
    target: Option<usize>,
    hand: usize,
    t: f32,
}

impl Hover {
    /// One frame with this frame's `hits` (target, hand, distance: those in
    /// reach). The target being filled keeps going while its hand stays
    /// on it; otherwise the nearest starts. Gives (target, hand) once full.
    pub fn step(
        &mut self,
        dt: f32,
        secs: f32,
        hits: &[(usize, usize, f32)],
    ) -> Option<(usize, usize)> {
        let keep = self
            .target
            .and_then(|t| hits.iter().find(|h| h.0 == t && h.1 == self.hand));
        let best = keep.or_else(|| hits.iter().min_by(|a, b| a.2.total_cmp(&b.2)));
        match best {
            Some(&(target, hand, _)) => {
                if self.target != Some(target) || self.hand != hand {
                    // A new one: what was filled drains into it, so moving
                    // between two close things doesn't start from nothing.
                    self.t *= 0.5;
                }
                self.target = Some(target);
                self.hand = hand;
                self.t += dt;
                if self.t >= secs {
                    self.t = 0.0;
                    self.target = None;
                    return Some((target, hand));
                }
            }
            None => {
                self.t -= dt * 1.5;
                if self.t <= 0.0 {
                    self.t = 0.0;
                    self.target = None;
                }
            }
        }
        None
    }

    /// The target being filled and how full (0..1).
    pub fn progress(&self, secs: f32) -> Option<(usize, f32)> {
        self.target.map(|t| (t, (self.t / secs).clamp(0.0, 1.0)))
    }

    pub fn reset(&mut self) {
        *self = Hover::default();
    }
}

/// The hits of free hands on targets: (target, hand, distance) for each
/// hand within `reach` of a target point.
pub fn hits(
    hands: [Option<Vec2>; 2],
    targets: &[(usize, Vec2)],
    reach: f32,
) -> Vec<(usize, usize, f32)> {
    let mut out = Vec::new();
    for (h, p) in hands.iter().enumerate() {
        let Some(p) = p else { continue };
        for &(t, at) in targets {
            let d = p.distance(at);
            if d <= reach {
                out.push((t, h, d));
            }
        }
    }
    out
}

/// The reference cook the stations are laid out for (station drawing
/// units): shoulders this high over the station's middle, a torso
/// (shoulders to hips) this long. Measured from the desktop simulator's
/// grown-up at the solo scale (x1.12).
const HOME_Y: f32 = 170.0;
const TORSO_REF: f32 = 224.0;
/// A cook standing this far off their station's middle still reaches from
/// where they stand; further, their reach is centred on the station.
const HOME_SHIFT: f32 = 60.0;
/// Hand movement within this many torso lengths of the shoulders maps one
/// to one (the tool stays in the hand, over the pan or grate in front);
/// beyond, a reach out to the side goes `REACH_GAIN` times as far.
const NEAR: f32 = 0.45;
const REACH_GAIN: f32 = 2.2;
/// A small cook's reach is scaled up to the reference's (at most this
/// much: a child far from the camera).
const MAX_GROW: f32 = 2.5;
/// The boosted part of a reach (beyond `NEAR`) is smoothed with this time
/// constant, so camera shake out at the sides isn't magnified; the one to
/// one part near the body isn't smoothed (no lag there), and nothing is
/// predicted.
const BOOST_SMOOTH_SECS: f32 = 0.05;

/// A cook's reach, from their own body, so a small child at their spot
/// reaches everything a grown-up does. Every grab point is laid out round
/// the reference cook; a hand is read relative to this cook's shoulders,
/// in their torso lengths, and placed round the reference's (the tool
/// drawn there). Near the body it's one to one; reaching out to the side
/// goes further ([`REACH_GAIN`]). Smoothed: shoulders quickly, size slowly.
#[derive(Clone, Copy, Default, Debug)]
pub struct Reach {
    shoulders: Option<Vec2>,
    torso: f32,
    /// Each hand's smoothed boost (what's added beyond the one to one
    /// part).
    boost: [Option<Vec2>; 2],
}

impl Reach {
    /// A reach for a cook whose shoulders' middle is at `shoulders`, torso
    /// `torso` long (station drawing units).
    pub fn of(shoulders: Vec2, torso: f32) -> Reach {
        Reach {
            shoulders: Some(shoulders),
            torso,
            boost: [None; 2],
        }
    }

    /// Where both hands (as seen, station drawing) reach this frame: the
    /// one to one part as is, the boost beyond it lightly smoothed. Call
    /// once a frame.
    pub fn hands(&mut self, raw: [Option<Vec2>; 2], dt: f32) -> [Option<Vec2>; 2] {
        let k = 1.0 - (-dt / BOOST_SMOOTH_SECS).exp();
        let mut out = [None; 2];
        for h in 0..2 {
            match raw[h] {
                Some(p) => {
                    let (near, boost) = self.split(p);
                    let b = self.boost[h].map_or(boost, |prev| prev + (boost - prev) * k);
                    self.boost[h] = Some(b);
                    out[h] = Some(near + b);
                }
                None => self.boost[h] = None,
            }
        }
        out
    }

    /// A hand's reach as the one to one part and the boost beyond it.
    fn split(&self, hand: Vec2) -> (Vec2, Vec2) {
        let (s, home, t) = self.frame();
        let u = (hand - s) / t;
        let r = u.length();
        let dir = u.normalize_or_zero();
        let span = Self::span(t);
        let near = r.min(NEAR);
        let r2 = if r <= NEAR {
            r
        } else {
            NEAR + (r - NEAR) * REACH_GAIN
        };
        (home + dir * near * span, dir * (r2 - near) * span)
    }

    /// Follows the cook's body (call once a frame).
    pub fn track(&mut self, body: Option<Body>, lane: &Lane) {
        let Some(b) = body else { return };
        let j = |i| b.joint(i).map(|p| lane.local(p));
        let (Some(l), Some(r)) = (j(landmark::LEFT_SHOULDER), j(landmark::RIGHT_SHOULDER)) else {
            return;
        };
        let mid = (l + r) * 0.5;
        let torso = match (j(landmark::LEFT_HIP), j(landmark::RIGHT_HIP)) {
            (Some(a), Some(b)) => mid.distance((a + b) * 0.5),
            // Hips out of sight: from the shoulders' width.
            _ => l.distance(r) * 1.47,
        }
        .clamp(60.0, 700.0);
        match self.shoulders {
            None => *self = Reach::of(mid, torso),
            Some(s) => {
                self.shoulders = Some(s.lerp(mid, 0.3));
                self.torso += (torso - self.torso) * 0.04;
            }
        }
    }

    fn frame(&self) -> (Vec2, Vec2, f32) {
        let s = self.shoulders.unwrap_or(Vec2::new(0.0, HOME_Y));
        let t = if self.torso > 0.0 {
            self.torso
        } else {
            TORSO_REF
        };
        let home = Vec2::new(s.x.clamp(-HOME_SHIFT, HOME_SHIFT), HOME_Y);
        (s, home, t)
    }

    /// The span a torso length covers round the reference (a small cook's
    /// is grown to the reference's).
    fn span(t: f32) -> f32 {
        t.max(TORSO_REF).min(t * MAX_GROW)
    }

    /// Where a hand (station drawing) reaches: what it picks up and where
    /// its tool is drawn.
    /// (Unsmoothed: tests; play uses [`Reach::hands`].)
    #[cfg(test)]
    pub fn assist(&self, hand: Vec2) -> Vec2 {
        let (near, boost) = self.split(hand);
        near + boost
    }

    /// Where a hand has to be to reach `at` (for bots, and the reach test).
    pub fn unassist(&self, at: Vec2) -> Vec2 {
        let (s, home, t) = self.frame();
        let v = (at - home) / Self::span(t);
        let r2 = v.length();
        let r = if r2 <= NEAR {
            r2
        } else {
            NEAR + (r2 - NEAR) / REACH_GAIN
        };
        s + v.normalize_or_zero() * r * t
    }

    /// Where shoulder `hand` (0 left, 1 right) is in the reach's own space
    /// (round the reference cook): the drawn forearms point from there.
    pub fn shoulder(&self, hand: usize) -> Vec2 {
        let (_, home, t) = self.frame();
        let side = if hand == 0 { -1.0 } else { 1.0 };
        home + Vec2::new(side * 0.34 * Self::span(t), 0.0)
    }

    /// How high a hand (as seen) is: torso lengths above the shoulders
    /// (about -1 hanging by the side).
    pub fn height(&self, hand: Vec2) -> f32 {
        let (s, _, t) = self.frame();
        (hand.y - s.y) / t
    }

    /// How far a hand must go from the nearer shoulder to reach `at`, in
    /// this cook's torso lengths (shoulders 0.68 torso apart).
    #[cfg(test)]
    pub fn effort(&self, at: Vec2) -> f32 {
        let (s, _, t) = self.frame();
        let p = self.unassist(at);
        let half = Vec2::new(0.34 * t, 0.0);
        p.distance(s - half).min(p.distance(s + half)) / t
    }
}

/// The filling ring in a player's colour, round what they're picking up
/// or putting down.
pub struct Ring {
    outline: Node,
    fill: Node,
}

impl Ring {
    pub fn spawn(ctx: &mut Ctx, lib: &mut Library, slot: usize, nodes: &mut Vec<Node>) -> Ring {
        let c = PLAYER_COLORS[slot % 2];
        let keys = [("ring_0", "ring_fill_0"), ("ring_1", "ring_fill_1")][slot % 2];
        let outline = lib.get(ctx, keys.0, false, || {
            let mut s = Shape::new();
            crate::paint::ring(&mut s, Vec2::ZERO, Vec2::ONE, 0.84, 1.0, 2, |t, _| {
                mix(Color::WHITE, c, 0.5 + 0.5 * t).with_alpha(0.95)
            });
            crate::paint::ring(&mut s, Vec2::ZERO, Vec2::ONE, 1.0, 1.12, 1, |t, _| {
                Color::srgba(0.1, 0.05, 0.05, 0.35 * (1.0 - t))
            });
            s
        });
        let fill = lib.get(ctx, keys.1, false, || {
            let mut s = Shape::new();
            s.glow(
                Vec2::ZERO,
                Vec2::ONE,
                mix(c, Color::WHITE, 0.4).with_alpha(0.55),
                c.with_alpha(0.3),
            );
            s
        });
        let outline = ctx.spawn_mesh(outline, None, Tf::at(0.0, -3000.0, Z_RING));
        let fill = ctx.spawn_mesh(fill, None, Tf::at(0.0, -3000.0, Z_RING - 0.1));
        ctx.set_visible(outline, false);
        ctx.set_visible(fill, false);
        nodes.push(outline);
        nodes.push(fill);
        Ring { outline, fill }
    }

    /// Shows the ring at `at` (radius `r`) filled to `progress`, or hides
    /// it. The outline shows as soon as a hand is on something (what it's
    /// about to pick up, highlighted), then it fills.
    pub fn show(&self, ctx: &mut Ctx, at: Option<(Vec2, f32, f32)>) {
        match at {
            Some((p, r, progress)) if progress > 0.0 => {
                ctx.set_visible(self.outline, true);
                ctx.set_visible(self.fill, true);
                let pulse = 1.0 + 0.04 * (ctx.time() * 10.0).sin();
                ctx.set_transform(self.outline, Tf::at_v(p, Z_RING).scaled(r * pulse));
                ctx.set_transform(
                    self.fill,
                    Tf::at_v(p, Z_RING - 0.1).scaled(r * progress.sqrt()),
                );
            }
            _ => {
                ctx.set_visible(self.outline, false);
                ctx.set_visible(self.fill, false);
            }
        }
    }
}

/// A bot (desktop autoplay): an empty node its simulated hand reaches
/// for, moved to wherever this cook's hand should be, and one it walks
/// towards (`bot_target`: the simulator moves a bot's body to the target
/// near its spot), so it steps over to reach things at its station's ends.
pub struct BotHand {
    node: Node,
    walker: Node,
    home: f32,
    /// Where the hand should be now (world) and which: what a bot, or a
    /// test's simulated child, reaches for.
    pub goal: Option<(Vec2, Option<usize>)>,
}

/// How far a bot reaches sideways before it takes a step.
const BOT_ARM: f32 = 250.0;

impl BotHand {
    /// A bot for the station centred at `home` (world x).
    pub fn spawn(ctx: &mut Ctx, nodes: &mut Vec<Node>, home: f32) -> BotHand {
        let node = ctx.spawn_empty(None, Tf::at(0.0, -3000.0, 0.0));
        let walker = ctx.spawn_empty(None, Tf::at(home, -100.0, 0.0));
        nodes.push(node);
        nodes.push(walker);
        if ctx.autoplay() {
            ctx.bot_target(walker);
        }
        BotHand {
            node,
            walker,
            home,
            goal: None,
        }
    }

    /// In autoplay, moves `slot`'s hand `hand` (0 left, 1 right; None: the
    /// one on that side of the body) to `at` this frame, the bot standing
    /// at `stand` (world x; None: near enough).
    pub fn reach(
        &mut self,
        ctx: &mut Ctx,
        slot: usize,
        at: Vec2,
        hand: Option<usize>,
        stand: Option<f32>,
    ) {
        self.goal = Some((at, hand));
        if !ctx.autoplay() {
            return;
        }
        let body = ctx
            .player(slot)
            .and_then(|b| b.joint(landmark::NOSE))
            .map_or(at.x, |n| n.x);
        let hand = hand.unwrap_or(if at.x >= body { 1 } else { 0 });
        ctx.set_transform(self.node, Tf::at_v(at, 0.0));
        let due = ctx.time() + 0.1;
        ctx.bot_reach(self.node, hand == 1, due);
        let off = at.x - self.home;
        let x = stand.unwrap_or(if off.abs() > BOT_ARM {
            at.x - off.signum() * BOT_ARM
        } else {
            self.home
        });
        ctx.set_transform(self.walker, Tf::at(x, -100.0, 0.0));
    }

    /// Nothing to reach: the bot stands at its station.
    pub fn idle(&mut self, ctx: &mut Ctx) {
        self.goal = None;
        if ctx.autoplay() {
            ctx.set_transform(self.walker, Tf::at(self.home, -100.0, 0.0));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Torso lengths from the nearer shoulder a grab point may need: a
    /// bent arm, no stretch.
    pub(crate) const EASY: f32 = 0.85;

    /// Nothing is drawn higher than this (station drawing): the drawn
    /// grown-up's shoulders at the close-up scale (190 world units up, at
    /// x1.35), so nothing sits at head height.
    pub(crate) const TOP: f32 = 145.0;

    /// The cooks every station's reach is tested for: a grown-up (the
    /// simulator's), a child two thirds the size with shoulders lower and
    /// standing a little off-centre, and a small child far from the camera.
    /// (Station drawing units at the solo close-up scale, x1.35: a torso of
    /// 120 world units, a small child at living-room distance, is 89; a
    /// grown-up's 190 is 141.)
    pub(crate) fn cooks() -> [(&'static str, Reach); 5] {
        [
            ("grown-up", Reach::of(Vec2::new(0.0, 170.0), 224.0)),
            ("child", Reach::of(Vec2::new(30.0, 40.0), 150.0)),
            ("small child", Reach::of(Vec2::new(-20.0, -10.0), 100.0)),
            (
                "small child, living room",
                Reach::of(Vec2::new(0.0, -40.0), 120.0 / 1.35),
            ),
            (
                "grown-up, living room",
                Reach::of(Vec2::new(0.0, 110.0), 190.0 / 1.35),
            ),
        ]
    }

    /// Whether a hand reaching `at` stays in a child's comfortable box:
    /// between hip and shoulder height, and no more than a forearm and
    /// hand (0.6 torso lengths) out past either shoulder (0.34 from the
    /// middle). In the cook's own torso lengths.
    pub(crate) fn in_box(reach: &Reach, at: Vec2) -> Option<Vec2> {
        let (s, _, t) = reach.frame();
        let r = (reach.unassist(at) - s) / t;
        let ok = r.y <= 0.05 && r.y >= -1.05 && r.x.abs() <= 0.34 + 0.6;
        if ok { None } else { Some(r) }
    }

    /// Every grab point of a station checked for every cook: easy (a bent
    /// arm) and in the box.
    pub(crate) fn check_reach(points: &[(&str, Vec2)]) {
        let mut bad = Vec::new();
        for (who, reach) in cooks() {
            for (name, at) in points {
                let e = reach.effort(*at);
                if e > EASY {
                    bad.push(format!("{who}: {name} at {at} needs {e:.2} torso lengths"));
                }
                if let Some(r) = in_box(&reach, *at) {
                    bad.push(format!("{who}: {name} at {at} is outside the reach box ({:.2}, {:.2} torso lengths from the shoulders)", r.x, r.y));
                }
                if at.y > TOP {
                    bad.push(format!(
                        "{name} at {at} is drawn above the cook's shoulders"
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn hovering_fills_then_picks_up() {
        let mut h = Hover::default();
        let on = [(3, 1, 10.0)];
        let mut got = None;
        for _ in 0..20 {
            got = got.or(h.step(0.05, GRAB_SECS, &on));
        }
        assert_eq!(got, Some((3, 1)));
    }

    #[test]
    fn wandering_off_drains_it() {
        let mut h = Hover::default();
        for _ in 0..6 {
            assert!(h.step(0.05, GRAB_SECS, &[(0, 0, 5.0)]).is_none());
        }
        for _ in 0..10 {
            h.step(0.05, GRAB_SECS, &[]);
        }
        assert!(h.progress(GRAB_SECS).is_none());
    }

    #[test]
    fn hits_are_the_hands_in_reach() {
        let got = hits(
            [Some(Vec2::ZERO), Some(Vec2::new(500.0, 0.0))],
            &[(0, Vec2::new(40.0, 0.0)), (1, Vec2::new(900.0, 0.0))],
            85.0,
        );
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].0, got[0].1), (0, 0));
    }
}
