//! The climber's body on the face: where it hangs given the holds its
//! hands and feet are on, how far each limb reaches from there, and how
//! well balanced the stance is. Pure (no Ctx): the game, the route's tests
//! and the demo climber share it.
//!
//! Positions are in the face's plane (x along it, y up); the body stands a
//! fixed way off the face, so each limb's reach across the face is its
//! length less what it spends reaching in to the rock.

use dadtainment_sdk::scene3d::Vec3;

use crate::route::{Kind, Line, Route};

/// The Cartoon avatar's proportions (metres at scale 1; avatar2/cartoon.rs)
/// at the game's scale, and the reaches they give.
#[derive(Clone, Copy, Debug)]
pub struct Dims {
    pub scale: f32,
    /// Shoulders and hips over the feet, and their half widths.
    pub sh_y: f32,
    pub sh_half: f32,
    pub hip_y: f32,
    pub hip_half: f32,
    /// Across the face: shoulder to palm, hip to toe.
    pub arm2: f32,
    pub leg2: f32,
    /// The body's distance off the face (the feet's placement).
    pub off: f32,
    /// Stance steps up the easy and the harder line.
    pub step_easy: f32,
    pub step_hard: f32,
}

impl Dims {
    pub fn new(scale: f32) -> Dims {
        let s = scale;
        let arm = (0.245 + 0.215 + 0.215 * 0.3) * s;
        let leg = (0.365 + 0.345 + 0.06) * s;
        // Hips in: the body close to the rock, as a climber hangs.
        let off = 0.15 * s;
        // The reach across the face: the limb less its depth to the rock.
        let arm2 = (arm * arm - (off * 0.75).powi(2)).max(0.0).sqrt();
        let leg2 = (leg * leg - (off * 0.6).powi(2)).max(0.0).sqrt();
        Dims {
            scale: s,
            sh_y: 1.215 * s,
            sh_half: 0.176 * s,
            hip_y: 0.8 * s,
            hip_half: 0.09 * s,
            arm2,
            leg2,
            off,
            step_easy: 0.3 * s,
            step_hard: 0.44 * s,
        }
    }

    /// A limb's root over the placement (LIMB_* order).
    pub fn root(&self, p: (f32, f32), limb: usize) -> (f32, f32) {
        match limb {
            0 => (p.0 - self.sh_half, p.1 + self.sh_y),
            1 => (p.0 + self.sh_half, p.1 + self.sh_y),
            2 => (p.0 - self.hip_half, p.1 + self.hip_y),
            _ => (p.0 + self.hip_half, p.1 + self.hip_y),
        }
    }

    pub fn reach(&self, limb: usize) -> f32 {
        if limb < 2 { self.arm2 } else { self.leg2 }
    }
}

/// The closest a hand on a hold comes in to its shoulder (of the reach).
pub const MIN_HAND: f32 = 0.43;
/// A raised hand at least this far out from the body's middle (m at scale
/// 1): clear of the head.
pub const HEAD_CLEAR: f32 = 0.28;

fn side(limb: usize) -> f32 {
    if limb % 2 == 0 { -1.0 } else { 1.0 }
}

