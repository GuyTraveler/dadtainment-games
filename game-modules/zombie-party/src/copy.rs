//! One copy system for the play screen:
//! every word the players read comes from here, in fixed places that
//! never overlap.
//!
//! - **The top line names the move** (`prompt`): the same move the
//!   bubble's picture shows, named the same way (`move_name`), so a header
//!   and a bubble can never disagree. Two players asked different moves
//!   get a line each, in their colour, over their own half.
//! - **The bubble shows only the picture** (no caption under it), placed
//!   beside the asker's head (`place_bubble`), inside the play band, clear
//!   of the other player's bubble by a minimum gap and of the head itself.
//! - **Praise and news go to their own band at the foot of the screen**
//!   (`Banner`): one line at a time, queued, each held long enough to
//!   read, stale ones dropped; never over a bubble or the top line. The
//!   spot's name is news too.
//!
//! The bands (screen units: the play field is 1080 high, y up, origin at
//! the centre): the HUD chips over `TOP_BAND`; the top line in
//! `PROMPT_BAND`; bubbles only inside `BUBBLE_BAND`; the banner in
//! `BANNER_BAND`.

use dadtainment_sdk::Vec2;

#[cfg(test)]
use crate::gesture::Side;
use crate::party::Want;

/// (low, high) y of each band.
#[cfg_attr(not(test), allow(dead_code))]
pub const TOP_BAND: (f32, f32) = (440.0, 540.0);
#[cfg_attr(not(test), allow(dead_code))]
pub const PROMPT_BAND: (f32, f32) = (350.0, 430.0);
pub const BUBBLE_BAND: (f32, f32) = (-330.0, 340.0);
#[cfg_attr(not(test), allow(dead_code))]
pub const BANNER_BAND: (f32, f32) = (-485.0, -375.0);
/// The top line's and the banner's middles.
pub const PROMPT_Y: f32 = 390.0;
pub const BANNER_Y: f32 = -430.0;
/// A bubble's half size on screen (its puffs, at its largest scale).
pub const BUBBLE_HALF: Vec2 = Vec2::new(150.0, 125.0);
/// Two bubbles' middles at least this far apart (x), and a bubble this far
/// from the head it belongs to (so the face shows).
pub const BUBBLE_GAP: f32 = 330.0;
const HEAD_CLEAR: Vec2 = Vec2::new(70.0, 90.0);
/// The screen's sides: a bubble stays this far in.
const EDGE: f32 = 20.0;

/// What a move is called, everywhere (the top line; the end's cheers).
pub fn move_name(w: Want) -> &'static str {
    match w {
        Want::High(_) => "High five!",
        Want::Stomp => "Stomp, stomp, stomp!",
        Want::Catch => crate::creature::Creature::now().gift_prompt(),
        Want::Hug => "Arms out wide... then a big hug!",
        Want::Double | Want::Together => "Both hands forward: double high five!",
        Want::Low(_) => "Low five: a hand out low to the side",
        Want::Dance(crate::gesture::Move::Hips) => "Sway side to side!",
        Want::Dance(crate::gesture::Move::Wiggle) => "Wiggle your arms!",
        Want::Dance(crate::gesture::Move::Chicken) => "Chicken wings!",
        Want::Conga(_) if crate::creature::Creature::now() == crate::creature::Creature::Ghosts => {
            "Hide and seek: turn away... then back to find them!"
        }
        Want::Conga(_) => "Turn your body to face them!",
        Want::Clap => "Clap your hands!",
        Want::Freeze => "Freeze like a statue!",
        Want::Twist => "Twist: one way, then the other!",
        Want::Pull => "Both hands forward... then pull down!",
        Want::Wide => "Strike the pose: arms out wide, and hold!",
    }
}

