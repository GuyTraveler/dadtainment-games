//! What the game says aloud (dadtainment_sdk::speech): the questions for the
//! youngest players (who may not read yet), praise, hints, and the pet's
//! adventures, in a warm voice. Older players' questions aren't read out
//! (they read faster than a voice speaks), but everyone hears the
//! adventure.
//!
//! Every fixed line is pre-rendered at build time into the package
//! (`assets/say/`, DadTainment's tools/tts with Kokoro-82M), so on the phone
//! they're only sounds. `all_lines()` lists them: a test writes it to
//! `say-lines.txt` (`SAY_LINES=1 cargo test -p number-garden
//! write_say_lines`), and another checks that everything the game can say
//! is on it. Nothing is said on the Play Card (its rule): the round's
//! words start with the round.

use crate::pet::STAGES;
use crate::skills::{LADDER, Question};
#[cfg(test)]
use crate::{
    adventure::{CREATURES, friend_line, hello_line},
    pet::Pet,
    skills::{Rand, generate},
};

/// Read the question aloud for this skill (the youngest rungs).
pub fn reads_aloud(skill: usize) -> bool {
    LADDER[skill].young
}

/// A question a pre-reader can't work out from its picture (a shape's
/// name, a word, a letter): it's always read to them.
pub fn must_hear(skill: usize) -> bool {
    reads_aloud(skill) && matches!(LADDER[skill].key, "shapes" | "words" | "letters")
}

/// The words for a question, as said aloud.
pub fn question(q: &Question) -> String {
    let p = q.prompt.as_str();
    match LADDER[q.skill].key {
        "count5" | "count10" => "How many?".into(),
        "more10" => "Which is the most?".into(),
        "tens" => "What number is this?".into(),
        "shapes" => format!("{}!", p),
        "words" => format!("Find the word {}!", p.trim_start_matches("Find: ")),
        "letters" => {
            let right = &q.answers[q.correct].label;
            format!("Which letter does {right}{} start with?", &p[1..])
        }
        "make10" => {
            let a = p.split_whitespace().next().unwrap_or("");
            format!("{a} and what make 10?")
        }
        _ => format!("What is {p}?"),
    }
}

/// An answer read aloud as a hand rests on its pad (the youngest rungs):
/// the number, the word, the shape's name, or the letter (said as its
/// name: "B").
pub fn answer(q: &Question, i: usize) -> Option<String> {
    let a = q.answers.get(i)?;
    reads_aloud(q.skill).then(|| {
        if LADDER[q.skill].key == "letters" {
            a.label.to_uppercase()
        } else {
            a.label.clone()
        }
    })
}

pub const PRAISE: [&str; 6] = [
    "Yes!",
    "You got it!",
    "Super!",
    "Great thinking!",
    "Brilliant!",
    "Hooray!",
];
/// Once the answer has been shown (a pick that wasn't it): kind words for
/// learning it, never about the pick.
pub const PRAISE_SHOWN: [&str; 2] = ["That's the one!", "Now you know it!"];
pub const FIRST: &str = "Reach out and hold your answer!";
pub const LETS_GO: &str = "Let's go on an adventure!";
pub const LOOK: &str = "Look what grew!";

/// The pet's line.
pub fn grew(name: &str, stage: u8) -> String {
    format!("Wow! {name} grew into a {}!", STAGES[stage as usize].0)
}

/// What a line is, for the speech budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A seat's question read aloud (its slot, its question's number).
    Question(usize, u32),
    /// A hint read aloud after a pick that wasn't it.
    Hint(usize, u32),
    /// An answer read as a hand rests on its pad.
    Answer(usize, u32),
    /// A new friend: the only line that goes ahead of a question.
    Friend,
    /// The adventure's other words (a creature's hello, the round's first
    /// words): said if there's room soon, else dropped.
    Hello,
    /// Praise: only into silence (the board always shows it).
    Cheer,
}

