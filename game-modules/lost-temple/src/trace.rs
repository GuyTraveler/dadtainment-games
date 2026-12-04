//! The run trace: with the start option `trace=1` the game logs one compact
//! line per new pose per player (the joints it reads and what it made of
//! them) so a session on the phone brings back real keypoints to tune the
//! run detector with. On the phone: launch with `--es gameargs "trace=1"`
//! and keep `adb logcat` (the lines start with "lt-trace").
//!
//! A line: `lt-trace <t> <slot> <x,y,v>x13 | <score> <drive> <moving>
//! <bob>,<knees>,<arms>,<sway>`; the joints in [`JOINTS`] order, in world
//! units (y up), the visibility to one decimal.
//!
//! The tests replay a trace (`LT_TRACE=<logcat file>`) or one of the
//! core's pose recordings (`LT_POSES=<recording>/poses.csv`) through the
//! reader and print what it read (`cargo test -p lost-temple replay --
//! --ignored --nocapture`).

use dadtainment_sdk::{Body, landmark as lm};

use crate::gesture::Reader;

/// The joints a trace keeps (BlazePose numbering).
pub const JOINTS: [usize; 13] = [
    lm::NOSE,
    lm::LEFT_SHOULDER,
    lm::RIGHT_SHOULDER,
    lm::LEFT_ELBOW,
    lm::RIGHT_ELBOW,
    lm::LEFT_WRIST,
    lm::RIGHT_WRIST,
    lm::LEFT_HIP,
    lm::RIGHT_HIP,
    lm::LEFT_KNEE,
    lm::RIGHT_KNEE,
    lm::LEFT_ANKLE,
    lm::RIGHT_ANKLE,
];

/// One trace line for a player's pose and reading.
pub fn line(t: f32, slot: usize, b: &Body, r: &Reader) -> String {
    let mut s = format!("lt-trace {t:.3} {slot}");
    for &j in &JOINTS {
        let (p, v) = b.joint_raw(j);
        s.push_str(&format!(" {:.0},{:.0},{:.1}", p.x, p.y, v));
    }
    let [bob, knees, arms, sway] = r.scores();
    s.push_str(&format!(
        " | {:.2} {:.2} {} {:.2},{:.2},{:.2},{:.2}",
        r.score, r.drive, r.moving as u8, bob, knees, arms, sway
    ));
    s
}

/// A pose (time, slot, body) back from a trace line (anything before
/// "lt-trace" on the line, a logcat prefix, is skipped).
#[cfg(test)]
pub fn parse(text: &str) -> Option<(f32, usize, Body)> {
    let at = text.find("lt-trace ")?;
    let mut it = text[at + 9..].split_whitespace();
    let t: f32 = it.next()?.parse().ok()?;
    let slot: usize = it.next()?.parse().ok()?;
    let mut j = [[0.0f32; 3]; dadtainment_sdk::protocol::LANDMARKS];
    for &k in &JOINTS {
        let mut v = it.next()?.split(',').map(|f| f.parse::<f32>().ok());
        j[k] = [v.next()??, v.next()??, v.next()??];
    }
    Some((t, slot, Body::from_joints(slot, j)))
}

