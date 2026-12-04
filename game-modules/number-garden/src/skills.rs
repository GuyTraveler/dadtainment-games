//! The skill ladder, K to grade 6, and the questions each skill makes.
//!
//! Questions are generated, never from a fixed bank: each skill has a
//! difficulty knob (0..1, the learner's level in it, learner.rs) that
//! widens its numbers. Every question comes with a picture that helps
//! (dots, a ten-frame, a number line, base-ten blocks, an array, shares,
//! fraction bars, a tenths strip):
//! - **young** skills (K and grade 1) show it from the start and use few
//!   words (a big "3 + 2", dots to count); the hint counts it out with
//!   them;
//! - older skills show it as the hint after a first try that didn't land.
//!
//! The wrong choices are the near misses a child really makes (one off, a
//! ten off, the digits swapped, adding instead of multiplying), so a right
//! answer means they knew it, and a wrong one is a teachable moment.

/// A small, fast random source (xorshift32): the same seed, the same
/// questions (tests, screenshots).
#[derive(Clone, Copy, Debug)]
pub struct Rand(pub u32);

impl Rand {
    pub fn new(seed: u32) -> Rand {
        Rand(seed.wrapping_mul(2_654_435_761).max(1))
    }
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// 0..1
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    /// lo..=hi
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next() as i64) % (hi - lo + 1)
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.next() as usize % items.len()]
    }
}

/// The strands of the ladder (each grows its own plant in the garden).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strand {
    Counting,
    AddSub,
    PlaceValue,
    Times,
    Fractions,
    Decimals,
    /// Early reading: finding a word, its first letter.
    Words,
    /// Naming shapes.
    Shapes,
}

impl Strand {
    pub const ALL: [Strand; 8] = [
        Strand::Counting,
        Strand::AddSub,
        Strand::PlaceValue,
        Strand::Times,
        Strand::Fractions,
        Strand::Decimals,
        Strand::Words,
        Strand::Shapes,
    ];

    /// Maths (the reading and shape rungs are for the youngest only).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn maths(self) -> bool {
        !matches!(self, Strand::Words | Strand::Shapes)
    }
}

/// The words for early reading: short, sound-it-out words, each with
/// three real words that look alike (a letter changed, or the same
/// letters muddled): the near misses.
pub const WORDS: [(&str, [&str; 3]); 24] = [
    ("cat", ["cut", "hat", "cap"]),
    ("dog", ["dig", "log", "dot"]),
    ("sun", ["run", "bun", "sum"]),
    ("hat", ["hot", "cat", "ham"]),
    ("bed", ["bet", "red", "bud"]),
    ("pig", ["big", "peg", "pin"]),
    ("cup", ["cap", "pup", "cut"]),
    ("red", ["rod", "bed", "rid"]),
    ("big", ["bag", "pig", "bug"]),
    ("run", ["ran", "sun", "rug"]),
    ("sit", ["sat", "six", "hit"]),
    ("top", ["tip", "mop", "tap"]),
    ("map", ["mop", "cap", "mat"]),
    ("fox", ["box", "fix", "fog"]),
    ("bus", ["bun", "but", "bud"]),
    ("hen", ["ten", "pen", "men"]),
    ("net", ["nut", "ten", "pet"]),
    ("log", ["leg", "dog", "lot"]),
    ("mug", ["bug", "rug", "hug"]),
    ("pen", ["pin", "hen", "pet"]),
    ("bat", ["bit", "cat", "bag"]),
    ("fan", ["fin", "van", "fun"]),
    ("jam", ["ham", "jet", "ram"]),
    ("box", ["fox", "bag", "boy"]),
];

/// The shapes, by how they're drawn (board.rs `shape_points`), easiest
/// first; and the pairs that are easy to mix up.
pub const SHAPES: [&str; 8] = [
    "circle",
    "square",
    "triangle",
    "star",
    "rectangle",
    "oval",
    "diamond",
    "hexagon",
];
const SHAPE_TWINS: [(usize, usize); 4] = [(0, 5), (1, 4), (1, 6), (2, 6)];

/// One rung of the ladder.
#[derive(Clone, Copy, Debug)]
pub struct Skill {
    /// Its stable id (start options, the levels' first rungs).
    pub key: &'static str,
    /// On the garden screen ("New flower: Counting to 5!").
    pub name: &'static str,
    /// The school grade (the ladder's order, checked by the tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub grade: &'static str,
    pub strand: Strand,
    /// The picture shows from the start, few words (K and grade 1).
    pub young: bool,
}

/// Every question offers four answers, one on each of the player's pads
/// (pads.rs). (The skill key "more10" is kept for saves; it now asks which
/// of four groups is the most.)
pub const OPTIONS: usize = 4;

const fn skill(
    key: &'static str,
    name: &'static str,
    grade: &'static str,
    strand: Strand,
    young: bool,
) -> Skill {
    Skill {
        key,
        name,
        grade,
        strand,
        young,
    }
}

use Strand::*;

