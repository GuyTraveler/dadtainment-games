//! Showtime's routine: which pad lights on which beat, made from the song's
//! chart (its sections and call phrases).
//!
//! It follows the song's shape, so the players feel the production build:
//! - **verse:** two pads a bar, side to side, now and then a knee;
//! - **call and response:** the band plays a phrase (its pads blink along,
//!   "listen"), then the same rhythm lights for the players ("your turn"):
//!   the answer climbs the pads the way the call climbed its notes;
//! - **build:** two a bar, then four, faster and faster into the drop;
//! - **the drop:** it lands on a **big hit**, both high pads together, then
//!   three or four pads a bar with knees;
//! - **breakdown:** one pad a bar, a breath;
//! - **finale:** four a bar, a big hit every other bar;
//! - **the final hit:** both high pads together on the last chord.
//!
//! Fair for children: pads at least `MIN_GAP` apart (a big hit's two pads
//! are one move: both fists out together), a leg at most once every
//! `MIN_FOOT_GAP` (two legs: `MIN_ANY_FOOT`). The same chart always gives
//! the same routine, so a family can learn it.

use crate::music::{Chart, Kind, PITCH_ORDER};
use crate::strike::Pad;

pub const MIN_GAP: f32 = 0.35;
pub const MIN_FOOT_GAP: f32 = 2.0;
pub const MIN_ANY_FOOT: f32 = 1.0;

/// What a lit pad is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// An ordinary cue.
    Beat,
    /// Answering the band's call.
    Answer,
    /// Both high pads together: the drop's (and the finale's) big hit.
    Big,
    /// The song's last chord.
    Final,
}

/// A pad lighting on a beat.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue {
    /// Chart time (s) the pad is fully lit: strike it then.
    pub t: f32,
    pub pad: Pad,
    /// Its beat (index into the chart's beats).
    pub beat: usize,
    pub role: Role,
}

/// A note of the band's call: its pad blinks with it (nothing to strike).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Echo {
    pub t: f32,
    pub pad: Pad,
}

use Pad::*;

/// One bar's pads by beat (None: rest).
type Pattern = [Option<Pad>; 4];

const VERSE: [Pattern; 4] = [
    [Some(HighL), None, Some(HighR), None],
    [Some(MidR), None, Some(MidL), None],
    [Some(HighR), None, Some(HighL), None],
    [Some(MidL), None, Some(LowR), None],
];
const BUILD: [Pattern; 4] = [
    [Some(HighL), None, Some(HighR), None],
    [Some(HighL), Some(HighR), Some(HighL), Some(HighR)],
    [Some(MidL), Some(MidR), Some(MidL), Some(MidR)],
    [Some(HighL), Some(HighR), Some(MidL), Some(MidR)],
];
const DROP: [Pattern; 4] = [
    [None, Some(HighR), Some(MidL), Some(LowL)],
    [Some(HighR), Some(HighL), Some(MidR), None],
    [Some(MidL), Some(MidR), Some(HighL), Some(LowR)],
    [Some(HighL), Some(HighR), Some(MidL), None],
];
const BREAK: [Pattern; 2] = [
    [Some(MidL), None, None, None],
    [Some(MidR), None, None, None],
];
const FINALE: [Pattern; 4] = [
    [None, Some(HighR), Some(MidL), Some(MidR)],
    [Some(HighL), Some(HighR), Some(LowL), None],
    [None, Some(MidR), Some(MidL), Some(HighR)],
    [Some(HighL), Some(MidR), Some(LowR), None],
];

/// The routine for the chart: the cues to strike, and the call notes to
/// echo.
pub fn build(chart: &Chart) -> (Vec<Cue>, Vec<Echo>) {
    let beat = chart.beat();
    let mut cues: Vec<Cue> = Vec::new();
    let mut echoes = Vec::new();
    for (i, bar) in chart.bars.iter().enumerate() {
        let b0 = i * 4;
        let pattern: Option<Pattern> = match bar.kind {
            Kind::Intro => None,
            Kind::Verse => Some(VERSE[bar.index % 4]),
            Kind::Build => Some(BUILD[bar.index.min(3)]),
            Kind::Drop => Some(DROP[bar.index % 4]),
            Kind::Break => Some(BREAK[bar.index % 2]),
            Kind::Finale => Some(FINALE[bar.index % 4]),
            Kind::End => None,
            Kind::Call => {
                if let Some((call, phrase)) = chart.call_at(i) {
                    for &(b, r) in phrase {
                        let t = (b0 as f32 + b) * beat;
                        let pad = PITCH_ORDER[r];
                        if call {
                            echoes.push(Echo { t, pad });
                        } else {
                            place(
                                &mut cues,
                                Cue {
                                    t,
                                    pad,
                                    beat: b0 + b as usize,
                                    role: Role::Answer,
                                },
                            );
                        }
                    }
                }
                None
            }
        };
        // The drop and the finale land on a big hit (and the finale has
        // another every other bar); the end on the final one.
        let big = match bar.kind {
            Kind::Drop => bar.index == 0,
            Kind::Finale => bar.index % 2 == 0,
            Kind::End => bar.index == 0,
            _ => false,
        };
        if big {
            let role = if bar.kind == Kind::End {
                Role::Final
            } else {
                Role::Big
            };
            let t = b0 as f32 * beat;
            for pad in [HighL, HighR] {
                cues.push(Cue {
                    t,
                    pad,
                    beat: b0,
                    role,
                });
            }
        }
        if let Some(p) = pattern {
            for (k, pad) in p.iter().enumerate() {
                if let Some(pad) = pad {
                    // (A big hit already took beat one.)
                    if big && k == 0 {
                        continue;
                    }
                    place(
                        &mut cues,
                        Cue {
                            t: (b0 + k) as f32 * beat,
                            pad: *pad,
                            beat: b0 + k,
                            role: Role::Beat,
                        },
                    );
                }
            }
        }
    }
    (cues, echoes)
}

