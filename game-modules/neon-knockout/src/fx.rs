//! What the players see of their pads: the sound pads round their own
//! avatar, each showing the sound it plays (atlas.rs), lit when active, and
//! the ripple of a struck one. Before a round, the same instances show
//! each player's **instrument cards** instead (a player who joins mid-song
//! gets their cards while the others play on).
//!
//! **At rest a pad is muted**: an opaque, low-saturation slate pad with a
//! paler rim and its picture faintly drawn on it (pads not in play stay
//! muted and opaque).
//!
//! **Active**, its rim glows in the player's colour and its picture in its
//! own (pitch colours for a melodic voice). In Showtime it charges over two
//! beats (it brightens and a ring closes in on it), is fully lit on its
//! beat, and simply fades again if nobody strikes it (no message).
//!
//! **Struck**, it pops (at most a quarter bigger) and sends out a ring in
//! the player's colour, like sound leaving a speaker.
//!
//! **Cards:** muted until a hand rests on one; then it lights and a ring
//! closes in on it as the hold fills; picked, it glows steadily in the
//! player's colour and pops once.
//!
//! Cheap for the phone: every pad (or card) of every player is one
//! instanced draw (muted), and every glow and closing ring one more, all
//! from one atlas texture. An instance's picture rides in its z scale
//! (assets/shaders/anchors.wgsl). Everything is built once; a round
//! creates nothing.

use dadtainment_sdk::protocol::op;
use dadtainment_sdk::scene3d::*;
use dadtainment_sdk::{Color, Ctx, Node};

use crate::atlas;
use crate::music::rank;
use crate::stage::ring;
use crate::strike::{CARD_RADIUS, CARD_SPOTS, PAD_RADIUS, Pad};

const RIPPLES: usize = 10;
const RIPPLE_LIFE: f32 = 0.55;
/// Pads float this far in front of the body's plane (m), towards the TV,
/// so the body never hides one (and they sit clear of its outline).
const IN_FRONT: f32 = 0.25;
/// The glow and ring sit this far in front of the muted pad (m).
const LIFT: f32 = 0.004;
/// Pads (and cards) per seat, seats.
const PER: usize = 6;
const SEATS: usize = crate::PLAYERS;

fn v4(c: Vec3) -> [f32; 4] {
    [c.x, c.y, c.z, 1.0]
}

fn lin(c: Color, k: f32) -> [f32; 4] {
    let a = c.to_linear_array();
    [a[0] * k, a[1] * k, a[2] * k, 1.0]
}

/// The pitch colours, low to high: red, orange, yellow, green, blue,
/// violet (like children's coloured bells).
const PITCH: [[f32; 3]; 6] = [
    [1.0, 0.36, 0.3],
    [1.0, 0.62, 0.22],
    [1.0, 0.88, 0.28],
    [0.45, 0.92, 0.35],
    [0.35, 0.65, 1.0],
    [0.74, 0.48, 1.0],
];

/// How a pad looks: its glow (0: muted, only the slate pad), the closing
/// ring's scale (0: none) and the pad's own scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub glow: f32,
    pub charge: f32,
    pub scale: f32,
}

/// At rest: muted.
pub const REST: Glow = Glow {
    glow: 0.0,
    charge: 0.0,
    scale: 1.0,
};

/// A pad's look at time `t`: lit for `lit_at` (charging over `charge`
/// seconds before it, held `late` after), struck at `struck_at`, and a
/// steady `hint` (a call's echo) under all of it.
pub fn glow(
    t: f32,
    lit_at: Option<f32>,
    struck_at: Option<f32>,
    charge: f32,
    late: f32,
    hint: f32,
) -> Glow {
    if let Some(s) = struck_at.filter(|&s| t >= s) {
        // A pop, fading back.
        let k = ((t - s) / 0.45).clamp(0.0, 1.0);
        let pulse = (k * std::f32::consts::PI).sin() * (1.0 - k);
        return Glow {
            glow: (1.0 - k * k).max(hint),
            charge: 0.0,
            scale: 1.0 + 0.25 * pulse,
        };
    }
    let rest = Glow { glow: hint, ..REST };
    let Some(at) = lit_at.filter(|&a| a - t <= charge) else {
        return rest;
    };
    let k = 1.0 - ((at - t) / charge).clamp(0.0, 1.0);
    if t <= at {
        // Charging: brighter, and the ring closes in onto it.
        return Glow {
            glow: (0.15 + 0.75 * k * k).max(hint),
            charge: 1.0 + 0.8 * (1.0 - k),
            scale: 1.0,
        };
    }
    // Lit, waiting a moment for a late strike, then fading again.
    let hold = 1.0 - ((t - at - late) / 0.4).clamp(0.0, 1.0);
    Glow {
        glow: (0.9 * hold).max(hint),
        charge: if hold < 1.0 { 0.0 } else { 1.0 },
        scale: 1.0,
    }
}