/// What the top line says at a fiesta spot, for each player (in lane
/// order): `asks` their asks now (None: choosing with the lantern).
/// One line when alone, or when both are asked the same; else a line
/// each.
pub fn fiesta_prompt(asks: &[Option<Want>], first_choice: bool, big: bool) -> Vec<String> {
    // (A half's line is shorter: it has half the screen.)
    let line = |a: Option<Want>, half: bool| -> String {
        match a {
            Some(Want::Catch) if half => "Cup your hands: catch!".into(),
            Some(Want::Hug) if half => "Arms wide... then a hug!".into(),
            Some(w) => move_name(w).to_string(),
            None if big => String::new(),
            None if half => "Turn to choose a sleeper".into(),
            None if first_choice => "Turn your body to shine your lantern on a sleeper".into(),
            None => "Turn to choose who wakes next".into(),
        }
    };
    if asks.len() <= 1 || asks.windows(2).all(|w| same(w[0], w[1])) {
        return vec![line(asks.first().copied().flatten(), false)];
    }
    asks.iter().map(|&a| line(a, true)).collect()
}

/// A line fits half the screen at the top line's size (44: about 21
/// units a letter; a half is 960 wide, kept 80 clear of the middle).
#[cfg_attr(not(test), allow(dead_code))]
pub fn fits_half(text: &str) -> bool {
    text.chars().count() as f32 * 21.0 <= 960.0 - 80.0
}

fn same(a: Option<Want>, b: Option<Want>) -> bool {
    match (a, b) {
        (Some(Want::High(_)), Some(Want::High(_))) => true,
        (a, b) => a == b,
    }
}

/// A point in the picture, a margin inside its edges and below the top
/// line (a cue may point at it).
pub fn on_screen(p: Vec2, field: Vec2) -> bool {
    let half = field * 0.5;
    p.x.abs() < half.x - 80.0 && p.y > -half.y + 40.0 && p.y < PROMPT_BAND.0
}

/// The parade's top line: marching; a friend to steer to; the bursts.
pub fn parade_prompt(friend_ahead: Option<f32>, time: f32, arrived: bool) -> String {
    if arrived {
        return String::new();
    }
    match friend_ahead {
        Some(off) if off > 0.0 => "Turn right to gather the sleepy friend!".into(),
        Some(_) => "Turn left to gather the sleepy friend!".into(),
        None if (time / 7.0) as u32 % 2 == 1 => format!(
            "Both arms up together: {}!",
            crate::creature::Creature::now().burst()
        ),
        None => "March in place to lead the parade!".into(),
    }
}

/// Where a bubble goes for a head at `head` (screen units), on the side
/// `prefer` (-1 left, 1 right) first, clear of `others` (the other
/// players' bubbles, placed first) and inside the bubble band.
pub fn place_bubble(head: Vec2, prefer: f32, field: Vec2, others: &[Vec2]) -> Vec2 {
    let half = field * 0.5;
    let lo = BUBBLE_BAND.0 + BUBBLE_HALF.y;
    let hi = BUBBLE_BAND.1 - BUBBLE_HALF.y;
    let clamp = |p: Vec2| {
        Vec2::new(
            p.x.clamp(
                -half.x + EDGE + BUBBLE_HALF.x,
                half.x - EDGE - BUBBLE_HALF.x,
            ),
            p.y.clamp(lo, hi),
        )
    };
    let side = if prefer < 0.0 { -1.0 } else { 1.0 };
    let beside = BUBBLE_HALF.x + HEAD_CLEAR.x;
    let candidates = [
        Vec2::new(head.x + side * beside, head.y + 40.0),
        Vec2::new(head.x, head.y + BUBBLE_HALF.y + HEAD_CLEAR.y),
        Vec2::new(head.x - side * beside, head.y + 40.0),
        Vec2::new(head.x + side * beside * 1.6, head.y),
    ];
    // Clear of every other bubble: apart across, or one above the other.
    let clear_others = |p: Vec2| {
        others.iter().all(|o| {
            (o.x - p.x).abs() >= BUBBLE_GAP || (o.y - p.y).abs() >= BUBBLE_HALF.y * 2.0 + 10.0
        })
    };
    let clear_head = |p: Vec2| {
        (p.x - head.x).abs() >= BUBBLE_HALF.x + HEAD_CLEAR.x - 1.0
            || (p.y - head.y) >= BUBBLE_HALF.y + HEAD_CLEAR.y - 1.0
            || (head.y - p.y) >= BUBBLE_HALF.y + HEAD_CLEAR.y - 1.0
    };
    for c in candidates {
        let p = clamp(c);
        if clear_head(p) && clear_others(p) {
            return p;
        }
    }
    // Nowhere clear of the head: at least clear of the other bubbles, as
    // near the first choice as can be (across, then a row up or down).
    let first = clamp(candidates[0]);
    for dy in [
        0.0,
        BUBBLE_HALF.y * 2.0 + 12.0,
        -(BUBBLE_HALF.y * 2.0 + 12.0),
    ] {
        for k in 0..48 {
            let dx = (k / 2) as f32 * 40.0 * if k % 2 == 0 { 1.0 } else { -1.0 };
            let p = clamp(first + Vec2::new(dx, dy));
            if clear_others(p) {
                return p;
            }
        }
    }
    first
}

