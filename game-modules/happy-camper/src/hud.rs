//! The few words on screen while playing (as in the design): a
//! small tag top left naming the stretch or the beat ("Rock garden",
//! "Chop wood"), and the shared count top middle ("6 logs split
//! together"). Both sit on soft dark pills, fade in and out, and never
//! flash. Pop-up calls are common.rs's `Calls`.

use dadtainment_sdk::ui::{cream, gold, z};
use dadtainment_sdk::{Color, Ctx, Node, Shape, Tf, Vec2};

/// A word on a pill.
struct Pill {
    back: Node,
    text: Node,
    shown: String,
    alpha: f32,
    want: bool,
    at: Vec2,
    width: f32,
}

impl Pill {
    fn spawn(ctx: &mut Ctx, size: f32) -> Pill {
        let text = ctx.spawn_text(
            "",
            size,
            cream(),
            size * 0.08,
            None,
            Tf::at(0.0, -3000.0, z::HUD),
        );
        let back = ctx.spawn_empty(None, Tf::at(0.0, -3000.0, z::HUD - 1.0));
        Pill {
            back,
            text,
            shown: String::new(),
            alpha: 0.0,
            want: false,
            at: Vec2::ZERO,
            width: 0.0,
        }
    }

    fn set(&mut self, ctx: &mut Ctx, text: &str, size: f32) {
        if text.is_empty() {
            self.want = false;
            return;
        }
        self.want = true;
        if self.shown != text {
            self.shown = text.to_string();
            ctx.set_text(self.text, text);
            // The pill fits the words (about 0.52 of the size per letter).
            let w = text.chars().count() as f32 * size * 0.52 + size * 1.6;
            if (w - self.width).abs() > 1.0 {
                self.width = w;
                let mut s = Shape::new();
                s.rounded_rect(
                    Vec2::ZERO,
                    Vec2::new(w, size * 1.55),
                    size * 0.78,
                    Color::srgba(0.12, 0.09, 0.07, 0.55),
                    Color::srgba(0.08, 0.06, 0.05, 0.55),
                );
                let m = ctx.mesh(&s, false);
                ctx.despawn(self.back);
                self.back = ctx.spawn_mesh(m, None, Tf::at(0.0, -3000.0, z::HUD - 1.0));
                self.alpha = self.alpha.min(0.99);
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32, at: Vec2) {
        let want = if self.want { 1.0 } else { 0.0 };
        let a = self.alpha + (want - self.alpha) * (1.0 - (-dt / 0.18).exp());
        if (a - self.alpha).abs() < 1e-4 && at == self.at {
            return;
        }
        self.alpha = if (a - want).abs() < 0.003 { want } else { a };
        self.at = at;
        let y = if self.alpha <= 0.0 { -3000.0 } else { at.y };
        ctx.set_transform(self.text, Tf::at(at.x, y, z::HUD));
        ctx.set_text_color(self.text, cream().with_alpha(self.alpha));
        // (The pill grows in with its words.)
        let s = if self.alpha < 0.02 {
            0.0
        } else {
            0.85 + 0.15 * self.alpha
        };
        ctx.set_transform(self.back, Tf::at(at.x, y, z::HUD - 1.0).scaled(s));
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        self.want = false;
        self.alpha = 0.0;
        ctx.set_transform(self.text, Tf::at(0.0, -3000.0, z::HUD));
        ctx.set_transform(self.back, Tf::at(0.0, -3000.0, z::HUD - 1.0));
    }
}

/// The tag (top left) and the count (top middle).
pub struct Hud {
    tag: Pill,
    count: Pill,
}

const TAG: f32 = 34.0;
const COUNT: f32 = 38.0;

impl Hud {
    pub fn spawn(ctx: &mut Ctx) -> Hud {
        Hud {
            tag: Pill::spawn(ctx, TAG),
            count: Pill::spawn(ctx, COUNT),
        }
    }

    pub fn tag(&mut self, ctx: &mut Ctx, text: &str) {
        self.tag.set(ctx, text, TAG);
    }

    pub fn count(&mut self, ctx: &mut Ctx, text: &str) {
        self.count.set(ctx, text, COUNT);
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let f = ctx.field();
        let top = f.y * 0.5 - 70.0;
        let tag_x = -f.x * 0.5 + 40.0 + self.tag.width * 0.5;
        self.tag.update(ctx, dt, Vec2::new(tag_x, top));
        self.count.update(ctx, dt, Vec2::new(0.0, top));
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.tag.hide(ctx);
        self.count.hide(ctx);
    }
}

/// Which move a demo shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Both hands up over the head, then down fast (the axe).
    Chop,
    /// Crouch down (set the log).
    Crouch,
    /// One hand holds low, the other scrapes down past it (the rod).
    Strike,
    /// A hand reaches down low and lets go (a stick).
    Place,
    /// Both hands low together, small circles (the stick turning).
    Toast,
    /// Marching on the spot: arms pumping in turn, a bob.
    March,
    /// A big knee lift: the body rises, the hands swing.
    Step,
    /// Both hands up to the eyes (binoculars).
    Look,
    /// An overhand cast: a hand up by the head, flung forward.
    Cast,
    /// Both hands lifted quickly (striking a bite).
    Lift,
}

/// A small looping figure showing a move (a head, a body, two hands), at
/// the bottom of the screen until the move has been made. Drawn in 2D,
/// soft cream on a dark disc, never flashing.
pub struct Demo {
    root: Node,
    head: Node,
    body: Node,
    hands: [Node; 2],
    arms: [Node; 2],
    pub showing: Option<Move>,
    t: f32,
    alpha: f32,
}

impl Demo {
    pub fn spawn(ctx: &mut Ctx) -> Demo {
        let root = ctx.spawn_empty(None, Tf::at(0.0, -3000.0, z::HUD));
        let mut back = Shape::new();
        back.rounded_rect(
            Vec2::ZERO,
            Vec2::new(190.0, 190.0),
            95.0,
            Color::srgba(0.1, 0.08, 0.06, 0.55),
            Color::srgba(0.06, 0.05, 0.04, 0.55),
        );
        let bm = ctx.mesh(&back, false);
        ctx.spawn_mesh(bm, Some(root), Tf::at(0.0, 0.0, -0.5));
        let disc = |ctx: &mut Ctx, r: f32| {
            let mut s = Shape::new();
            s.rounded_rect(Vec2::ZERO, Vec2::splat(r * 2.0), r, cream(), cream());
            ctx.mesh(&s, false)
        };
        let hm = disc(ctx, 17.0);
        let head = ctx.spawn_mesh(hm, Some(root), Tf::at(0.0, 45.0, 0.0));
        let mut b = Shape::new();
        b.rounded_rect(Vec2::ZERO, Vec2::new(26.0, 70.0), 13.0, cream(), cream());
        let bmesh = ctx.mesh(&b, false);
        let body = ctx.spawn_mesh(bmesh, Some(root), Tf::at(0.0, -5.0, 0.0));
        let gm = {
            let mut s = Shape::new();
            s.rounded_rect(Vec2::ZERO, Vec2::splat(28.0), 14.0, gold(), gold());
            ctx.mesh(&s, false)
        };
        let hands = [0, 1].map(|_| ctx.spawn_mesh(gm, Some(root), Tf::at(0.0, 0.0, 0.2)));
        // Arms: a bar 1 unit long along x, stretched shoulder to hand.
        let mut a = Shape::new();
        a.rounded_rect(
            Vec2::new(0.5, 0.0),
            Vec2::new(1.0, 10.0),
            0.4,
            cream(),
            cream(),
        );
        let am = ctx.mesh(&a, false);
        let arms = [0, 1].map(|_| ctx.spawn_mesh(am, Some(root), Tf::at(0.0, 0.0, 0.1)));
        Demo {
            root,
            head,
            body,
            hands,
            arms,
            showing: None,
            t: 0.0,
            alpha: 0.0,
        }
    }