impl Kind {
    /// A learning read: never dropped by the core as a repeat
    /// (`Ctx::say_read`), and spaced by this budget instead.
    pub fn read(self) -> bool {
        matches!(self, Kind::Question(..) | Kind::Hint(..) | Kind::Answer(..))
    }
}

/// The least time between the starts of two lines, across both children
/// (a speech budget: calm, never a stream of words).
pub const GAP: f32 = 4.0;
/// With two children: a little longer.
pub const GAP_TWO: f32 = 4.5;
/// An answer read that waited this long is no longer wanted.
const STALE: f32 = 2.5;
/// A hello that waited this long is dropped (the creature is already there).
const HELLO_STALE: f32 = 3.5;
/// Praise that waited this long is no longer wanted.
const CHEER_STALE: f32 = 3.0;
/// Praise only after this much quiet beyond the gap.
const CHEER_QUIET: f32 = 1.5;
/// A question that isn't needed (words the child already heard, read
/// lately) isn't read within this long of the other child's same words.
const SAME_WORDS: f32 = 12.0;

/// One waiting line.
#[derive(Debug, Clone)]
struct Wait {
    kind: Kind,
    text: String,
    bright: bool,
    at: f32,
    /// A question that must be read (new words to the child, or none of
    /// their last two was read): never dropped, and its pads wait for it.
    needed: bool,
}

/// The game's speech budget: one line at a time, at least `gap` apart.
/// Order: a new friend; the questions that must be read, the two children
/// taking turns; hints; other questions; a hello (if still fresh); a
/// hovered answer; praise only into silence. A read for a question that has
/// moved on is dropped, never said late.
#[derive(Debug)]
pub struct Budget {
    /// The least time between two lines' starts (s).
    pub gap: f32,
    waiting: Vec<Wait>,
    last: Option<f32>,
    /// The last question read: its seat, words, when.
    last_question: Option<(usize, String, f32)>,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            gap: GAP,
            waiting: Vec::new(),
            last: None,
            last_question: None,
        }
    }
}

impl Budget {
    /// Wants a line said (`bright`: the pet and creatures' voice).
    pub fn push(&mut self, kind: Kind, text: &str, bright: bool, now: f32) {
        self.push_line(kind, text, bright, now, false);
    }

    /// Wants a seat's question read; `needed`: it must be (see [`Wait`]).
    pub fn push_question(&mut self, slot: usize, n: u32, text: &str, needed: bool, now: f32) {
        self.push_line(Kind::Question(slot, n), text, false, now, needed);
    }

    fn push_line(&mut self, kind: Kind, text: &str, bright: bool, now: f32, needed: bool) {
        // (One per seat and kind: a newer one replaces it.)
        self.waiting.retain(|w| w.kind != kind);
        self.waiting.push(Wait {
            kind,
            text: text.to_string(),
            bright,
            at: now,
            needed,
        });
    }