/// The ladder, easiest first. A child climbs it in order; mastered rungs
/// come back now and then for review (learner.rs).
pub const LADDER: [Skill; 33] = [
    skill("count5", "Counting to 5", "K", Counting, true),
    skill("shapes", "Naming shapes", "K", Shapes, true),
    skill("count10", "Counting to 10", "K", Counting, true),
    skill("words", "Finding a word", "K", Words, true),
    skill("more10", "Which is most", "K", Counting, true),
    skill("letters", "First letters", "K", Words, true),
    skill("add5", "Adding within 5", "K", AddSub, true),
    skill("sub5", "Taking away within 5", "K", AddSub, true),
    skill("add10", "Adding within 10", "1", AddSub, true),
    skill("sub10", "Taking away within 10", "1", AddSub, true),
    skill("make10", "Making 10", "1", AddSub, true),
    skill("add20", "Adding within 20", "1", AddSub, true),
    skill("sub20", "Taking away within 20", "1", AddSub, true),
    skill("tens", "Tens and ones", "1", PlaceValue, true),
    skill(
        "compare100",
        "Comparing numbers to 100",
        "2",
        PlaceValue,
        false,
    ),
    skill("add100", "Adding within 100", "2", AddSub, false),
    skill("sub100", "Taking away within 100", "2", AddSub, false),
    skill(
        "hundreds",
        "Hundreds, tens and ones",
        "2",
        PlaceValue,
        false,
    ),
    skill("times2510", "Times tables: 2, 5 and 10", "3", Times, false),
    skill("times34", "Times tables: 3 and 4", "3", Times, false),
    skill("times6789", "Times tables: 6 to 9", "3", Times, false),
    skill("divide", "Division facts", "3", Times, false),
    skill("fractions", "Fractions of a shape", "3", Fractions, false),
    skill("fraccompare", "Comparing fractions", "4", Fractions, false),
    skill("fracequiv", "Equivalent fractions", "4", Fractions, false),
    skill("mult2", "Two-digit times one-digit", "4", Times, false),
    skill("tenths", "Tenths and hundredths", "4", Decimals, false),
    skill("fracadd", "Adding fractions", "5", Fractions, false),
    skill("decadd", "Adding decimals", "5", Decimals, false),
    skill("fracof", "A fraction of a number", "5", Fractions, false),
    skill("longdiv", "Dividing bigger numbers", "6", Times, false),
    skill("percent", "Percent of a number", "6", Decimals, false),
    skill("decmult", "Multiplying decimals", "6", Decimals, false),
];

pub fn by_key(key: &str) -> Option<usize> {
    LADDER.iter().position(|s| s.key == key)
}

/// A picture that helps.
#[derive(Clone, Debug, PartialEq)]
pub enum Support {
    None,
    /// Dots to count, in a friendly pattern.
    Dots {
        n: u32,
    },
    /// Four groups of dots side by side (which is the most).
    Groups {
        n: [u32; 4],
    },
    /// Ten-frames: `a` dots, then `b` more in another colour; empty cells
    /// show what's missing (making 10).
    TenFrame {
        a: u32,
        b: u32,
    },
    /// `total` dots, the last `gone` of them faded away (taking away).
    TakeAway {
        total: u32,
        gone: u32,
    },
    /// A number line from `lo` to `hi`, a hop from `from` by `by`.
    NumberLine {
        lo: i64,
        hi: i64,
        from: i64,
        by: i64,
    },
    /// Base-ten blocks: hundred flats, ten rods, ones.
    Blocks {
        hundreds: u32,
        tens: u32,
        ones: u32,
    },
    /// Rows of dots (times tables).
    Array {
        rows: u32,
        cols: u32,
    },
    /// `total` dots shared into `groups` circles (division).
    Share {
        total: u32,
        groups: u32,
    },
    /// A bar in `den` parts with `num` shaded.
    Bar {
        num: u32,
        den: u32,
    },
    /// Two bars, one above the other (equivalent fractions).
    Bars {
        a: (u32, u32),
        b: (u32, u32),
    },
    /// Four bars, one above another (comparing fractions).
    FourBars {
        bars: [(u32, u32); 4],
    },
    /// A strip of 10 (or 100) with `parts` shaded (decimals).
    Tenths {
        parts: u32,
        of: u32,
    },
}

/// One choice: its words (a number, a fraction) and, for "which is
/// more" with the youngest, a group of dots instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub label: String,
    pub dots: Option<u32>,
    /// A shape to choose (SHAPES), drawn instead of the words.
    pub shape: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub skill: usize,
    /// The big line: "3 + 2", "How many?", "12 ÷ 3".
    pub prompt: String,
    pub answers: Vec<Answer>,
    pub correct: usize,
    pub support: Support,
    /// Shown from the start (young skills), else as the hint.
    pub support_first: bool,
    /// The gentle line after a try that didn't land.
    pub hint: String,
}

/// A number written as a decimal from hundredths (120 -> "1.2").
pub fn decimal(hundredths: i64) -> String {
    let neg = hundredths < 0;
    let h = hundredths.abs();
    let (whole, frac) = (h / 100, h % 100);
    let s = if frac == 0 {
        format!("{whole}")
    } else if frac % 10 == 0 {
        format!("{whole}.{}", frac / 10)
    } else {
        format!("{whole}.{frac:02}")
    };
    if neg { format!("-{s}") } else { s }
}

fn frac(n: u32, d: u32) -> String {
    format!("{n}/{d}")
}

#[cfg(test)]
fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Builds a question from the right label and candidates for wrong ones
/// (the first `options - 1` distinct, sensible ones are used; more come
/// from `spare` if they run out), shuffled.
fn choose(
    rng: &mut Rand,
    options: usize,
    right: String,
    wrong: &[String],
    spare: &mut dyn FnMut(&mut Rand) -> String,
) -> (Vec<Answer>, usize) {
    let mut labels = vec![right.clone()];
    // (Never a silly choice: a negative, or a zero nobody would pick.)
    let ok = |w: &str, labels: &[String]| {
        !w.is_empty()
            && !w.starts_with('-')
            && w != "0"
            && !w.starts_with("0/")
            && !labels.iter().any(|l| l == w)
    };
    for w in wrong {
        if labels.len() >= options {
            break;
        }
        if ok(w, &labels) {
            labels.push(w.clone());
        }
    }
    let mut guard = 0;
    while labels.len() < options && guard < 200 {
        let w = spare(rng);
        if ok(&w, &labels) {
            labels.push(w);
        }
        guard += 1;
    }
    // Shuffle.
    for i in (1..labels.len()).rev() {
        let j = rng.next() as usize % (i + 1);
        labels.swap(i, j);
    }
    let correct = labels.iter().position(|l| *l == right).unwrap_or(0);
    (
        labels
            .into_iter()
            .map(|label| Answer {
                label,
                dots: None,
                shape: None,
            })
            .collect(),
        correct,
    )
}

fn n(v: i64) -> String {
    v.to_string()
}

/// The youngest's near misses for `v`, within lo..=hi: at an easy level
/// (with four to choose from) they keep a step or two away, harder ones
/// are one off.
fn steps_from(v: i64, d: f32, lo: i64, hi: i64) -> Vec<String> {
    let order: &[i64] = if d < 0.35 {
        &[2, -2, 3, -3, 1, -1, 4, -4]
    } else {
        &[1, -1, 2, -2, 3, -3, 4, -4]
    };
    order
        .iter()
        .map(|k| v + k)
        .filter(|w| (lo..=hi).contains(w))
        .map(n)
        .collect()
}

