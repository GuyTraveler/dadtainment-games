//! The driver card: a small plate at the bottom
//! left of a player's half with a figure doing the move that would help
//! right now, and its words. It reacts to what the child is doing (lib.rs
//! picks the move); it never shows on a timer.

use crate::text::{Align, Label, Weight};
use dadtainment_sdk::ui::z;
use dadtainment_sdk::{Color, Ctx, Node, Shape, Tf, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    /// Arms out wide: the drum spins up.
    Wide,
    /// A scoop: the flipper fires.
    Scoop,
    /// Both hands up, then down: the hammer slams.
    Slam,
    /// Turn the body (the sign: which way to turn).
    Turn(i8),
    March,
    Brace,
    /// A hug: the grabber's forks and clamp.
    Hug,
}

impl Hint {
    pub fn words(self) -> &'static str {
        match self {
            Hint::Wide => "ARMS WIDE: SPIN UP",
            Hint::Scoop => "SCOOP UP: FLIP",
            Hint::Slam => "HANDS UP, THEN SLAM",
            Hint::Turn(_) => "TURN TO STEER",
            Hint::March => "MARCH TO DRIVE",
            Hint::Brace => "SQUAT TO BRACE",
            Hint::Hug => "HUG TO GRAB",
        }
    }
}

pub const SIZE: Vec2 = Vec2::new(240.0, 290.0);

/// The figure's moves loop over this long, drawn as FRAMES pre-built
/// meshes (built once: no new mesh per frame).
const LOOP: f32 = 1.6;
const FRAMES: usize = 20;
const HINTS: [Hint; 8] = [
    Hint::Wide,
    Hint::Scoop,
    Hint::Slam,
    Hint::Turn(-1),
    Hint::Turn(1),
    Hint::March,
    Hint::Brace,
    Hint::Hug,
];

pub struct Card {
    plate: Node,
    fig: Node,
    frames: Vec<Vec<dadtainment_sdk::MeshId>>,
    words: Label,
    pub centre: Vec2,
    team: Color,
    shown: Option<Hint>,
    /// How long the current hint has shown (for its motion).
    t: f32,
}

impl Card {
    pub fn spawn(ctx: &mut Ctx, centre: Vec2, team: Color, who: &str) -> (Card, Label) {
        let plate_c = Color::srgba(0.035, 0.037, 0.045, 0.8);
        let mut s = Shape::new();
        s.rounded_rect(centre, SIZE, 4.0, plate_c, plate_c);
        s.rounded_rect(
            centre + Vec2::new(-SIZE.x * 0.5 + 3.0, 0.0),
            Vec2::new(4.0, SIZE.y - 10.0),
            1.0,
            team,
            team,
        );
        let pm = ctx.mesh(&s, false);
        let plate = ctx.spawn_mesh(pm, None, Tf::at(0.0, 0.0, z::HUD - 2.0));
        let fig = ctx.spawn_mesh(pm, None, Tf::at(0.0, 0.0, z::HUD - 1.0));
        let words = Label::spawn(
            ctx,
            "",
            30.0,
            Weight::Bold,
            Color::srgba(0.93, 0.91, 0.87, 0.95),
            Align::Centre,
            None,
            Tf::at(centre.x, centre.y - SIZE.y * 0.5 + 26.0, z::HUD),
        );
        let title = Label::spawn(
            ctx,
            who,
            22.0,
            Weight::Medium,
            dadtainment_sdk::mix(team, Color::WHITE, 0.35),
            Align::Centre,
            None,
            Tf::at(centre.x, centre.y + SIZE.y * 0.5 - 22.0, z::HUD),
        );
        let frames = HINTS
            .iter()
            .map(|&h| {
                (0..FRAMES)
                    .map(|f| {
                        ctx.mesh(
                            &figure(
                                centre + Vec2::new(0.0, 6.0),
                                h,
                                f as f32 / FRAMES as f32 * LOOP,
                                team,
                            ),
                            false,
                        )
                    })
                    .collect()
            })
            .collect();
        let mut c = Card {
            plate,
            fig,
            frames,
            words,
            centre,
            team,
            shown: None,
            t: 0.0,
        };
        c.show(ctx, None, &title);
        (c, title)
    }

