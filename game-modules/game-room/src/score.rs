//! Ten-pin scoring for a game of any length: every frame but the last is
//! one or two balls (a strike ends it), the last frame gives bonus balls
//! after a strike or a spare. Short games (3 frames) score the same way.

#[derive(Clone, Debug)]
pub struct Card {
    pub frames: usize,
    pub rolls: Vec<u8>,
}

impl Card {
    pub fn new(frames: usize) -> Card {
        Card {
            frames: frames.max(1),
            rolls: Vec::new(),
        }
    }

    /// The rolls, split into frames (the frame being played last, partial).
    pub fn split(&self) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = Vec::new();
        let mut cur: Vec<u8> = Vec::new();
        for &r in &self.rolls {
            cur.push(r);
            let last = out.len() + 1 == self.frames;
            if Self::complete(&cur, last) {
                out.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    fn complete(frame: &[u8], last: bool) -> bool {
        if !last {
            return frame.first() == Some(&10) || frame.len() == 2;
        }
        match frame {
            [a, b] => a + b < 10 && *a < 10,
            [_, _, _] => true,
            _ => false,
        }
    }

    /// Frames finished so far.
    pub fn completed(&self) -> usize {
        let split = self.split();
        let n = split.len();
        let last_done = split
            .last()
            .is_some_and(|f| Self::complete(f, n == self.frames));
        if last_done { n } else { n.saturating_sub(1) }
    }

    pub fn done(&self) -> bool {
        self.completed() >= self.frames
    }

    /// The frame being played (0-based; `frames` once done).
    pub fn frame(&self) -> usize {
        self.completed()
    }

    /// The current frame's rolls so far.
    pub fn current(&self) -> Vec<u8> {
        if self.done() {
            return Vec::new();
        }
        let split = self.split();
        if split.len() > self.completed() {
            split.last().cloned().unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    /// Pins standing for the next ball: 10 means a fresh rack.
    pub fn standing(&self) -> u8 {
        let cur = self.current();
        let last = self.frame() + 1 == self.frames;
        match (cur.as_slice(), last) {
            ([], _) => 10,
            ([a], false) => 10 - a,
            ([a], true) => {
                if *a == 10 {
                    10
                } else {
                    10 - a
                }
            }
            ([a, b], true) => {
                if *a == 10 && *b < 10 {
                    10 - b
                } else {
                    10
                }
            }
            _ => 10,
        }
    }

    pub fn add(&mut self, pins: u8) {
        if !self.done() {
            let pins = pins.min(self.standing());
            self.rolls.push(pins);
        }
    }

    /// Running total at the end of each frame, once it can be counted.
    pub fn totals(&self) -> Vec<Option<u32>> {
        let mut out = Vec::new();
        let mut i = 0;
        let mut total = 0u32;
        let r = |k: usize| self.rolls.get(k).map(|&v| v as u32);
        for f in 0..self.frames {
            if f + 1 == self.frames {
                let split = self.split();
                let done = split.len() == self.frames && Self::complete(&split[f], true);
                out.push(done.then(|| total + split[f].iter().map(|&v| v as u32).sum::<u32>()));
                break;
            }
            let Some(a) = r(i) else {
                out.push(None);
                i += 1;
                continue;
            };
            let value = if a == 10 {
                let v = r(i + 1).zip(r(i + 2)).map(|(b, c)| 10 + b + c);
                i += 1;
                v
            } else {
                let v = match r(i + 1) {
                    Some(b) if a + b == 10 => r(i + 2).map(|c| 10 + c),
                    Some(b) => Some(a + b),
                    None => None,
                };
                i += 2;
                v
            };
            match value {
                Some(v) if out.iter().all(|o: &Option<u32>| o.is_some()) => {
                    total += v;
                    out.push(Some(total));
                }
                _ => out.push(None),
            }
        }
        out
    }

    /// The final score so far (the last counted frame).
    pub fn score(&self) -> u32 {
        self.totals().into_iter().flatten().last().unwrap_or(0)
    }

    /// What each frame's little boxes show: X, /, or the pins.
    pub fn marks(&self) -> Vec<Vec<String>> {
        let digit = |v: u8| v.to_string();
        self.split()
            .iter()
            .enumerate()
            .map(|(f, fr)| {
                let last = f + 1 == self.frames;
                let mut m = Vec::new();
                if !last {
                    match fr.as_slice() {
                        // A strike shows in the frame's right-hand box.
                        [10] => {
                            m.push(String::new());
                            m.push("X".to_string());
                        }
                        [a] => m.push(digit(*a)),
                        [a, b] => {
                            m.push(digit(*a));
                            m.push(if a + b == 10 { "/".into() } else { digit(*b) });
                        }
                        _ => {}
                    }
                    return m;
                }
                let mark = |prev_open: Option<u8>, v: u8| match prev_open {
                    Some(p) if p + v == 10 => "/".to_string(),
                    _ if v == 10 => "X".to_string(),
                    _ => digit(v),
                };
                let mut open: Option<u8> = None;
                for &v in fr {
                    m.push(mark(open, v));
                    // After a strike or a spare the rack is fresh.
                    open = match open {
                        Some(p) if p + v == 10 => None,
                        Some(_) => None,
                        None if v == 10 => None,
                        None => Some(v),
                    };
                }
                m
            })
            .collect()
    }

    pub fn strikes(&self) -> usize {
        self.marks().iter().flatten().filter(|m| *m == "X").count()
    }

    pub fn spares(&self) -> usize {
        self.marks().iter().flatten().filter(|m| *m == "/").count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(frames: usize, rolls: &[u8]) -> Card {
        let mut c = Card::new(frames);
        for &r in rolls {
            c.add(r);
        }
        c
    }

    #[test]
    fn perfect_game() {
        let c = play(10, &[10; 12]);
        assert!(c.done());
        assert_eq!(c.score(), 300);
        assert_eq!(c.strikes(), 12);
        assert_eq!(c.marks()[9], vec!["X", "X", "X"]);
    }

    #[test]
    fn all_spares() {
        let c = play(10, &[5; 21]);
        assert!(c.done());
        assert_eq!(c.score(), 150);
        assert_eq!(c.marks()[9], vec!["5", "/", "5"]);
    }

    #[test]
    fn open_game() {
        let c = play(10, &[9, 0].repeat(10));
        assert!(c.done());
        assert_eq!(c.score(), 90);
    }

    #[test]
    fn classic_card() {
        // X, 7/, 9-, X, -8, 8/, -6, X, X, X81 = 167.
        let c = play(
            10,
            &[10, 7, 3, 9, 0, 10, 0, 8, 8, 2, 0, 6, 10, 10, 10, 8, 1],
        );
        assert!(c.done());
        assert_eq!(c.score(), 167);
        let t = c.totals();
        assert_eq!(t[0], Some(20));
        assert_eq!(t[1], Some(39));
        assert_eq!(t[2], Some(48));
        assert_eq!(c.marks()[9], vec!["X", "8", "1"]);
    }

    #[test]
    fn tenth_frame_rules() {
        // Open tenth: two balls, done.
        let c = play(10, &[[0u8; 18].as_slice(), &[3, 4]].concat());
        assert!(c.done());
        assert_eq!(c.score(), 7);
        // Strike then 6: the third ball faces the 4 left.
        let mut c = play(10, &[[0u8; 18].as_slice(), &[10, 6]].concat());
        assert!(!c.done());
        assert_eq!(c.standing(), 4);
        c.add(4);
        assert!(c.done());
        assert_eq!(c.marks()[9], vec!["X", "6", "/"]);
        assert_eq!(c.score(), 20);
        // A spare earns one fresh rack.
        let mut c = play(10, &[[0u8; 18].as_slice(), &[6, 4]].concat());
        assert_eq!(c.standing(), 10);
        c.add(10);
        assert!(c.done());
        assert_eq!(c.score(), 20);
    }

    #[test]
    fn pending_bonuses() {
        let c = play(10, &[10, 3]);
        assert_eq!(c.totals()[0], None);
        assert_eq!(c.standing(), 7);
        assert_eq!(c.frame(), 1);
        let c = play(10, &[10, 3, 4]);
        assert_eq!(c.totals()[0], Some(17));
        assert_eq!(c.totals()[1], Some(24));
    }

    #[test]
    fn three_frame_game() {
        let c = play(3, &[10, 10, 10, 10, 10]);
        assert!(c.done());
        assert_eq!(c.score(), 90);
        let c = play(3, &[7, 2, 5, 5, 3, 1]);
        assert!(c.done());
        assert_eq!(c.score(), 9 + 13 + 4);
        assert_eq!(c.marks()[1], vec!["5", "/"]);
    }

    #[test]
    fn pins_never_exceed_standing() {
        let c = play(10, &[7, 9]);
        assert_eq!(c.rolls, vec![7, 3]);
    }
}