/// A card's look: picked (steady, a pop at `picked_at`), held (lighting
/// up as the hold fills, a ring closing in), or muted.
pub fn card_glow(t: f32, chosen: bool, picked_at: Option<f32>, hold: Option<f32>) -> Glow {
    let pop = picked_at.map_or(0.0, |p| {
        let k = ((t - p) / 0.5).clamp(0.0, 1.0);
        (k * std::f32::consts::PI).sin() * (1.0 - k)
    });
    match (chosen, hold) {
        (_, Some(h)) if !chosen || h < 1.0 => Glow {
            glow: 0.35 + 0.55 * h,
            charge: 1.0 + 0.9 * (1.0 - h),
            scale: 1.0 + 0.06 * h,
        },
        (true, _) => Glow {
            glow: 0.95,
            charge: 0.0,
            scale: 1.08 + 0.3 * pop,
        },
        _ => REST,
    }
}

/// The z scale that carries a pad's picture: the seat and atlas cell, and
/// (for a glow) its brightness as the fraction.
pub fn code(seat: usize, cell: usize, level: f32) -> f32 {
    (seat * 64 + cell) as f32 + 0.02 + 0.96 * level.clamp(0.0, 1.0)
}

/// One pad of one player.
#[derive(Clone, Copy, Default)]
struct PadState {
    lit_at: Option<f32>,
    struck_at: Option<f32>,
    hint_at: Option<f32>,
}

/// A seat's cards, while they choose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cards {
    pub chosen: Option<usize>,
    pub picked_at: Option<f32>,
    /// The card a hand is on and the hold's progress (0..1).
    pub hold: Option<(usize, f32)>,
}

/// Every seat's pads.
pub struct Pads {
    muted: Node,
    lit: Node,
    /// Instances: muted pads (seat * 6 + pad), then glows and closing
    /// rings (the same index, then + 12).
    muted_items: Vec<Tf3>,
    lit_items: Vec<Tf3>,
    states: [[PadState; PER]; SEATS],
    /// Each seat's voice (its pictures).
    voices: [usize; SEATS],
    /// A seat choosing shows its cards instead of its pads.
    cards: [Option<Cards>; SEATS],
    /// Smoothed placement per seat: shoulders' middle and torso (m).
    place: [Option<(Vec3, f32)>; SEATS],
}

fn hidden() -> Tf3 {
    Tf3::IDENTITY.scaled(0.0)
}