/// The top line's part for player `k` of `n` (the halves, or the whole
/// width alone) and its size.
pub fn part_x(k: usize, n: usize, w: f32) -> f32 {
    let n = n.max(1);
    (k as f32 + 0.5) / n as f32 * w - w * 0.5
}

pub const PART_SIZE: f32 = 44.0;

/// The banner at the foot of the screen: one line at a time, queued.
#[derive(Default, Debug)]
pub struct Banner {
    /// Waiting lines: text, colour (rgb), size, how long to show, age.
    queue: Vec<Line>,
    /// The line showing: it, how long it has shown.
    pub now: Option<(Line, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub color: [f32; 4],
    pub size: f32,
    pub secs: f32,
    pub age: f32,
}

/// Each line shows at least this long before the next (s); a queued line
/// older than STALE is dropped (the moment has passed); at most QUEUE
/// wait.
pub const MIN_SHOW: f32 = 1.3;
const STALE: f32 = 4.0;
const QUEUE: usize = 3;

impl Banner {
    /// Queues a line (`urgent`: to the front of the queue).
    pub fn say(&mut self, text: &str, color: [f32; 4], size: f32, secs: f32, urgent: bool) {
        if self.now.as_ref().is_some_and(|(l, _)| l.text == text)
            || self.queue.iter().any(|l| l.text == text)
        {
            return;
        }
        let line = Line {
            text: text.to_string(),
            color,
            size,
            secs: secs.max(MIN_SHOW),
            age: 0.0,
        };
        if urgent {
            self.queue.insert(0, line);
        } else {
            self.queue.push(line);
        }
        self.queue.truncate(QUEUE);
    }

    /// Advances `dt`: the line to show now, if it changed (Some(None):
    /// nothing now).
    pub fn step(&mut self, dt: f32) -> Option<Option<Line>> {
        for l in &mut self.queue {
            l.age += dt;
        }
        self.queue.retain(|l| l.age < STALE);
        let mut changed = None;
        if let Some((l, t)) = self.now.as_mut() {
            *t += dt;
            let done = *t >= l.secs || (*t >= MIN_SHOW && !self.queue.is_empty());
            if done {
                self.now = None;
                changed = Some(None);
            }
        }
        if self.now.is_none() && !self.queue.is_empty() {
            let l = self.queue.remove(0);
            self.now = Some((l.clone(), 0.0));
            changed = Some(Some(l));
        }
        changed
    }

    pub fn clear(&mut self) {
        self.queue.clear();
        self.now = None;
    }

    /// Lines in all (showing and waiting).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> usize {
        self.queue.len() + self.now.is_some() as usize
    }
}

