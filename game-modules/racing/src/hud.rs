//! The 2D layer: each view's lap counter, the player's colour chip with
//! their ride, the cue line (one toast at a time, in the player's own
//! half), the racing-line cue at the bottom (TURN IN / APEX / EXIT), the
//! start lights panel and the finish card.
//!
//! Every word is about the player's own race: no positions, no order, no
//! gaps, nothing compared.

use dadtainment_sdk::ui::z;
use dadtainment_sdk::{Color, Ctx, MeshId, Node, Shape, Tf, Vec2};

pub fn cream() -> Color {
    Color::srgb(0.96, 0.95, 0.92)
}
pub fn amber() -> Color {
    Color::srgb(1.0, 0.78, 0.25)
}
pub fn plate() -> Color {
    Color::srgba(0.03, 0.035, 0.04, 0.82)
}
pub fn team(slot: usize) -> Color {
    match slot {
        0 => Color::srgb(1.0, 0.33, 0.33),
        _ => Color::srgb(0.38, 0.6, 1.0),
    }
}

/// A rounded plate mesh of a size and colour (made once per size).
pub fn plate_mesh(ctx: &mut Ctx, size: Vec2, color: Color, radius: f32) -> MeshId {
    let mut s = Shape::new();
    s.rounded_rect(Vec2::ZERO, size, radius, color, color);
    ctx.mesh(&s, false)
}

/// A rounded plate with an outline in a colour.
pub fn framed_mesh(ctx: &mut Ctx, size: Vec2, fill: Color, edge: Color) -> MeshId {
    let mut s = Shape::new();
    s.rounded_rect(Vec2::ZERO, size + Vec2::splat(6.0), 12.0, edge, edge);
    s.rounded_rect(Vec2::ZERO, size, 10.0, fill, fill);
    ctx.mesh(&s, false)
}

/// One view's rectangle on the 2D field (centre and size).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub centre: Vec2,
    pub size: Vec2,
}

impl View {
    pub fn top(&self) -> f32 {
        self.centre.y + self.size.y / 2.0
    }
    pub fn bottom(&self) -> f32 {
        self.centre.y - self.size.y / 2.0
    }
    pub fn left(&self) -> f32 {
        self.centre.x - self.size.x / 2.0
    }
    pub fn right(&self) -> f32 {
        self.centre.x + self.size.x / 2.0
    }
}

/// A toast: big words in a colour, a life, an optional small line.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub color: Color,
    pub size: f32,
    pub life: f32,
    pub sub: Option<String>,
    /// Lower priority toasts are dropped when the queue is busy.
    pub minor: bool,
}

#[derive(Default)]
struct Showing {
    nodes: Vec<Node>,
    age: f32,
    life: f32,
    size: f32,
    base: Vec2,
}

/// One view's HUD.
pub struct Panel {
    pub view: View,
    pub slot: usize,
    lap: Node,
    lap_plate: Node,
    lap_text: String,
    fresh: u8,
    chip: Node,
    chip_plate: Node,
    queue: Vec<Toast>,
    showing: Option<Showing>,
    mark: Option<(Node, Node, f32)>,
}

impl Panel {
    pub fn new(ctx: &mut Ctx, view: View, slot: usize, ride: &str) -> Panel {
        // Top left: the lap pill, the colour chip under it (clear of the
        // core's chip, top right, and its seat marks along the bottom).
        let lap_pos = Vec2::new(view.left() + 60.0 + 115.0, view.top() - 60.0);
        let pm = plate_mesh(ctx, Vec2::new(230.0, 62.0), plate(), 12.0);
        let lap_plate = ctx.spawn_mesh(pm, None, Tf::at(lap_pos.x, lap_pos.y, z::HUD));
        let lap = ctx.spawn_text(
            "LAP 1",
            40.0,
            cream(),
            0.0,
            None,
            Tf::at(lap_pos.x, lap_pos.y - 2.0, z::HUD + 1.0),
        );
        let chip_text = format!(
            "{}  \u{b7}  {}",
            dadtainment_sdk::ui::player_name(slot).to_uppercase(),
            ride
        );
        let w = 34.0 + chip_text.len() as f32 * 17.0;
        let chip_pos = Vec2::new(view.left() + 60.0 + w / 2.0, view.top() - 128.0);
        let cm = framed_mesh(ctx, Vec2::new(w, 50.0), plate(), team(slot));
        let chip_plate = ctx.spawn_mesh(cm, None, Tf::at(chip_pos.x, chip_pos.y, z::HUD));
        let chip = ctx.spawn_text(
            &chip_text,
            30.0,
            team(slot),
            0.0,
            None,
            Tf::at(chip_pos.x, chip_pos.y - 1.0, z::HUD + 1.0),
        );
        Panel {
            view,
            slot,
            lap,
            lap_plate,
            lap_text: "LAP 1".to_string(),
            fresh: 3,
            chip,
            chip_plate,
            queue: Vec::new(),
            showing: None,
            mark: None,
        }
    }