/// Four different numbers from 1..=hi for "which is the most?": the
/// biggest stands out by `gap` (smaller when harder), shuffled; and where
/// the biggest is.
fn four_groups(rng: &mut Rand, hi: i64, gap: i64) -> ([i64; 4], usize) {
    let top = rng.range((3 + gap).min(hi), hi);
    let mut v = vec![top];
    let mut guard = 0;
    while v.len() < 4 && guard < 200 {
        guard += 1;
        let w = rng.range(1, top - gap);
        if !v.contains(&w) {
            v.push(w);
        }
    }
    // (Not enough room under the gap: the nearest free numbers below.)
    let mut w = top - 1;
    while v.len() < 4 && w >= 1 {
        if !v.contains(&w) {
            v.push(w);
        }
        w -= 1;
    }
    for i in (1..v.len()).rev() {
        let j = rng.next() as usize % (i + 1);
        v.swap(i, j);
    }
    let at = v.iter().position(|&x| x == top).unwrap_or(0);
    ([v[0], v[1], v[2], v[3]], at)
}

/// A number in lo..=hi that grows with the difficulty: at 0 the bottom
/// third, at 1 anywhere up to hi.
fn grow(rng: &mut Rand, lo: i64, hi: i64, d: f32) -> i64 {
    let top = lo + ((hi - lo) as f32 * (0.35 + 0.65 * d.clamp(0.0, 1.0))).round() as i64;
    rng.range(lo, top.max(lo))
}