    /// The line to say now, if any: `live(slot)` is that seat's current
    /// question number.
    pub fn next(
        &mut self,
        now: f32,
        live: impl Fn(usize) -> Option<u32>,
    ) -> Option<(Kind, String, bool)> {
        let same = self.last_question.clone();
        self.waiting.retain(|w| match w.kind {
            Kind::Question(s, n) => {
                live(s) == Some(n)
                    && (w.needed
                        || !same.as_ref().is_some_and(|(seat, t, at)| {
                            *seat != s && *t == w.text && now - at < SAME_WORDS
                        }))
            }
            Kind::Hint(s, n) => live(s) == Some(n),
            Kind::Answer(s, n) => live(s) == Some(n) && now - w.at < STALE,
            Kind::Friend => now - w.at < 15.0,
            Kind::Hello => now - w.at < HELLO_STALE,
            Kind::Cheer => now - w.at < CHEER_STALE,
        });
        if self.last.is_some_and(|t| now - t < self.gap) {
            return None;
        }
        let last_seat = self.last_question.as_ref().map(|q| q.0);
        let quiet = self.last.is_none_or(|t| now - t >= self.gap + CHEER_QUIET);
        let alone = self.waiting.len() == 1;
        let rank = |w: &Wait| -> Option<(u8, u8, i64)> {
            let again = match w.kind {
                Kind::Question(s, _) | Kind::Hint(s, _) => u8::from(Some(s) == last_seat),
                _ => 0,
            };
            let r = match w.kind {
                Kind::Friend => 0,
                Kind::Question(..) if w.needed => 1,
                Kind::Hint(..) => 2,
                Kind::Question(..) => 3,
                Kind::Hello => 4,
                Kind::Answer(..) => 5,
                Kind::Cheer if quiet && alone => 6,
                Kind::Cheer => return None,
            };
            Some((r, again, (w.at * 1000.0) as i64))
        };
        let i = (0..self.waiting.len())
            .filter_map(|i| rank(&self.waiting[i]).map(|r| (r, i)))
            .min()?
            .1;
        let w = self.waiting.remove(i);
        self.last = Some(now);
        if let Kind::Question(seat, _) = w.kind {
            self.last_question = Some((seat, w.text.clone(), now));
        }
        Some((w.kind, w.text, w.bright))
    }
}

