//! One child's learning: where they are on the ladder, what's mastered,
//! what comes back for review, and what they've grown. It belongs to
//! whoever stands in that seat: it starts at the level they chose on the
//! Play Card ([`Learner::starting_at`]) and is kept, in memory, for that
//! seat's colour while the game is open. Nothing is saved to a profile.
//!
//! **Mastery** is a Leitner box per skill (0..=5). Two right first tries
//! in a row move a skill up a box; a try that needed the hint moves it
//! back one (never below 0). Box 4 is mastered: the skill's plant blooms
//! in their garden and stays for good, whatever happens later.
//!
//! **Adaptivity** inside a skill is its level (0..1, the difficulty knob
//! of skills.rs): up a step for each right first try, down a bigger one
//! for a try that needed help, so it settles where they're right most of
//! the time but still stretched.
//!
//! **Spaced review:** a mastered skill comes back after a few sessions (2
//! from box 4, 5 from box 5). Right first time, it moves up; needing the
//! hint, it goes back to learning (box 3), and its plant stays.
//!
//! **Placement:** a new learner doesn't start at counting to 5 forever.
//! While they get everything right first time, two in a row on a rung
//! skips them past it and the next ones (1, then 2, then 4 rungs at a
//! time); the first try that needs help ends it, and that rung is where
//! they learn. It runs from the level's first rung: a 6th grader who chose
//! TIMES is at their level in a round or two; a kindergartner on COUNTING
//! simply starts at the start. Rungs below the level's first count as
//! known, but never bloom (nothing unearned in the garden) and never come
//! back for review.
//!
//! **Rewards** celebrate effort: every finished question is a seed for
//! their buddy, right first time or not. Seeds grow the buddy and earn it
//! accessories; mastered skills bloom in the garden.

use crate::skills::{LADDER, Rand};

pub const SKILLS: usize = LADDER.len();
pub const MASTER_BOX: u8 = 4;
pub const TOP_BOX: u8 = 5;
/// A new skill's level.
const START_LEVEL: f32 = 0.25;
const LEVEL_UP: f32 = 0.1;
const LEVEL_DOWN: f32 = 0.14;

/// How a question ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Right on the first try.
    FirstTry,
    /// They picked another, and were shown which one it is. (With four
    /// pads there's no second try: the answer is shown, and on they go.)
    Shown,
}

/// Something to celebrate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reward {
    /// A skill mastered: its plant blooms.
    Bloom(usize),
    /// Skipped past on the placement: their plants bloom too.
    Placed(usize),
    /// The buddy grew to this stage.
    Grew(u8),
    /// The buddy earned an accessory.
    Accessory(Accessory),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Accessory {
    Bow,
    Scarf,
    Glasses,
    FlowerCrown,
    Cape,
    Crown,
}

impl Accessory {
    pub const ALL: [Accessory; 6] = [
        Accessory::Bow,
        Accessory::Scarf,
        Accessory::Glasses,
        Accessory::FlowerCrown,
        Accessory::Cape,
        Accessory::Crown,
    ];

    /// The seeds that earn it.
    pub fn seeds(self) -> u32 {
        [10, 30, 60, 100, 160, 250][self as usize]
    }

    pub fn name(self) -> &'static str {
        [
            "a bow",
            "a scarf",
            "sunglasses",
            "a flower crown",
            "a cape",
            "a golden crown",
        ][self as usize]
    }
}

/// The buddy's growth stages (seeds to reach each).
pub const STAGES: [u32; 6] = [0, 15, 40, 90, 180, 320];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillState {
    /// Leitner box 0..=5 (4 and up: mastered).
    pub boxed: u8,
    /// Difficulty within the skill, 0..1.
    pub level: f32,
    pub seen: u32,
    pub right: u32,
    /// Right first tries in a row (towards the next box).
    pub streak: u8,
    /// The session it was last asked in.
    pub last: u32,
    /// Its plant has bloomed (stays).
    pub bloomed: bool,
}

impl Default for SkillState {
    fn default() -> Self {
        SkillState {
            boxed: 0,
            level: START_LEVEL,
            seen: 0,
            right: 0,
            streak: 0,
            last: 0,
            bloomed: false,
        }
    }
}