/// A question for skill `i` at difficulty `d` (0..1).
pub fn generate(i: usize, d: f32, rng: &mut Rand) -> Question {
    let sk = LADDER[i.min(LADDER.len() - 1)];
    let o = OPTIONS;
    let d = d.clamp(0.0, 1.0);
    let near = |v: i64, r: &mut Rand| n((v + r.range(-3, 3)).max(0));
    let q = |prompt: String,
             (answers, correct): (Vec<Answer>, usize),
             support: Support,
             hint: &str| Question {
        skill: i,
        prompt,
        answers,
        correct,
        support,
        support_first: sk.young,
        hint: hint.to_string(),
    };
    match sk.key {
        // Early reading and shapes (read aloud where the core can speak).
        "shapes" => {
            // Easy: four plainly different shapes (round, three sides,
            // points...). Harder: one of them a look-alike (circle and
            // oval, square and rectangle).
            let twin = d > 0.45 && rng.chance(0.6);
            // (The easiest four first: circle, square, triangle, star.)
            let top = if twin {
                SHAPES.len() as i64 - 1
            } else {
                (3 + (d * 4.0) as i64).min(SHAPES.len() as i64 - 1)
            };
            let (right, mut set) = if twin {
                let (a, b) = rng.pick(&SHAPE_TWINS);
                let (r, o) = if rng.chance(0.5) { (a, b) } else { (b, a) };
                (r, vec![r, o])
            } else {
                let r = rng.range(0, top) as usize;
                (r, vec![r])
            };
            let twins = |a: usize, b: usize| {
                SHAPE_TWINS
                    .iter()
                    .any(|&(x, y)| (x, y) == (a, b) || (y, x) == (a, b))
            };
            let mut guard = 0;
            while set.len() < o && guard < 200 {
                guard += 1;
                let s = rng.range(
                    0,
                    if guard > 60 {
                        SHAPES.len() as i64 - 1
                    } else {
                        top
                    },
                ) as usize;
                // (Only the one look-alike: the rest plainly different.)
                if !set.contains(&s)
                    && !twins(right, s)
                    && (guard > 100 || set.iter().all(|&t| !twins(t, s)))
                {
                    set.push(s);
                }
            }
            for k in (1..set.len()).rev() {
                let j = rng.next() as usize % (k + 1);
                set.swap(k, j);
            }
            let correct = set.iter().position(|&s| s == right).unwrap_or(0);
            let answers = set
                .iter()
                .map(|&s| Answer {
                    label: SHAPES[s].to_string(),
                    dots: None,
                    shape: Some(s as u8),
                })
                .collect();
            let what = [
                "is round all the way",
                "has 4 sides, all the same",
                "has 3 sides",
                "has 5 points",
                "has 2 long sides and 2 short",
                "is round like an egg",
                "stands on its corner",
                "has 6 sides",
            ][right];
            Question {
                skill: i,
                prompt: format!("Find the {}", SHAPES[right]),
                answers,
                correct,
                support: Support::None,
                support_first: true,
                hint: format!("A {} {what}!", SHAPES[right]),
            }
        }
        "words" => {
            let (w, near) = rng.pick(&WORDS);
            let wrong: Vec<String> = near.iter().map(|s| s.to_string()).collect();
            let pick = choose(rng, o, w.to_string(), &wrong, &mut |r| {
                r.pick(&WORDS).0.to_string()
            });
            q(
                format!("Find: {w}"),
                pick,
                Support::None,
                &format!("Look at each letter of {w}!"),
            )
        }
        "letters" => {
            let (w, _) = rng.pick(&WORDS);
            let first = &w[..1];
            let letters = [
                "b", "c", "d", "f", "h", "j", "l", "m", "n", "p", "r", "s", "t",
            ];
            let pick = choose(rng, o, first.to_string(), &[], &mut |r| {
                r.pick(&letters).to_string()
            });
            q(
                format!("?{}", &w[1..]),
                pick,
                Support::None,
                &format!("Say it slowly: {w}!"),
            )
        }
        "count5" | "count10" => {
            let (lo, hi) = if sk.key == "count5" { (1, 5) } else { (4, 10) };
            let v = grow(rng, lo, hi, d);
            // (Counting answers stay in 1..=10: never a number they haven't met.)
            let wrong = steps_from(v, d, 1, 10);
            let pick = choose(rng, o, n(v), &wrong, &mut |r| {
                n((v + r.range(-4, 4)).clamp(1, 10))
            });
            let support = if v <= 5 {
                Support::Dots { n: v as u32 }
            } else {
                Support::TenFrame { a: v as u32, b: 0 }
            };
            q("How many?".into(), pick, support, "Let's count together!")
        }
        "more10" => {
            // Four groups of dots: which is the most? The biggest stands
            // out by two at first, by one when harder.
            let hi = 5 + (5.0 * d) as i64;
            let gap = if d < 0.5 { 2 } else { 1 };
            let (v, correct) = four_groups(rng, hi, gap);
            let answers = v
                .iter()
                .map(|&x| Answer {
                    label: n(x),
                    dots: Some(x as u32),
                    shape: None,
                })
                .collect();
            // (Few words on the board; the voice asks "Which is the most?".)
            Question {
                skill: i,
                prompt: "Which is most?".into(),
                answers,
                correct,
                support: Support::Groups {
                    n: v.map(|x| x as u32),
                },
                support_first: true,
                hint: "Let's count each group!".into(),
            }
        }
        "add5" | "add10" => {
            let top = if sk.key == "add5" { 5 } else { 10 };
            let sum = grow(rng, 2, top, d);
            let a = rng.range(1, sum - 1);
            let b = sum - a;
            let wrong = steps_from(sum, d, 1, top + 3);
            let pick = choose(rng, o, n(sum), &wrong, &mut |r| near(sum, r));
            q(
                format!("{a} + {b}"),
                pick,
                Support::TenFrame {
                    a: a as u32,
                    b: b as u32,
                },
                "Let's count them all!",
            )
        }
        "sub5" | "sub10" => {
            let top = if sk.key == "sub5" { 5 } else { 10 };
            let total = grow(rng, 2, top, d);
            let gone = rng.range(1, total - 1);
            let left = total - gone;
            // One off, two off, and adding instead of taking away.
            let mut wrong = steps_from(left, d, 1, top);
            wrong.insert(2.min(wrong.len()), n(total + gone));
            let pick = choose(rng, o, n(left), &wrong, &mut |r| near(left, r));
            q(
                format!("{total} − {gone}"),
                pick,
                Support::TakeAway {
                    total: total as u32,
                    gone: gone as u32,
                },
                "Let's count the ones left!",
            )
        }
        "make10" => {
            let a = rng.range(1, 9);
            let v = 10 - a;
            let wrong = [n(v + 1), n(v - 1), n(a), n(10 + a)];
            let pick = choose(rng, o, n(v), &wrong, &mut |r| near(v, r));
            q(
                format!("{a} + ? = 10"),
                pick,
                Support::TenFrame { a: a as u32, b: 0 },
                "Count the empty spaces!",
            )
        }
        "add20" => {
            let a = grow(rng, 3, 15, d);
            let b = rng.range(2, (20 - a).clamp(2, 9));
            let sum = a + b;
            let wrong = [n(sum + 1), n(sum - 1), n(sum + 10), n(sum - 2)];
            let pick = choose(rng, o, n(sum), &wrong, &mut |r| near(sum, r));
            q(
                format!("{a} + {b}"),
                pick,
                Support::NumberLine {
                    lo: 0,
                    hi: 20,
                    from: a,
                    by: b,
                },
                "Let's hop along the number line!",
            )
        }
        "sub20" => {
            let total = grow(rng, 8, 20, d);
            let b = rng.range(2, 9.min(total - 1));
            let left = total - b;
            let wrong = [n(left + 1), n(left - 1), n(total + b), n(left + 2)];
            let pick = choose(rng, o, n(left), &wrong, &mut |r| near(left, r));
            q(
                format!("{total} − {b}"),
                pick,
                Support::NumberLine {
                    lo: 0,
                    hi: 20,
                    from: total,
                    by: -b,
                },
                "Let's hop back along the number line!",
            )
        }
        "tens" => {
            let v = grow(rng, 11, 99, d);
            let (t, u) = (v / 10, v % 10);
            let swapped = u * 10 + t;
            let wrong = [
                if u > 0 && swapped != v {
                    n(swapped)
                } else {
                    String::new()
                },
                n(v + 10),
                n(v - 10),
                n(v + 1),
            ];
            let pick = choose(rng, o, n(v), &wrong, &mut |r| near(v, r));
            q(
                "What number?".into(),
                pick,
                Support::Blocks {
                    hundreds: 0,
                    tens: t as u32,
                    ones: u as u32,
                },
                "Count the tens, then the ones!",
            )
        }
        "compare100" => {
            // Four two-digit numbers: which is the biggest? The near misses
            // are the ones children mix up: the digits swapped, the same
            // tens with more ones, a ten less. Harder: closer together.
            let top = grow(rng, 31, 99, d);
            let swapped = (top % 10) * 10 + top / 10;
            let spread = if d < 0.5 { 12 } else { 6 };
            let cands = [
                swapped,
                top - rng.range(1, 9.min(top % 10).max(1)),
                top - 10,
                top - rng.range(2, spread),
                top - rng.range(spread, 2 * spread),
            ];
            let mut v = vec![top];
            for c in cands {
                if v.len() < 4 && (10..top).contains(&c) && !v.contains(&c) {
                    v.push(c);
                }
            }
            let mut guard = 0;
            while v.len() < 4 && guard < 200 {
                guard += 1;
                let c = rng.range(10, top - 1);
                if !v.contains(&c) {
                    v.push(c);
                }
            }
            for k in (1..v.len()).rev() {
                let j = rng.next() as usize % (k + 1);
                v.swap(k, j);
            }
            let correct = v.iter().position(|&x| x == top).unwrap_or(0);
            let answers = v
                .iter()
                .map(|&x| Answer {
                    label: n(x),
                    dots: None,
                    shape: None,
                })
                .collect();
            let low = *v.iter().min().unwrap_or(&top);
            let (lo, hi) = ((low / 10) * 10, ((top + 9) / 10) * 10);
            Question {
                skill: i,
                prompt: "Which is the biggest?".into(),
                answers,
                correct,
                support: Support::NumberLine {
                    lo,
                    hi,
                    from: low,
                    by: top - low,
                },
                support_first: false,
                hint: "Look at the tens first!".into(),
            }
        }
        "add100" => {
            let a = grow(rng, 12, 70, d);
            let regroup = d > 0.45 && rng.chance(0.6);
            let b = if regroup {
                rng.range(10 - a % 10, 29).min(99 - a)
            } else {
                rng.range(1, (9 - a % 10).max(1)) + 10 * rng.range(0, ((99 - a) / 10 - 1).max(0))
            };
            let sum = a + b;
            let wrong = [n(sum - 10), n(sum + 10), n(sum + 1), n(sum - 1)];
            let pick = choose(rng, o, n(sum), &wrong, &mut |r| near(sum, r));
            q(
                format!("{a} + {b}"),
                pick,
                Support::NumberLine {
                    lo: (a / 10) * 10,
                    hi: ((sum + 9) / 10) * 10,
                    from: a,
                    by: b,
                },
                "Add the tens, then the ones!",
            )
        }
        "sub100" => {
            let a = grow(rng, 20, 99, d);
            let regroup = d > 0.45 && rng.chance(0.6);
            let b = if regroup && a % 10 < 9 {
                (rng.range(a % 10 + 1, 9) + 10 * rng.range(0, (a / 10 - 1).max(0))).min(a - 1)
            } else {
                rng.range(0, a % 10) + 10 * rng.range(1, (a / 10 - 1).max(1))
            };
            let b = b.clamp(1, a - 1);
            let left = a - b;
            let wrong = [n(left + 10), n(left - 10), n(left + 1), n(a + b)];
            let pick = choose(rng, o, n(left), &wrong, &mut |r| near(left, r));
            q(
                format!("{a} − {b}"),
                pick,
                Support::NumberLine {
                    lo: (left / 10) * 10,
                    hi: ((a + 9) / 10) * 10,
                    from: a,
                    by: -b,
                },
                "Take away the tens, then the ones!",
            )
        }
        "hundreds" => {
            let v = grow(rng, 101, 999, d);
            let (h, t, u) = (v / 100, (v / 10) % 10, v % 10);
            let wrong = [
                n(h * 100 + u * 10 + t),
                n(t * 100 + h * 10 + u),
                n(v + 100),
                n(v - 100),
                n(v + 10),
            ];
            let pick = choose(rng, o, n(v), &wrong, &mut |r| near(v, r));
            q(
                "What number?".into(),
                pick,
                Support::Blocks {
                    hundreds: h as u32,
                    tens: t as u32,
                    ones: u as u32,
                },
                "Hundreds first, then tens, then ones!",
            )
        }
        "times2510" | "times34" | "times6789" => {
            let tables: &[i64] = match sk.key {
                "times2510" => &[2, 5, 10],
                "times34" => &[3, 4],
                _ => &[6, 7, 8, 9],
            };
            let a = rng.pick(tables);
            let b = grow(rng, 1, 10, d);
            let p = a * b;
            let wrong = [n(p + a), n(p - a), n(a + b), n(p + 1), n(p - 1)];
            let pick = choose(rng, o, n(p), &wrong, &mut |r| n(a * r.range(1, 10)));
            let (x, y) = if rng.chance(0.5) { (a, b) } else { (b, a) };
            q(
                format!("{x} × {y}"),
                pick,
                Support::Array {
                    rows: b as u32,
                    cols: a as u32,
                },
                &format!("{b} rows of {a}: let's count by {a}s!"),
            )
        }
        "divide" => {
            let g = grow(rng, 2, 9, d);
            let each = rng.range(2, (4.0 + 6.0 * d) as i64);
            let total = g * each;
            let wrong = [n(each + 1), n(each - 1), n(total - g), n(g)];
            let pick = choose(rng, o, n(each), &wrong, &mut |r| near(each, r));
            q(
                format!("{total} ÷ {g}"),
                pick,
                Support::Share {
                    total: total as u32,
                    groups: g as u32,
                },
                &format!("Share {total} into {g} groups!"),
            )
        }
        "fractions" => {
            let den = grow(rng, 2, 8, d) as u32;
            let num = if d < 0.4 {
                1
            } else {
                rng.range(1, den as i64 - 1) as u32
            };
            let wrong = [
                frac(den - num, den),
                frac(num, den + 1),
                frac(num + 1, den),
                frac(num, den.saturating_sub(1).max(2)),
                frac(den, num.max(1)),
            ];
            let pick = choose(rng, o, frac(num, den), &wrong, &mut |r| {
                frac(r.range(1, 3) as u32, r.range(2, 9) as u32)
            });
            Question {
                skill: i,
                prompt: "How much is coloured?".into(),
                answers: pick.0,
                correct: pick.1,
                support: Support::Bar { num, den },
                support_first: true,
                hint: format!("Count the parts: {den} in all, {num} coloured!"),
            }
        }
        "fraccompare" => {
            // Four fractions: which is the biggest? Either the same bottom
            // (more parts is more) or, harder, the same top (smaller parts
            // are less: the one children trip on).
            let same_bottom = d < 0.4 || rng.chance(0.5);
            let mut bars: Vec<(u32, u32)> = Vec::new();
            let mut guard = 0;
            if same_bottom {
                let den = rng.range(5, 12) as u32;
                while bars.len() < 4 && guard < 200 {
                    guard += 1;
                    let x = rng.range(1, den as i64 - 1) as u32;
                    if !bars.iter().any(|b| b.0 == x) {
                        bars.push((x, den));
                    }
                }
            } else {
                let num = rng.range(1, 3) as u32;
                while bars.len() < 4 && guard < 200 {
                    guard += 1;
                    let den = rng.range(num as i64 + 1, 12) as u32;
                    if !bars.iter().any(|b| b.1 == den) {
                        bars.push((num, den));
                    }
                }
            }
            let value = |b: &(u32, u32)| b.0 as f32 / b.1 as f32;
            let correct = (0..bars.len())
                .max_by(|&a, &b| value(&bars[a]).total_cmp(&value(&bars[b])))
                .unwrap_or(0);
            let answers = bars
                .iter()
                .map(|b| Answer {
                    label: frac(b.0, b.1),
                    dots: None,
                    shape: None,
                })
                .collect();
            let four = [bars[0], bars[1], bars[2], bars[3]];
            Question {
                skill: i,
                prompt: "Which is the biggest?".into(),
                answers,
                correct,
                support: Support::FourBars { bars: four },
                support_first: false,
                hint: "Let's line them up and look!".into(),
            }
        }
        "fracequiv" => {
            let den = rng.pick(&[2u32, 3, 4, 5]);
            let num = rng.range(1, den as i64 - 1) as u32;
            // (Halves into sixths at least: four believable answers.)
            let k = (grow(rng, 2, 4, d) as u32).max(if den == 2 { 3 } else { 2 });
            let (bn, bd) = (num * k, den * k);
            let wrong = [
                frac(num + k, bd),
                frac(num, bd),
                frac(bn + 1, bd),
                frac(bn - 1, bd),
            ];
            let pick = choose(rng, o, frac(bn, bd), &wrong, &mut |r| {
                frac(r.range(1, bd as i64 - 1) as u32, bd)
            });
            q(
                format!("{} = ?/{bd}", frac(num, den)),
                pick,
                Support::Bars {
                    a: (num, den),
                    b: (bn, bd),
                },
                "The same amount, cut into smaller parts!",
            )
        }
        "mult2" => {
            let a = grow(rng, 12, 99, d);
            let b = rng.range(2, (3.0 + 6.0 * d) as i64);
            let p = a * b;
            let (t, u) = (a / 10 * 10, a % 10);
            let wrong = [n(t * b + u), n(p + 10), n(p - b), n(p + b), n(t * b)];
            let pick = choose(rng, o, n(p), &wrong, &mut |r| near(p, r));
            q(
                format!("{a} × {b}"),
                pick,
                Support::None,
                &format!("Split it up: {t} × {b} and {u} × {b}, then add!"),
            )
        }
        "tenths" => {
            if d < 0.5 || rng.chance(0.5) {
                let p = rng.range(1, 9);
                let wrong = [
                    decimal(p),
                    decimal(p * 100),
                    decimal(p * 10 + 10),
                    format!("{p}.{p}"),
                ];
                let pick = choose(rng, o, decimal(p * 10), &wrong, &mut |r| {
                    decimal(r.range(1, 9) * 10)
                });
                q(
                    format!("{p}/10 = ?"),
                    pick,
                    Support::Tenths {
                        parts: p as u32,
                        of: 10,
                    },
                    "Ten parts in all: how many are coloured?",
                )
            } else {
                let p = rng.range(11, 99);
                let wrong = [decimal(p * 10), decimal(p * 100), decimal(p + 1)];
                let pick = choose(rng, o, decimal(p), &wrong, &mut |r| decimal(r.range(1, 99)));
                q(
                    format!("{p}/100 = ?"),
                    pick,
                    Support::Tenths {
                        parts: p as u32,
                        of: 100,
                    },
                    "A hundred parts in all: how many are coloured?",
                )
            }
        }
        "fracadd" => {
            let den = grow(rng, 3, 12, d) as u32;
            let a = rng.range(1, den as i64 - 2) as u32;
            let b = rng.range(1, (den - a - 1).max(1) as i64) as u32;
            let s = a + b;
            let wrong = [
                frac(s, den * 2),
                frac(s, den + den),
                frac(s + 1, den),
                frac(a * b, den),
                frac(s - 1, den),
            ];
            let pick = choose(rng, o, frac(s, den), &wrong, &mut |r| {
                frac(r.range(1, den as i64 - 1) as u32, den)
            });
            q(
                format!("{} + {}", frac(a, den), frac(b, den)),
                pick,
                Support::Bar { num: s, den },
                "Same size parts: add the tops!",
            )
        }
        "decadd" => {
            if d < 0.5 {
                let a = rng.range(1, 8);
                let b = rng.range(1, 9 - a);
                let s = (a + b) * 10;
                let wrong = [
                    decimal(a * 10 + b),
                    decimal((a + b) * 100),
                    decimal(s + 10),
                    decimal(s - 1),
                ];
                let pick = choose(rng, o, decimal(s), &wrong, &mut |r| {
                    decimal(r.range(1, 9) * 10)
                });
                q(
                    format!("{} + {}", decimal(a * 10), decimal(b * 10)),
                    pick,
                    Support::Tenths {
                        parts: (a + b) as u32,
                        of: 10,
                    },
                    "Tenths and tenths: add them up!",
                )
            } else {
                let a = rng.range(11, 89);
                let b = rng.range(1, 9) * 10;
                let s = a + b;
                let wrong = [
                    decimal(a + b / 10),
                    decimal(s + 10),
                    decimal(s - 10),
                    decimal(s * 10),
                ];
                let pick = choose(rng, o, decimal(s), &wrong, &mut |r| {
                    decimal(r.range(11, 199))
                });
                q(
                    format!("{} + {}", decimal(a), decimal(b)),
                    pick,
                    Support::Tenths {
                        parts: s.min(100) as u32,
                        of: 100,
                    },
                    "Line up the decimal points!",
                )
            }
        }
        "fracof" => {
            let den = grow(rng, 2, 6, d);
            let num = if d < 0.5 { 1 } else { rng.range(1, den - 1) };
            let each = rng.range(2, 8);
            let total = den * each;
            let v = num * each;
            let wrong = [
                n(total - v),
                n(v + each),
                n(total / num.max(1) + 1),
                n(each),
                n(v + 1),
            ];
            let pick = choose(rng, o, n(v), &wrong, &mut |r| near(v, r));
            q(
                format!("{num}/{den} of {total}"),
                pick,
                Support::Share {
                    total: total as u32,
                    groups: den as u32,
                },
                &format!("Share {total} into {den} groups, then take {num}!"),
            )
        }
        "longdiv" => {
            let g = grow(rng, 2, 9, d);
            let each = grow(rng, 11, 40, d);
            let total = g * each;
            let wrong = [
                n(each + 1),
                n(each - 1),
                n(each + 10),
                n(each - 10),
                n(total - g),
            ];
            let pick = choose(rng, o, n(each), &wrong, &mut |r| near(each, r));
            let tens = (total / 10 / g) * 10 * g;
            q(
                format!("{total} ÷ {g}"),
                pick,
                Support::None,
                &format!("Split it: {tens} ÷ {g}, then {} ÷ {g}!", total - tens),
            )
        }
        "percent" => {
            let pct = rng.pick(if d < 0.5 {
                &[50i64, 10, 100][..]
            } else {
                &[25i64, 20, 75, 10, 50][..]
            });
            let base = match pct {
                25 | 75 => rng.range(1, 10) * 4,
                20 => rng.range(1, 10) * 5,
                _ => rng.range(1, 12) * 10,
            };
            let v = base * pct / 100;
            let wrong = [n(base - v), n(v * 2), n(v + 10), n(pct), n(v / 2), n(v + 1)];
            let pick = choose(rng, o, n(v), &wrong, &mut |r| near(v, r));
            let tip = match pct {
                50 => "50% is half!",
                10 => "10% is one tenth!",
                25 => "25% is one quarter!",
                75 => "75% is three quarters!",
                20 => "20% is one fifth!",
                _ => "100% is all of it!",
            };
            q(
                format!("{pct}% of {base}"),
                pick,
                Support::Tenths {
                    parts: (pct / 10).max(1) as u32,
                    of: 10,
                },
                tip,
            )
        }
        _ => {
            // "decmult": tenths times a whole number.
            let a = rng.range(1, 9);
            let b = grow(rng, 2, 9, d);
            let p = a * b * 10;
            let wrong = [
                decimal(a * b),
                decimal(a * b * 100),
                decimal(p + 10),
                decimal(p - 10),
            ];
            let pick = choose(rng, o, decimal(p), &wrong, &mut |r| {
                decimal(r.range(1, 90) * 10)
            });
            q(
                format!("{} × {b}", decimal(a * 10)),
                pick,
                Support::Tenths {
                    parts: (a * b).min(100) as u32,
                    of: if a * b > 10 { 100 } else { 10 },
                },
                &format!("{a} × {b} = {}, then one decimal place!", a * b),
            )
        }
    }
}