impl Pads {
    pub fn new(ctx: &mut Ctx, colors: [Color; SEATS]) -> Pads {
        let tex = ctx.texture_rgba(atlas::SIZE as u32, atlas::SIZE as u32, &atlas::build(), 0);
        let mut params = vec![[0.0; 4]; 16];
        for (i, p) in PITCH.iter().enumerate() {
            params[1 + i] = lin(Color::srgb(p[0], p[1], p[2]), 1.0);
        }
        for (i, c) in colors.iter().enumerate() {
            params[8 + i] = lin(
                dadtainment_sdk::mix(*c, Color::srgb(1.0, 0.92, 0.8), 0.3),
                2.2,
            );
        }
        params[12] = lin(Color::srgb(0.13, 0.135, 0.16), 1.0);
        params[13] = lin(Color::srgb(0.3, 0.3, 0.34), 1.0);
        params[14] = lin(Color::srgb(0.6, 0.6, 0.64), 1.0);
        params[15] = lin(Color::srgb(1.0, 0.85, 0.65), 1.0);
        let quad = ctx.mesh3d(&Mesh3::quad(2.0, 2.0));
        let muted_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Mask(0.5),
            vertex: true,
            double_sided: true,
            fog: false,
            params: &params,
            textures: [tex, TexId::NONE, TexId::NONE, TexId::NONE],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/anchors.wgsl"))
        });
        params[0] = [1.0, 0.0, 0.0, 0.0];
        let lit_mat = ctx.shader_material(&ShaderMat {
            alpha: Alpha::Premultiplied,
            vertex: true,
            double_sided: true,
            depth_write: false,
            fog: false,
            params: &params,
            textures: [tex, TexId::NONE, TexId::NONE, TexId::NONE],
            ..ShaderMat::new(ShaderSrc::Asset("shaders/anchors.wgsl"))
        });
        let muted_items = vec![hidden(); SEATS * PER];
        let lit_items = vec![hidden(); 2 * SEATS * PER];
        let flags = op::NODEF_VISIBLE | op::NODEF_NO_CULL;
        let muted = ctx.instances3d(quad, muted_mat, None, &muted_items, flags, 1);
        let lit = ctx.instances3d(quad, lit_mat, None, &lit_items, flags, 1);
        Pads {
            muted,
            lit,
            muted_items,
            lit_items,
            states: [[PadState::default(); PER]; SEATS],
            voices: [0; SEATS],
            cards: [None; SEATS],
            place: [None; SEATS],
        }
    }

    /// `slot` plays `voice` (its pads show it).
    pub fn voice(&mut self, slot: usize, voice: usize) {
        self.voices[slot] = voice;
    }

    /// `slot` is choosing (its cards show, as given), or not (its pads).
    pub fn cards(&mut self, slot: usize, cards: Option<Cards>) {
        self.cards[slot] = cards;
    }

    /// Lights `pad` of `slot` for time `at`.
    pub fn light(&mut self, slot: usize, pad: Pad, at: f32) {
        let s = &mut self.states[slot][pad.index()];
        s.lit_at = Some(at);
        s.struck_at = None;
    }

    /// `pad` of `slot` was struck at time `t`.
    pub fn struck(&mut self, slot: usize, pad: Pad, t: f32) {
        self.states[slot][pad.index()].struck_at = Some(t);
    }

    /// `pad` of `slot` blinks with a note of the band's call at `t`.
    pub fn echo(&mut self, slot: usize, pad: Pad, t: f32) {
        self.states[slot][pad.index()].hint_at = Some(t);
    }

    /// Back to rest (between screens).
    pub fn rest(&mut self) {
        self.states = [[PadState::default(); PER]; SEATS];
    }

    /// The smoothed placement of `slot`'s body (for labels and ripples).
    pub fn placement(&self, slot: usize) -> Option<(Vec3, f32)> {
        self.place[slot]
    }

    /// Where a point of the body's frame (torso lengths) floats in the
    /// world, for a body placed at (shoulders' middle, torso length): in
    /// front of it.
    pub fn world_at(body: (Vec3, f32), spot: dadtainment_sdk::Vec2) -> Vec3 {
        let (c, torso) = body;
        c + Vec3::new(spot.x * torso, spot.y * torso, IN_FRONT)
    }

    pub fn world(body: (Vec3, f32), pad: Pad) -> Vec3 {
        Self::world_at(body, pad.spot())
    }

    /// Every frame: each seat's pads (or cards) round its body (None: not
    /// playing, hidden), lit and struck by time `t` (the cards by `now`).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        ctx: &mut Ctx,
        bodies: [Option<(Vec3, f32)>; SEATS],
        t: f32,
        now: f32,
        charge: f32,
        late: f32,
        dt: f32,
    ) {
        for slot in 0..SEATS {
            // The placement eases after the body: steady pads, no jitter.
            let place = match (bodies[slot], self.place[slot]) {
                (Some(b), Some(p)) => {
                    let k = 1.0 - (-dt / 0.15).exp();
                    Some((p.0.lerp(b.0, k), p.1 + (b.1 - p.1) * k))
                }
                (b, _) => b,
            };
            self.place[slot] = place;
            for k in 0..PER {
                let i = slot * PER + k;
                let (glow_i, ring_i) = (i, SEATS * PER + i);
                let Some(body) = place else {
                    self.muted_items[i] = hidden();
                    self.lit_items[glow_i] = hidden();
                    self.lit_items[ring_i] = hidden();
                    continue;
                };
                let (g, cell, ring_shape, pos, size) = if let Some(c) = self.cards[slot] {
                    let hold = c.hold.filter(|h| h.0 == k).map(|h| h.1);
                    let chosen = c.chosen == Some(k);
                    let g = card_glow(now, chosen, if chosen { c.picked_at } else { None }, hold);
                    (
                        g,
                        atlas::card_cell(k),
                        atlas::Shape::Round,
                        Self::world_at(body, CARD_SPOTS[k]),
                        CARD_RADIUS * body.1 * g.scale,
                    )
                } else {
                    let pad = Pad::ALL[k];
                    let s = &mut self.states[slot][k];
                    // A struck or long-past pad rests again.
                    if s.struck_at.is_some_and(|a| t - a > 0.6 || t < a - 5.0)
                        || s.lit_at.is_some_and(|a| t - a > late + 0.5)
                    {
                        s.lit_at = None;
                        s.struck_at = None;
                    }
                    // A call's note: a short soft blink.
                    let hint = s.hint_at.map_or(0.0, |h| {
                        if t >= h {
                            (0.55 * (1.0 - (t - h) / 0.4)).max(0.0)
                        } else {
                            0.0
                        }
                    });
                    if s.hint_at.is_some_and(|h| t - h > 0.5 || t < h - 5.0) {
                        s.hint_at = None;
                    }
                    let g = glow(t, s.lit_at, s.struck_at, charge, late, hint);
                    let r = rank(pad);
                    (
                        g,
                        atlas::cell(self.voices[slot], r),
                        atlas::shape(r),
                        Self::world(body, pad),
                        PAD_RADIUS * body.1 * g.scale,
                    )
                };
                let tf =
                    |at: Vec3, s: f32, code: f32| Tf3::at_v(at).scaled_xyz(Vec3::new(s, s, code));
                self.muted_items[i] = tf(pos, size, code(0, cell, 0.0));
                let level = g.glow.max(if g.charge > 0.0 { 0.3 } else { 0.0 });
                self.lit_items[glow_i] = if level > 0.01 {
                    tf(pos + Vec3::Z * LIFT, size, code(slot, cell, level))
                } else {
                    hidden()
                };
                self.lit_items[ring_i] = if g.charge > 0.0 {
                    tf(
                        pos + Vec3::Z * LIFT * 2.0,
                        size * g.charge,
                        code(slot, atlas::ring_cell(ring_shape), 0.7),
                    )
                } else {
                    hidden()
                };
            }
        }
        ctx.set_instances3d(self.muted, 0, &self.muted_items);
        ctx.set_instances3d(self.lit, 0, &self.lit_items);
    }
}

