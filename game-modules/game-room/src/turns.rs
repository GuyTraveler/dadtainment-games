//! Whose turn it is on a lane two bowlers share. (Dormant: this is from
//! the lounge's old three- and four-player games, seats 0 and 2 on the
//! left lane, 1 and 3 on the right. Leisure Lounge now allows two players,
//! Red and Blue, one a lane, so each lane's lineup has one bowler. The
//! seat names in the tests below, "P1" and "P3", are only test labels.)
//!
//! Turns are by seat, never by where someone stands: only the bowler up
//! can roll. Standard bowling order: one bowler bowls their whole frame,
//! then the next. Nobody is dropped or loses their place:
//!
//! - The next bowler is the next seat in the lane's order who is here and
//!   has frames left. Someone away when their turn comes is passed over for
//!   now: their turn is saved (said once), and their partner carries on.
//!   Back (the core finds them again, or someone takes their seat's spot
//!   and inherits it), they slot back into the alternation and make their
//!   frames up.
//! - Someone who goes away at the start of their own frame is passed over
//!   after a moment (SKIP_AFTER), if their partner can bowl. Mid-frame
//!   (their pins are on the lane) the lane waits for them, and rolls that
//!   ball for them after ROLL_FOR_THEM, as a lone bowler's lane always has.
//! - When only someone away has frames left, the lane waits for them (the
//!   game asks them back), and after HOUSE_AFTER the house rolls their
//!   frames for them, briskly, until they're back.
//! - A person who takes a free seat mid-game joins with a fresh card (the
//!   game's job); from then on they're in the alternation like everyone.

/// Seats a lane can have (by seat number, 0..4).
const SEATS: usize = 4;

/// Someone up at the start of their frame who's away this long is passed
/// over, if a partner can bowl.
pub const SKIP_AFTER: f32 = 2.0;
/// Away mid-frame (or a lane's only bowler): that ball is rolled for them
/// after this long.
pub const ROLL_FOR_THEM: f32 = 15.0;
/// Only their frames left and they're away: the house takes over their
/// frames after this long.
pub const HOUSE_AFTER: f32 = 30.0;

/// Who the lane goes to next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    /// This seat bowls their next frame.
    Bowl(usize),
    /// Only people who are away have frames left: wait for this one.
    Wait(usize),
    /// Everyone on the lane has finished.
    Done,
}

/// The next bowler after `after` (None: the first of the game), in the
/// lane's `order`: the next seat that is `here` with frames `left`, the one
/// who just bowled only if nobody else can. Also the seats passed over (away,
/// with frames left) on the way.
pub fn next(
    order: &[usize],
    after: Option<usize>,
    here: impl Fn(usize) -> bool,
    left: impl Fn(usize) -> bool,
) -> (Next, Vec<usize>) {
    let n = order.len();
    let start = after
        .and_then(|a| order.iter().position(|&s| s == a))
        .map_or(0, |p| p + 1);
    let ring: Vec<usize> = (0..n).map(|k| order[(start + k) % n]).collect();
    let mut passed = Vec::new();
    for &s in &ring {
        if !left(s) {
            continue;
        }
        if here(s) {
            return (Next::Bowl(s), passed);
        }
        passed.push(s);
    }
    match ring.into_iter().find(|&s| left(s)) {
        Some(s) => (Next::Wait(s), Vec::new()),
        None => (Next::Done, Vec::new()),
    }
}

/// What the lane says when the turn moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// This seat is up now.
    Up(usize),
    /// This seat's turn is saved (they're away): said once per absence.
    Saved(usize),
}

/// What the lane does this frame, waiting for the bowler up to roll.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Act {
    /// They're here: their go.
    Bowl,
    /// Waiting for them (`asking`: only their frames are left, so the game
    /// asks them back).
    Wait { asking: bool },
    /// Roll this ball for them.
    House,
    /// They were passed over: someone else is up now.
    Switched(Vec<Event>),
}