/// Every line the game says that can be pre-rendered: (bright voice, text).
#[cfg(test)]
pub fn all_lines() -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |bright: bool, s: String| {
        if seen.insert((bright, s.clone())) {
            out.push((bright, s));
        }
    };
    for s in PRAISE
        .iter()
        .chain(&PRAISE_SHOWN)
        .chain(&[FIRST, LETS_GO, LOOK])
    {
        add(false, s.to_string());
    }
    for c in &CREATURES {
        for visit in [false, true] {
            add(false, hello_line(c, visit));
            add(true, friend_line(c, visit));
        }
    }
    // (The game's pet has one name now: no pet screen to rename it.)
    let name = Pet::default().name();
    for stage in 1..STAGES.len() as u8 {
        add(true, grew(name, stage));
    }
    // The young questions, their hints and answers, over every number they
    // use (generated: the same generator the game uses, swept widely).
    for (i, sk) in LADDER.iter().enumerate().filter(|(i, _)| reads_aloud(*i)) {
        let _ = sk;
        let mut rng = Rand::new(i as u32 * 7919 + 1);
        for k in 0..8000 {
            let q = generate(i, (k % 11) as f32 / 10.0, &mut rng);
            add(false, question(&q));
            add(false, q.hint.clone());
            for a in 0..q.answers.len() {
                if let Some(l) = answer(&q, a) {
                    add(false, l);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_the_game_can_say_is_pre_rendered() {
        let lines = all_lines();
        let has = |s: &str| lines.iter().any(|l| !l.0 && l.1 == s);
        // Other seeds than the list's: every young question and hint is on it.
        let mut rng = Rand::new(424242);
        for (i, _) in LADDER.iter().enumerate().filter(|(i, _)| reads_aloud(*i)) {
            for k in 0..500 {
                let q = generate(i, (k % 7) as f32 / 6.0, &mut rng);
                assert!(has(&question(&q)), "{}", question(&q));
                assert!(has(&q.hint), "{}", q.hint);
                for a in 0..q.answers.len() {
                    let l = answer(&q, a).expect("the youngest's answers are read");
                    assert!(has(&l), "{l}");
                }
            }
        }
        assert!(lines.len() < 900, "{} lines", lines.len());
    }

    #[test]
    fn spoken_questions_read_naturally() {
        let mut rng = Rand::new(5);
        let key = |k: &str| crate::skills::by_key(k).unwrap();
        let q = generate(key("add5"), 0.5, &mut rng);
        assert!(question(&q).starts_with("What is ") && question(&q).contains('+'));
        let q = generate(key("words"), 0.5, &mut rng);
        assert_eq!(
            question(&q),
            format!("Find the word {}!", q.answers[q.correct].label)
        );
        let q = generate(key("letters"), 0.5, &mut rng);
        assert!(question(&q).starts_with("Which letter does "));
        let q = generate(key("make10"), 0.5, &mut rng);
        assert!(question(&q).ends_with("make 10?"));
        // Answers read as themselves, a letter by its name; older rungs'
        // answers aren't read.
        let q = generate(key("letters"), 0.5, &mut rng);
        assert_eq!(answer(&q, 0), Some(q.answers[0].label.to_uppercase()));
        let q = generate(key("count10"), 0.5, &mut rng);
        assert_eq!(answer(&q, 3), Some(q.answers[3].label.clone()));
        let q = generate(key("times34"), 0.5, &mut rng);
        assert_eq!(answer(&q, 0), None);
        // Kind words only.
        for (_, l) in all_lines() {
            for w in ["wrong", "miss", "fail", "lose", "beat", "bad"] {
                assert!(
                    !l.to_lowercase()
                        .split(|c: char| !c.is_alphabetic())
                        .any(|x| x == w),
                    "{l}"
                );
            }
        }
    }

    #[test]
    fn the_budget_reads_needed_questions_fairly_and_keeps_quiet() {
        let live = |s: usize| Some(if s == 0 { 3 } else { 7 });
        let mut b = Budget::default();
        b.push(Kind::Hello, "A shy Puff Cloud is here!", false, 0.0);
        b.push_question(0, 3, "Find the star!", true, 0.0);
        b.push_question(1, 7, "Find the word cat!", true, 0.0);
        b.push(Kind::Cheer, "Yes!", false, 0.0);
        // Needed questions first, the two children taking turns (Red was
        // read last time, so Blue goes first), never two within the gap.
        b.last_question = Some((0, "How many?".into(), -10.0));
        assert_eq!(
            b.next(0.0, live).map(|l| l.1),
            Some("Find the word cat!".into())
        );
        assert_eq!(b.next(2.0, live), None);
        assert_eq!(
            b.next(4.0, live).map(|l| l.1),
            Some("Find the star!".into())
        );
        // The hello waited too long and the praise wasn't into silence:
        // both dropped, nothing said late.
        assert_eq!(b.next(8.0, live), None);
        // Only a new friend goes ahead of a needed question.
        b.push_question(0, 3, "Find the star!", true, 9.0);
        b.push(
            Kind::Friend,
            "Hooray! Puff Cloud is our friend now!",
            true,
            9.0,
        );
        b.push(Kind::Hello, "A shy Bumble Bean is here!", false, 9.0);
        assert_eq!(b.next(9.0, live).unwrap().0, Kind::Friend);
        assert_eq!(b.next(13.0, live).unwrap().0, Kind::Question(0, 3));
        // A question the child doesn't need (words heard, read lately) is
        // left out right after the other child's same words: quiet.
        b.push_question(1, 7, "Find the star!", false, 14.0);
        assert_eq!(b.next(18.0, live), None);
        // Praise plays into silence.
        b.push(Kind::Cheer, "Yes!", false, 23.0);
        assert_eq!(b.next(23.0, live).map(|l| l.1), Some("Yes!".into()));
        assert!(Kind::Question(0, 1).read() && !Kind::Cheer.read() && !Kind::Friend.read());
    }

    /// Writes the list for DadTainment's tools/tts.
    #[test]
    fn write_say_lines() {
        if std::env::var("SAY_LINES").is_err() {
            return;
        }
        let mut text = String::from(
            "# Sprout Quest's spoken lines (talk.rs all_lines), for DadTainment's tools/tts.\n",
        );
        for (bright, l) in all_lines() {
            text.push_str(&if bright {
                format!("bright|{l}\n")
            } else {
                format!("{l}\n")
            });
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/say-lines.txt");
        std::fs::write(path, text).unwrap();
    }
}