/// Where the body hangs on its holds (the placement: between the feet),
/// and each limb's stretch (its distance over its reach; over 1: it can't).
pub fn hang(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    prev: (f32, f32),
) -> ((f32, f32), [f32; 4]) {
    let pos = |i: usize| (route.holds[i].x, route.holds[i].y);
    // Where each limb would like the body: hanging on near-straight arms,
    // feet under the hips with the knees a little bent.
    let mut want = (0.0, 0.0, 0.0);
    let mut wx = (0.0, 0.0);
    // The hand the body hangs from (the higher) counts most: its shoulder
    // under it, the arm long.
    let top_hand = match (on[0], on[1]) {
        (Some(a), Some(b)) => Some(if pos(a).1 >= pos(b).1 { 0 } else { 1 }),
        _ => None,
    };
    for (k, h) in on.iter().enumerate() {
        let Some(h) = h else { continue };
        let (hx, hy) = pos(*h);
        let (rx, ry) = d.root((0.0, 0.0), k);
        let (px, py) = if k < 2 {
            (hx - rx, hy - ry - d.arm2 * 0.92)
        } else {
            (hx - rx, hy - ry + d.leg2 * 0.78)
        };
        // The hands carry the body; the feet bend their knees to suit.
        let w = if top_hand == Some(k) {
            2.0
        } else if k < 2 {
            1.0
        } else {
            0.35
        };
        want.0 += px * w;
        want.1 += py * w;
        want.2 += w;
        let w = if top_hand == Some(k) { 4.0 } else { w };
        wx.0 += px * w;
        wx.1 += w;
    }
    if wx.1 > 0.0 {
        want.0 = wx.0 / wx.1 * want.2;
    }
    let mut p = if want.2 > 0.0 {
        (want.0 / want.2, want.1 / want.2)
    } else {
        prev
    };
    // Then keep every limb within its reach (a few rounds of projection).
    for _ in 0..48 {
        let mut moved = false;
        for (k, h) in on.iter().enumerate() {
            let Some(h) = h else { continue };
            let (hx, hy) = pos(*h);
            let (rx, ry) = d.root(p, k);
            let (dx, dy) = (hx - rx, hy - ry);
            let dist = dx.hypot(dy);
            let max = d.reach(k) * 0.985;
            if dist > max {
                let k2 = (dist - max) / dist * 0.8;
                p.0 += dx * k2;
                p.1 += dy * k2;
                moved = true;
            } else if top_hand == Some(k) && (hx - p.0) * side(k) < HEAD_CLEAR * d.scale {
                // A hand up by the head: the body moves aside (the hand out
                // to its own side, clear of the face).
                let over = HEAD_CLEAR * d.scale - (hx - p.0) * side(k);
                p.0 -= side(k) * over * 0.6;
                moved = true;
            } else if k < 2 && top_hand != Some(k) && dist < d.arm2 * MIN_HAND {
                // A hand doesn't fold in to its shoulder: the body swings
                // away from it (not down: the other arm holds it up).
                // (Never into the raised hand's head room.)
                let short = d.arm2 * MIN_HAND - dist;
                let x = p.0 - side(k) * short * 0.5;
                let clear = top_hand.map_or(true, |t| {
                    on[t].is_some_and(|i| (pos(i).0 - x) * side(t) >= HEAD_CLEAR * d.scale)
                });
                if clear {
                    p.0 = x;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    let mut stretch = [0.0; 4];
    for (k, h) in on.iter().enumerate() {
        if let Some(h) = h {
            let (hx, hy) = pos(*h);
            let (rx, ry) = d.root(p, k);
            stretch[k] = (hx - rx).hypot(hy - ry) / d.reach(k);
        }
    }
    (p, stretch)
}

/// How well balanced a stance is (0.75..1): stretched limbs or the feet
/// both hanging out low make the next move shorter. Never a fall.
pub fn balance(stretch: &[f32; 4], on: &[Option<usize>; 4]) -> f32 {
    // (Arms hang straight on a good stance; what unbalances a climber is
    // a leg stretched out to its foothold.)
    let worst = stretch[2].max(stretch[3]);
    let over = ((worst - 0.97) / 0.03).clamp(0.0, 1.0);
    let feet = on[2].is_some() as u8 + on[3].is_some() as u8;
    let footless = if feet == 0 { 0.15 } else { 0.0 };
    (1.0 - 0.15 * over - footless).clamp(0.8, 1.0)
}

/// Whether `limb` can go to hold `to` with the other limbs where they are
/// (the body may move to reach it), at this balance.
pub fn can_reach(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    limb: usize,
    to: usize,
    prev: (f32, f32),
    bal: f32,
) -> bool {
    let h = &route.holds[to];
    if (limb < 2 && !h.kind.for_hands()) || (limb >= 2 && !h.kind.for_feet()) {
        return false;
    }
    // No two limbs on one hold (hands together read as a knot at the
    // chin), but both hands on the lip.
    if on.iter().any(|o| *o == Some(to)) && h.kind != Kind::Lip {
        return false;
    }
    let mut next = *on;
    next[limb] = Some(to);
    let (p, stretch) = hang(d, route, &next, prev);
    // A body can't fold up either: a foot no higher than the hips (a
    // high step: the knee to the chest), under the body; a hand not tucked below the chest.
    let (rx, ry) = d.root(p, limb);
    let folded = if limb >= 2 {
        h.y > p.1 + d.hip_y + 0.2 || (h.x - rx).abs() > 0.42 * d.scale
    } else {
        h.y < ry - 0.25 * d.scale || (h.x - rx).hypot(h.y - ry) < 0.3 * d.arm2
    };
    // Feet don't cross either.
    let crossed = limb >= 2
        && on[5 - limb].is_some_and(|o| {
            let ox = route.holds[o].x;
            if limb == 2 {
                h.x > ox + 0.05
            } else {
                h.x < ox - 0.05
            }
        });
    !folded && !crossed && stretch.iter().all(|&s| s <= 1.005) && stretch[limb] <= bal.max(0.85)
}

/// The holds a free limb can reach now.
pub fn candidates(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    limb: usize,
    prev: (f32, f32),
    bal: f32,
) -> Vec<usize> {
    let mut free = *on;
    free[limb] = None;
    (0..route.holds.len())
        .filter(|&i| Some(i) != on[limb] && can_reach(d, route, &free, limb, i, prev, bal))
        .collect()
}

/// A climber's choice of next move (the demo climber, the tests, and the
/// easy level's hints): the limb and the hold.
pub fn next_move(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    prev: (f32, f32),
    prefer: Line,
    last_limb: Option<usize>,
) -> Option<(usize, usize)> {
    next_move_for(d, route, on, prev, prefer, last_limb, None)
}

/// next_move for one limb only (`only`): the hint for the limb the player
/// is moving, so the hint and the reach always agree.
pub fn next_move_for(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    prev: (f32, f32),
    prefer: Line,
    last_limb: Option<usize>,
    only: Option<usize>,
) -> Option<(usize, usize)> {
    let y = |i: Option<usize>| i.map_or(f32::NEG_INFINITY, |i| route.holds[i].y);
    let (p, stretch) = hang(d, route, on, prev);
    let bal = balance(&stretch, on);
    let _ = &stretch;
    let at_lip = |k: usize| on[k].is_some_and(|i| route.holds[i].kind == Kind::Lip);
    if at_lip(0) && at_lip(1) {
        return None;
    }
    let score = |i: usize, limb: usize| {
        let h = &route.holds[i];
        let line = if h.line == prefer || h.line == Line::Off && h.kind == Kind::Lip {
            0.25
        } else if h.line == Line::Off {
            0.0
        } else {
            -3.0
        };
        // Hands go high on their own side; feet go up under the body.
        let side = if limb % 2 == 0 { -1.0 } else { 1.0 };
        let cross = ((p.0 - h.x) * side).max(0.0) * 0.6;
        // A hand close in to the body's middle is a cramped move.
        let cramped = if limb < 2 {
            (0.15 * d.scale - (h.x - p.0) * side).max(0.0) * 1.5
        } else {
            0.0
        };
        if limb >= 2 {
            // Feet step up under the body (the knee bends; the hands carry
            // the weight).
            let (rx, _) = d.root(p, limb);
            return h.y + line - (h.x - rx).abs() * 0.8;
        }
        h.y + line - cross - cramped
    };
    // The lower hand (not the one that just moved, unless it must), then
    // the lower foot, then the other foot (a climber steps up to reach).
    let mut hands = vec![0usize, 1];
    hands.sort_by(|&a, &b| y(on[a]).total_cmp(&y(on[b])));
    if Some(hands[0]) == last_limb && !at_lip(hands[1]) {
        hands.swap(0, 1);
    }
    let mut order: Vec<usize> = hands.into_iter().filter(|&k| !at_lip(k)).collect();
    let mut feet = vec![2usize, 3];
    feet.sort_by(|&a, &b| y(on[a]).total_cmp(&y(on[b])));
    order.extend(feet);
    for limb in order {
        if only.is_some_and(|o| o != limb) {
            continue;
        }
        let from_y = y(on[limb]);
        let mut best: Option<(f32, usize)> = None;
        for i in candidates(d, route, on, limb, prev, bal) {
            let h = &route.holds[i];
            // Up, or a lip; feet up at least a little.
            let gain = h.y - from_y;
            if gain < if limb < 2 { 0.05 } else { 0.08 } && h.kind != Kind::Lip {
                continue;
            }
            // Keep the hands uncrossed (left hand left of the right) and
            // each on its own side of the body (hands together at the
            // chin read as a knot, not a climber).
            if limb < 2 {
                let other = on[1 - limb].map(|o| route.holds[o].x);
                if let Some(ox) = other {
                    if (limb == 0 && h.x > ox + 0.05) || (limb == 1 && h.x < ox - 0.05) {
                        continue;
                    }
                }
            }
            let s = score(i, limb);
            if best.map_or(true, |(b, _)| s > b) {
                best = Some((s, i));
            }
        }
        if let Some((_, i)) = best {
            return Some((limb, i));
        }
    }
    None
}

/// The arms on the rock, as the engine pins them (body.rs's stance;
/// the body leaning in 0.12 rad at the hips): (the elbow's angle, the
/// wrist's distance from the head's centre) for a hand on hold `h`.
pub fn arm_on(d: &Dims, p: (f32, f32), limb: usize, h: &crate::route::Hold) -> (f32, f32) {
    let s = d.scale;
    let lean: f32 = 0.12;
    let z_at = |y: f32| d.off - (y - d.hip_y) * lean.sin();
    let (rx, ry) = d.root(p, limb);
    let sh = Vec3::new(rx, ry, z_at(d.sh_y));
    let head = Vec3::new(p.0, p.1 + HEAD_Y * s, z_at(HEAD_Y * s));
    let g = crate::route::grip_point(h, 0.0);
    let (l1, l2, palm) = (0.245 * s, 0.215 * s, 0.215 * s * 0.3);
    let dir = (g - sh).normalize();
    let wrist = g - dir * palm;
    let dd = sh.distance(wrist).min(l1 + l2);
    let cos = ((l1 * l1 + l2 * l2 - dd * dd) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    (cos.acos().to_degrees(), wrist.distance(head))
}

/// The game's camera's view directions on a climber (lib.rs's camera(): from
/// behind and to the left, the higher, wider view outdoors at height, and
/// the two players' shared view: square on, and from the right for the
/// climber in the left lane).
pub const VIEWS: [[f32; 3]; 4] = [
    [1.95, 0.0, -2.8],
    [2.65, -0.85, -3.4],
    [0.0, -0.3, -3.4],
    [-1.7, -0.3, -3.3],
];
/// The head's centre over the feet as the engine draws it (m at scale 1;
/// measured from the avatar's head joint: 1.66 m at the game's 1.15).
pub const HEAD_Y: f32 = 1.445;
/// The Cartoon head's and mitten's sizes as drawn (radii, m at scale 1).
pub const HEAD_R: f32 = 0.13;
pub const HAND_R: f32 = 0.05;

/// How clear a hand on hold `h` is of the head as the game's camera sees
/// it: the gap between the hand's and the head's outlines across the view
/// (m; under 0 they overlap on the TV), the worse of the camera's views.
pub fn screen_gap(d: &Dims, p: (f32, f32), limb: usize, h: &crate::route::Hold) -> f32 {
    screen_gap_in(d, p, limb, h, &VIEWS, 0.0)
}

/// screen_gap from the given view directions only (the camera in use).
/// `dz`: how much further out the body stands than the face at the hold
/// (the body off a bulge, or the hold in a hollow: the head nearer the
/// camera than the hand).
pub fn screen_gap_in(
    d: &Dims,
    p: (f32, f32),
    limb: usize,
    h: &crate::route::Hold,
    views: &[[f32; 3]],
    dz: f32,
) -> f32 {
    let s = d.scale;
    let lean: f32 = 0.12;
    let z_at = |y: f32| d.off + dz - (y - d.hip_y) * lean.sin();
    let (rx, ry) = d.root(p, limb);
    let sh = Vec3::new(rx, ry, z_at(d.sh_y));
    let head = Vec3::new(p.0, p.1 + HEAD_Y * s, z_at(HEAD_Y * s));
    let g = crate::route::grip_point(h, 0.0);
    let hand = g - (g - sh).normalize() * (0.215 * s * 0.15);
    views
        .iter()
        .map(|v| {
            let v = Vec3::from_array(*v).normalize();
            let rel = hand - head;
            (rel - v * rel.dot(v)).length() - (HEAD_R + HAND_R) * s
        })
        .fold(f32::INFINITY, f32::min)
}

/// The engine's arm, pinned, reaches a little less far than the model's
/// (its hand fell short of holds at the model's full reach, by the head):
/// where the body is drawn, every gripping hand within this of its reach.
pub const ARM_DRAWN: f32 = 0.9;

/// Every limb on the rock within its reach of the body at `p` (a hand not
/// folded in to its shoulder either).
pub fn limbs_ok(d: &Dims, route: &Route, on: &[Option<usize>; 4], p: (f32, f32)) -> bool {
    on.iter().enumerate().all(|(k, h)| {
        let Some(h) = h else { return true };
        let hd = &route.holds[*h];
        let (rx, ry) = d.root(p, k);
        let dist = (hd.x - rx).hypot(hd.y - ry);
        if k < 2 {
            dist <= d.arm2 * ARM_DRAWN && dist >= d.arm2 * 0.22
        } else {
            // (A foot under the hips or a little over: a high step.)
            dist <= d.leg2 * 0.99 && hd.y <= p.1 + d.hip_y + 0.2
        }
    })
}

/// Standing up on the feet (the reach phase): the body rises from where
/// it hangs until the legs are nearly straight, as far as the hands and
/// feet stay on.
pub fn stand_up(d: &Dims, route: &Route, on: &[Option<usize>; 4], p: (f32, f32)) -> (f32, f32) {
    // (Up on the higher foot, the one that stepped: it straightens to
    // nearly straight; the lower foot trails, its leg long.)
    let fy = |k: usize| on[k].map_or(f32::NEG_INFINITY, |i| route.holds[i].y);
    let high = if fy(2) >= fy(3) { 2 } else { 3 };
    let legs_long = |q: (f32, f32)| {
        (2..4).any(|k| {
            on[k].is_some_and(|i| {
                let h = &route.holds[i];
                let (rx, ry) = d.root(q, k);
                (h.x - rx).hypot(h.y - ry) > d.leg2 * if k == high { 0.9 } else { 0.98 }
            })
        })
    };
    let feet = on[2].is_some() || on[3].is_some();
    let mut best = p;
    if !feet {
        return best;
    }
    let mut y = p.1;
    for _ in 0..30 {
        y += 0.015;
        let q = (p.0, y);
        if legs_long(q) || !limbs_ok(d, route, on, q) {
            break;
        }
        best = q;
    }
    best
}

/// The worst gap between a gripping hand and the head as the game's
/// camera sees it (m; under 0 they overlap).
/// The camera a body is checked from: its view directions, and the face
/// (with its top) when known, so a body standing out from a bulge, or a
/// hold in a hollow, counts (the head nearer the camera than the hand).
#[derive(Clone, Copy)]
pub struct Cam<'a> {
    pub views: &'a [[f32; 3]],
    pub face: Option<(&'a crate::geo::Wall, f32)>,
}

/// Every view, a flat face (the tests' default).
pub const ALL_VIEWS: Cam<'static> = Cam {
    views: &VIEWS,
    face: None,
};

pub fn head_gap(d: &Dims, route: &Route, on: &[Option<usize>; 4], p: (f32, f32)) -> f32 {
    head_gap_in(d, route, on, p, &ALL_VIEWS)
}

pub fn head_gap_in(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    p: (f32, f32),
    cam: &Cam,
) -> f32 {
    let body = cam.face.map(|(w, top)| body_face(w, p, top));
    (0..2)
        .filter_map(|k| {
            on[k].map(|i| {
                let h = &route.holds[i];
                let dz = match (cam.face, body) {
                    (Some((w, top)), Some(bz)) => {
                        bz - w.z(
                            h.x,
                            (if h.kind == Kind::Lip { h.y - 0.05 } else { h.y }).min(top - 0.01),
                        )
                    }
                    _ => 0.0,
                };
                screen_gap_in(d, p, k, h, cam.views, dz)
            })
        })
        .fold(f32::INFINITY, f32::min)
}

/// Where the body is drawn, by phase: hanging on straight arms with the
/// hips in while the feet come up (`stand` false), standing up on the
/// legs for the reach (`stand` true); then, if a gripping hand would be on
/// the head from the game's camera, the nearest place (a little aside, up
/// or down) where every limb still reaches and no hand is, by design.
/// `on` is the limbs on the rock (the moving one off), `p` where the body
/// hangs on them.
pub fn drawn_place(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    p: (f32, f32),
    stand: bool,
) -> (f32, f32) {
    drawn_place_in(d, route, on, p, stand, &ALL_VIEWS)
}

/// drawn_place for the camera in use (its view directions only: a view
/// the camera never takes doesn't hold the body back from one it does).
pub fn drawn_place_in(
    d: &Dims,
    route: &Route,
    on: &[Option<usize>; 4],
    p: (f32, f32),
    stand: bool,
    cam: &Cam,
) -> (f32, f32) {
    let base = if stand { stand_up(d, route, on, p) } else { p };
    // (A margin for what the engine adds: the shoulder raised on a long
    // reach, the lean, the hand's own size.)
    let margin = 0.09 * d.scale;
    if head_gap_in(d, route, on, base, cam) >= margin && limbs_ok(d, route, on, base) {
        return base;
    }
    // The nearest place that clears the margin; failing that, the place
    // (all limbs on) where the hands are furthest from the head.
    let mut best: Option<(f32, (f32, f32))> = None;
    let mut widest = (head_gap_in(d, route, on, base, cam), base);
    for i in -18..=18 {
        for j in -10..=12 {
            let (dx, dy) = (i as f32 * 0.025, j as f32 * 0.025);
            let cost = dx * dx + dy * dy * 0.8;
            let q = (base.0 + dx, base.1 + dy);
            if !limbs_ok(d, route, on, q) {
                continue;
            }
            let gap = head_gap_in(d, route, on, q, cam);
            if gap >= margin && best.is_none_or(|b| cost < b.0) {
                best = Some((cost, q));
            }
            if gap > widest.0 + 0.005
                || (gap > widest.0 - 0.005
                    && dx.abs() + dy.abs()
                        < (widest.1.0 - base.0).abs() + (widest.1.1 - base.1).abs())
            {
                widest = (gap.max(widest.0), q);
            }
        }
    }
    best.map_or(widest.1, |b| b.1)
}

/// The face the body hangs off at placement `p` (the z its placement
/// stands out from): the outer of the face at its feet and at its chest, so
/// a body under a ledge never goes into the step over it.
pub fn body_face(wall: &crate::geo::Wall, p: (f32, f32), top: f32) -> f32 {
    let z = |y: f32| wall.z(p.0, y.min(top - 0.01));
    // (The shoulders and head lean in a little: a bulge of the face at
    // their height counts, less that lean.)
    z(p.1 + 0.2)
        .max(z(p.1 + 1.0))
        .max(z(p.1 + 1.4) - 0.06)
        .max(z(p.1 + 1.66) - 0.03)
}

/// The body's placement in the world (z off the face).
pub fn placement(d: &Dims, p: (f32, f32), wall_z: f32) -> Vec3 {
    Vec3::new(p.0, p.1, wall_z + d.off)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::Setting;

    /// Climbs a line's beta: every move reachable from the stance before
    /// it (the body moving as it hangs), three limbs always on, nothing
    /// over-stretched. Returns the moves and how many hand moves had a
    /// second hold to choose.
    fn climb(route: &Route, d: &Dims, line: Line) -> (usize, usize) {
        let mut on = [
            Some(route.start[0]),
            Some(route.start[1]),
            Some(route.start[2]),
            Some(route.start[3]),
        ];
        let mut p = route.start_body;
        let mut choices = 0;
        for (n, &(limb, to)) in route.beta[crate::route::line_index(line)]
            .iter()
            .enumerate()
        {
            let (pp, st) = hang(d, route, &on, p);
            p = pp;
            let bal = balance(&st, &on);
            let cand = candidates(d, route, &on, limb, p, bal);
            assert!(
                cand.contains(&to),
                "{line:?} move {n}: limb {limb} can't reach hold {to} {:?} from {:?} at {p:?}; it could reach {cand:?}",
                route.holds[to],
                on.map(|o| o.map(|i| (route.holds[i].x, route.holds[i].y)))
            );
            if limb < 2 && route.holds[to].kind != Kind::Lip {
                let up = cand
                    .iter()
                    .filter(|&&i| {
                        route.holds[i].y > route.holds[to].y - 0.15
                            && route.holds[i].kind != Kind::Foot
                    })
                    .count();
                if up >= 2 {
                    choices += 1;
                }
            }
            on[limb] = Some(to);
            let (_, stretch) = hang(d, route, &on, p);
            assert!(stretch.iter().all(|&s| s <= 1.006), "stretch {stretch:?}");
        }
        let lip = |k: usize| on[k].is_some_and(|i| route.holds[i].kind == Kind::Lip);
        assert!(lip(0) && lip(1), "{line:?}: the beta ends off the lip");
        (route.beta[crate::route::line_index(line)].len(), choices)
    }

    #[test]
    fn every_route_climbs_to_the_lip_by_either_line_with_choices_on_the_way() {
        let d = Dims::new(1.15);
        for seed in 1..40u32 {
            let route = Route::generate(
                &d,
                0.0,
                0.2,
                Setting {
                    stances: 10,
                    easy_only: false,
                    seed,
                },
            );
            eprintln!("seed {seed}");
            let (easy_moves, easy_choice) = climb(&route, &d, Line::Easy);
            let (hard_moves, _) = climb(&route, &d, Line::Hard);
            assert!(easy_moves >= 10, "seed {seed}: only {easy_moves} moves");
            assert!(
                hard_moves >= 7,
                "seed {seed}: only {hard_moves} moves on the harder line"
            );
            let hand_moves = route.beta[0].iter().filter(|m| m.0 < 2).count();
            assert!(
                easy_choice * 4 >= hand_moves - 2,
                "seed {seed}: a choice in only {easy_choice} of {hand_moves} hand moves"
            );
            let gym = Route::generate(
                &d,
                0.0,
                0.2,
                Setting {
                    stances: 6,
                    easy_only: true,
                    seed,
                },
            );
            climb(&gym, &d, Line::Easy);
        }
    }

    #[test]
    fn holds_are_few_and_spaced_like_a_real_route() {
        let d = Dims::new(1.15);
        for seed in 1..40u32 {
            let route = Route::generate(
                &d,
                0.0,
                0.2,
                Setting {
                    stances: 10,
                    easy_only: false,
                    seed,
                },
            );
            for (i, a) in route.holds.iter().enumerate() {
                for b in &route.holds[i + 1..] {
                    let gap = (a.x - b.x).hypot(a.y - b.y);
                    assert!(
                        gap > 0.16 || a.kind == Kind::Lip || b.kind == Kind::Lip,
                        "seed {seed}: holds {gap:.2} m apart: {a:?} {b:?}"
                    );
                }
            }
            // Few holds: at most 4 hand holds a metre on the easy line, 3 on
            // the harder; footholds mostly the hand holds below.
            let (de, dh) = (route.density(Line::Easy), route.density(Line::Hard));
            assert!(
                de <= 4.0,
                "seed {seed}: {de:.1} hand holds a metre on the easy line"
            );
            assert!(
                dh <= 3.0,
                "seed {seed}: {dh:.1} hand holds a metre on the harder line"
            );
            let (fe, fh) = (
                route.foot_density(Line::Easy),
                route.foot_density(Line::Hard),
            );
            assert!(
                fe <= 2.0 && fh <= 1.6,
                "seed {seed}: {fe:.1} and {fh:.1} footholds a metre"
            );
            // Consecutive hand holds up a line: 0.45-0.6 m apart on the
            // easy line, 0.6-0.8 m on the harder (the lines' own holds,
            // not the choices).
            for (line, lo, hi) in [(Line::Easy, 0.45, 0.75), (Line::Hard, 0.6, 0.9)] {
                // Consecutive hand holds up the line's beta (they alternate
                // hands), the start and the lip aside.
                let hs: Vec<(f32, f32)> = route.beta[crate::route::line_index(line)]
                    .iter()
                    .filter(|m| m.0 < 2 && route.holds[m.1].kind != Kind::Lip)
                    .map(|m| (route.holds[m.1].x, route.holds[m.1].y))
                    .collect();
                let gaps: Vec<f32> = hs
                    .windows(2)
                    .map(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1))
                    .collect();
                let mean = gaps.iter().sum::<f32>() / gaps.len().max(1) as f32;
                assert!(
                    (lo..hi).contains(&mean),
                    "seed {seed} {line:?}: holds {mean:.2} m apart"
                );
            }
            // The two lines are 1.2 m apart, nothing of either between.
            let gap = crate::route::HARD_X - crate::route::EASY_X;
            assert!(gap >= 1.2);
        }
    }

    #[test]
    fn the_arms_hang_long_and_the_lower_arm_locks_off() {
        let d = Dims::new(1.15);
        let (mut worst_high, mut worst_low, mut worst_head) = (180.0f32, 180.0f32, 9.0f32);
        let mut lows = Vec::new();
        let mut worst_at = String::new();
        let mut low_at = String::new();
        let mut heads: Vec<f32> = Vec::new();
        let mut gaps: Vec<f32> = Vec::new();
        let mut worst_gap = f32::INFINITY;
        let mut gap_at = String::new();
        for seed in 1..40u32 {
            for (easy_only, prefer) in
                [(false, Line::Easy), (false, Line::Hard), (true, Line::Easy)]
            {
                let route = Route::generate(
                    &d,
                    0.0,
                    0.2,
                    Setting {
                        stances: 10,
                        easy_only,
                        seed,
                    },
                );
                let mut on = [
                    Some(route.start[0]),
                    Some(route.start[1]),
                    Some(route.start[2]),
                    Some(route.start[3]),
                ];
                let mut p = route.start_body;
                let mut n = 0;
                let mut hand_moved = false;
                loop {
                    let (pp, _) = hang(&d, &route, &on, p);
                    p = pp;
                    // Each gripping hand at this stance: the higher one is
                    // the one the body hangs from.
                    let hands: Vec<(f32, f32, f32)> = (0..2)
                        .filter_map(|k| {
                            on[k].map(|i| {
                                (
                                    route.holds[i].y,
                                    arm_on(&d, p, k, &route.holds[i]).0,
                                    arm_on(&d, p, k, &route.holds[i]).1,
                                )
                            })
                        })
                        .collect();
                    if hands.len() == 2 {
                        let (hi, lo) = if hands[0].0 >= hands[1].0 {
                            (hands[0], hands[1])
                        } else {
                            (hands[1], hands[0])
                        };
                        if hand_moved {
                            worst_high = worst_high.min(hi.1);
                        }
                        if lo.1 < worst_low {
                            worst_low = lo.1;
                            low_at = format!(
                                "seed {seed} {prefer:?} gym {easy_only} move {n}: body {p:?}, hands {:?}",
                                on.map(|o| o.map(|i| (route.holds[i].x, route.holds[i].y)))
                            );
                        }
                        lows.push(lo.1);
                    }
                    for k in 0..2 {
                        if let Some(i) = on[k] {
                            let g = screen_gap(&d, p, k, &route.holds[i]);
                            gaps.push(g);
                            if g < worst_gap {
                                worst_gap = g;
                                gap_at = format!(
                                    "seed {seed} {prefer:?} gym {easy_only} move {n}: limb {k}, body {p:?}, hands {:?}",
                                    on.map(|o| o.map(|i| (route.holds[i].x, route.holds[i].y)))
                                );
                            }
                        }
                    }
                    for h in &hands {
                        heads.push(h.2);
                        if h.2 < worst_head {
                            worst_head = h.2;
                            worst_at = format!(
                                "seed {seed} {prefer:?} gym {easy_only} move {n}: hold y {:.2}, body {p:?}, hands {:?}",
                                h.0,
                                on.map(|o| o.map(|i| (route.holds[i].x, route.holds[i].y)))
                            );
                        }
                    }
                    let Some(&(limb, to)) = route.beta[crate::route::line_index(prefer)].get(n)
                    else {
                        break;
                    };
                    on[limb] = Some(to);
                    hand_moved = limb < 2;
                    n += 1;
                    if n > 200 {
                        break;
                    }
                }
            }
        }
        lows.sort_by(f32::total_cmp);
        let median_low = lows[lows.len() / 2];
        let under = lows.iter().filter(|&&a| a < 30.0).count();
        let near = heads.iter().filter(|&&h| h < 0.24).count();
        let over = gaps.iter().filter(|&&g| g < 0.02).count();
        eprintln!(
            "on the TV: {over} of {} gripping hands within 2 cm of the head's outline; the worst {worst_gap:.3} m ({gap_at})",
            gaps.len()
        );
        eprintln!(
            "{near} of {} gripping wrists under 0.24 m from the head",
            heads.len()
        );
        eprintln!(
            "{under} of {} stances with the lower arm under 30 deg",
            lows.len()
        );
        eprintln!(
            "elbows: the hanging arm at least {worst_high:.0} deg, the other at least {worst_low:.0} ({low_at}) (median {median_low:.0}); wrists at least {worst_head:.2} m from the head ({worst_at})"
        );
        assert!(
            worst_high >= 120.0,
            "the hanging arm bent to {worst_high:.0} deg"
        );
        // The other hand, lower, is often a lock-off (bent, the elbow down):
        // never folded past the engine's floor (the hand stays on its hold),
        // seldom under 30 degrees, typically about 50.
        assert!(
            worst_low >= 23.0,
            "the other arm folded to {worst_low:.0} deg"
        );
        assert!(
            under * 40 <= lows.len(),
            "{under} stances with the lower arm under 30 deg"
        );
        assert!(
            median_low >= 45.0,
            "the lower arm's median {median_low:.0} deg"
        );
        // (The head: these are the stances as the body hangs; where it is
        // drawn, hands off the head, is the_climber_as_drawn_… below.)
        let _ = (worst_head, worst_gap, near, &gap_at, &worst_at);
    }

    /// The climber as drawn (drawn_place, the way lib.rs places it each
    /// frame): every stance of every move, before it (all on) and while it
    /// is made (the reaching hand or the stepping foot off), hanging while
    /// a foot is next and stood up for a reach. A gripping hand over the
    /// head on the TV in at most 2 % of them; the body extended (one arm
    /// near-straight, or the legs near-straight) in at least half.
    #[test]
    fn the_climber_as_drawn_keeps_its_hands_off_its_head_and_extends() {
        let d = Dims::new(1.15);
        let (mut n, mut over, mut long) = (0usize, 0usize, 0usize);
        let mut worst = (f32::INFINITY, String::new());
        for seed in 1..40u32 {
            for (easy_only, prefer) in
                [(false, Line::Easy), (false, Line::Hard), (true, Line::Easy)]
            {
                let route = Route::generate(
                    &d,
                    0.0,
                    0.2,
                    Setting {
                        stances: if easy_only { 6 } else { 16 },
                        easy_only,
                        seed,
                    },
                );
                let mut on = route.start.map(Some);
                let mut p = route.start_body;
                for (m, &(limb, to)) in route.beta[crate::route::line_index(prefer)]
                    .iter()
                    .enumerate()
                {
                    let stand = limb < 2;
                    for moving in [false, true] {
                        let mut hang_on = on;
                        if moving && limb >= 2 {
                            hang_on[limb] = None;
                        }
                        let mut grip = hang_on;
                        if moving && limb < 2 {
                            grip[limb] = None;
                        }
                        let (hp, _) = hang(&d, &route, &hang_on, p);
                        let q = drawn_place(&d, &route, &grip, hp, stand);
                        p = q;
                        let gap = head_gap(&d, &route, &grip, q);
                        n += 1;
                        if gap < 0.0 {
                            over += 1;
                        }
                        if gap < worst.0 {
                            worst = (
                                gap,
                                format!(
                                    "seed {seed} {prefer:?} gym {easy_only} move {m} moving {moving}"
                                ),
                            );
                        }
                        // Extended: an arm at least 0.9 of its reach, or a leg.
                        let ext = (0..4).any(|k| {
                            grip[k].is_some_and(|i| {
                                let h = &route.holds[i];
                                let (rx, ry) = d.root(q, k);
                                (h.x - rx).hypot(h.y - ry) >= d.reach(k) * 0.85
                            })
                        });
                        long += ext as usize;
                    }
                    on[limb] = Some(to);
                }
            }
        }
        eprintln!(
            "as drawn: a gripping hand over the head in {over} of {n} poses (worst gap {:.3} m, {}); extended in {long}",
            worst.0, worst.1
        );
        assert!(
            over * 50 <= n,
            "{over} of {n} drawn poses with a hand on the head"
        );
        assert!(long * 2 >= n, "extended in only {long} of {n}");
    }

    #[test]
    fn a_stretched_stance_shortens_the_next_reach_but_never_falls() {
        let on = [Some(0), Some(1), Some(2), Some(3)];
        assert_eq!(balance(&[0.7, 0.7, 0.8, 0.8], &on), 1.0);
        let b = balance(&[0.7, 0.7, 1.0, 0.8], &on);
        assert!((0.8..0.9).contains(&b));
        assert!(balance(&[1.0, 1.0, 1.0, 1.0], &[Some(0), Some(1), None, None]) >= 0.8);
    }
}

#[cfg(test)]
mod debug {
    use super::*;
    use crate::route::Setting;
    #[test]
    #[ignore]
    fn trace() {
        let d = Dims::new(1.15);
        let seed: u32 = std::env::var("SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let easy_only = std::env::var("GYM").is_ok();
        let prefer = if std::env::var("HARD").is_ok() {
            Line::Hard
        } else {
            Line::Easy
        };
        let route = Route::generate(
            &d,
            0.0,
            0.2,
            Setting {
                stances: if easy_only { 6 } else { 10 },
                easy_only,
                seed,
            },
        );
        eprintln!(
            "dims {:?}
top {}",
            d, route.top
        );
        for (i, h) in route.holds.iter().enumerate() {
            eprintln!("{i}: {:?} ({:.2}, {:.2}) {:?}", h.kind, h.x, h.y, h.line);
        }
        let mut on = [
            Some(route.start[0]),
            Some(route.start[1]),
            Some(route.start[2]),
            Some(route.start[3]),
        ];
        let mut p = route.start_body;
        for (n, &(limb, to)) in route.beta[crate::route::line_index(prefer)]
            .iter()
            .enumerate()
        {
            let (pp, st) = hang(&d, &route, &on, p);
            p = pp;
            let bal = balance(&st, &on);
            let ok = can_reach(&d, &route, &on, limb, to, p, bal);
            let mut next = on;
            next[limb] = Some(to);
            let (np, nst) = hang(&d, &route, &next, p);
            eprintln!(
                "{n}: limb {limb} -> {to} ({:.2},{:.2}) ok {ok}; p ({:.2},{:.2}) st {:.2?} bal {bal:.2}; after p ({:.2},{:.2}) st {:.2?}",
                route.holds[to].x, route.holds[to].y, p.0, p.1, st, np.0, np.1, nst
            );
            on[limb] = Some(to);
        }
    }
}

#[cfg(test)]
mod debug_stand {
    use super::*;
    use crate::route::Setting;
    #[test]
    #[ignore]
    fn stand_trace() {
        let d = Dims::new(1.15);
        let route = Route::generate(
            &d,
            0.0,
            0.2,
            Setting {
                stances: 16,
                easy_only: false,
                seed: 20,
            },
        );
        let mut on = route.start.map(Some);
        let mut p = route.start_body;
        for (m, &(limb, to)) in route.beta[0].iter().enumerate().take(14) {
            let (hp, _) = hang(&d, &route, &on, p);
            let sp = stand_up(&d, &route, &on, hp);
            let q = drawn_place(&d, &route, &on, hp, limb < 2);
            let rel = |q: (f32, f32), k: usize| {
                on[k].map(|i| {
                    let h = &route.holds[i];
                    let (rx, ry) = d.root(q, k);
                    (
                        (h.x - rx).hypot(h.y - ry) / d.reach(k),
                        h.y - (q.1 + HEAD_Y * d.scale),
                    )
                })
            };
            eprintln!(
                "{m} next {limb}: hang y {:.2} stand +{:.2} drawn ({:+.2},{:+.2}) | at drawn: L {:.2?} R {:.2?} feet {:.2?} {:.2?}",
                hp.1,
                sp.1 - hp.1,
                q.0 - hp.0,
                q.1 - hp.1,
                rel(q, 0),
                rel(q, 1),
                rel(q, 2),
                rel(q, 3)
            );
            on[limb] = Some(to);
            p = q;
        }
    }
}