    /// Shows a hint (or none: the card hides).
    pub fn show(&mut self, ctx: &mut Ctx, hint: Option<Hint>, title: &Label) {
        let on = hint.is_some();
        ctx.set_visible(self.plate, on);
        ctx.set_visible(self.fig, on);
        self.words.show(ctx, on);
        title.show(ctx, on);
        if hint != self.shown {
            self.t = 0.0;
            if let Some(h) = hint {
                self.words.set(ctx, h.words());
            }
        }
        self.shown = hint;
    }

    pub fn shown(&self) -> Option<Hint> {
        self.shown
    }

    /// Animates the figure.
    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(h) = self.shown else { return };
        self.t += dt;
        let k = HINTS.iter().position(|&x| x == h).unwrap_or(0);
        let f = ((self.t % LOOP) / LOOP * FRAMES as f32) as usize % FRAMES;
        ctx.set_mesh(self.fig, self.frames[k][f]);
        let _ = self.team;
    }

    pub fn despawn(self, ctx: &mut Ctx, title: Label) {
        ctx.despawn(self.plate);
        ctx.despawn(self.fig);
        self.words.despawn(ctx);
        title.despawn(ctx);
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The figure, front view (as the TV camera sees the driver): limbs as
/// capsules in warm grey, the torso in the team colour.
pub fn figure(c: Vec2, h: Hint, t: f32, team: Color) -> Shape {
    let col = Color::srgba(0.88, 0.87, 0.84, 0.95);
    let mut s = Shape::new();
    let k = 0.85;
    let j = |x: f32, y: f32| c + Vec2::new(x, y) * k;
    let (mut sw, mut hw, mut shift) = (30.0f32, 17.0f32, 0.0f32);
    let (mut hip_y, mut knee_out) = (-4.0f32, 0.0f32);
    let mut march = 0.0f32;
    let mut arrow_turn = 0.0f32;
    // Arms: (elbow, wrist) offsets from the shoulders, left then right.
    let mut arms = [
        (Vec2::new(-6.0, -34.0), Vec2::new(-4.0, -66.0)),
        (Vec2::new(6.0, -34.0), Vec2::new(4.0, -66.0)),
    ];
    match h {
        Hint::Wide => {
            let k = smooth((t % LOOP) / 0.5) * (1.0 - smooth((t % LOOP - 1.3) / 0.3));
            for (a, sx) in arms.iter_mut().zip([-1.0f32, 1.0]) {
                *a = (
                    Vec2::new(sx * (6.0 + 26.0 * k), -34.0 + 34.0 * k),
                    Vec2::new(sx * (4.0 + 62.0 * k), -66.0 + 68.0 * k),
                );
            }
        }
        Hint::Scoop => {
            // Both hands low together, then swept up.
            let p = t % LOOP;
            let k = smooth((p - 0.5) / 0.4) * (1.0 - smooth((p - 1.3) / 0.3));
            for (a, sx) in arms.iter_mut().zip([-1.0f32, 1.0]) {
                let low_e = Vec2::new(sx * 12.0, -30.0);
                let low_w = Vec2::new(sx * 6.0, -62.0);
                let up_e = Vec2::new(sx * 14.0, 26.0);
                let up_w = Vec2::new(sx * 10.0, 58.0);
                *a = (low_e.lerp(up_e, k), low_w.lerp(up_w, k));
            }
            hip_y = -4.0 - 14.0 * (1.0 - k);
        }
        Hint::Slam => {
            // Hands up over the head, then down together.
            let p = t % LOOP;
            let up = smooth(p / 0.45) * (1.0 - smooth((p - 0.95) / 0.25));
            for (a, sx) in arms.iter_mut().zip([-1.0f32, 1.0]) {
                *a = (
                    Vec2::new(sx * 6.0, -34.0).lerp(Vec2::new(sx * 14.0, 34.0), up),
                    Vec2::new(sx * 4.0, -66.0).lerp(Vec2::new(sx * 10.0, 68.0), up),
                );
            }
        }
        Hint::Turn(dir) => {
            let d = dir as f32;
            let k = (t / LOOP * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            sw = 30.0 * (1.0 - 0.45 * k);
            hw = 17.0 * (1.0 - 0.3 * k);
            shift = 10.0 * k * d;
            arrow_turn = d;
            march = (t / LOOP * 2.0 * std::f32::consts::TAU).sin() * 0.5;
        }
        Hint::March => march = (t / LOOP * 2.0 * std::f32::consts::TAU).sin(),
        Hint::Hug => {
            // Arms open wide, then close round the chest.
            let p = t % LOOP;
            let k = smooth((p - 0.4) / 0.4) * (1.0 - smooth((p - 1.3) / 0.3));
            for (a, sx) in arms.iter_mut().zip([-1.0f32, 1.0]) {
                let open_e = Vec2::new(sx * 30.0, 4.0);
                let open_w = Vec2::new(sx * 60.0, 6.0);
                let shut_e = Vec2::new(sx * 18.0, -18.0);
                let shut_w = Vec2::new(-sx * 18.0, -14.0);
                *a = (open_e.lerp(shut_e, k), open_w.lerp(shut_w, k));
            }
        }
        Hint::Brace => {
            let k = smooth((t % LOOP) / 0.4) * (1.0 - smooth((t % LOOP - 1.3) / 0.3));
            hip_y = -4.0 - 34.0 * k;
            knee_out = 12.0 * k;
            for (a, sx) in arms.iter_mut().zip([-1.0f32, 1.0]) {
                *a = (Vec2::new(sx * 16.0, -20.0), Vec2::new(sx * 10.0, -36.0));
            }
        }
    }
    let drop = hip_y + 4.0;
    let neck = j(shift * 0.6, 62.0 + drop);
    let ls = j(-sw + shift, 56.0 + drop);
    let rs = j(sw + shift, 56.0 + drop);
    let lh = j(-hw, hip_y);
    let rh = j(hw, hip_y);
    let le = ls + arms[0].0 * k;
    let lw = ls + arms[0].1 * k;
    let re = rs + arms[1].0 * k;
    let rw = rs + arms[1].1 * k;
    let lk = j(
        -hw - 2.0 - knee_out,
        -50.0 + 14.0 * march.max(0.0) + drop * 0.4,
    );
    let rk = j(
        hw + 2.0 + knee_out,
        -50.0 + 14.0 * (-march).max(0.0) + drop * 0.4,
    );
    let la = j(-hw - 3.0, -96.0 + 16.0 * march.max(0.0));
    let ra = j(hw + 3.0, -96.0 + 16.0 * (-march).max(0.0));
    s.quad([ls, rs, rh, lh], [team, team, team, team]);
    for (a, b) in [
        (ls, rs),
        (lh, rh),
        (ls, lh),
        (rs, rh),
        (ls, le),
        (le, lw),
        (rs, re),
        (re, rw),
        (lh, lk),
        (lk, la),
        (rh, rk),
        (rk, ra),
    ] {
        s.capsule(a, b, 10.0 * k, col);
    }
    s.capsule(neck, j(shift * 0.8, 72.0 + drop), 9.0 * k, col);
    s.circle(j(shift, 88.0 + drop), 15.0 * k, col);
    if arrow_turn != 0.0 {
        let cen = j(shift, 88.0 + drop);
        for i in 0..8 {
            let a0 = 0.55 + i as f32 * 0.24;
            let a1 = a0 + 0.24;
            let p0 = cen + Vec2::new(a0.cos() * 46.0 * arrow_turn, a0.sin() * 22.0 + 6.0) * k;
            let p1 = cen + Vec2::new(a1.cos() * 46.0 * arrow_turn, a1.sin() * 22.0 + 6.0) * k;
            s.capsule(p0, p1, 4.0, team);
        }
        let tip = cen
            + Vec2::new(
                0.55f32.cos() * 46.0 * arrow_turn,
                0.55f32.sin() * 22.0 + 6.0,
            ) * k;
        s.poly(
            &[
                tip + Vec2::new(8.0 * arrow_turn, -10.0),
                tip + Vec2::new(-10.0 * arrow_turn, -4.0),
                tip + Vec2::new(2.0 * arrow_turn, 10.0),
            ],
            team,
        );
    }
    s
}
