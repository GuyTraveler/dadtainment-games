//! Reading the player's body: how long their arms and legs are (learnt as
//! they move, so the reach maps onto the climber's), robust to the
//! tracker's spikes. Pure, tested.

/// A limb's length (in torso lengths), learnt from the player's own
/// movement: the long end of what's been seen over the last few seconds
/// (a straight arm shows its length every reach), so it grows when the
/// player stretches further and shrinks again if an early estimate was too
/// long, and one wild sample (a tracking spike) never moves it.
#[derive(Clone, Debug)]
pub struct Learn {
    pub value: f32,
    samples: Vec<f32>,
    next: usize,
    lo: f32,
    hi: f32,
}

/// Samples kept (a frame each: some 8 s at 60 fps).
const WINDOW: usize = 480;

impl Learn {
    pub fn new(start: f32, lo: f32, hi: f32) -> Learn {
        Learn {
            value: start,
            samples: Vec::with_capacity(WINDOW),
            next: 0,
            lo,
            hi,
        }
    }

    /// One sample (a limb's length this frame, torso lengths); `dt` the
    /// time since the last.
    pub fn add(&mut self, x: f32, dt: f32) {
        if !x.is_finite() {
            return;
        }
        let x = x.clamp(self.lo * 0.5, self.hi * 1.5);
        if self.samples.len() < WINDOW {
            self.samples.push(x);
        } else {
            self.samples[self.next] = x;
            self.next = (self.next + 1) % WINDOW;
        }
        // The window's long end, past its top few (spikes): the 92nd
        // percentile.
        let mut v = self.samples.clone();
        v.sort_by(f32::total_cmp);
        let at = ((v.len() as f32 - 1.0) * 0.92).round() as usize;
        let target = v[at].clamp(self.lo, self.hi);
        // Eased: quick to grow (a first real reach), slower to shrink.
        let tau = if target > self.value { 0.6 } else { 3.0 };
        self.value += (target - self.value) * (1.0 - (-dt / tau).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_learns_the_reach_and_ignores_a_spike() {
        let mut l = Learn::new(0.95, 0.7, 1.3);
        // Reaching: the arm goes straight (1.0) now and then, bent between.
        for k in 0..300 {
            let x = if k % 30 < 8 { 1.0 } else { 0.6 };
            l.add(x, 1.0 / 15.0);
        }
        assert!((l.value - 1.0).abs() < 0.03, "{}", l.value);
        // One spike to 3 torso lengths: nothing happens.
        l.add(3.0, 1.0 / 15.0);
        for _ in 0..10 {
            l.add(0.6, 1.0 / 15.0);
        }
        assert!((l.value - 1.0).abs() < 0.03, "after a spike {}", l.value);
    }

    #[test]
    fn a_too_long_first_guess_shrinks_to_the_players_reach() {
        // A child: arms 0.8 of the torso, the start guess 0.95.
        let mut l = Learn::new(0.95, 0.7, 1.3);
        for k in 0..400 {
            let x = if k % 20 < 6 { 0.8 } else { 0.5 };
            l.add(x, 1.0 / 15.0);
        }
        assert!((l.value - 0.8).abs() < 0.03, "{}", l.value);
        // And grows when they reach further.
        for k in 0..200 {
            let x = if k % 20 < 6 { 0.9 } else { 0.5 };
            l.add(x, 1.0 / 15.0);
        }
        assert!((l.value - 0.9).abs() < 0.03, "{}", l.value);
    }
}