    pub fn show(&mut self, m: Option<Move>) {
        if self.showing != m {
            self.showing = m;
            self.t = 0.0;
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let want = if self.showing.is_some() { 1.0 } else { 0.0 };
        self.alpha += (want - self.alpha) * (1.0 - (-dt / 0.25).exp());
        let f = ctx.field();
        if self.alpha < 0.02 {
            ctx.set_transform(self.root, Tf::at(0.0, -3000.0, z::HUD));
            return;
        }
        self.t += dt;
        ctx.set_transform(
            self.root,
            Tf::at(-f.x * 0.5 + 150.0, -f.y * 0.5 + 150.0, z::HUD).scaled(0.8 + 0.2 * self.alpha),
        );
        let sm = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        // Hand positions (px from the root) and the body's drop, by move.
        let (l, r, drop) = match self.showing.unwrap_or(Move::Chop) {
            Move::Chop => {
                let c = self.t % 2.0;
                let y = if c < 0.8 {
                    -30.0 + 120.0 * sm(c / 0.8)
                } else if c < 1.1 {
                    90.0
                } else if c < 1.35 {
                    90.0 - 140.0 * sm((c - 1.1) / 0.25)
                } else {
                    -50.0
                };
                (Vec2::new(-24.0, y), Vec2::new(24.0, y + 4.0), 0.0)
            }
            Move::Crouch => {
                let c = self.t % 2.0;
                let d = if c < 0.6 {
                    sm(c / 0.6)
                } else if c < 1.2 {
                    1.0
                } else {
                    1.0 - sm((c - 1.2) / 0.6)
                };
                (Vec2::new(-30.0, -35.0), Vec2::new(30.0, -35.0), d * 35.0)
            }
            Move::Strike => {
                let c = self.t % 1.0;
                let y = if c < 0.3 {
                    -10.0 - 45.0 * sm(c / 0.3)
                } else {
                    -55.0 + 45.0 * sm((c - 0.3) / 0.7)
                };
                (Vec2::new(-12.0, -40.0), Vec2::new(14.0, y), 0.0)
            }
            Move::Place => {
                let c = self.t % 2.2;
                let y = if c < 0.5 {
                    -25.0
                } else if c < 1.1 {
                    -25.0 - 45.0 * sm((c - 0.5) / 0.6)
                } else if c < 1.6 {
                    -70.0
                } else {
                    -70.0 + 45.0 * sm((c - 1.6) / 0.6)
                };
                (Vec2::new(-32.0, -40.0), Vec2::new(30.0, y), 0.0)
            }
            Move::Toast => {
                let a = self.t * 4.0;
                let c = Vec2::new(a.cos() * 9.0, -40.0 + a.sin() * 9.0);
                (c + Vec2::new(-10.0, 0.0), c + Vec2::new(10.0, 0.0), 0.0)
            }
            Move::March => {
                let a = (self.t * 5.0).sin();
                (
                    Vec2::new(-26.0, -20.0 + a * 16.0),
                    Vec2::new(26.0, -20.0 - a * 16.0),
                    a.abs() * -5.0,
                )
            }
            Move::Step => {
                let c = self.t % 1.4;
                let up = if c < 0.5 {
                    sm(c / 0.5)
                } else if c < 0.8 {
                    1.0
                } else {
                    1.0 - sm((c - 0.8) / 0.6)
                };
                (
                    Vec2::new(-28.0, -25.0 + up * 25.0),
                    Vec2::new(28.0, -25.0 - up * 10.0),
                    -up * 22.0,
                )
            }
            Move::Look => {
                let c = self.t % 2.0;
                let up = if c < 0.6 {
                    sm(c / 0.6)
                } else if c < 1.6 {
                    1.0
                } else {
                    1.0 - sm((c - 1.6) / 0.4)
                };
                (
                    Vec2::new(-10.0 - (1.0 - up) * 20.0, -35.0 + up * 82.0),
                    Vec2::new(10.0 + (1.0 - up) * 20.0, -35.0 + up * 82.0),
                    0.0,
                )
            }
            Move::Cast => {
                let c = self.t % 1.8;
                let (x, y) = if c < 0.7 {
                    (24.0 + 6.0 * sm(c / 0.7), -30.0 + 100.0 * sm(c / 0.7))
                } else if c < 0.95 {
                    (30.0, 70.0)
                } else if c < 1.2 {
                    (
                        30.0 - 10.0 * sm((c - 0.95) / 0.25),
                        70.0 - 90.0 * sm((c - 0.95) / 0.25),
                    )
                } else {
                    (20.0, -20.0)
                };
                (Vec2::new(-26.0, -35.0), Vec2::new(x, y), 0.0)
            }
            Move::Lift => {
                let c = self.t % 1.5;
                let y = if c < 0.6 {
                    -40.0
                } else if c < 0.85 {
                    -40.0 + 60.0 * sm((c - 0.6) / 0.25)
                } else {
                    20.0 - 60.0 * sm((c - 0.85) / 0.65)
                };
                (Vec2::new(-10.0, y), Vec2::new(10.0, y), 0.0)
            }
        };
        ctx.set_transform(self.head, Tf::at(0.0, 45.0 - drop, 0.0));
        ctx.set_transform(self.body, Tf::at(0.0, -5.0 - drop, 0.0));
        let hl = Vec2::new(l.x, l.y - drop * 0.5);
        let hr = Vec2::new(r.x, r.y - drop * 0.5);
        ctx.set_transform(self.hands[0], Tf::at(hl.x, hl.y, 0.2));
        ctx.set_transform(self.hands[1], Tf::at(hr.x, hr.y, 0.2));
        for (k, h) in [hl, hr].into_iter().enumerate() {
            let sh = Vec2::new(if k == 0 { -14.0 } else { 14.0 }, 22.0 - drop);
            let d = h - sh;
            let mut tf = Tf::at(sh.x, sh.y, 0.1);
            tf.rot = d.y.atan2(d.x);
            tf.scale = Vec2::new(d.length().max(1.0), 1.0);
            ctx.set_transform(self.arms[k], tf);
        }
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.showing = None;
        self.alpha = 0.0;
        ctx.set_transform(self.root, Tf::at(0.0, -3000.0, z::HUD));
    }
}

/// "1 log split together", "6 logs split together": the shared count's
/// words (never a zero; "together" only with two).
pub fn counted(n: u32, one: &str, many: &str, rest: &str, two: bool) -> String {
    if n == 0 {
        return String::new();
    }
    format!(
        "{n} {}{}{}",
        if n == 1 { one } else { many },
        if rest.is_empty() {
            String::new()
        } else {
            format!(" {rest}")
        },
        if two { " together" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_naturally_and_never_show_zero() {
        assert_eq!(counted(0, "log", "logs", "split", true), "");
        assert_eq!(
            counted(1, "log", "logs", "split", true),
            "1 log split together"
        );
        assert_eq!(counted(6, "log", "logs", "split", false), "6 logs split");
        assert_eq!(
            counted(12, "rock", "rocks", "steered round", true),
            "12 rocks steered round together"
        );
    }
}