    pub fn set_lap(&mut self, ctx: &mut Ctx, text: &str) {
        // (Sent again over the first frames: a change in the frame the
        // text was spawned can be lost.)
        if self.lap_text != text || self.fresh > 0 {
            self.fresh = self.fresh.saturating_sub(1);
            self.lap_text = text.to_string();
            ctx.set_text(self.lap, text);
        }
    }

    pub fn show_lap(&mut self, ctx: &mut Ctx, on: bool) {
        ctx.set_visible(self.lap, on);
        ctx.set_visible(self.lap_plate, on);
    }

    pub fn toast(&mut self, t: Toast) {
        if t.minor
            && (self.queue.len() >= 1
                || self.showing.as_ref().is_some_and(|s| s.age < s.life * 0.6))
        {
            return;
        }
        if self.queue.len() < 4 {
            self.queue.push(t);
        }
    }

    pub fn clear_toasts(&mut self, ctx: &mut Ctx) {
        self.queue.clear();
        if let Some(s) = self.showing.take() {
            for n in s.nodes {
                ctx.despawn(n);
            }
        }
    }

    /// The racing-line cue at the bottom (TURN IN / APEX / EXIT).
    pub fn mark(&mut self, ctx: &mut Ctx, text: &str, color: Color) {
        if let Some((a, b, _)) = self.mark.take() {
            ctx.despawn(a);
            ctx.despawn(b);
        }
        let pos = Vec2::new(self.view.centre.x, self.view.bottom() + 150.0);
        let w = 60.0 + text.len() as f32 * 22.0;
        let pm = plate_mesh(ctx, Vec2::new(w, 64.0), plate(), 12.0);
        let p = ctx.spawn_mesh(pm, None, Tf::at(pos.x, pos.y, z::HUD));
        let t = ctx.spawn_text(
            text,
            40.0,
            color,
            0.0,
            None,
            Tf::at(pos.x, pos.y - 2.0, z::HUD + 1.0),
        );
        // (Gone as the kart reaches the chevrons: the cue comes about
        // 0.8 s ahead of them.)
        self.mark = Some((p, t, 0.85));
    }

    pub fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some((a, b, life)) = self.mark.as_mut() {
            *life -= dt;
            if *life <= 0.0 {
                ctx.despawn(*a);
                ctx.despawn(*b);
                self.mark = None;
            }
        }
        if let Some(s) = self.showing.as_mut() {
            s.age += dt;
            // In with a small rise and grow, out with a fade upward.
            let k_in = (s.age / 0.18).min(1.0);
            let scale = 0.82 + 0.18 * (1.0 - (1.0 - k_in).powi(3));
            let out = ((s.age - (s.life - 0.3)) / 0.3).clamp(0.0, 1.0);
            let y = s.base.y + 10.0 * out;
            for (k, n) in s.nodes.iter().enumerate() {
                let dy = if k == 0 { 0.0 } else { -s.size * 0.62 };
                ctx.set_transform(
                    *n,
                    Tf::at(s.base.x, y + dy, z::HUD + 2.0).scaled(scale * (1.0 - 0.15 * out)),
                );
            }
            if s.age >= s.life {
                let s = self.showing.take().unwrap();
                for n in s.nodes {
                    ctx.despawn(n);
                }
            }
        }
        if self.showing.is_none() && !self.queue.is_empty() {
            let t = self.queue.remove(0);
            let base = Vec2::new(
                self.view.centre.x,
                self.view.centre.y + self.view.size.y * 0.24,
            );
            let mut nodes = vec![ctx.spawn_text(
                &t.text,
                t.size,
                t.color,
                t.size * 0.08,
                None,
                Tf::at(base.x, base.y, z::HUD + 2.0),
            )];
            if let Some(sub) = &t.sub {
                nodes.push(ctx.spawn_text(
                    sub,
                    t.size * 0.42,
                    cream(),
                    t.size * 0.03,
                    None,
                    Tf::at(base.x, base.y - t.size * 0.62, z::HUD + 2.0),
                ));
            }
            self.showing = Some(Showing {
                nodes,
                age: 0.0,
                life: t.life,
                size: t.size,
                base,
            });
        }
    }

    pub fn despawn(mut self, ctx: &mut Ctx) {
        self.clear_toasts(ctx);
        for n in [self.lap, self.lap_plate, self.chip, self.chip_plate] {
            ctx.despawn(n);
        }
        if let Some((a, b, _)) = self.mark.take() {
            ctx.despawn(a);
            ctx.despawn(b);
        }
    }
}

