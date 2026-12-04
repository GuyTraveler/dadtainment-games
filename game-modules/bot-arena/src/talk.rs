//! The voice, kept rare (Holiday Cheer's rules: canned lines played back
//! to back are what make a game's voice annoying): in play only standout moments; at least `GAP` between
//! in-play lines and `BREATH` between any two (a key line waits for it);
//! never the same line twice in a bout. Routine hits are left to the
//! sounds, the crowd and the words on screen.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// A standout moment in play: dropped unless quiet for GAP.
    Moment,
    /// Said once a bout, after a breath (the weapon's gesture at the first GO).
    Key,
    /// The bout titles and the finish: always, after a breath.
    Must,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub bright: bool,
    pub weight: Weight,
}

impl Line {
    pub fn new(text: &str, bright: bool, weight: Weight) -> Line {
        Line {
            text: text.to_string(),
            bright,
            weight,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Talk {
    last_at: f32,
    said: Vec<String>,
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
    pub const GAP: f32 = 22.0;
    pub const BREATH: f32 = 5.0;

    /// A new bout: its lines may be said again.
    pub fn new_bout(&mut self) {
        self.said.clear();
        self.waiting = None;
    }

    /// Offers a line at `now` (or None, to let a waiting line through);
    /// returns the line to speak now, if any.
    pub fn offer(&mut self, now: f32, line: Option<Line>) -> Option<Line> {
        if let Some(l) = line.filter(|l| !l.text.is_empty()) {
            let fresh = !self.said.contains(&l.text);
            match l.weight {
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
mod tests {
    use super::*;

    #[test]
    fn moments_wait_out_the_gap_and_never_repeat() {
        let mut t = Talk::default();
        let mut spoken = Vec::new();
        for k in 0..600 {
            let now = k as f32 * 0.1;
            // A cheer offered every second, the same two lines.
            let line = (k % 10 == 0).then(|| {
                Line::new(
                    if k % 20 == 0 {
                        "Huge flip!"
                    } else {
                        "Sparks fly!"
                    },
                    true,
                    Weight::Moment,
                )
            });
            if let Some(l) = t.offer(now, line) {
                spoken.push((now, l));
            }
        }
        assert!(spoken.len() <= 2, "{spoken:?}");
        for w in spoken.windows(2) {
            assert!(w[1].0 - w[0].0 >= Talk::GAP - 1e-3);
            assert_ne!(w[0].1.text, w[1].1.text);
        }
    }

    #[test]
    fn key_and_must_lines_wait_a_breath() {
        let mut t = Talk::default();
        assert!(
            t.offer(0.0, Some(Line::new("Bout one!", true, Weight::Must)))
                .is_some()
        );
        assert!(
            t.offer(
                0.5,
                Some(Line::new("Scoop up to FLIP!", false, Weight::Key))
            )
            .is_none()
        );
        let mut got = None;
        for k in 1..80 {
            if let Some(l) = t.offer(0.5 + k as f32 * 0.1, None) {
                got = Some((0.5 + k as f32 * 0.1, l));
                break;
            }
        }
        let (at, l) = got.unwrap();
        assert_eq!(l.text, "Scoop up to FLIP!");
        assert!(at >= Talk::BREATH - 1e-3);
    }
}