/// A lane's turn order and who's up.
#[derive(Clone, Debug, Default)]
pub struct Lineup {
    /// The lane's seats in bowling order.
    pub order: Vec<usize>,
    /// Whose turn it is (None: not started, or everyone's finished).
    pub up: Option<usize>,
    /// How long the lane has waited for them (away).
    waited: f32,
    /// Per seat: the house is rolling their frames (away too long).
    house: [bool; SEATS],
    /// Per seat: passed over and told so (until they're back).
    saved: [bool; SEATS],
}

impl Lineup {
    pub fn new(order: &[usize]) -> Lineup {
        Lineup {
            order: order.to_vec(),
            ..Default::default()
        }
    }

    /// Passed over while away, with frames to make up.
    #[allow(dead_code)]
    pub fn is_saved(&self, seat: usize) -> bool {
        self.saved.get(seat).copied().unwrap_or(false)
    }

    /// The house is bowling for them.
    pub fn house(&self, seat: usize) -> bool {
        self.house.get(seat).copied().unwrap_or(false)
    }

    /// Who would bowl after the one up, if it's someone else.
    #[allow(dead_code)]
    pub fn up_next(
        &self,
        here: impl Fn(usize) -> bool,
        left: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        match next(&self.order, self.up, here, left).0 {
            Next::Bowl(s) if Some(s) != self.up => Some(s),
            _ => None,
        }
    }

    /// The game starts, or the bowler up finished a frame: the turn moves
    /// on. Returns what to say (empty, and `up` None, once everyone's
    /// done).
    pub fn advance(
        &mut self,
        here: impl Fn(usize) -> bool,
        left: impl Fn(usize) -> bool,
    ) -> Vec<Event> {
        self.waited = 0.0;
        for &s in &self.order {
            if here(s) {
                self.saved[s] = false;
                self.house[s] = false;
            }
        }
        let (n, passed) = next(&self.order, self.up, &here, &left);
        let mut events = Vec::new();
        for s in passed {
            if !self.saved[s] {
                self.saved[s] = true;
                events.push(Event::Saved(s));
            }
        }
        self.up = match n {
            Next::Bowl(s) | Next::Wait(s) => Some(s),
            Next::Done => None,
        };
        events.extend(self.up.map(Event::Up));
        events
    }