// ---- ripples ----------------------------------------------------------------

fn additive(ctx: &mut Ctx) -> MaterialId {
    ctx.material3d(&Pbr {
        base: Color::BLACK,
        unlit: true,
        alpha: Alpha::Add,
        fog: false,
        double_sided: true,
        ..Pbr::default()
    })
}

struct Ripple {
    node: Node,
    mat: MaterialId,
    start: f32,
    at: Vec3,
    size: f32,
    color: Vec3,
    grow: f32,
}

/// A pool of rings: a struck pad sends one out, like sound leaving a
/// speaker cone; a big hit or a pick sends a bigger one.
pub struct Ripples {
    pool: Vec<Ripple>,
    next: usize,
}

impl Ripples {
    pub fn new(ctx: &mut Ctx) -> Ripples {
        let mut m = Mesh3::new();
        ring(
            &mut m,
            Vec3::ZERO,
            0.88,
            1.0,
            40,
            Color::WHITE,
            Color::linear_rgba(0.3, 0.3, 0.3, 1.0),
        );
        let mesh = ctx.mesh3d(&m);
        let pool = (0..RIPPLES)
            .map(|_| {
                let mat = additive(ctx);
                let node = ctx.spawn3d_with(Some(mesh), Some(mat), None, Tf3::IDENTITY, 0, 1);
                Ripple {
                    node,
                    mat,
                    start: -100.0,
                    at: Vec3::ZERO,
                    size: 0.0,
                    color: Vec3::ZERO,
                    grow: 1.0,
                }
            })
            .collect();
        Ripples { pool, next: 0 }
    }

    /// A ring from `at` (a pad of radius `size`, m) in `color`, at time `t`;
    /// `big` grows further.
    pub fn send(&mut self, ctx: &mut Ctx, at: Vec3, size: f32, color: Color, t: f32, big: bool) {
        let r = &mut self.pool[self.next];
        self.next = (self.next + 1) % RIPPLES;
        let c = color.to_linear_array();
        let k = if big { 1.6 } else { 1.0 };
        *r = Ripple {
            start: t,
            at: at + Vec3::Z * 0.02,
            size,
            color: (Vec3::new(c[0], c[1], c[2]) * 1.2 + Vec3::splat(0.2)) * k,
            grow: if big { 2.4 } else { 1.3 },
            ..*r
        };
        ctx.set_visible(r.node, true);
    }