/// Adds a cue, keeping the spacing rules (one that would come too soon is
/// left out: a rest instead).
fn place(cues: &mut Vec<Cue>, cue: Cue) {
    let since = |f: &dyn Fn(Pad) -> bool| {
        cues.iter()
            .rev()
            .find(|c| f(c.pad))
            .map_or(f32::INFINITY, |c| cue.t - c.t)
    };
    let ok = since(&|_| true) >= MIN_GAP
        && match cue.pad {
            LowL | LowR => {
                since(&|p| p == cue.pad) >= MIN_FOOT_GAP
                    && since(&|p| matches!(p, LowL | LowR)) >= MIN_ANY_FOOT
            }
            _ => true,
        };
    if ok {
        cues.push(cue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::SONGS;

    #[test]
    fn every_pad_lights_on_a_beat_after_the_intro() {
        for s in SONGS {
            let chart = s.chart();
            let beats = chart.beats();
            let (cues, _) = build(&chart);
            for c in &cues {
                assert!((c.t - beats[c.beat]).abs() < 1e-4, "{c:?}");
            }
            let intro = chart
                .bars
                .iter()
                .take_while(|b| b.kind == Kind::Intro)
                .count();
            assert!(cues[0].t >= chart.bar_time(intro) - 1e-4);
        }
    }

    #[test]
    fn spacing_is_fair_and_it_ends_on_the_final_hit() {
        for s in SONGS {
            let chart = s.chart();
            let (cues, _) = build(&chart);
            assert!((100..300).contains(&cues.len()), "{}: {}", s.id, cues.len());
            for w in cues.windows(2) {
                let pair = w[0].t == w[1].t
                    && matches!(w[0].role, Role::Big | Role::Final)
                    && w[0].role == w[1].role
                    && w[0].pad != w[1].pad;
                assert!(pair || w[1].t - w[0].t >= MIN_GAP - 1e-4, "{w:?}");
            }
            for pad in [LowL, LowR] {
                let ts: Vec<f32> = cues.iter().filter(|c| c.pad == pad).map(|c| c.t).collect();
                assert!(
                    ts.windows(2).all(|w| w[1] - w[0] >= MIN_FOOT_GAP - 1e-4),
                    "{pad:?} {ts:?}"
                );
            }
            let last = cues.last().unwrap();
            assert_eq!(last.role, Role::Final);
            assert!(
                cues.iter()
                    .filter(|c| c.role == Role::Final)
                    .all(|c| matches!(c.pad, HighL | HighR))
            );
        }
    }

    #[test]
    fn the_song_builds_the_drop_lands_and_answers_echo_calls() {
        for s in SONGS {
            let chart = s.chart();
            let (cues, echoes) = build(&chart);
            for pad in Pad::ALL {
                assert!(cues.iter().any(|c| c.pad == pad), "{pad:?}");
            }
            let per_bar = |kind: Kind| {
                let bars: Vec<usize> = (0..chart.bars.len())
                    .filter(|&b| chart.bars[b].kind == kind)
                    .collect();
                let n = cues
                    .iter()
                    .filter(|c| bars.contains(&((c.t / chart.bar_len() + 1e-3) as usize)))
                    .count();
                n as f32 / bars.len() as f32
            };
            assert!(per_bar(Kind::Drop) > per_bar(Kind::Verse) * 1.3, "{}", s.id);
            assert!(per_bar(Kind::Finale) >= per_bar(Kind::Drop));
            assert!(per_bar(Kind::Break) < per_bar(Kind::Verse));
            // The drop's first beat is a big hit.
            let drop = chart
                .bars
                .iter()
                .position(|b| b.kind == Kind::Drop)
                .unwrap();
            let t = chart.bar_time(drop);
            assert_eq!(
                cues.iter()
                    .filter(|c| (c.t - t).abs() < 1e-3 && c.role == Role::Big)
                    .count(),
                2
            );
            // Every answer follows a call with the same rhythm, a bar later.
            assert!(!echoes.is_empty());
            for e in &echoes {
                let answer = e.t + chart.bar_len();
                assert!(
                    cues.iter()
                        .any(|c| c.role == Role::Answer && (c.t - answer).abs() < 1e-3),
                    "{e:?}"
                );
            }
        }
    }

    #[test]
    fn same_chart_same_routine() {
        let chart = SONGS[0].chart();
        assert_eq!(build(&chart), build(&chart));
    }
}
