//! The three levels, and the moves each one asks for.
//!
//! The speed of the moves coming at you matters most (2026-11-18): three
//! difficulty levels, as before, set the pace at which moves arrive. A
//! level sets:
//! - **how often** moves come (the chart, thinned to a shortest gap);
//! - **how early** they show and how slowly they fly in (approach time);
//! - **the timing window** a swing may land in;
//! - **how often a move is a pair** (both hands at once).
//!
//! The moves come from the chart engine's charts (dadtainment-chart v2), the
//! same files the old Francci plays: its Slash notes, with body moves
//! turned into slashes (a lean or a dodge: a sideways slash that way; a
//! circle: a diagonal up and out; tunnels go), as Francci v4 does.
//!
//! Easy is for a young child: about one move every two and a half
//! seconds, four directions only (no diagonals), no pairs, a long quiet
//! start, slow notes and a generous window.

use dadtainment_chart::v2;

/// Which hand a move suggests (either hand may meet it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
}

/// One move: a slash in `dir` (0 up, clockwise in 45 degree steps) on the
/// beat at `time` (song seconds). `pair`: the other half of a two-hand
/// move at the same time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    pub time: f32,
    pub dir: u8,
    pub side: Side,
    pub pair: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Level {
    /// Its id on the Play Card (and in the session's memory).
    pub id: &'static str,
    /// Its name on its card: the card-wide pace words.
    pub name: &'static str,
    /// The line under its name on its card.
    pub blurb: &'static str,
    /// The chart it is drawn from (the chart engine's level).
    pub chart: &'static str,
    /// How long a move is in view before its beat (s): it shows earlier
    /// and flies slower on the easier levels.
    pub approach: f32,
    /// How far from the beat a swing still counts (s).
    pub window: f32,
    /// The shortest gap between two moves (s).
    pub min_gap: f32,
    /// In a chorus, every n-th move is a pair (0: never).
    pub pair_every: usize,
    /// Moves start this many seconds into the song at the earliest.
    pub lead_in: f32,
    /// Diagonals allowed (Easy: up, down, left and right only).
    pub diagonals: bool,
    /// The notes' size.
    pub size: f32,
}

pub const LEVELS: [Level; 3] = [
    Level {
        id: "gentle",
        name: "GENTLE",
        blurb: "Slow and calm",
        chart: "normal",
        approach: 2.6,
        window: 0.45,
        min_gap: 2.4,
        pair_every: 0,
        lead_in: 8.0,
        diagonals: false,
        size: 1.15,
    },
    Level {
        id: "lively",
        name: "LIVELY",
        blurb: "Dance along",
        chart: "normal",
        approach: 1.9,
        window: 0.34,
        min_gap: 0.95,
        pair_every: 8,
        lead_in: 5.0,
        diagonals: true,
        size: 1.0,
    },
    Level {
        id: "wild",
        name: "WILD",
        blurb: "Fast feet",
        chart: "hard",
        approach: 1.4,
        window: 0.28,
        min_gap: 0.45,
        pair_every: 4,
        lead_in: 3.0,
        diagonals: true,
        size: 0.95,
    },
];

/// A direction mirrored left to right.
pub fn mirror(dir: u8) -> u8 {
    (8 - dir % 8) % 8
}

fn side(s: v2::Side) -> Side {
    if s == v2::Side::Left {
        Side::Left
    } else {
        Side::Right
    }
}

/// The chart's Slash notes as slashes (Francci v4's `slashes_only`).
pub fn slashes(chart: &v2::ChartV2) -> Vec<Move> {
    let side_dir = |s: Side| if s == Side::Right { 2 } else { 6 };
    let mut out: Vec<Move> = chart
        .slash
        .iter()
        .filter_map(|n| {
            let (time, s, dir) = match *n {
                v2::SlashNote::Arrow {
                    time, side: s, dir, ..
                } => (time, side(s), dir % 8),
                v2::SlashNote::Circle { time, side: s, .. } => {
                    let s = side(s);
                    (time, s, if s == Side::Right { 1 } else { 7 })
                }
                v2::SlashNote::Lean { time, side: s } => {
                    let s = side(s);
                    (time, s, side_dir(s))
                }
                v2::SlashNote::Dodge { time, lane } => {
                    let away = if lane == 0 { Side::Right } else { Side::Left };
                    (time, away, side_dir(away))
                }
                v2::SlashNote::Tunnel { .. } => return None,
            };
            Some(Move {
                time,
                dir,
                side: s,
                pair: false,
            })
        })
        .collect();
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
    out
}

