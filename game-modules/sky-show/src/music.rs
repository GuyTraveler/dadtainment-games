//! The show's music: a backing in D major that always sounds good, bursts
//! on its beat, and a chime in key for every burst.
//!
//! - **The backing** (tools/assetgen/src/bin/sky_show_sounds.rs): 90 bpm, a 16-bar
//!   loop, one chord a bar (`PROGRESSION`), in two stems that start
//!   together: a calm one (a warm pad and a celesta) and a full one (soft
//!   drums, a bass and strings). The full stem fades in as the show gets
//!   busy (`Intensity`), and is all the way up for the grand finale.
//! - **On the beat:** a launch's shell bursts on a beat (show.rs asks
//!   `Clock::next_beat` for the first beat after its shortest climb), so the
//!   bursts land with the music however the family launches.
//! - **In key:** each burst rings a chime: tones of the bar's chord, low for
//!   big and low bursts, high for small and high ones; a ring plays an
//!   arpeggio, a heart a whole chord, comets a run upwards.
//! - **The limiter** (`Mixer`): many bursts on one beat play at most a few
//!   notes, each a little quieter, with a running level against pile-ups.
//!
//! Plain data, tested below.

/// Beats a minute, beats a bar, and the backing's loop in bars.
pub const BPM: f32 = 90.0;
pub const BAR_BEATS: f32 = 4.0;
pub const LOOP_BARS: usize = 16;

/// D major's chords, as pitch classes (root first).
pub const D: [u8; 3] = [2, 6, 9];
pub const BM: [u8; 3] = [11, 2, 6];
pub const G: [u8; 3] = [7, 11, 2];
pub const A: [u8; 3] = [9, 1, 4];
pub const FSM: [u8; 3] = [6, 9, 1];
pub const EM: [u8; 3] = [4, 7, 11];

/// One chord a bar (the generator renders exactly these).
pub const PROGRESSION: [[u8; 3]; LOOP_BARS] = [D, BM, G, A, D, FSM, G, A, BM, G, D, A, EM, G, A, D];

/// The chimes in the package: every D major note from D4 to D6.
pub const CHIME_LOW: u8 = 62;
pub const CHIME_HIGH: u8 = 86;
pub const SCALE: [u8; 7] = [2, 4, 6, 7, 9, 11, 1];

pub fn chime_notes() -> impl Iterator<Item = u8> {
    (CHIME_LOW..=CHIME_HIGH).filter(|n| SCALE.contains(&(n % 12)))
}

/// A burst plays this, at most this many notes a step, with this ceiling.
pub const MAX_PER_STEP: usize = 4;
const LEVEL_CEILING: f32 = 2.4;
const LEVEL_FADE: f32 = 0.4;

/// The show's beat: beat k is at `origin + k * period` (game seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub origin: f32,
    pub period: f32,
}

impl Clock {
    pub fn new(origin: f32) -> Clock {
        Clock {
            origin,
            period: 60.0 / BPM,
        }
    }

    pub fn bar_len(&self) -> f32 {
        self.period * BAR_BEATS
    }

    /// The first beat at or after `t`.
    pub fn next_beat(&self, t: f32) -> f32 {
        let k = ((t - self.origin) / self.period - 1e-4).ceil();
        self.origin + k * self.period
    }

    /// The chord sounding at `t`.
    pub fn chord_at(&self, t: f32) -> [u8; 3] {
        let bar = ((t - self.origin) / self.bar_len()).floor().max(0.0) as usize;
        PROGRESSION[bar % LOOP_BARS]
    }

    /// 0 .. 1 through the current beat (a gentle pulse for the HUD).
    pub fn phase(&self, t: f32) -> f32 {
        ((t - self.origin) / self.period).rem_euclid(1.0)
    }
}

/// The chord's tones among the chimes, low to high.
pub fn chord_tones(chord: &[u8; 3]) -> Vec<u8> {
    chime_notes()
        .filter(|n| chord.contains(&(n % 12)))
        .collect()
}

/// How a burst sings: (delay in 16ths, MIDI note) for each note.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
    /// One tone, by height (0 low .. 255 high).
    Single(u8),
    /// The two lowest tones together (the giant one).
    Low,
    /// Three tones climbing on 8ths (a ring).
    Arpeggio(u8),
    /// The chord at once (a heart).
    Chord,
    /// Four tones climbing on 16ths (comets).
    Run,
    /// Two high tones (crackles).
    Sparkle,
}

