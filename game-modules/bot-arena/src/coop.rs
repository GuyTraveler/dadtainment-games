//! Co-op ("Team up"): one or two players together against the computer's
//! machines. Pure rules (no drawing), so the fairness is tested here.
//!
//! - **Who you meet:** bout one Ironside (the patient flipper), bout two
//!   Grinder (the quick drum), and in the final bout **Big Iron**, the boss:
//!   a Hammer built half as big again, slow to turn.
//! - **Beating a machine:** the computer's machines run their power right
//!   down and power down (steam, lights out): the bout ends there with a
//!   shared "Together!". If the bell comes first, it's still "What a bout!".
//!   Players' machines are never out: at the floor they vent and rejoin, as
//!   in versus.
//! - **Tag team:** a second player's hit on the same machine within
//!   `TAG_WINDOW` of the first lands harder (`TAG_BONUS`), with its own
//!   call.
//! - **Big Iron** telegraphs every slam: its hammer rises for
//!   `ai::WIND_SECS` with a flashing lamp (time to squat and brace), then it
//!   slams all round its front and stands **open** for `OPEN_SECS`, steam
//!   from its sides (hits land harder). Its plated face takes less from the
//!   front.
//!   - **Two players:** it goes after one at a time and switches every
//!     `SWITCH_SECS` (or when that one is venting), so the other gets round
//!     to its back: it needs both.
//!   - **Solo:** its face is less plated and it takes more, so one driver
//!     beats it by bracing the slam and hitting it while it's open.
//!   - The final bout has no bell: Big Iron tires after most of a bout's
//!     length (`Bout::tire`), so the team always beats it.
//! - **Difficulty** follows the game's coach (the computer's skill eases
//!   after a bout the team didn't clear, rises after one it did); the tests
//!   check calm, busy and expert children, solo and with a grown-up.

use crate::ai::{Brain, FOES, damage_mult};
use crate::arena::{BOUTS, Robot, Tool};
use crate::bots;

pub const BOSS_NAME: &str = "Big Iron";
pub const BOSS_INTRO: &str = "Big Iron, the giant hammer";
pub const BOSS_SIZE: f32 = 1.45;
/// The computer's machines before the final bout (FOES indices).
const ORDER: [usize; 2] = [0, 2];

/// The computer's machine in bout `bout_no` (from FOES), or None for the
/// boss.
pub fn foe_id(bout_no: usize) -> Option<usize> {
    (bout_no + 1 < BOUTS).then(|| ORDER[bout_no.min(ORDER.len() - 1)])
}

/// A paint none of the players wears.
fn clear_paint(p: usize, avoid: &[usize]) -> usize {
    (0..bots::PAINTS.len())
        .map(|k| (p + k * 2) % bots::PAINTS.len())
        .find(|q| !avoid.contains(q))
        .unwrap_or(p)
}

/// How much the computer's machine takes from each hit (against one
/// player it goes down sooner; against two it lasts).
pub fn armor(bout_no: usize, players: usize) -> f32 {
    match (players >= 2, bout_no) {
        (false, 0) => 1.6,
        (false, _) => 1.35,
        (true, 0) => 0.95,
        (true, _) => 0.8,
    }
}

/// The boss: a Hammer half as big again, gunmetal with the computer's
/// amber, slow to turn. Against two its plated face takes much less (it
/// needs both: one in front, one at its side or back).
pub fn boss(players: usize, skill: f32, avoid: &[usize]) -> Robot {
    let mut r = Robot::new(None, Tool::Hammer, clear_paint(0, avoid));
    r.name = BOSS_NAME;
    r.beatable = true;
    r.team = 1;
    r.size = BOSS_SIZE;
    r.turn = 0.55;
    let two = players >= 2;
    r.armor = if two { 0.55 } else { 0.85 };
    r.front_armor = if two { 0.45 } else { 0.7 };
    // Tougher as the coach's skill rises (quick players get a long fight).
    r.armor *= 1.0 - 0.35 * skill.clamp(0.0, 1.0);
    r.dmg_mult = damage_mult(skill) * 1.2;
    r
}

/// The computer's machine for bout `bout_no`.
pub fn foe(bout_no: usize, players: usize, skill: f32, avoid: &[usize]) -> Robot {
    let Some(id) = foe_id(bout_no) else {
        return boss(players, skill, avoid);
    };
    let f = FOES[id];
    let mut r = Robot::new(None, f.tool, clear_paint(f.paint, avoid));
    r.name = f.name;
    r.beatable = true;
    r.team = 1;
    r.dmg_mult = damage_mult(skill);
    r.armor = armor(bout_no, players);
    r
}