/// Does a text line at `y` (centre) of `size` stay inside `band`?
#[cfg_attr(not(test), allow(dead_code))]
pub fn in_band(y: f32, size: f32, band: (f32, f32)) -> bool {
    y - size * 0.55 >= band.0 && y + size * 0.55 <= band.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::Move;

    const FIELD: Vec2 = Vec2::new(1920.0, 1080.0);

    fn rect_overlap(a: Vec2, ah: Vec2, b: Vec2, bh: Vec2) -> bool {
        (a.x - b.x).abs() < ah.x + bh.x && (a.y - b.y).abs() < ah.y + bh.y
    }

    #[test]
    fn the_bands_never_overlap() {
        let bands = [TOP_BAND, PROMPT_BAND, BUBBLE_BAND, BANNER_BAND];
        for (i, a) in bands.iter().enumerate() {
            for b in &bands[i + 1..] {
                assert!(a.1 <= b.0 || b.1 <= a.0, "{a:?} {b:?}");
            }
        }
        assert!(in_band(PROMPT_Y, 50.0, PROMPT_BAND));
        assert!(in_band(BANNER_Y, 62.0, BANNER_BAND));
        assert!(in_band(BANNER_Y, 84.0, BANNER_BAND));
    }

    /// Evidence 1 and 2 (`10-sk-copy-mismatch`, `sk2_01`): "Sway your
    /// skirt from side to side!" over a bubble saying "Shake your hips!";
    /// "Reach out and light the candle!" over "High five!". The top line
    /// is the move's one name now, and the bubble has no words.
    #[test]
    fn the_top_line_and_the_bubble_name_the_same_move() {
        for w in [
            Want::High(Side::Left),
            Want::High(Side::Right),
            Want::Stomp,
            Want::Catch,
            Want::Hug,
        ] {
            let p = fiesta_prompt(&[Some(w)], false, false);
            assert_eq!(p, vec![move_name(w).to_string()]);
        }
        assert_eq!(move_name(Want::Dance(Move::Hips)), "Sway side to side!");
        for w in [
            Want::Dance(Move::Hips),
            Want::Dance(Move::Wiggle),
            Want::High(Side::Left),
        ] {
            let n = move_name(w).to_lowercase();
            assert!(!n.contains("skirt") && !n.contains("candle"), "{n}");
        }
    }

    /// Evidence 4 (`12-sk-bubble-collision`): the two players' bubbles
    /// overlapped and their captions garbled. Bubbles keep a gap; two
    /// different asks get a line each (never run together).
    #[test]
    fn two_bubbles_never_overlap_and_two_asks_get_a_line_each() {
        for hx in [-300.0f32, -150.0, -60.0, 0.0] {
            for hy in [-200.0f32, 0.0, 150.0, 260.0, 330.0] {
                let a = place_bubble(Vec2::new(hx, hy), -1.0, FIELD, &[]);
                let b = place_bubble(Vec2::new(-hx + 40.0, hy - 30.0), 1.0, FIELD, &[a]);
                assert!(
                    !rect_overlap(a, BUBBLE_HALF, b, BUBBLE_HALF),
                    "{hx} {hy}: {a} {b}"
                );
                // The same head (the Big Sleeper's two steps).
                let c = place_bubble(Vec2::new(hx, hy), 1.0, FIELD, &[a]);
                assert!(
                    !rect_overlap(a, BUBBLE_HALF, c, BUBBLE_HALF),
                    "{hx} {hy}: {a} {c}"
                );
            }
        }
        let p = fiesta_prompt(
            &[Some(Want::High(Side::Left)), Some(Want::Stomp)],
            false,
            false,
        );
        assert_eq!(p.len(), 2);
        // Each half's line fits its half (never running into the other).
        for a in [
            None,
            Some(Want::High(Side::Left)),
            Some(Want::Stomp),
            Some(Want::Catch),
            Some(Want::Hug),
        ] {
            for b in [None, Some(Want::Stomp), Some(Want::Catch), Some(Want::Hug)] {
                for l in fiesta_prompt(&[a, b], true, false) {
                    assert!(
                        fiesta_prompt(&[a, b], true, false).len() == 1 || fits_half(&l),
                        "{l}"
                    );
                }
            }
        }
        for w in [
            Want::Double,
            Want::Low(Side::Left),
            Want::Clap,
            Want::Freeze,
            Want::Twist,
            Want::Pull,
            Want::Wide,
            Want::Conga(Side::Left),
            Want::Dance(crate::gesture::Move::Hips),
        ] {
            assert!(fits_half(move_name(w)), "{}", move_name(w));
        }
        let p = fiesta_prompt(
            &[Some(Want::High(Side::Left)), Some(Want::High(Side::Right))],
            false,
            false,
        );
        assert_eq!(p, vec!["High five!".to_string()]);
    }

    /// Evidence 5, 6 and 8 (`13`, `sk2_05`, `05`): praise ("Let's dance!",
    /// "Woo-hoo!") and the spot's name ("The Town Square") drawn over a
    /// bubble. Bubbles stay in their band, the banner in its own, and a
    /// bubble never covers its own asker's face.
    #[test]
    fn bubbles_stay_out_of_the_top_line_and_the_banner() {
        for hx in [-900.0f32, -500.0, 0.0, 500.0, 900.0] {
            for hy in [-520.0f32, -300.0, 0.0, 200.0, 400.0, 540.0] {
                for prefer in [-1.0, 1.0] {
                    let b = place_bubble(Vec2::new(hx, hy), prefer, FIELD, &[]);
                    assert!(
                        b.y - BUBBLE_HALF.y >= BUBBLE_BAND.0 - 0.5
                            && b.y + BUBBLE_HALF.y <= BUBBLE_BAND.1 + 0.5,
                        "{hx} {hy}: {b}"
                    );
                    assert!(b.x.abs() + BUBBLE_HALF.x <= FIELD.x * 0.5, "{b}");
                    // The face shows (a head inside the play band).
                    if (BUBBLE_BAND.0..BUBBLE_BAND.1).contains(&hy) && hx.abs() < 600.0 {
                        assert!(
                            !rect_overlap(b, BUBBLE_HALF, Vec2::new(hx, hy), Vec2::new(40.0, 40.0)),
                            "{hx} {hy}: {b}"
                        );
                    }
                }
            }
        }
    }

    /// Evidence 3 and 7 (`11-sk-banner-collision`, `06`): "Red: double
    /// high five!" over "Together! Everybody's awake!", "Let's dance!"
    /// under "Everybody's awake!". One line at a time, each held to be
    /// read, in order; urgent news first.
    #[test]
    fn the_banner_shows_one_line_at_a_time_and_holds_each() {
        let mut b = Banner::default();
        b.say("The Plaza", [1.0; 4], 84.0, 2.2, false);
        b.say("Red woke the guitarrón!", [1.0; 4], 62.0, 1.6, false);
        b.say("The Big Sleeper is awake!", [1.0; 4], 84.0, 2.4, true);
        let mut shown: Vec<String> = Vec::new();
        let mut t = 0.0;
        let mut since = 0.0;
        while t < 10.0 {
            if let Some(change) = b.step(0.05) {
                if let Some(l) = change {
                    assert!(shown.is_empty() || since >= MIN_SHOW - 0.06, "{since}");
                    shown.push(l.text);
                    since = 0.0;
                }
            }
            // Never two at once.
            assert!(b.now.iter().count() <= 1);
            since += 0.05;
            t += 0.05;
        }
        assert_eq!(
            shown,
            vec![
                "The Big Sleeper is awake!",
                "The Plaza",
                "Red woke the guitarrón!"
            ]
        );
        // The same line twice is said once.
        b.say("Hooray!", [1.0; 4], 62.0, 1.5, false);
        b.say("Hooray!", [1.0; 4], 62.0, 1.5, false);
        assert_eq!(b.len(), 1);
    }

    /// Stale news is dropped (a pile-up never plays out late).
    #[test]
    fn stale_lines_are_dropped() {
        let mut b = Banner::default();
        b.say("A", [1.0; 4], 62.0, 3.9, false);
        b.step(0.01);
        for k in 0..3 {
            b.say(&format!("L{k}"), [1.0; 4], 62.0, 3.9, false);
        }
        let mut shown = Vec::new();
        for _ in 0..400 {
            if let Some(Some(l)) = b.step(0.05) {
                shown.push(l.text);
            }
        }
        assert!(shown.len() < 3, "{shown:?}");
    }

    #[test]
    fn the_parade_line_names_one_thing() {
        assert_eq!(
            parade_prompt(Some(1.0), 0.0, false),
            "Turn right to gather the sleepy friend!"
        );
        assert_eq!(
            parade_prompt(Some(-1.0), 0.0, false),
            "Turn left to gather the sleepy friend!"
        );
        assert!(parade_prompt(None, 0.0, false).contains("March"));
        assert!(parade_prompt(None, 8.0, false).contains("arms up"));
        assert!(parade_prompt(None, 8.0, true).is_empty());
    }
}