pub fn notes(chord: &[u8; 3], voice: Voice) -> Vec<(u32, u8)> {
    let tones = chord_tones(chord);
    let n = tones.len();
    let at = |k: f32| tones[((k * (n - 1) as f32).round() as usize).min(n - 1)];
    match voice {
        Voice::Single(h) => vec![(0, at(0.15 + 0.7 * h as f32 / 255.0))],
        Voice::Low => vec![(0, tones[0]), (0, tones[1])],
        Voice::Arpeggio(h) => {
            let i = ((h as usize * (n - 3)) / 255).min(n - 3);
            vec![(0, tones[i]), (2, tones[i + 1]), (4, tones[i + 2])]
        }
        Voice::Chord => {
            let i = n / 3;
            vec![(0, tones[i]), (0, tones[i + 1]), (0, tones[i + 2])]
        }
        Voice::Run => {
            let i = n / 2 - 1;
            (0..4)
                .map(|k| (k as u32, tones[(i + k).min(n - 1)]))
                .collect()
        }
        Voice::Sparkle => vec![(0, tones[n - 2]), (1, tones[n - 1])],
    }
}

/// A sound the show asked for, by name.
#[derive(Clone, PartialEq, Debug)]
pub struct Cue {
    pub at: f32,
    pub asset: String,
    pub volume: f32,
}

pub fn chime_asset(note: u8) -> String {
    format!("chime_{note}.ogg")
}

/// Holds sounds until their time, then lets them out, limited.
#[derive(Default)]
pub struct Mixer {
    pending: Vec<Cue>,
    fired: Vec<Cue>,
    level: f32,
    last: f32,
}

impl Mixer {
    pub fn add(&mut self, at: f32, asset: String, volume: f32) {
        // The same sound at the same moment plays once (the louder).
        if let Some(p) = self
            .pending
            .iter_mut()
            .find(|p| p.asset == asset && (p.at - at).abs() < 0.04)
        {
            p.volume = p.volume.max(volume);
            return;
        }
        self.pending.push(Cue { at, asset, volume });
    }

    /// Everything due by time `t` (a frame of `dt`), limited: at most a
    /// few chimes together, each quieter the more there are, and a running
    /// level. The other sounds (booms, crackles) pass, under the level.
    pub fn due(&mut self, t: f32, dt: f32) -> &[Cue] {
        self.fired.clear();
        self.level *= (-(t - self.last).max(0.0) / LEVEL_FADE).exp();
        self.last = t;
        let cut = t + dt * 0.5;
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].at <= cut {
                self.fired.push(self.pending.swap_remove(i));
            } else {
                i += 1;
            }
        }
        if self.fired.is_empty() {
            return &self.fired;
        }
        self.fired.sort_by(|a, b| b.volume.total_cmp(&a.volume));
        let chimes = self
            .fired
            .iter()
            .filter(|c| c.asset.starts_with("chime_"))
            .count();
        let mut kept = 0;
        self.fired.retain(|c| {
            if !c.asset.starts_with("chime_") {
                return true;
            }
            kept += 1;
            kept <= MAX_PER_STEP
        });
        let together = 1.0 / (chimes.clamp(1, MAX_PER_STEP) as f32).sqrt();
        for c in &mut self.fired {
            let v = if c.asset.starts_with("chime_") {
                c.volume * together
            } else {
                c.volume
            };
            let room = (LEVEL_CEILING - self.level).max(0.0);
            let v = v.min(room.max(v * 0.35));
            self.level += v;
            c.volume = v;
        }
        &self.fired
    }

    pub fn clear(&mut self) {
        self.pending.clear();
    }

    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }
}

/// How busy the show is, 0 .. 1, from recent launches (the full stem's
/// volume follows it, slowly).
#[derive(Clone, Copy, Debug, Default)]
pub struct Intensity {
    pub level: f32,
    recent: f32,
}

impl Intensity {
    pub fn launch(&mut self, weight: f32) {
        self.recent += weight;
    }