/// A co-op bout's machines: the players' (one or two), then the
/// computer's.
pub fn lineup(players: Vec<Robot>, bout_no: usize, skill: f32) -> Vec<Robot> {
    let avoid: Vec<usize> = players.iter().map(|r| r.paint).collect();
    let n = players.len();
    let mut v = players;
    v.push(foe(bout_no, n, skill, &avoid));
    v
}

/// The computer's driver for its machine in bout `bout_no`.
pub fn brain(bout_no: usize, skill: f32, seed: u64) -> Brain {
    match foe_id(bout_no) {
        Some(id) => Brain::foe(&FOES[id], skill, seed),
        None => Brain::boss(skill, seed),
    }
}

/// Its one-line intro ("Meet ...").
pub fn intro(bout_no: usize) -> &'static str {
    match foe_id(bout_no) {
        Some(id) => FOES[id].intro,
        None => BOSS_INTRO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Coach;
    use crate::ai::tests::{BUSY, CALM, EXPERT, IDLE, Kid, KidDriver};
    use crate::arena::{
        Bout, Event, FLOOR, Intent, Match, Move, OPEN_BONUS, Phase, TAG_BONUS, Winner,
    };

    const DT: f32 = 1.0 / 30.0;

    /// What one co-op match did.
    #[derive(Default, Debug)]
    struct Run {
        results: Vec<Winner>,
        /// The final bout's length (s).
        boss_secs: f32,
        total: f32,
        tags: u32,
        /// The longest a player's machine stayed at the floor.
        player_min_power: f32,
        boss_slams: u32,
    }

    /// Plays a whole co-op match: `kids` drive the players' machines (one
    /// or two), the coached computer the rest.
    fn coop_match(kids: &[Kid], seed: u64, coach: &mut Coach) -> Run {
        let players: Vec<Robot> = kids
            .iter()
            .enumerate()
            .map(|(s, _)| Robot::new(Some(s), Tool::ALL[(seed as usize + 2 * s) % 5], s))
            .collect();
        let mut m = Match::coop(players, coach.skill);
        let mut drivers: Vec<KidDriver> = kids
            .iter()
            .enumerate()
            .map(|(s, k)| KidDriver::new(*k, seed * 31 + s as u64))
            .collect();
        let mut ai = brain(0, coach.skill, seed * 7 + 1);
        let mut ev = Vec::new();
        let mut run = Run {
            player_min_power: 100.0,
            ..Run::default()
        };
        let mut boss_t = 0.0;
        while m.phase != Phase::Done && m.total < 600.0 {
            let r = m.bout.robots.clone();
            let mut it = vec![Intent::default(); r.len()];
            for (i, d) in drivers.iter_mut().enumerate() {
                it[i] = d.intent(&r[i], &r[m.bout.foe_of(i)], DT);
            }
            let ai_i = r.len() - 1;
            it[ai_i] = ai.intent(&r[ai_i], &r[m.bout.foe_of(ai_i)], DT);
            if m.phase == Phase::Fight && m.bout.endless {
                boss_t += DT;
            }
            if let Some(p) = m.step(&it, DT, &mut ev) {
                if p == Phase::BoutEnd {
                    coach.after_bout(Some(m.last() == Some(Winner::Cleared)));
                    if let Some(pl) = m.plan.as_mut() {
                        pl.skill = coach.skill;
                    }
                }
                if p == Phase::Countdown {
                    ai = brain(m.bout_no, coach.skill, seed * 7 + 2 + m.bout_no as u64);
                }
            }
            for e in &ev {
                if let Event::Open { .. } = e {
                    run.boss_slams += 1;
                }
            }
            ev.clear();
            for p in m.bout.players() {
                let r = &m.bout.robots[p];
                assert!(
                    r.beaten.is_none() && r.out.is_none(),
                    "a player's machine is never out"
                );
                assert!(r.power >= FLOOR - 1e-3, "never below the floor");
                run.player_min_power = run.player_min_power.min(r.power);
            }
        }
        run.results = m.results.clone();
        run.boss_secs = boss_t;
        run.total = m.total;
        run.tags = m.bout.robots.iter().map(|r| r.stats.tags).sum();
        run
    }

    struct Season {
        cleared: f32,
        boss_beaten: f32,
        boss_mean: f32,
        boss_max: f32,
        longest: f32,
        tags: u32,
    }

    fn season(kids: &[Kid], matches: u64) -> Season {
        let mut coach = Coach::default();
        let (mut cleared, mut early, mut beaten, mut sum, mut max, mut longest, mut tags) =
            (0, 0, 0, 0.0, 0.0f32, 0.0f32, 0);
        for seed in 0..matches {
            let r = coop_match(kids, seed, &mut coach);
            assert_eq!(r.results.len(), BOUTS, "seed {seed}: the match finishes");
            for w in &r.results[..BOUTS - 1] {
                early += 1;
                cleared += (*w == Winner::Cleared) as u32;
            }
            beaten += (r.results[BOUTS - 1] == Winner::Cleared) as u32;
            sum += r.boss_secs;
            max = max.max(r.boss_secs);
            longest = longest.max(r.total);
            tags += r.tags;
        }
        Season {
            cleared: cleared as f32 / early as f32,
            boss_beaten: beaten as f32 / matches as f32,
            boss_mean: sum / matches as f32,
            boss_max: max,
            longest,
            tags,
        }
    }

    fn names(kids: &[Kid]) -> String {
        kids.iter().map(|k| k.name).collect::<Vec<_>>().join(" + ")
    }

    /// Solo: the computer's machines are fun to beat (a calm child clears
    /// some bouts, a busy one most), and every child beats Big Iron.
    #[test]
    fn a_solo_child_clears_bouts_and_always_beats_big_iron() {
        for (k, least) in [(CALM, 0.3), (BUSY, 0.6), (EXPERT, 0.75)] {
            let s = season(&[k], 24);
            println!(
                "solo {}: clears {:.0}% of bouts one and two; Big Iron beaten {:.0}%, in {:.0} s on average (longest {:.0} s); longest match {:.0} s",
                k.name,
                s.cleared * 100.0,
                s.boss_beaten * 100.0,
                s.boss_mean,
                s.boss_max,
                s.longest
            );
            assert!(
                s.cleared >= least,
                "solo {}: clears {:.0}%",
                k.name,
                s.cleared * 100.0
            );
            assert_eq!(
                s.boss_beaten, 1.0,
                "solo {}: Big Iron always powers down",
                k.name
            );
            assert!(
                s.boss_max < 110.0,
                "solo {}: Big Iron takes at most about a minute and a half ({:.0} s)",
                k.name,
                s.boss_max
            );
            assert!(
                s.longest < 240.0,
                "solo {}: a match is about 2-4 minutes ({:.0} s)",
                k.name,
                s.longest
            );
        }
        // The finale is the biggest fight for quick players too (without
        // the second wind it was 20-25 s for busy and expert children).
        for k in [BUSY, EXPERT] {
            let s = season(&[k], 24);
            assert!(
                s.boss_mean >= 30.0,
                "solo {}: Big Iron is a real fight ({:.0} s)",
                k.name,
                s.boss_mean
            );
        }
    }

    /// Big Iron needs both in two-player: with one driver hanging back it
    /// takes clearly longer than with both in (and still always goes down).
    #[test]
    fn big_iron_needs_both_players() {
        let both = season(&[BUSY, BUSY], 16);
        let one = season(&[BUSY, IDLE], 16);
        println!(
            "busy + busy: Big Iron in {:.0} s; busy + idle: {:.0} s (beaten {:.0}%)",
            both.boss_mean,
            one.boss_mean,
            one.boss_beaten * 100.0
        );
        assert!(
            one.boss_mean > both.boss_mean * 1.3,
            "{:.0} vs {:.0}",
            one.boss_mean,
            both.boss_mean
        );
        assert_eq!(one.boss_beaten, 1.0, "it still goes down");
    }

    /// Two players: a child with a grown-up (or two children) clear more,
    /// beat Big Iron sooner than one alone, and tag-team.
    #[test]
    fn two_players_team_up_tag_team_and_always_beat_big_iron() {
        for kids in [[CALM, CALM], [CALM, BUSY], [BUSY, EXPERT]] {
            let s = season(&kids, 20);
            println!(
                "{}: clears {:.0}%; Big Iron beaten {:.0}%, in {:.0} s on average (longest {:.0} s); {} tag-team hits in 20 matches; longest match {:.0} s",
                names(&kids),
                s.cleared * 100.0,
                s.boss_beaten * 100.0,
                s.boss_mean,
                s.boss_max,
                s.tags,
                s.longest
            );
            assert_eq!(
                s.boss_beaten,
                1.0,
                "{}: Big Iron always powers down",
                names(&kids)
            );
            // (110 s, as solo: since 11-29 a player's machine drives only
            // when they march, so two calm drivers who need the card's
            // "MARCH TO DRIVE" take a little longer.)
            assert!(
                s.boss_max < 110.0,
                "{}: longest boss bout {:.0} s",
                names(&kids),
                s.boss_max
            );
            assert!(
                s.boss_mean >= 30.0,
                "{}: Big Iron is the big fight ({:.0} s)",
                names(&kids),
                s.boss_mean
            );
            assert!(
                s.tags >= 20,
                "{}: tag-team hits happen ({})",
                names(&kids),
                s.tags
            );
            assert!(
                s.cleared >= 0.35,
                "{}: clears {:.0}%",
                names(&kids),
                s.cleared * 100.0
            );
            assert!(s.longest < 240.0);
        }
    }

    /// Big Iron telegraphs: the hammer rises for the whole wind-up before
    /// the slam, and the slam opens it.
    #[test]
    fn big_iron_raises_its_hammer_before_every_slam() {
        let mut b = Bout::new(vec![Robot::new(Some(0), Tool::Drum, 0), boss(1, 0.5, &[0])]);
        b.robots[1].pos = b.robots[0].pos + glam_y(-2.6);
        let mut brain = Brain::boss(0.5, 3);
        let mut ev = Vec::new();
        let (mut raised_for, mut slams, mut seen_before) = (0.0f32, 0, Vec::new());
        for _ in 0..30 * 20 {
            let r = b.robots.clone();
            let it = [Intent::default(), brain.intent(&r[1], &r[0], DT)];
            raised_for = if b.robots[1].raise > 0.3 {
                raised_for + DT
            } else {
                0.0
            };
            b.step(it, DT, &mut ev);
            for e in ev.drain(..) {
                match e {
                    Event::Swing {
                        by: 1,
                        kind: Move::Chop,
                    } => seen_before.push(raised_for),
                    Event::Open { robot: 1 } => slams += 1,
                    _ => {}
                }
            }
        }
        assert!(slams >= 3, "it slams ({slams})");
        assert!(
            seen_before.iter().all(|&t| t >= 0.6),
            "the hammer is up a good while before each slam: {seen_before:?}"
        );
    }

    fn glam_y(y: f32) -> dadtainment_sdk::Vec2 {
        dadtainment_sdk::Vec2::new(0.0, y)
    }

    /// Hits on Big Iron's plated face take less; open, they take more; a
    /// teammate's hit straight after another's is a tag team.
    #[test]
    fn the_plated_face_the_open_moment_and_the_tag_team() {
        let mk = || {
            let mut b = Bout::new(vec![
                Robot::new(Some(0), Tool::Hammer, 0),
                Robot::new(Some(1), Tool::Hammer, 1),
                boss(2, 0.5, &[0, 1]),
            ]);
            // Red in front of it, Blue at its side, both facing it.
            b.robots[2].pos = glam_y(0.0);
            b.robots[2].yaw = 0.0;
            b.robots[0].pos = glam_y(-2.5);
            b.robots[0].yaw = std::f32::consts::PI;
            b.robots[1].pos = dadtainment_sdk::Vec2::new(2.5, 0.0);
            b.robots[1].yaw = -std::f32::consts::FRAC_PI_2;
            b
        };
        let chop = Intent {
            chop: true,
            ..Intent::default()
        };
        let idle = Intent::default();
        let hit_by = |b: &mut Bout, who: usize| -> (f32, bool) {
            let mut ev = Vec::new();
            for k in 0..20 {
                let mut it = [idle; 3];
                if k == 0 {
                    it[who] = chop;
                }
                b.step(it, DT, &mut ev);
            }
            ev.iter()
                .find_map(|e| {
                    if let Event::Hit {
                        by,
                        on: 2,
                        damage,
                        combo,
                        ..
                    } = *e
                    {
                        (by == who).then_some((damage, combo))
                    } else {
                        None
                    }
                })
                .expect("lands")
        };
        let mut b = mk();
        let (front, _) = hit_by(&mut b, 0);
        let mut b = mk();
        let (side, combo) = hit_by(&mut b, 1);
        assert!(!combo);
        assert!(
            front < side * 0.6,
            "the plated face takes less: {front} vs {side}"
        );
        // Open after a slam: more, front or not.
        let mut b = mk();
        b.robots[2].open = Some(0.0);
        let (open, _) = hit_by(&mut b, 0);
        assert!(open > side * (OPEN_BONUS - 0.1), "open: {open} vs {side}");
        // Red hits, then Blue within the window: Blue's is a tag team.
        let mut b = mk();
        hit_by(&mut b, 0);
        let (tag, combo) = hit_by(&mut b, 1);
        assert!(combo, "a tag team");
        assert!(tag > side * (TAG_BONUS - 0.05), "{tag} vs {side}");
        assert_eq!(b.robots[1].stats.tags, 1);
    }

    /// Against two, the computer's machine turns to the other player after
    /// a while, and straight away if its target is venting.
    #[test]
    fn the_computer_takes_turns_and_leaves_a_player_who_is_down() {
        let mut b = Bout::new(lineup(
            vec![
                Robot::new(Some(0), Tool::Drum, 0),
                Robot::new(Some(1), Tool::Drum, 1),
            ],
            0,
            0.5,
        ));
        let mut ev = Vec::new();
        let first = b.robots[2].target;
        assert!(first < 2);
        let mut switched_at = None;
        for k in 0..30 * 10 {
            b.step([Intent::default(); 3], DT, &mut ev);
            if b.robots[2].target != first && switched_at.is_none() {
                switched_at = Some(k as f32 * DT);
            }
        }
        let t = switched_at.expect("it turns to the other player");
        assert!((6.0..9.0).contains(&t), "after about {:.0} s", t);
        let now = b.robots[2].target;
        b.robots[now].overheat = Some(0.0);
        b.step([Intent::default(); 3], DT, &mut ev);
        assert_ne!(b.robots[2].target, now, "it leaves a venting player alone");
    }

    /// A computer's machine powers down at the bottom of its power and the
    /// bout ends together; a player's never does.
    #[test]
    fn the_computers_machine_powers_down_and_the_bout_is_cleared() {
        let mut b = Bout::new(lineup(vec![Robot::new(Some(0), Tool::Hammer, 0)], 0, 0.3));
        b.robots[1].pos = b.robots[0].pos + glam_y(-2.2);
        b.robots[1].power = 3.0;
        let mut ev = Vec::new();
        for k in 0..20 {
            let it = [
                Intent {
                    chop: k == 0,
                    ..Intent::default()
                },
                Intent::default(),
            ];
            b.step(it, DT, &mut ev);
        }
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Beaten { robot: 1, by: 0 })),
            "{ev:?}"
        );
        assert_eq!(b.decided(), None, "a moment for it to power down first");
        for _ in 0..30 {
            b.step([Intent::default(); 2], DT, &mut ev);
        }
        assert_eq!(b.decided(), Some(Winner::Cleared));
        // A player's machine at the floor vents (as ever), never powers down.
        let mut b = Bout::new(lineup(vec![Robot::new(Some(0), Tool::Hammer, 0)], 0, 0.3));
        b.robots[0].power = FLOOR + 1.0;
        b.robots[1].pos = b.robots[0].pos + glam_y(-2.2);
        b.robots[1].yaw = std::f32::consts::PI;
        b.robots[1].dmg_mult = 2.0;
        b.robots[1].tool = Tool::Hammer;
        for k in 0..30 {
            let it = [
                Intent::default(),
                Intent {
                    chop: k == 0,
                    ..Intent::default()
                },
            ];
            b.step(it, DT, &mut ev);
        }
        assert!(b.robots[0].overheat.is_some() && b.robots[0].beaten.is_none());
    }

    /// Each bout meets a different machine, the last the boss; their paint
    /// never matches a player's.
    #[test]
    fn each_bout_meets_its_own_machine_and_the_last_is_the_boss() {
        let mut seen = Vec::new();
        for n in 0..BOUTS {
            let r = foe(n, 1, 0.3, &[1, 3]);
            assert!(r.beatable && r.slot.is_none());
            assert!(![1, 3].contains(&r.paint), "paint {}", r.paint);
            seen.push((r.tool, r.name));
        }
        assert!(seen[0] != seen[1] && seen[1] != seen[2]);
        assert_eq!(seen[BOUTS - 1].1, BOSS_NAME);
        assert!(foe(BOUTS - 1, 2, 0.3, &[]).is_boss());
        assert!(!foe(0, 2, 0.3, &[]).is_boss());
        // Against two the boss is tougher than against one.
        assert!(boss(2, 0.3, &[]).armor < boss(1, 0.3, &[]).armor);
    }
}
