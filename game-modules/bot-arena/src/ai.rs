//! The computer's bots (solo play), and the bots that play for seated
//! players on the desktop (DAD_AUTOPLAY).
//!
//! A `Brain` drives a bot like a child would: steers onto the other bot,
//! rolls in, weaves a little, fires its weapon every so often, and
//! sometimes braces when it sees a weapon coming. Its **skill** (0..1)
//! sets how often it fires, how often it braces and (through the bot's
//! damage multiplier) how hard it hits. Each of the computer's bots has
//! its own personality on top (how much it weaves, how eager it is).
//!
//! **Fair for children** (the brief: a child wins about half the time or
//! more):
//! - The AI starts gentle (skill 0.3, about two-thirds damage).
//! - Within a bout it aims to trail the child a little at low skill: it
//!   mostly holds back when ahead of that, and pushes a little when well
//!   behind (rubber banding), so bouts stay close and exciting.
//! - Between bouts the `Coach` adapts: a bout the child lost lowers the
//!   skill clearly, a bout the child won raises it a little less, so a
//!   child settles at winning about three bouts in five.
//! The tests play three kinds of simulated child (calm, busy, expert)
//! with every bot through whole matches and check the share of bouts they
//! take.

use crate::arena::{self, Act, Intent, Move, Rand, Robot, Tool, Winner};

/// The boss's telegraph: its hammer rises this long (its warning lamp
/// flashing) before the slam, time enough to squat and brace.
pub const WIND_SECS: f32 = 1.1;

/// The computer's bots, one per bout: each its own machine and character.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub name: &'static str,
    pub tool: Tool,
    pub paint: usize,
    /// How much it weaves about (0 steady .. 1 zippy).
    pub weave: f32,
    /// Fires a little sooner (1) or later than its skill says.
    pub eager: f32,
    /// One line about it, for its intro.
    pub intro: &'static str,
}

pub const FOES: [Foe; 3] = [
    Foe {
        name: "Ironside",
        tool: Tool::Flipper,
        paint: 1,
        weave: 0.3,
        eager: 0.9,
        intro: "Ironside, the patient flipper",
    },
    Foe {
        name: "Anvil",
        tool: Tool::Hammer,
        paint: 3,
        weave: 0.2,
        eager: 1.0,
        intro: "Anvil, the steady hammer",
    },
    Foe {
        name: "Grinder",
        tool: Tool::Drum,
        paint: 2,
        weave: 0.9,
        eager: 1.1,
        intro: "Grinder, the quick drum spinner",
    },
];

/// The skill the first bout starts at, and its range.
pub const START_SKILL: f32 = 0.3;
const MIN_SKILL: f32 = 0.05;
const MAX_SKILL: f32 = 1.0;

/// How hard the AI's bot hits at a skill.
pub fn damage_mult(skill: f32) -> f32 {
    0.6 + 0.5 * skill.clamp(0.0, 1.0)
}

/// Adapts the AI between bouts (solo).
#[derive(Clone, Copy, Debug)]
pub struct Coach {
    pub skill: f32,
}

impl Default for Coach {
    fn default() -> Self {
        Coach { skill: START_SKILL }
    }
}

impl Coach {
    /// After a bout: did the child take it (Some(true)), the AI
    /// (Some(false)), or was it even (None)?
    pub fn after_bout(&mut self, child_won: Option<bool>) {
        self.skill = match child_won {
            Some(true) => self.skill + 0.15,
            Some(false) => self.skill - 0.25,
            None => self.skill + 0.02,
        }
        .clamp(MIN_SKILL, MAX_SKILL);
    }

    #[allow(dead_code)]
    pub fn child_won(w: Winner, child: usize) -> Option<bool> {
        match w {
            Winner::Robot(i) => Some(i == child),
            Winner::Cleared => Some(true),
            Winner::Even => None,
        }
    }
}