/// The value of an answer label (for the tests: checks every answer
/// independently of how it was made).
#[cfg(test)]
fn value(label: &str) -> f64 {
    if let Some((a, b)) = label.split_once('/') {
        a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap()
    } else {
        label.parse().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Works the prompt out from its own numbers (an independent check).
    fn solve(q: &Question) -> Option<f64> {
        let p = q.prompt.replace(' ', "");
        let num = |s: &str| -> f64 {
            if s.contains('/') {
                value(s)
            } else {
                s.trim_end_matches('%').parse().unwrap()
            }
        };
        if let Some((a, rest)) = p.split_once("of") {
            return Some(
                num(a) * rest.parse::<f64>().ok()? / if a.ends_with('%') { 100.0 } else { 1.0 },
            );
        }
        if let Some(lhs) = p.strip_suffix("=10") {
            return Some(10.0 - lhs.split_once('+')?.0.parse::<f64>().ok()?);
        }
        if let Some((l, r)) = p.split_once("=?/") {
            return Some(value(l) * r.parse::<f64>().ok()?);
        }
        if let Some(l) = p.strip_suffix("=?") {
            return Some(value(l));
        }
        for (op, f) in [
            ("+", (|a, b| a + b) as fn(f64, f64) -> f64),
            ("−", |a, b| a - b),
            ("×", |a, b| a * b),
            ("÷", |a, b| a / b),
        ] {
            if let Some((a, b)) = p.split_once(op) {
                return Some(f(num(a), num(b)));
            }
        }
        None
    }

    /// "1/2 = ?/6": the answer is a whole fraction, its top is what's asked.
    fn p_has_part(q: &Question) -> bool {
        q.prompt.replace(' ', "").contains("=?/")
    }

    fn check(q: &Question) {
        let sk = LADDER[q.skill];
        assert_eq!(q.answers.len(), OPTIONS, "{}: {:?}", sk.key, q);
        let mut labels: Vec<&str> = q.answers.iter().map(|a| a.label.as_str()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(
            labels.len(),
            q.answers.len(),
            "{}: repeated answers {:?}",
            sk.key,
            q.answers
        );
        assert!(q.correct < q.answers.len());
        for a in &q.answers {
            assert!(
                !a.label.starts_with('-') && !a.label.is_empty(),
                "{}: {:?}",
                sk.key,
                a
            );
        }
        let right = &q.answers[q.correct].label;
        // The right answer really is right.
        if let Some(v) = solve(q) {
            let eq = if p_has_part(q) {
                value(right) * right.split_once('/').unwrap().1.parse::<f64>().unwrap()
            } else {
                value(right)
            };
            assert!(
                (eq - v).abs() < 1e-6,
                "{}: {} -> {right} (wanted {v})",
                sk.key,
                q.prompt
            );
            for (k, a) in q.answers.iter().enumerate() {
                if k != q.correct && !p_has_part(q) {
                    assert!(
                        (value(&a.label) - v).abs() > 1e-6,
                        "{}: a wrong answer is also right {:?}",
                        sk.key,
                        q
                    );
                }
            }
        }
        match q.support {
            Support::Dots { n } => assert_eq!(n as f64, value(right)),
            Support::Groups { n } => {
                // The groups are the answers' dots; the right one the most.
                assert_eq!(*n.iter().max().unwrap() as f64, value(right));
                assert!(q.answers.iter().zip(n).all(|(a, k)| a.dots == Some(k)));
            }
            Support::Blocks {
                hundreds,
                tens,
                ones,
            } => assert_eq!((hundreds * 100 + tens * 10 + ones) as f64, value(right)),
            Support::Bar { num, den } if sk.key == "fractions" => {
                assert_eq!(frac(num, den), *right)
            }
            Support::FourBars { bars } => {
                assert!(
                    bars.iter()
                        .zip(&q.answers)
                        .all(|(b, a)| frac(b.0, b.1) == a.label)
                );
            }
            _ => {}
        }
        // "Which is the most / biggest?": the right one is bigger than every
        // other, and only one is.
        if q.prompt.starts_with("Which is") {
            for (k, a) in q.answers.iter().enumerate() {
                if k != q.correct {
                    assert!(
                        value(right) > value(&a.label),
                        "{}: {:?}",
                        sk.key,
                        q.answers
                    );
                }
            }
        }
        // The youngest's near misses are near: a few counts away, never a
        // wild guess (with four to choose from, each must be believable).
        if matches!(sk.key, "count5" | "count10" | "add5" | "add10") {
            let r = value(right);
            for a in &q.answers {
                assert!(
                    (value(&a.label) - r).abs() <= 4.0 + 1e-6 && value(&a.label) >= 1.0,
                    "{}: {} far from {right} in {:?}",
                    sk.key,
                    a.label,
                    q.prompt
                );
            }
        }
        if q.prompt == "How many?" {
            assert!(matches!(
                q.support,
                Support::Dots { .. } | Support::TenFrame { .. }
            ));
        }
    }

    #[test]
    fn every_skill_makes_right_questions_at_every_difficulty() {
        let mut rng = Rand::new(7);
        for (i, sk) in LADDER.iter().enumerate() {
            for k in 0..=10 {
                for _ in 0..40 {
                    let q = generate(i, k as f32 / 10.0, &mut rng);
                    assert_eq!(q.skill, i);
                    if sk.strand.maths() {
                        check(&q);
                    } else {
                        check_reading(&q);
                    }
                }
            }
            assert!(!sk.name.is_empty() && by_key(sk.key) == Some(i));
        }
    }

    /// The reading and shape rungs: one right answer, the others real and
    /// different; the right one is what the prompt asks for.
    fn check_reading(q: &Question) {
        let labels: Vec<&str> = q.answers.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(q.answers.len(), OPTIONS, "{labels:?}");
        let mut seen = labels.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), OPTIONS, "{labels:?}");
        let right = labels[q.correct];
        match LADDER[q.skill].key {
            "shapes" => {
                assert_eq!(q.prompt, format!("Find the {right}"));
                assert!(
                    q.answers
                        .iter()
                        .all(|a| a.shape.is_some_and(|s| SHAPES[s as usize] == a.label))
                );
                // At most one look-alike of the right one.
                let r = q.answers[q.correct].shape.unwrap() as usize;
                let twins = q
                    .answers
                    .iter()
                    .filter(|a| {
                        SHAPE_TWINS.iter().any(|&(x, y)| {
                            (x == r && y == a.shape.unwrap() as usize)
                                || (y == r && x == a.shape.unwrap() as usize)
                        })
                    })
                    .count();
                assert!(twins <= 1, "{labels:?}");
            }
            "words" => {
                assert_eq!(q.prompt, format!("Find: {right}"));
                assert!(
                    labels
                        .iter()
                        .all(|l| l.len() == 3 && l.chars().all(|c| c.is_ascii_lowercase()))
                );
                // The near misses share at least a letter in place with it.
                for l in &labels {
                    assert!(
                        l.chars().zip(right.chars()).any(|(a, b)| a == b),
                        "{right}: {l}"
                    );
                }
            }
            "letters" => {
                let word = format!("{right}{}", &q.prompt[1..]);
                assert!(WORDS.iter().any(|w| w.0 == word), "{word}");
                assert!(labels.iter().all(|l| l.len() == 1));
            }
            k => panic!("{k}"),
        }
    }

    #[test]
    fn the_youngest_get_pictures_four_choices_and_few_words() {
        let mut rng = Rand::new(11);
        for (i, sk) in LADDER
            .iter()
            .enumerate()
            .filter(|(_, s)| s.grade == "K" && s.strand.maths())
        {
            for _ in 0..50 {
                let q = generate(i, rng.unit(), &mut rng);
                assert_eq!(q.answers.len(), OPTIONS, "{}", sk.key);
                assert!(q.support_first && q.support != Support::None, "{}", sk.key);
                // A big sum or two or three short words, never a sentence.
                assert!(
                    q.prompt.split_whitespace().count() <= 3,
                    "{}: {}",
                    sk.key,
                    q.prompt
                );
                assert!(
                    q.answers
                        .iter()
                        .all(|a| a.label.parse::<u32>().is_ok_and(|v| v <= 10))
                );
            }
        }
        // Grade 1 keeps the picture and short prompts too.
        for (i, sk) in LADDER.iter().enumerate().filter(|(_, s)| s.grade == "1") {
            let q = generate(i, 0.5, &mut rng);
            assert!(
                q.support_first
                    && q.support != Support::None
                    && q.prompt.split_whitespace().count() <= 5,
                "{}",
                sk.key
            );
        }
    }

    #[test]
    fn harder_means_bigger_numbers() {
        let mut rng = Rand::new(3);
        for key in ["count10", "add10", "add20", "tens", "times6789", "hundreds"] {
            let i = by_key(key).unwrap();
            let avg = |d: f32, rng: &mut Rand| {
                (0..300)
                    .map(|_| {
                        let q = generate(i, d, rng);
                        value(&q.answers[q.correct].label)
                    })
                    .sum::<f64>()
                    / 300.0
            };
            let (easy, hard) = (avg(0.0, &mut rng), avg(1.0, &mut rng));
            assert!(hard > easy * 1.15, "{key}: {easy} vs {hard}");
        }
    }

    #[test]
    fn the_same_seed_makes_the_same_questions() {
        let (mut a, mut b) = (Rand::new(5), Rand::new(5));
        for i in 0..LADDER.len() {
            assert_eq!(generate(i, 0.5, &mut a), generate(i, 0.5, &mut b));
        }
    }

    #[test]
    fn decimals_read_naturally() {
        assert_eq!(decimal(120), "1.2");
        assert_eq!(decimal(7), "0.07");
        assert_eq!(decimal(300), "3");
        assert_eq!(decimal(45), "0.45");
        assert_eq!(gcd(12, 8), 4);
    }

    #[test]
    fn the_ladder_climbs_by_grade() {
        let order = ["K", "1", "2", "3", "4", "5", "6"];
        let mut last = 0;
        for sk in LADDER {
            let g = order.iter().position(|g| *g == sk.grade).unwrap();
            assert!(g >= last, "{} out of order", sk.key);
            last = g;
        }
        // Every strand has skills (each grows its own plant).
        for s in Strand::ALL {
            assert!(LADDER.iter().any(|k| k.strand == s), "{s:?}");
        }
    }
}