    /// One frame; `floor` keeps it up (the finale).
    pub fn step(&mut self, dt: f32, floor: f32) -> f32 {
        // The recent launches fade over about 8 s; four of them fill it.
        self.recent *= (-dt / 8.0).exp();
        let want = (self.recent / 4.0).min(1.0).max(floor);
        let tau = if want > self.level { 1.5 } else { 5.0 };
        self.level += (want - self.level) * (1.0 - (-dt / tau).exp());
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chord_is_in_d_major_and_has_its_chimes() {
        for chord in PROGRESSION {
            assert!(chord.iter().all(|p| SCALE.contains(p)), "{chord:?}");
            assert!(chord_tones(&chord).len() >= 6, "{chord:?}");
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for n in chime_notes() {
            assert!(
                dir.join(chime_asset(n)).is_file(),
                "missing {}",
                chime_asset(n)
            );
        }
        for f in ["music_calm.ogg", "music_full.ogg"] {
            assert!(dir.join(f).is_file(), "missing {f}");
        }
    }

    #[test]
    fn every_voice_plays_chord_tones_that_exist() {
        for chord in PROGRESSION {
            for v in [
                Voice::Single(0),
                Voice::Single(128),
                Voice::Single(255),
                Voice::Low,
                Voice::Arpeggio(0),
                Voice::Arpeggio(255),
                Voice::Chord,
                Voice::Run,
                Voice::Sparkle,
            ] {
                let ns = notes(&chord, v);
                assert!(!ns.is_empty());
                for (delay, n) in ns {
                    assert!(chord.contains(&(n % 12)), "{v:?} {n}");
                    assert!((CHIME_LOW..=CHIME_HIGH).contains(&n));
                    assert!(delay <= 4);
                }
            }
            // Higher bursts sing higher.
            assert!(notes(&chord, Voice::Single(255))[0].1 > notes(&chord, Voice::Single(0))[0].1);
        }
    }

    #[test]
    fn bursts_land_on_the_beat() {
        let c = Clock::new(3.0);
        for i in 0..500 {
            let t = 3.0 + i as f32 * 0.0371;
            let b = c.next_beat(t);
            assert!(b >= t - 1e-3 && b - t <= c.period + 1e-3, "{t} -> {b}");
            let k = (b - c.origin) / c.period;
            assert!((k - k.round()).abs() < 1e-3, "{t} -> {b}");
        }
        assert_eq!(c.chord_at(3.1), D);
        assert_eq!(c.chord_at(3.0 + c.bar_len() * 1.5), BM);
        assert_eq!(c.chord_at(3.0 + c.bar_len() * (LOOP_BARS as f32 + 0.5)), D);
    }

    #[test]
    fn the_mixer_keeps_many_bursts_musical() {
        let mut m = Mixer::default();
        for n in 0..10 {
            m.add(2.0, chime_asset(62 + n), 1.0);
        }
        m.add(2.0, "boom.ogg".into(), 0.6);
        m.add(2.01, "boom.ogg".into(), 0.8);
        assert!(m.due(1.9, 1.0 / 30.0).is_empty());
        let fired = m.due(2.0, 1.0 / 30.0).to_vec();
        assert_eq!(
            fired
                .iter()
                .filter(|c| c.asset.starts_with("chime_"))
                .count(),
            MAX_PER_STEP
        );
        assert_eq!(fired.iter().filter(|c| c.asset == "boom.ogg").count(), 1);
        let total: f32 = fired.iter().map(|c| c.volume).sum();
        assert!(total <= LEVEL_CEILING + 1e-3, "{total}");
        assert_eq!(m.waiting(), 0);
        // A lone chime after a rest is full again.
        m.add(20.0, chime_asset(74), 1.0);
        assert!((m.due(20.0, 1.0 / 30.0)[0].volume - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_show_gets_fuller_as_the_family_launches() {
        let mut i = Intensity::default();
        for _ in 0..300 {
            i.step(1.0 / 30.0, 0.0);
        }
        assert!(i.level < 0.05);
        for k in 0..300 {
            if k % 30 == 0 {
                i.launch(1.0);
            }
            i.step(1.0 / 30.0, 0.0);
        }
        assert!(i.level > 0.6, "{}", i.level);
        for _ in 0..900 {
            i.step(1.0 / 30.0, 0.0);
        }
        assert!(i.level < 0.3, "{}", i.level);
        for _ in 0..300 {
            i.step(1.0 / 30.0, 1.0);
        }
        assert!(i.level > 0.9);
    }
}