/// Sets the intent's flag for a weapon's gesture (the wedge: a march).
pub fn ask(it: &mut Intent, m: Move) {
    match m {
        Move::Chop => it.chop = true,
        Move::Spin => it.spin = true,
        Move::Flip => it.flip = true,
        Move::Grab => it.grab = true,
        Move::Ram => it.drive = 1.0,
    }
}

#[derive(Clone, Debug)]
pub struct Brain {
    pub skill: f32,
    weave: f32,
    eager: f32,
    rng: Rand,
    next: f32,
    wiggle: f32,
    wiggle_t: f32,
    shield_t: f32,
    react: f32,
    saw: bool,
    charge_t: f32,
    /// Circling away after a shot (time left, and which way), so a bout
    /// moves round the pit instead of two machines leaning nose to nose.
    circle_t: f32,
    circle_dir: f32,
    /// The boss: a slow, telegraphed slam (`boss_intent`).
    boss: bool,
    /// The boss's wind-up: time left before the slam.
    wind: f32,
}

impl Brain {
    pub fn new(skill: f32, seed: u64) -> Brain {
        Brain {
            skill,
            weave: 0.4,
            eager: 1.0,
            rng: Rand::new(seed),
            next: 1.5,
            wiggle: 0.0,
            wiggle_t: 0.0,
            shield_t: 0.0,
            react: -1.0,
            saw: false,
            charge_t: 0.0,
            circle_t: 0.0,
            circle_dir: 1.0,
            boss: false,
            wind: 0.0,
        }
    }

    /// A computer bot with its character.
    pub fn foe(f: &Foe, skill: f32, seed: u64) -> Brain {
        Brain {
            weave: f.weave,
            eager: f.eager,
            ..Brain::new(skill, seed)
        }
    }

    /// The co-op boss: it lumbers after its target, raises its hammer
    /// slowly (the telegraph), slams all round its front, then stands open
    /// for a moment.
    pub fn boss(skill: f32, seed: u64) -> Brain {
        Brain {
            boss: true,
            next: 2.5,
            ..Brain::new(skill, seed)
        }
    }

    /// Winding up its slam (0..1), for the drawing and the driver cards.
    pub fn winding(&self) -> f32 {
        if self.wind > 0.0 {
            1.0 - self.wind / WIND_SECS
        } else {
            0.0
        }
    }

    /// Seconds between the boss's slams.
    fn boss_interval(&mut self) -> f32 {
        (3.8 - 1.4 * self.skill.clamp(0.0, 1.0)) * self.rng.r(0.85, 1.2)
    }

    fn boss_intent(&mut self, me: &Robot, foe: &Robot, dt: f32) -> Intent {
        let mut it = Intent::default();
        if me.beaten.is_some() || me.open.is_some() {
            self.wind = 0.0;
            return it;
        }
        let dist = me.pos.distance(foe.pos);
        let bearing = me.bearing(foe.pos);
        let reach = arena::reach(me, foe);
        if self.wind > 0.0 {
            // The telegraph: the hammer rises (its lamp flashes), it turns
            // only a little after its target, then slams.
            self.wind -= dt;
            it.raise = self.winding().clamp(0.0, 1.0);
            it.steer = (bearing * 0.8).clamp(-0.35, 0.35);
            if self.wind <= 0.0 {
                self.wind = 0.0;
                it.chop = true;
                it.raise = 1.0;
                // (After its second wind it slams sooner; the telegraph stays
                // as long.)
                self.next = self.boss_interval() * if me.second_wind { 0.7 } else { 1.0 };
            }
            return it;
        }
        it.steer = (bearing * 2.0).clamp(-1.0, 1.0);
        it.drive = if dist > reach - 0.5 && bearing.abs() < 0.9 {
            0.7
        } else {
            0.0
        };
        self.next -= dt;
        if self.next <= 0.0 && me.act.is_none() && dist <= reach + 0.5 && bearing.abs() < 0.5 {
            self.wind = WIND_SECS;
        }
        it
    }

    /// The power lead the AI aims for: behind the child at low skill, a
    /// little ahead at the top.
    pub fn aim_lead(&self) -> f32 {
        -25.0 + 30.0 * self.skill.clamp(0.0, 1.0)
    }