    /// A frame of the lane waiting for the bowler up to roll a ball.
    /// `fresh`: no ball of their frame rolled yet (their pins aren't on the
    /// lane); `lone`: the lane's only bowler this game.
    pub fn tick(
        &mut self,
        dt: f32,
        here: impl Fn(usize) -> bool,
        left: impl Fn(usize) -> bool,
        fresh: bool,
        lone: bool,
    ) -> Act {
        let Some(up) = self.up else {
            return Act::Wait { asking: false };
        };
        if here(up) {
            self.waited = 0.0;
            self.house[up] = false;
            self.saved[up] = false;
            return Act::Bowl;
        }
        self.waited += dt;
        if fresh && !lone && self.waited >= SKIP_AFTER {
            if let (Next::Bowl(other), _) = next(&self.order, Some(up), &here, &left) {
                if other != up {
                    self.up = Some(other);
                    self.waited = 0.0;
                    let mut events = Vec::new();
                    if !self.saved[up] {
                        self.saved[up] = true;
                        events.push(Event::Saved(up));
                    }
                    events.push(Event::Up(other));
                    return Act::Switched(events);
                }
            }
        }
        if self.house[up] {
            return Act::House;
        }
        // Only their frames are left (nobody here to bowl instead).
        let asking = fresh && !lone && self.waited >= SKIP_AFTER;
        let limit = if asking { HOUSE_AFTER } else { ROLL_FOR_THEM };
        if self.waited > limit {
            self.waited = 0.0;
            if asking {
                self.house[up] = true;
            }
            return Act::House;
        }
        Act::Wait { asking }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lane of `frames`-frame cards played out: who bowls each frame.
    /// `away(t, seat)`: whether that seat is away at turn `t`. The house
    /// rolls (or a lone bowler's roll-for-them) count as that seat's frame.
    struct Sim {
        lineup: Lineup,
        done: [usize; SEATS],
        joined: [bool; SEATS],
        frames: usize,
        log: Vec<String>,
    }

    impl Sim {
        fn new(order: &[usize], joined: &[usize], frames: usize) -> Sim {
            let mut j = [false; SEATS];
            for &s in joined {
                j[s] = true;
            }
            Sim {
                lineup: Lineup::new(order),
                done: [0; SEATS],
                joined: j,
                frames,
                log: Vec::new(),
            }
        }

        fn lone(&self) -> bool {
            self.lineup
                .order
                .iter()
                .filter(|&&s| self.joined[s])
                .count()
                == 1
        }

        /// Plays one turn (the turn moves on as it starts, as the last
        /// frame finishes); returns false once the lane is done.
        fn turn(&mut self, here: &dyn Fn(usize) -> bool) -> bool {
            let left = |s: usize| self.joined[s] && self.done[s] < self.frames;
            let ev = self.lineup.advance(here, left);
            self.note(&ev);
            if self.lineup.up.is_none() {
                return false;
            }
            // Wait at the start of their frame (a second at a time).
            let mut waited = 0.0;
            loop {
                let lone = self.lone();
                let left = |s: usize| self.joined[s] && self.done[s] < self.frames;
                match self.lineup.tick(1.0, here, left, true, lone) {
                    Act::Bowl => {
                        let s = self.lineup.up.unwrap();
                        self.log.push(format!("P{}", s + 1));
                        break;
                    }
                    Act::House => {
                        let s = self.lineup.up.unwrap();
                        self.log.push(format!("house P{}", s + 1));
                        break;
                    }
                    Act::Switched(ev) => self.note(&ev),
                    Act::Wait { .. } => {
                        waited += 1.0;
                        assert!(waited < 100.0, "the lane waits forever");
                    }
                }
            }
            let s = self.lineup.up.unwrap();
            self.done[s] += 1;
            true
        }

        fn note(&mut self, ev: &[Event]) {
            for e in ev {
                if let Event::Saved(s) = e {
                    self.log.push(format!("saved P{}", s + 1));
                }
            }
        }
    }

    #[test]
    fn partners_alternate_frame_by_frame() {
        let mut sim = Sim::new(&[0, 2], &[0, 2], 3);
        while sim.turn(&|_| true) {}
        assert_eq!(sim.log, ["P1", "P3", "P1", "P3", "P1", "P3"]);
    }

    #[test]
    fn a_lone_bowler_bowls_every_frame() {
        let mut sim = Sim::new(&[1, 3], &[1], 3);
        while sim.turn(&|_| true) {}
        assert_eq!(sim.log, ["P2", "P2", "P2"]);
    }

    #[test]
    fn someone_away_is_saved_and_catches_up() {
        // P3 is away for turns 1-2 (P1 bowls on), then back: they slot in
        // and make their frames up; nobody is dropped.
        let mut sim = Sim::new(&[0, 2], &[0, 2], 3);
        let mut t = 0;
        loop {
            let away = (1..=2).contains(&t);
            let more = sim.turn(&|s| !(away && s == 2));
            t += 1;
            if !more {
                break;
            }
        }
        assert_eq!(sim.log, ["P1", "saved P3", "P1", "P1", "P3", "P3", "P3"]);
        assert_eq!(sim.done, [3, 0, 3, 0]);
    }

    #[test]
    fn back_in_time_slots_straight_back_in() {
        // P3 misses one turn and is back before P1 finishes: they
        // alternate again, then make up the frame they missed.
        let mut sim = Sim::new(&[0, 2], &[0, 2], 3);
        let mut t = 0;
        loop {
            let more = sim.turn(&|s| !(t == 1 && s == 2));
            t += 1;
            if !more {
                break;
            }
        }
        assert_eq!(sim.log, ["P1", "saved P3", "P1", "P3", "P1", "P3", "P3"]);
    }

    #[test]
    fn saved_is_said_once_per_absence() {
        let mut sim = Sim::new(&[0, 2], &[0, 2], 4);
        let mut t = 0;
        loop {
            let away = t >= 1 && t <= 4;
            let more = sim.turn(&|s| !(away && s == 2));
            t += 1;
            if !more {
                break;
            }
        }
        assert_eq!(sim.log.iter().filter(|l| l.starts_with("saved")).count(), 1);
        assert_eq!(sim.done, [4, 0, 4, 0]);
    }

    #[test]
    fn up_but_away_at_the_start_of_their_frame_is_passed_over() {
        // P3 is up but gone: after SKIP_AFTER, P1 bowls and P3 is saved.
        let mut lineup = Lineup::new(&[0, 2]);
        let here = |s: usize| s == 0;
        let left = |_: usize| true;
        lineup.up = Some(2);
        assert_eq!(
            lineup.tick(1.0, here, left, true, false),
            Act::Wait { asking: false }
        );
        assert_eq!(
            lineup.tick(1.0, here, left, true, false),
            Act::Switched(vec![Event::Saved(2), Event::Up(0)])
        );
        assert_eq!(lineup.up, Some(0));
        assert!(lineup.is_saved(2));
        // Mid-frame, nobody is passed over: the lane waits, then rolls
        // that ball for them.
        lineup.up = Some(2);
        for _ in 0..15 {
            assert!(matches!(
                lineup.tick(1.0, here, left, false, false),
                Act::Wait { .. }
            ));
        }
        assert_eq!(lineup.tick(1.0, here, left, false, false), Act::House);
    }

    #[test]
    fn the_house_rolls_for_someone_long_away_at_the_end() {
        // P3 leaves after their first frame and never comes back: P1
        // finishes, the lane asks P3 back for 30 s, then the house bowls
        // P3's frames and the lane finishes.
        let mut sim = Sim::new(&[0, 2], &[0, 2], 3);
        let mut t = 0;
        loop {
            let more = sim.turn(&|s| !(t >= 2 && s == 2));
            t += 1;
            if !more {
                break;
            }
        }
        assert_eq!(
            sim.log,
            ["P1", "P3", "P1", "saved P3", "P1", "house P3", "house P3"]
        );
        assert_eq!(sim.done, [3, 0, 3, 0]);
    }

    #[test]
    fn waiting_asks_them_back_then_the_house_takes_over() {
        let mut lineup = Lineup::new(&[0, 2]);
        let here = |s: usize| s == 0;
        let left = |s: usize| s == 2;
        lineup.up = Some(2);
        let mut asked = 0;
        let mut t = 0.0;
        loop {
            t += 0.5;
            match lineup.tick(0.5, here, left, true, false) {
                Act::Wait { asking } => asked += asking as usize,
                Act::House => break,
                other => panic!("{other:?}"),
            }
        }
        assert!(asked > 50 && t > HOUSE_AFTER, "asked {asked} over {t} s");
        assert!(lineup.house(2));
        // Brisk from then on, until they're back.
        assert_eq!(lineup.tick(0.1, here, left, true, false), Act::House);
        assert_eq!(lineup.tick(0.1, |_| true, left, true, false), Act::Bowl);
        assert!(!lineup.house(2));
    }

    #[test]
    fn a_late_joiner_starts_at_frame_one_in_the_alternation() {
        // P3 takes the free seat during P1's second frame.
        let mut sim = Sim::new(&[0, 2], &[0], 3);
        let mut t = 0;
        loop {
            if t == 2 {
                sim.joined[2] = true;
            }
            let more = sim.turn(&|s| s == 0 || t >= 2);
            t += 1;
            if !more {
                break;
            }
        }
        assert_eq!(sim.log, ["P1", "P1", "P3", "P1", "P3", "P3"]);
        assert_eq!(sim.done, [3, 0, 3, 0]);
    }

    #[test]
    fn a_lone_bowler_away_gets_a_roll_after_15_s_each_ball() {
        let mut lineup = Lineup::new(&[1, 3]);
        lineup.up = Some(1);
        let mut n = 0;
        while lineup.tick(1.0, |_| false, |s| s == 1, true, true) != Act::House {
            n += 1;
        }
        assert_eq!(n, 15);
        assert!(!lineup.house(1));
    }
}