    pub fn update(&mut self, ctx: &mut Ctx, t: f32) {
        for r in &mut self.pool {
            let age = t - r.start;
            if !(0.0..RIPPLE_LIFE).contains(&age) {
                if r.start > -100.0 {
                    r.start = -100.0;
                    ctx.set_visible(r.node, false);
                }
                continue;
            }
            let k = age / RIPPLE_LIFE;
            let ease = 1.0 - (1.0 - k) * (1.0 - k);
            ctx.set_transform3d(
                r.node,
                Tf3::at_v(r.at).scaled(r.size * (1.05 + r.grow * ease)),
            );
            ctx.set_params(r.mat, 0, &[v4(r.color * (1.0 - k) * (1.0 - k))]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_rests_muted_charges_lights_on_its_beat_and_fades_again() {
        let at = 10.0;
        let (charge, late) = (1.2, 0.35);
        assert_eq!(glow(8.0, Some(at), None, charge, late, 0.0), REST);
        let half = glow(9.5, Some(at), None, charge, late, 0.0);
        let full = glow(10.0, Some(at), None, charge, late, 0.0);
        assert!(half.glow > 0.0 && half.glow < full.glow && half.charge > full.charge);
        assert_eq!(full.charge, 1.0);
        // Missed: it simply fades again (no message).
        let after = glow(11.0, Some(at), None, charge, late, 0.0);
        assert_eq!(after.glow, 0.0);
        assert_eq!(after.charge, 0.0);
        // Struck: a pop (at most a quarter bigger), then muted.
        let pulse = (0..50)
            .map(|i| {
                glow(
                    10.0 + i as f32 * 0.01,
                    Some(at),
                    Some(10.0),
                    charge,
                    late,
                    0.0,
                )
                .scale
            })
            .fold(0.0, f32::max);
        assert!(pulse > 1.05 && pulse <= 1.25);
        assert_eq!(
            glow(10.6, Some(at), Some(10.0), charge, late, 0.0).glow,
            0.0
        );
        // A call's echo stays under it all.
        assert_eq!(glow(3.0, None, None, charge, late, 0.5).glow, 0.5);
    }

    #[test]
    fn a_card_lights_as_the_hold_fills_and_stays_lit_when_picked() {
        assert_eq!(card_glow(0.0, false, None, None), REST);
        let a = card_glow(0.0, false, None, Some(0.2));
        let b = card_glow(0.0, false, None, Some(0.8));
        assert!(b.glow > a.glow && b.charge < a.charge && a.charge > 1.0);
        let picked = card_glow(5.0, true, Some(1.0), None);
        assert!(picked.glow > 0.9 && picked.charge == 0.0);
        // The pop on picking, at most a third bigger.
        let pop = (0..60)
            .map(|i| card_glow(1.0 + i as f32 * 0.01, true, Some(1.0), None).scale)
            .fold(0.0, f32::max);
        assert!(pop > 1.15 && pop < 1.45, "{pop}");
    }

    #[test]
    fn a_picture_code_survives_the_trip_through_the_shader() {
        // What anchors.wgsl does: floor -> seat * 64 + cell, fract -> level.
        for seat in 0..SEATS {
            for cell in [
                0,
                13,
                atlas::RING - 1,
                atlas::ring_cell(atlas::Shape::Square),
            ] {
                for level in [0.0, 0.3, 1.0] {
                    let c = code(seat, cell, level);
                    let id = c.floor() as usize;
                    assert_eq!((id / 64, id % 64), (seat, cell));
                    assert!((c.fract() - (0.02 + 0.96 * level)).abs() < 1e-3);
                }
            }
        }
        // Every cell fits the shader's 64 per seat, and the shader's
        // constants match the atlas.
        assert!(atlas::CELLS < 64);
        let wgsl = include_str!("../assets/shaders/anchors.wgsl");
        assert!(wgsl.contains(&format!("const PADS: f32 = {}.0;", atlas::PADS)));
        assert!(wgsl.contains(&format!("const RING: f32 = {}.0;", atlas::RING)));
    }
}