impl SkillState {
    pub fn mastered(&self) -> bool {
        self.boxed >= MASTER_BOX
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Learner {
    pub skills: [SkillState; SKILLS],
    /// Rounds played (spacing counts in these).
    pub session: u32,
    /// Seeds earned: one per finished question.
    pub seeds: u32,
    /// Still on the placement (everything right first time so far).
    pub fast: bool,
    /// The placement's next skip (rungs), and right answers towards it.
    pub jump: u8,
    pub fast_streak: u8,
    /// Questions finished, all time.
    pub answered: u32,
    /// The level's first rung: the ones below it count as known but are
    /// never asked (no warm-ups, no reviews from under the level).
    pub floor: usize,
    /// Asked this session: the first is an easy warm-up, and the same
    /// review isn't asked twice in a row.
    asked: u32,
    last_skill: Option<usize>,
}

impl Default for Learner {
    fn default() -> Self {
        Self::new()
    }
}

/// Sessions until a mastered skill comes back.
fn interval(boxed: u8) -> u32 {
    if boxed >= TOP_BOX { 5 } else { 2 }
}

impl Learner {
    pub fn new() -> Learner {
        Learner {
            skills: [SkillState::default(); SKILLS],
            session: 0,
            seeds: 0,
            fast: true,
            jump: 1,
            fast_streak: 0,
            answered: 0,
            floor: 0,
            asked: 0,
            last_skill: None,
        }
    }

    /// A new learner at a level whose first rung is `rung`: everything
    /// below it counts as known (but isn't bloomed: their garden grows only
    /// from what they do), and the placement runs on from there.
    pub fn starting_at(rung: usize) -> Learner {
        let mut l = Learner::new();
        l.floor = rung.min(SKILLS - 1);
        for s in &mut l.skills[..l.floor] {
            s.boxed = MASTER_BOX;
            s.level = s.level.max(0.55);
        }
        l
    }

    pub fn mastered(&self, i: usize) -> bool {
        self.skills[i].mastered()
    }

    /// The rung they're learning: the first not mastered (None: all done).
    pub fn frontier(&self) -> Option<usize> {
        (0..SKILLS).find(|&i| !self.mastered(i))
    }

    /// Mastered skills due for review this session, oldest first.
    pub fn due(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (self.floor..SKILLS)
            .filter(|&i| {
                self.mastered(i)
                    && self.session >= self.skills[i].last + interval(self.skills[i].boxed)
            })
            .collect();
        v.sort_by_key(|&i| self.skills[i].last);
        v
    }

    /// A new round starts.
    pub fn begin_session(&mut self) {
        self.session += 1;
        self.asked = 0;
        self.last_skill = None;
    }

    /// The next question's skill and difficulty.
    pub fn next(&mut self, rng: &mut Rand) -> (usize, f32) {
        let f = self.frontier();
        let mastered: Vec<usize> = (self.floor..SKILLS).filter(|&i| self.mastered(i)).collect();
        let pick = if self.fast {
            f.unwrap_or(SKILLS - 1)
        } else if self.asked == 0 && f.is_some_and(|f| f > 0) && !mastered.is_empty() {
            // A warm-up they know (the rung just below where they learn).
            let f = f.unwrap_or(SKILLS);
            mastered
                .iter()
                .copied()
                .filter(|&i| i < f)
                .max()
                .unwrap_or(mastered[0])
        } else {
            let due: Vec<usize> = self
                .due()
                .into_iter()
                .filter(|&i| Some(i) != self.last_skill)
                .collect();
            let r = rng.unit();
            match f {
                _ if r < 0.25 && !due.is_empty() => due[0],
                Some(f) if r < 0.33 && f > 0 && !mastered.is_empty() => {
                    // Now and then something recent they know: confidence.
                    let near: Vec<usize> = mastered
                        .iter()
                        .copied()
                        .filter(|&i| i < f && i + 4 >= f)
                        .collect();
                    if near.is_empty() { f } else { rng.pick(&near) }
                }
                Some(f) => f,
                // Everything mastered: reviews, or anything from the top.
                None => due
                    .first()
                    .copied()
                    .unwrap_or_else(|| rng.range(SKILLS as i64 - 8, SKILLS as i64 - 1) as usize),
            }
        };
        self.asked += 1;
        self.last_skill = Some(pick);
        let s = &self.skills[pick];
        let level = if self.fast {
            // The placement asks a fair middle of each rung.
            0.55
        } else if s.mastered() {
            s.level.max(0.5)
        } else {
            s.level
        };
        (pick, level)
    }

    /// A question on skill `i` ended so; what to celebrate.
    pub fn record(&mut self, i: usize, how: Outcome) -> Vec<Reward> {
        let mut out = Vec::new();
        let session = self.session;
        let first = how == Outcome::FirstTry;
        // The seed for trying, every time.
        let stage = self.stage();
        let before = self.seeds;
        self.seeds += 1;
        self.answered += 1;
        for a in Accessory::ALL {
            if before < a.seeds() && self.seeds >= a.seeds() {
                out.push(Reward::Accessory(a));
            }
        }
        if self.stage() > stage {
            out.push(Reward::Grew(self.stage()));
        }
        // The placement: skip ahead while it's all right first time.
        let on_frontier = self.frontier() == Some(i);
        if self.fast && on_frontier {
            if first {
                self.fast_streak += 1;
                if self.fast_streak >= 2 {
                    self.fast_streak = 0;
                    let jump = self.jump as usize;
                    for k in i..(i + jump).min(SKILLS) {
                        let s = &mut self.skills[k];
                        s.boxed = MASTER_BOX;
                        s.level = s.level.max(0.55);
                        s.last = session;
                        if !s.bloomed {
                            s.bloomed = true;
                            out.push(Reward::Placed(k));
                        }
                    }
                    self.jump = (self.jump * 2).min(4);
                }
            } else {
                self.fast = false;
            }
        }
        let s = &mut self.skills[i];
        s.seen += 1;
        s.last = session;
        if first {
            s.right += 1;
            s.level = (s.level + LEVEL_UP).min(1.0);
            if s.mastered() {
                // A review that landed.
                s.boxed = (s.boxed + 1).min(TOP_BOX);
            } else {
                s.streak += 1;
                if s.streak >= 2 {
                    s.streak = 0;
                    s.boxed += 1;
                    if s.mastered() && !s.bloomed {
                        s.bloomed = true;
                        out.push(Reward::Bloom(i));
                    }
                }
            }
        } else {
            s.streak = 0;
            s.level = (s.level - LEVEL_DOWN).max(0.0);
            if s.mastered() {
                // Back to learning it a while; the plant stays.
                s.boxed = MASTER_BOX - 1;
            } else {
                s.boxed = s.boxed.saturating_sub(1);
            }
        }
        out
    }

    /// The buddy's stage (0..=5) by seeds.
    pub fn stage(&self) -> u8 {
        STAGES
            .iter()
            .filter(|&&s| self.seeds >= s)
            .count()
            .saturating_sub(1) as u8
    }

    /// The accessories earned (by one child's seeds: the family pet wears
    /// the family's now, pet.rs).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn accessories(&self) -> Vec<Accessory> {
        Accessory::ALL
            .iter()
            .copied()
            .filter(|a| self.seeds >= a.seeds())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated child: knows every rung below `ability` (right first
    /// time with `sure` odds), and the rung at it partly (by its level).
    fn answer(ability: f32, skill: usize, level: f32, rng: &mut Rand) -> Outcome {
        let reach = ability - skill as f32 - level * 0.8;
        let p = 1.0 / (1.0 + (-reach * 4.0).exp());
        if rng.unit() < p {
            Outcome::FirstTry
        } else {
            Outcome::Shown
        }
    }

    fn play(l: &mut Learner, ability: f32, questions: usize, rng: &mut Rand) -> Vec<Reward> {
        let mut all = Vec::new();
        for k in 0..questions {
            if k % 12 == 0 {
                l.begin_session();
            }
            let (i, level) = l.next(rng);
            let how = answer(ability, i, level, rng);
            all.extend(l.record(i, how));
        }
        all
    }

    #[test]
    fn two_right_first_tries_climb_a_box_and_four_boxes_bloom() {
        let mut l = Learner::new();
        l.fast = false;
        l.begin_session();
        let mut rewards = Vec::new();
        for _ in 0..7 {
            rewards.extend(l.record(0, Outcome::FirstTry));
        }
        assert_eq!(l.skills[0].boxed, 3);
        assert!(!rewards.iter().any(|r| matches!(r, Reward::Bloom(_))));
        rewards.extend(l.record(0, Outcome::FirstTry));
        assert!(l.mastered(0));
        assert!(rewards.contains(&Reward::Bloom(0)));
        assert_eq!(l.frontier(), Some(1));
        // A try that needed help steps back gently.
        l.record(1, Outcome::FirstTry);
        l.record(1, Outcome::FirstTry);
        assert_eq!(l.skills[1].boxed, 1);
        l.record(1, Outcome::Shown);
        assert_eq!(l.skills[1].boxed, 0);
        l.record(1, Outcome::Shown);
        assert_eq!(l.skills[1].boxed, 0);
    }

    #[test]
    fn a_missed_review_goes_back_to_learning_and_the_plant_stays() {
        let mut l = Learner::new();
        l.fast = false;
        for _ in 0..8 {
            l.record(0, Outcome::FirstTry);
        }
        assert!(l.skills[0].bloomed);
        l.record(0, Outcome::Shown);
        assert!(!l.mastered(0) && l.skills[0].bloomed);
        assert_eq!(l.frontier(), Some(0));
    }

    #[test]
    fn mastered_skills_come_back_after_a_few_sessions() {
        let mut l = Learner::new();
        l.fast = false;
        l.begin_session();
        for _ in 0..8 {
            l.record(0, Outcome::FirstTry);
        }
        assert!(l.due().is_empty());
        l.begin_session();
        assert!(l.due().is_empty());
        l.begin_session();
        assert_eq!(l.due(), vec![0]);
        // It's asked within the session.
        let mut rng = Rand::new(2);
        let asked: Vec<usize> = (0..12).map(|_| l.next(&mut rng).0).collect();
        assert!(asked.contains(&0) && asked.contains(&1), "{asked:?}");
        // Right first time: up a box, and the next review is further off.
        l.record(0, Outcome::FirstTry);
        assert_eq!(l.skills[0].boxed, TOP_BOX);
        for _ in 0..4 {
            l.begin_session();
            assert!(l.due().is_empty());
        }
        l.begin_session();
        assert_eq!(l.due(), vec![0]);
    }

    #[test]
    fn the_placement_finds_an_older_childs_rung_quickly() {
        let mut rng = Rand::new(9);
        // A 6th grader who knows nearly the whole ladder.
        let mut l = Learner::new();
        play(&mut l, 27.5, 30, &mut rng);
        let f = l.frontier().unwrap_or(SKILLS);
        assert!(f >= 20, "after 30 questions they're learning rung {f}");
        // A 1st grader who knows counting and adding within 5.
        let mut l = Learner::new();
        play(&mut l, 4.6, 24, &mut rng);
        let f = l.frontier().unwrap();
        assert!((2..=7).contains(&f), "rung {f}");
        // A kindergartner just starting: from the start, no skipping.
        let mut l = Learner::new();
        play(&mut l, 0.3, 12, &mut rng);
        assert!(!l.fast);
        assert!(l.frontier().unwrap() <= 1);
    }

    #[test]
    fn the_level_settles_where_they_are_mostly_right() {
        let mut rng = Rand::new(4);
        let mut l = Learner::new();
        l.fast = false;
        // A child partway through rung 0: right about 3 in 4 at level ~0.45.
        let mut firsts = 0;
        for k in 0..400 {
            let level = l.skills[0].level;
            let how = answer(0.75, 0, level, &mut rng);
            if k >= 100 && how == Outcome::FirstTry {
                firsts += 1;
            }
            l.record(0, how);
            // Keep it a learning skill for the test (no mastery).
            l.skills[0].boxed = l.skills[0].boxed.min(2);
        }
        let rate = firsts as f32 / 300.0;
        assert!((0.45..0.8).contains(&rate), "right first time {rate}");
    }

    #[test]
    fn every_question_is_a_seed_and_seeds_grow_the_buddy() {
        let mut l = Learner::new();
        let mut rewards = Vec::new();
        for _ in 0..40 {
            rewards.extend(l.record(0, Outcome::Shown));
        }
        assert_eq!(l.seeds, 40);
        assert_eq!(l.stage(), 2);
        assert!(rewards.contains(&Reward::Grew(1)) && rewards.contains(&Reward::Grew(2)));
        assert!(
            rewards.contains(&Reward::Accessory(Accessory::Bow))
                && rewards.contains(&Reward::Accessory(Accessory::Scarf))
        );
        assert_eq!(l.accessories(), vec![Accessory::Bow, Accessory::Scarf]);
    }

    #[test]
    fn a_level_starts_at_its_first_rung_with_nothing_unearned_or_from_below() {
        let rung = crate::skills::by_key("times2510").unwrap();
        let mut l = Learner::starting_at(rung);
        // Learning starts at the level's first rung.
        assert_eq!(l.frontier(), Some(rung));
        // Nothing below it blooms in their garden (it wasn't grown here).
        assert!(l.skills.iter().all(|s| !s.bloomed));
        // Questions come from the level and up, never from under it, over
        // many rounds (no warm-ups or reviews from below).
        let mut rng = Rand::new(11);
        for k in 0..300 {
            if k % 12 == 0 {
                l.begin_session();
            }
            let (i, level) = l.next(&mut rng);
            assert!(i >= rung, "asked rung {i} under the level's {rung}");
            l.record(i, answer(rung as f32 + 2.5, i, level, &mut rng));
        }
        // The first level is the whole ladder from the start.
        assert_eq!(Learner::starting_at(0), Learner::new());
    }
}