/// The level's moves from the chart's slashes and the song's choruses.
pub fn shape(level: &Level, chart_moves: &[Move], choruses: &[(f32, f32)], end: f32) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::new();
    let mut last = f32::NEG_INFINITY;
    let mut in_chorus = 0usize;
    for m in chart_moves {
        if m.time < level.lead_in || m.time > end - 1.0 {
            continue;
        }
        if m.time - last < level.min_gap - 1e-3 {
            continue;
        }
        let mut dir = m.dir;
        if !level.diagonals && dir % 2 == 1 {
            // To the nearest sideways direction: the easier swing.
            dir = if dir < 4 { 2 } else { 6 };
        }
        let s = match dir {
            1..=3 => Side::Right,
            5..=7 => Side::Left,
            _ => m.side,
        };
        let chorus = choruses.iter().any(|&(a, b)| m.time >= a && m.time < b);
        last = m.time;
        out.push(Move {
            time: m.time,
            dir,
            side: s,
            pair: false,
        });
        if chorus && level.pair_every > 0 {
            in_chorus += 1;
            if in_chorus % level.pair_every == 0 && dir % 4 != 0 {
                // Both hands at once: the other hand mirrors it.
                out.last_mut().unwrap().pair = true;
                let other = if s == Side::Left {
                    Side::Right
                } else {
                    Side::Left
                };
                out.push(Move {
                    time: m.time,
                    dir: mirror(dir),
                    side: other,
                    pair: true,
                });
            }
        }
    }
    out
}

/// A level's moves for a song: its chart and fingerprint texts.
pub fn moves_for(
    level: &Level,
    chart_text: &str,
    fp_text: &str,
) -> Option<(Vec<Move>, v2::Fingerprint)> {
    let chart = v2::ChartV2::parse(chart_text)?;
    let fp = v2::Fingerprint::parse(fp_text)?;
    let choruses: Vec<(f32, f32)> = fp
        .sections
        .iter()
        .filter(|s| s.chorus)
        .map(|s| (s.start, s.end))
        .collect();
    let all = slashes(&chart);
    Some((shape(level, &all, &choruses, chart.duration), fp))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: &str = include_str!("../assets/music_can_can_v2_normal.chart");
    const HARD: &str = include_str!("../assets/music_can_can_v2_hard.chart");
    const FP: &str = include_str!("../assets/music_can_can_fingerprint.txt");

    fn level_moves(i: usize) -> Vec<Move> {
        let l = &LEVELS[i];
        moves_for(l, if l.chart == "hard" { HARD } else { NORMAL }, FP)
            .unwrap()
            .0
    }

    #[test]
    fn levels_get_faster_and_tighter() {
        for w in LEVELS.windows(2) {
            assert!(
                w[0].approach > w[1].approach
                    && w[0].window > w[1].window
                    && w[0].min_gap > w[1].min_gap
                    && w[0].lead_in > w[1].lead_in
            );
        }
        let n: Vec<usize> = (0..3).map(|i| level_moves(i).len()).collect();
        assert!(n[0] < n[1] && n[1] < n[2], "{n:?}");
        assert!(n[0] >= 30, "Easy still dances the whole song: {n:?}");
    }

    #[test]
    fn easy_is_gentle() {
        let m = level_moves(0);
        assert!(
            m.iter().all(|x| !x.pair && x.dir % 2 == 0),
            "no pairs, no diagonals"
        );
        assert!(m[0].time >= 8.0, "a quiet start");
        for w in m.windows(2) {
            assert!(w[1].time - w[0].time >= 2.4 - 1e-3, "{:?}", w);
        }
    }

    #[test]
    fn pairs_come_in_twos_and_mirror() {
        for i in 1..3 {
            let m = level_moves(i);
            let pairs: Vec<&Move> = m.iter().filter(|x| x.pair).collect();
            assert!(!pairs.is_empty() && pairs.len() % 2 == 0, "level {i}");
            for p in pairs.chunks(2) {
                assert_eq!(p[0].time, p[1].time);
                assert_eq!(p[1].dir, mirror(p[0].dir));
                assert_ne!(p[0].side, p[1].side);
            }
        }
    }

    #[test]
    fn mirror_is_left_right() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 6, 7].map(mirror),
            [0, 7, 6, 5, 4, 3, 2, 1]
        );
    }
}