/// Feeds poses through a reader at their own times, updating it at 60 fps
/// in between (as the game does): the share of time moving, the mean
/// drive, and (time, score, drive) per pose.
#[cfg(test)]
fn replay(poses: &[(f32, Body)]) -> (f32, f32, Vec<(f32, f32, f32)>) {
    let mut r = Reader::default();
    let (mut moving, mut drive, mut n) = (0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::new();
    let dt = 1.0 / 60.0;
    for w in poses.windows(2) {
        let (t0, b) = (w[0].0, &w[0].1);
        let mut t = t0;
        while t < w[1].0 {
            r.update(b, dt);
            t += dt;
            moving += r.moving as u32 as f32;
            drive += r.drive;
            n += 1.0;
        }
        out.push((t0, r.score, r.drive));
    }
    (moving / n.max(1.0), drive / n.max(1.0), out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::tests::{Stance, body};
    use dadtainment_sdk::protocol::LANDMARKS;

    #[test]
    fn a_trace_line_reads_back() {
        let b = body(Stance {
            lift_l: 0.5,
            ..Stance::default()
        });
        let mut r = Reader::default();
        r.update(&b, 1.0 / 60.0);
        let l = line(12.5, 2, &b, &r);
        let (t, slot, back) = parse(&format!("11-08 09:00:00.000 I/game: {l}")).unwrap();
        assert_eq!((t, slot), (12.5, 2));
        for &j in &JOINTS {
            assert!((back.joint_raw(j).0 - b.joint_raw(j).0).length() < 0.6);
        }
    }

    fn print(name: &str, poses: &[(f32, Body)]) {
        let (moving, drive, out) = replay(poses);
        println!(
            "{name}: {} poses, moving {:.0} % of the time, mean drive {drive:.2}",
            poses.len(),
            moving * 100.0
        );
        for (t, score, d) in out.iter().step_by(15) {
            println!("  {t:7.2} s  score {score:5.2}  drive {d:4.2}");
        }
    }

    /// Replays a phone trace: LT_TRACE=<logcat text>.
    #[test]
    #[ignore]
    fn replay_trace() {
        let Ok(path) = std::env::var("LT_TRACE") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let mut by_slot: Vec<Vec<(f32, Body)>> = vec![Vec::new(); 4];
        for l in text.lines() {
            if let Some((t, slot, b)) = parse(l) {
                by_slot[slot.min(3)].push((t, b));
            }
        }
        for (slot, poses) in by_slot.iter().enumerate().filter(|(_, p)| p.len() > 1) {
            print(&format!("slot {slot}"), poses);
        }
    }

    /// Replays one of the core's recordings' poses (BlazePose, normalised,
    /// y down): LT_POSES=<recording>/poses.csv.
    #[test]
    #[ignore]
    fn replay_recording() {
        let Ok(path) = std::env::var("LT_POSES") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let mut poses = Vec::new();
        let mut t0 = None;
        for l in text.lines() {
            let v: Vec<f32> = l.split(',').filter_map(|f| f.parse().ok()).collect();
            if v.len() < 2 + 33 * 3 || v[1] < 1.0 {
                continue;
            }
            let t = v[0] / 1000.0;
            let t0 = *t0.get_or_insert(t);
            let mut j = [[0.0f32; 3]; LANDMARKS];
            for (i, jj) in j.iter_mut().enumerate().take(33) {
                let (x, y, vis) = (v[2 + i * 3], v[3 + i * 3], v[4 + i * 3]);
                // To the play field's world units (1080 high, y up).
                *jj = [(x - 0.5) * 1920.0, (0.5 - y) * 1080.0, vis];
            }
            poses.push((t - t0, Body::from_joints(0, j)));
        }
        print("recording", &poses);
    }

    /// The first recorded phone session's trace, kept on the PC only (personal data):
    /// LT_TRACE=<path>/lt-trace-session.log. The windows are
    /// what the player did, in game seconds.
    #[test]
    #[ignore]
    fn the_playtest_trace_reads_jog_march_and_standing() {
        let Ok(path) = std::env::var("LT_TRACE") else {
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let poses: Vec<(f32, Body)> = text
            .lines()
            .filter_map(parse)
            .map(|(t, _, b)| (t, b))
            .collect();
        let (_, _, out) = replay(&poses);
        let window = |a: f32, b: f32| out.iter().filter(move |(t, ..)| *t >= a && *t < b);
        // (A hand raised at 11 s reads as a moment of moving that eases off.)
        for (a, b) in [(16.0, 16.9), (108.0, 117.0)] {
            assert!(window(a, b).all(|(_, _, d)| *d < 0.15), "standing {a}..{b}");
        }
        for (a, b) in [(19.0, 26.0), (35.0, 45.0), (62.0, 72.0), (84.0, 91.0)] {
            assert!(window(a, b).all(|(_, _, d)| *d > 0.75), "jogging {a}..{b}");
        }
        for (a, b) in [(28.0, 31.0), (57.0, 60.0), (94.0, 98.0)] {
            assert!(window(a, b).all(|(_, _, d)| *d > 0.8), "marching {a}..{b}");
        }
        // Moving again within a second and a half of starting to jog.
        assert!(window(17.0, 18.5).any(|(_, _, d)| *d > 0.7), "starting");
    }
}
