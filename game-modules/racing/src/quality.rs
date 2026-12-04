//! Quality tiers, and the governor that picks one by itself (Steel
//! Showdown's, with this game's knobs): the 3D render scale and MSAA, the
//! sun's shadows (desktop High only; the karts always carry a blob
//! shadow), how full the grandstands are, how many trees, the rain's
//! streaks and the smoke and spray puffs.
//!
//! A phone starts at Medium, a desktop at High. Sustained frame load steps
//! down, never up (no flicker). Two players draw the circuit twice: Medium
//! at most on a desktop, Low on a phone.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    pub render_scale: f32,
    pub msaa: u8,
    pub shadows: u8,
    pub shadow_distance: f32,
    pub bloom: f32,
    /// Rows of fans in each grandstand (of 7).
    pub crowd_rows: usize,
    /// The share of the trees planted.
    pub trees: f32,
    pub rain: usize,
    /// Smoke and spray puffs at most.
    pub puffs: usize,
}

pub const TIERS: [Tier; 4] = [
    Tier {
        name: "high",
        render_scale: 0.75,
        msaa: 4,
        shadows: 2,
        shadow_distance: 45.0,
        bloom: 1.0,
        crowd_rows: 7,
        trees: 1.0,
        rain: 900,
        puffs: 96,
    },
    Tier {
        name: "medium",
        render_scale: 0.6,
        msaa: 2,
        shadows: 0,
        shadow_distance: 0.0,
        bloom: 1.0,
        crowd_rows: 5,
        trees: 0.55,
        rain: 600,
        puffs: 64,
    },
    Tier {
        name: "low",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        bloom: 0.8,
        crowd_rows: 3,
        trees: 0.5,
        rain: 400,
        puffs: 40,
    },
    Tier {
        name: "lowest",
        render_scale: 0.5,
        msaa: 1,
        shadows: 0,
        shadow_distance: 0.0,
        bloom: 0.6,
        crowd_rows: 2,
        trees: 0.35,
        rain: 250,
        puffs: 24,
    },
];

const MAX_LOAD: f32 = 0.5;
const WINDOW: f32 = 3.0;
const SETTLE: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: usize,
    phone: bool,
    pinned: bool,
    settle: f32,
    sum: f32,
    load: f32,
}

impl Governor {
    pub fn new(phone: bool, pinned: Option<usize>) -> Governor {
        let tier = pinned
            .unwrap_or(if phone { 1 } else { 0 })
            .min(TIERS.len() - 1);
        Governor {
            tier,
            phone,
            pinned: pinned.is_some(),
            settle: SETTLE,
            sum: 0.0,
            load: 0.0,
        }
    }

    pub fn tier(&self) -> &'static Tier {
        &TIERS[self.tier]
    }

    /// The tier to use while split (two views).
    pub fn split_tier(&self) -> usize {
        if self.pinned {
            self.tier
        } else {
            self.tier.max(if self.phone { 2 } else { 1 })
        }
    }

    /// One frame: true when the tier stepped down (apply it).
    pub fn frame(&mut self, dt: f32, load: f32, thermal: u8) -> bool {
        if self.pinned {
            return false;
        }
        let floor = (thermal as usize).min(TIERS.len() - 1);
        if self.tier < floor {
            self.tier = floor;
            self.settle = SETTLE;
            return true;
        }
        if self.settle > 0.0 {
            self.settle -= dt;
            return false;
        }
        self.sum += dt;
        self.load += load.max(0.0) * dt;
        if self.sum < WINDOW {
            return false;
        }
        let mean = self.load / self.sum;
        self.sum = 0.0;
        self.load = 0.0;
        if mean > MAX_LOAD && self.tier + 1 < TIERS.len() {
            self.tier += 1;
            self.settle = SETTLE;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_only_steps_down() {
        let mut g = Governor::new(true, None);
        assert_eq!(g.tier, 1);
        for _ in 0..600 {
            g.frame(1.0 / 30.0, 1.0, 0);
        }
        assert_eq!(g.tier, 3);
        for _ in 0..600 {
            g.frame(1.0 / 30.0, 0.0, 0);
        }
        assert_eq!(g.tier, 3);
    }
}