    /// Seconds between shots: gentle at low skill; mostly holding back
    /// when ahead of where it aims, a little quicker when well behind.
    pub fn interval(&self, me: &Robot, foe: &Robot) -> f32 {
        let base = (2.7 + (0.9 - 2.7) * self.skill.clamp(0.0, 1.0)) / self.eager;
        let over = (me.power - foe.power) - self.aim_lead();
        let band = if over > 4.0 {
            3.0
        } else if over < -20.0 {
            0.8
        } else {
            1.0
        };
        // Flippers fire a little less often, so launches stay special.
        let flip = if me.tool == Tool::Flipper { 1.35 } else { 1.0 };
        base * band * flip
    }

    pub fn shield_chance(&self) -> f32 {
        0.05 + 0.35 * self.skill.clamp(0.0, 1.0)
    }

    pub fn intent(&mut self, me: &Robot, foe: &Robot, dt: f32) -> Intent {
        if self.boss {
            return self.boss_intent(me, foe, dt);
        }
        let mut it = Intent::default();
        if me.out.is_some() || me.beaten.is_some() {
            return it;
        }
        let dist = me.pos.distance(foe.pos);
        let near = arena::contact(me, foe) + 0.8;
        // Steer onto the other bot, weaving a little by character.
        self.wiggle_t -= dt;
        if self.wiggle_t <= 0.0 {
            self.wiggle = self.rng.r(-1.0, 1.0) * self.weave * 0.6;
            self.wiggle_t = self.rng.r(0.8, 2.0);
        }
        let bearing = me.bearing(foe.pos);
        it.steer = (bearing * 2.0 + self.wiggle * (dist > 2.6) as u8 as f32).clamp(-1.0, 1.0);
        it.drive = if dist > 2.4 && bearing.abs() < 0.8 {
            0.8
        } else {
            0.0
        };
        // Sees a weapon coming: sometimes braces, after a reaction time.
        let coming = matches!(foe.act, Some(Act::Weapon { t, .. }) if t < 0.2);
        if coming && !self.saw {
            self.saw = true;
            if self.rng.f() < self.shield_chance() {
                self.react = 0.25 - 0.12 * self.skill;
            }
        }
        if !coming {
            self.saw = false;
        }
        if self.react >= 0.0 {
            self.react -= dt;
            if self.react < 0.0 {
                self.shield_t = self.rng.r(0.6, 1.1);
            }
        }
        if self.shield_t > 0.0 {
            self.shield_t -= dt;
            it.shield = true;
            it.drive = 0.0;
            return it;
        }
        // Circling: an arc out and round, then back in.
        if self.circle_t > 0.0 {
            self.circle_t -= dt;
            it.steer = self.circle_dir;
            it.drive = 0.95;
            return it;
        }
        // A wedge's charge: drive in hard for a moment.
        if self.charge_t > 0.0 {
            self.charge_t -= dt;
            it.drive = 1.0;
            it.steer = (bearing * 2.0).clamp(-1.0, 1.0);
        }
        self.next -= dt;
        let ready = me.act.is_none() && bearing.abs() < 0.6;
        if self.next <= 0.0 && ready && dist <= arena::reach(me, foe).max(near) {
            let m = me.tool.weapon_move();
            if m == Move::Ram {
                self.charge_t = 0.6;
            } else {
                ask(&mut it, m);
            }
            it.charge = if it.spin { 1.0 } else { 0.0 };
            self.next = self.interval(me, foe) * self.rng.r(0.75, 1.3);
            // Often, after a shot, wheel away and come round again.
            if self.rng.f() < 0.45 * self.weave.max(0.3) + 0.15 {
                self.circle_t = self.rng.r(0.7, 1.2);
                self.circle_dir = if self.rng.f() < 0.5 { -1.0 } else { 1.0 };
            }
        }
        // Holding back (between shots, close in): a wedge doesn't keep
        // ramming by creeping; it backs its drive off.
        if me.tool == Tool::Wedge && self.charge_t <= 0.0 && dist < near {
            it.steer = (it.steer + 0.8).clamp(-1.0, 1.0);
        }
        it
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::arena::{BOUTS, Event, Match, Phase};

    /// A simulated child: how often they try their bot's gesture, how
    /// often the camera reads it, whether they march and steer, whether
    /// they squat to brace.
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Kid {
        pub(crate) name: &'static str,
        every: f32,
        reads: f32,
        marches: bool,
        steers: f32,
        blocks: f32,
    }

    pub(crate) struct KidDriver {
        k: Kid,
        rng: Rand,
        next: f32,
        shield_t: f32,
        march_t: f32,
        /// How long they've stood apart from the other bot: past the
        /// driver card's 3 s ("MARCH TO DRIVE"), a child who doesn't march
        /// on their own follows the card now and then.
        apart_t: f32,
    }

    impl KidDriver {
        pub(crate) fn new(k: Kid, seed: u64) -> KidDriver {
            KidDriver {
                k,
                rng: Rand::new(seed),
                next: 1.0,
                shield_t: 0.0,
                march_t: 0.0,
                apart_t: 0.0,
            }
        }

        pub(crate) fn intent(&mut self, me: &Robot, foe: &Robot, dt: f32) -> Intent {
            let mut it = Intent::default();
            let b = me.bearing(foe.pos);
            // Turning towards the other bot, sloppily.
            if b.abs() > 0.5 {
                it.steer = b.signum() * self.k.steers;
            }
            let far = me.pos.distance(foe.pos) > 2.2;
            if self.k.marches && far {
                it.drive = 0.9;
            }
            // (Not a marcher: the card asks after 3 s apart; they march a
            // couple of seconds when they read it.)
            self.apart_t = if far && me.speed < 0.3 {
                self.apart_t + dt
            } else {
                0.0
            };
            if !self.k.marches && self.k.reads > 0.0 && self.apart_t > 3.0 {
                self.apart_t = 0.0;
                if self.rng.f() < self.k.reads {
                    self.march_t = 2.0;
                }
            }
            if self.march_t > 0.0 {
                self.march_t -= dt;
                it.drive = 1.0;
            }
            if self.shield_t > 0.0 {
                self.shield_t -= dt;
                it.shield = true;
                return it;
            }
            if matches!(foe.act, Some(a) if a.t() < dt * 1.5) && self.rng.f() < self.k.blocks {
                self.shield_t = 0.8;
            }
            self.next -= dt;
            if self.next <= 0.0 {
                self.next = self.k.every * self.rng.r(0.7, 1.3);
                if self.rng.f() < self.k.reads {
                    let m = me.tool.weapon_move();
                    if m == Move::Ram {
                        self.march_t = 1.0;
                    } else {
                        ask(&mut it, m);
                    }
                }
            }
            it
        }
    }

    // Every weapon gesture is a big two-armed move (about a second to
    // make), so even an expert makes one about every 0.9 s.
    pub(crate) const CALM: Kid = Kid {
        name: "calm",
        every: 3.0,
        reads: 0.6,
        marches: false,
        steers: 0.4,
        blocks: 0.0,
    };
    pub(crate) const BUSY: Kid = Kid {
        name: "busy",
        every: 1.4,
        reads: 0.8,
        marches: true,
        steers: 0.8,
        blocks: 0.05,
    };
    pub(crate) const EXPERT: Kid = Kid {
        name: "expert",
        every: 0.9,
        reads: 0.92,
        marches: true,
        steers: 1.0,
        blocks: 0.4,
    };
    /// A player who hangs back (stands, never fires): for the co-op tests.
    pub(crate) const IDLE: Kid = Kid {
        name: "idle",
        every: 999.0,
        reads: 0.0,
        marches: false,
        steers: 0.0,
        blocks: 0.0,
    };

    /// Plays whole solo matches (the child in bot 0, the coached AI's bots
    /// in bot 1), the child's bot cycling through every kind, and returns
    /// the share of decided bouts the child took, the share even, and the
    /// longest match. `keep_coach`: the coach carries on from match to
    /// match (playing again, as the game does).
    fn season(k: Kid, matches: u64, keep_coach: bool) -> (f32, f32, f32) {
        let (mut kid_won, mut decided, mut even, mut bouts, mut longest) = (0, 0, 0, 0, 0.0f32);
        let mut kept = Coach::default();
        for seed in 0..matches {
            let mut coach = if keep_coach { kept } else { Coach::default() };
            let tool = Tool::ALL[seed as usize % Tool::ALL.len()];
            let f = FOES[0];
            let mut ai_robot = Robot::new(None, f.tool, f.paint);
            ai_robot.dmg_mult = damage_mult(coach.skill);
            let mut m = Match::new([Robot::new(Some(0), tool, 0), ai_robot]);
            let mut brain = Brain::foe(&f, coach.skill, seed * 7 + 1);
            let mut kid = KidDriver::new(k, seed * 13 + 5);
            let mut ev: Vec<Event> = Vec::new();
            let dt = 1.0 / 30.0;
            while m.phase != Phase::Done && m.total < 400.0 {
                let r = &m.bout.robots;
                let it = [kid.intent(&r[0], &r[1], dt), brain.intent(&r[1], &r[0], dt)];
                if let Some(p) = m.step(it, dt, &mut ev) {
                    if p == Phase::BoutEnd {
                        coach.after_bout(Coach::child_won(m.last().unwrap(), 0));
                    }
                    if p == Phase::Countdown {
                        let f = FOES[m.bout_no % FOES.len()];
                        let r1 = &mut m.bout.robots[1];
                        r1.tool = f.tool;
                        r1.dmg_mult = damage_mult(coach.skill);
                        brain = Brain::foe(&f, coach.skill, seed * 7 + m.bout_no as u64);
                    }
                }
                ev.clear();
            }
            assert_eq!(
                m.results.len(),
                BOUTS,
                "{} seed {seed}: the match finishes",
                k.name
            );
            kept = coach;
            longest = longest.max(m.total);
            for w in &m.results {
                bouts += 1;
                match w {
                    Winner::Robot(0) => {
                        kid_won += 1;
                        decided += 1;
                    }
                    Winner::Robot(_) => decided += 1,
                    Winner::Even | Winner::Cleared => even += 1,
                }
            }
        }
        (
            kid_won as f32 / decided.max(1) as f32,
            even as f32 / bouts as f32,
            longest,
        )
    }

    #[test]
    fn children_win_about_half_the_bouts_or_more() {
        for keep in [false, true] {
            for k in [CALM, BUSY, EXPERT] {
                let (share, even, longest) = season(k, 40, keep);
                println!(
                    "{} ({}): takes {:.0}% of decided bouts, {:.0}% even, longest match {:.0} s",
                    k.name,
                    if keep { "playing again" } else { "first match" },
                    share * 100.0,
                    even * 100.0,
                    longest
                );
                assert!(share >= 0.5, "{} child takes {:.0}%", k.name, share * 100.0);
                assert!(
                    even < 0.35,
                    "{}: most bouts are decided ({:.0}% even)",
                    k.name,
                    even * 100.0
                );
                assert!(
                    longest < 185.0,
                    "{}: a match takes about 2-3 minutes ({longest:.0} s)",
                    k.name
                );
            }
        }
    }

    #[test]
    fn every_bot_kind_gives_a_calm_child_a_fair_chance() {
        // The calm child with each bot in turn, playing again and again.
        for (i, t) in Tool::ALL.iter().enumerate() {
            let (mut won, mut decided) = (0, 0);
            let mut coach = Coach::default();
            for seed in 0..16u64 {
                let f = FOES[(seed as usize + i) % FOES.len()];
                let mut ai = Robot::new(None, f.tool, f.paint);
                ai.dmg_mult = damage_mult(coach.skill);
                let mut m = Match::new([Robot::new(Some(0), *t, 0), ai]);
                let mut brain = Brain::foe(&f, coach.skill, seed);
                let mut kid = KidDriver::new(CALM, seed + 100);
                let mut ev = Vec::new();
                while m.phase != Phase::Done {
                    let r = &m.bout.robots;
                    let it = [
                        kid.intent(&r[0], &r[1], 1.0 / 30.0),
                        brain.intent(&r[1], &r[0], 1.0 / 30.0),
                    ];
                    if m.step(it, 1.0 / 30.0, &mut ev) == Some(Phase::BoutEnd) {
                        coach.after_bout(Coach::child_won(m.last().unwrap(), 0));
                        brain = Brain::foe(&f, coach.skill, seed + 50);
                        m.bout.robots[1].dmg_mult = damage_mult(coach.skill);
                    }
                    ev.clear();
                }
                for w in &m.results {
                    match w {
                        Winner::Robot(0) => {
                            won += 1;
                            decided += 1;
                        }
                        Winner::Robot(_) => decided += 1,
                        _ => {}
                    }
                }
            }
            let share = won as f32 / decided.max(1) as f32;
            println!(
                "calm child with the {}: takes {:.0}%",
                t.name(),
                share * 100.0
            );
            assert!(share >= 0.45, "{t:?}: {share}");
        }
    }

    #[test]
    fn the_ai_is_not_a_pushover_for_a_busy_child() {
        // Playing match after match, the coach raises the AI to meet them.
        let (share, _, _) = season(BUSY, 40, true);
        assert!(share < 0.9, "busy takes {:.0}%", share * 100.0);
    }

    #[test]
    fn the_coach_eases_after_a_lost_bout_and_rises_after_a_won_one() {
        let mut c = Coach::default();
        c.after_bout(Some(false));
        assert!(c.skill < START_SKILL);
        let low = c.skill;
        c.after_bout(Some(true));
        assert!(c.skill > low);
        for _ in 0..20 {
            c.after_bout(Some(false));
        }
        assert!(c.skill >= MIN_SKILL);
        assert!(damage_mult(c.skill) < damage_mult(START_SKILL));
    }

    #[test]
    fn the_ai_eases_off_when_ahead_of_its_aim() {
        let b = Brain::new(0.5, 1);
        let mut me = Robot::new(None, Tool::Hammer, 0);
        let mut foe = Robot::new(Some(0), Tool::Hammer, 0);
        assert!(b.aim_lead() < 0.0);
        me.power = 90.0;
        let on_aim = b.interval(&me, &foe);
        me.power = 100.0;
        assert!(b.interval(&me, &foe) > on_aim * 1.4);
        me.power = 40.0;
        foe.power = 90.0;
        assert!(b.interval(&me, &foe) < on_aim);
    }

    #[test]
    fn every_computer_bot_fires_and_braces() {
        for f in FOES {
            let mut m = Match::new([
                Robot::new(Some(0), Tool::Flipper, 0),
                Robot::new(None, f.tool, 1),
            ]);
            let mut b = Brain::foe(&f, 0.8, 3);
            let mut ev = Vec::new();
            let mut fired = 0;
            let mut braced = false;
            let mut k0 = KidDriver::new(BUSY, 9);
            for _ in 0..30 * 90 {
                let r = &m.bout.robots;
                let it = [
                    k0.intent(&r[0], &r[1], 1.0 / 30.0),
                    b.intent(&r[1], &r[0], 1.0 / 30.0),
                ];
                braced |= it[1].shield;
                m.step(it, 1.0 / 30.0, &mut ev);
                fired += ev
                    .iter()
                    .filter(|e| matches!(e, Event::Swing { by: 1, .. }))
                    .count();
                ev.clear();
            }
            assert!(fired > 5, "{}: {fired}", f.name);
            assert!(braced, "{}", f.name);
        }
    }

    #[test]
    fn the_computer_bots_are_all_different() {
        for (i, a) in FOES.iter().enumerate() {
            for b in &FOES[i + 1..] {
                assert!(a.tool != b.tool && a.paint != b.paint && a.name != b.name);
            }
        }
    }
}