/// The start lights panel at the top centre: five lamps.
pub struct Lights {
    plate: Node,
    lamps: [Node; 5],
    on: MeshId,
    off: MeshId,
    lit: usize,
}

impl Lights {
    pub fn new(ctx: &mut Ctx, x: f32, y: f32) -> Lights {
        let pm = plate_mesh(
            ctx,
            Vec2::new(370.0, 86.0),
            Color::srgba(0.02, 0.02, 0.025, 0.9),
            16.0,
        );
        let plate = ctx.spawn_mesh(pm, None, Tf::at(x, y, z::HUD));
        let mut s = Shape::new();
        s.circle(Vec2::ZERO, 27.0, Color::srgb(1.0, 0.1, 0.08));
        s.circle(Vec2::new(-7.0, 8.0), 9.0, Color::srgb(1.0, 0.55, 0.5));
        let on = ctx.mesh(&s, false);
        let mut s = Shape::new();
        s.circle(Vec2::ZERO, 27.0, Color::srgb(0.14, 0.06, 0.06));
        let off = ctx.mesh(&s, false);
        let lamps = [0, 1, 2, 3, 4].map(|k| {
            ctx.spawn_mesh(
                off,
                None,
                Tf::at(x - 140.0 + 70.0 * k as f32, y, z::HUD + 1.0),
            )
        });
        Lights {
            plate,
            lamps,
            on,
            off,
            lit: 0,
        }
    }

    pub fn set(&mut self, ctx: &mut Ctx, n: usize) {
        if n == self.lit {
            return;
        }
        self.lit = n;
        for k in 0..5 {
            ctx.set_mesh(self.lamps[k], if k < n { self.on } else { self.off });
        }
    }

    pub fn despawn(self, ctx: &mut Ctx) {
        ctx.despawn(self.plate);
        for l in self.lamps {
            ctx.despawn(l);
        }
    }
}

/// A player's finish card: their colour, then their own highlights.
pub fn finish_card(ctx: &mut Ctx, centre: Vec2, slot: usize, lines: &[String]) -> Vec<Node> {
    let h = 96.0 + lines.len() as f32 * 46.0;
    let m = framed_mesh(ctx, Vec2::new(470.0, h), plate(), team(slot));
    let mut nodes = vec![ctx.spawn_mesh(m, None, Tf::at(centre.x, centre.y, z::HUD + 3.0))];
    let top = centre.y + h / 2.0;
    nodes.push(ctx.spawn_text(
        &dadtainment_sdk::ui::player_name(slot).to_uppercase(),
        50.0,
        team(slot),
        0.0,
        None,
        Tf::at(centre.x, top - 46.0, z::HUD + 4.0),
    ));
    for (k, l) in lines.iter().enumerate() {
        nodes.push(ctx.spawn_text(
            l,
            32.0,
            cream(),
            0.0,
            None,
            Tf::at(centre.x, top - 100.0 - k as f32 * 46.0, z::HUD + 4.0),
        ));
    }
    nodes
}
