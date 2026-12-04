//! The music: the songs and their charts, the voices, which note each pad
//! plays, the mixer that keeps players' strikes sounding like music, and
//! the **power** that lets the players' hits drive the band.
//!
//! - **Songs** (assets/song_<id>.txt, written by
//!   tools/assetgen/src/bin/neon_knockout_sounds.rs with the song's stems): three
//!   upbeat styles (funk, dance, a marching band), each built the same
//!   way: intro, verse, call and response, a build, the drop (the chorus),
//!   a breakdown, more call and response, a second build, the finale and
//!   the final hit. All in C major / A minor, one chord a bar.
//! - **Stems:** each song is three tracks played together: the core (beat,
//!   bass, chords, the band's calls, the builds and drops: always on), the
//!   band (the extra rhythm section) and the hook (the lead melody). The
//!   players' hits power the band up ([`Power`]): the band layer joins
//!   first, then the hook, then the crowd goes wild. The drops and the
//!   finale lift the floor, so the big moments are big for everyone.
//! - **Voices:** a drum kit (one piece per pad) or a melodic voice. A
//!   melodic voice's pads play the current chord's tones, climbing from
//!   the voice's lowest note: the knee pads lowest, the high pads highest,
//!   left below right. Any strikes, in any order, by anyone, are chord
//!   tones over the song, so they always sound right.
//! - **The mixer:** strikes snap to the 16th-note grid. On the grid or
//!   just past it (`ON_GRID`), a note plays at once; otherwise it waits
//!   for the next 16th (at most `MAX_DELAY`). The same note asked twice in
//!   one step plays once; at most `MAX_PER_STEP` notes start together
//!   (the loudest), each a little quieter the more there are; and a
//!   running level keeps a flurry of strikes from piling up into noise.
//!
//! Plain data, tested below.

use crate::strike::Pad;

/// A strike exactly on the grid or this late (s) plays at once.
pub const ON_GRID: f32 = 0.035;
/// A strike never waits longer than this (s) for the grid.
pub const MAX_DELAY: f32 = 0.13;
/// Notes starting on one step, at most.
pub const MAX_PER_STEP: usize = 4;
/// The running level's ceiling (sum of recent note volumes) and how fast
/// it fades (s).
const LEVEL_CEILING: f32 = 2.2;
const LEVEL_FADE: f32 = 0.35;
/// Pads per player.
pub const ANCHORS: usize = 6;

/// A song the players can choose.
#[derive(Clone, Copy, Debug)]
pub struct SongInfo {
    /// Its files' prefix (song_<id>...).
    pub id: &'static str,
    pub name: &'static str,
    /// A few words under its name.
    pub style: &'static str,
    /// What the band layer and the hook are called when they join in.
    pub band: &'static str,
    pub hook: &'static str,
    /// The card's colours (top, bottom).
    pub colors: [[f32; 3]; 2],
    chart: &'static str,
}

impl SongInfo {
    pub fn chart(&self) -> Chart {
        Chart::parse(self.chart).expect("song chart")
    }

    pub fn stem(&self, part: &str) -> String {
        format!("song_{}_{part}.ogg", self.id)
    }
}

/// Three or more: they sit on a carousel.
pub const SONGS: [SongInfo; 3] = [
    SongInfo {
        id: "funk",
        name: "Funky Monkey",
        style: "funk: horns, slap bass, congas",
        band: "The congas join in!",
        hook: "The horns join in!",
        colors: [[1.0, 0.55, 0.15], [0.55, 0.12, 0.35]],
        chart: include_str!("../assets/song_funk.txt"),
    },
    SongInfo {
        id: "dance",
        name: "Neon Rush",
        style: "dance: big builds and drops",
        band: "The synths join in!",
        hook: "The lead synth joins in!",
        colors: [[0.2, 0.85, 1.0], [0.42, 0.12, 0.75]],
        chart: include_str!("../assets/song_dance.txt"),
    },
    SongInfo {
        id: "parade",
        name: "Big Parade",
        style: "marching band: drums and brass",
        band: "The drumline joins in!",
        hook: "The trumpets join in!",
        colors: [[1.0, 0.82, 0.25], [0.75, 0.15, 0.15]],
        chart: include_str!("../assets/song_parade.txt"),
    },
];

/// What a section does (the song's shape).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Intro,
    Verse,
    /// Call and response: the band plays a phrase, the players answer.
    Call,
    /// The build-up: a riser and a snare roll into the drop.
    Build,
    /// The chorus: everything at once.
    Drop,
    /// The breakdown: a breath.
    Break,
    /// The last chorus, bigger still.
    Finale,
    /// The final hit, ringing out.
    End,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "intro" => Kind::Intro,
            "verse" => Kind::Verse,
            "call" => Kind::Call,
            "build" => Kind::Build,
            "drop" => Kind::Drop,
            "break" => Kind::Break,
            "finale" => Kind::Finale,
            "end" => Kind::End,
            _ => return None,
        })
    }

    /// How full the music is (0..1): the stage's lights and bars.
    pub fn energy(self) -> f32 {
        match self {
            Kind::Intro => 0.3,
            Kind::Verse => 0.5,
            Kind::Call => 0.55,
            Kind::Build => 0.7,
            Kind::Drop | Kind::Finale => 1.0,
            Kind::Break => 0.35,
            Kind::End => 0.6,
        }
    }

    /// The chorus-like sections: everything plays, the stage goes big.
    pub fn big(self) -> bool {
        matches!(self, Kind::Drop | Kind::Finale)
    }
}

/// A bar of the chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Index into `Chart::chords`.
    pub chord: usize,
    pub kind: Kind,
    /// Which bar of its section this is, and the section's length.
    pub index: usize,
    pub len: usize,
    /// How many sections of this kind came before.
    pub nth: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub bpm: f32,
    pub bars: Vec<Bar>,
    /// (name, pitch classes, root first).
    pub chords: Vec<(String, Vec<u8>)>,
    /// (voice id, its lowest note).
    pub bases: Vec<(String, u8)>,
    /// The call-and-response phrases: (beat in the bar, pad rank).
    pub calls: Vec<Vec<(f32, usize)>>,
    /// The verse's chords (the lobby loop plays them).
    pub verse: Vec<usize>,
}

impl Chart {
    pub fn parse(text: &str) -> Option<Chart> {
        let mut chart = Chart {
            bpm: 0.0,
            bars: Vec::new(),
            chords: Vec::new(),
            bases: Vec::new(),
            calls: Vec::new(),
            verse: Vec::new(),
        };
        let mut sections: Vec<(Kind, usize, Vec<String>)> = Vec::new();
        for line in text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut w = line.split_whitespace();
            match w.next()? {
                "bpm" => chart.bpm = w.next()?.parse().ok()?,
                "section" => {
                    let kind = Kind::parse(w.next()?)?;
                    let bars = w.next()?.parse().ok()?;
                    sections.push((kind, bars, w.map(String::from).collect()));
                }
                "call" => {
                    let notes: Option<Vec<(f32, usize)>> = w
                        .map(|p| {
                            let (b, r) = p.split_once(':')?;
                            Some((b.parse().ok()?, r.parse().ok()?))
                        })
                        .collect();
                    chart.calls.push(notes?);
                }
                "chord" => {
                    let name = w.next()?.to_string();
                    let pcs: Option<Vec<u8>> = w.map(|p| p.parse().ok()).collect();
                    chart.chords.push((name, pcs?));
                }
                "voice" => {
                    let id = w.next()?.to_string();
                    chart.bases.push((id, w.next()?.parse().ok()?));
                }
                _ => {}
            }
        }
        let mut seen = [0usize; 8];
        for (kind, bars, chords) in sections {
            let ids: Option<Vec<usize>> = chords
                .iter()
                .map(|n| chart.chords.iter().position(|c| &c.0 == n))
                .collect();
            let ids = ids?;
            if ids.is_empty() {
                return None;
            }
            if kind == Kind::Verse && chart.verse.is_empty() {
                chart.verse = ids.clone();
            }
            let nth = seen[kind as usize];
            seen[kind as usize] += 1;
            for i in 0..bars {
                chart.bars.push(Bar {
                    chord: ids[i % ids.len()],
                    kind,
                    index: i,
                    len: bars,
                    nth,
                });
            }
        }
        if chart.verse.is_empty() {
            chart.verse = vec![chart.bars.first()?.chord];
        }
        (chart.bpm > 0.0 && !chart.bars.is_empty()).then_some(chart)
    }

    pub fn beat(&self) -> f32 {
        60.0 / self.bpm
    }

    pub fn bar_len(&self) -> f32 {
        4.0 * self.beat()
    }

    /// A 16th note (s).
    pub fn step(&self) -> f32 {
        self.beat() / 4.0
    }

    /// The whole chart (s); the final chord rings a little past it.
    pub fn duration(&self) -> f32 {
        self.bars.len() as f32 * self.bar_len()
    }

    /// The bar's index at time `t` (clamped to the chart).
    pub fn bar_index(&self, t: f32) -> usize {
        ((t.max(0.0) / self.bar_len()) as usize).min(self.bars.len() - 1)
    }

    pub fn bar_at(&self, t: f32) -> &Bar {
        &self.bars[self.bar_index(t)]
    }

    /// When bar `i` starts.
    pub fn bar_time(&self, i: usize) -> f32 {
        i as f32 * self.bar_len()
    }

    /// Every beat's time.
    #[cfg(test)]
    pub fn beats(&self) -> Vec<f32> {
        (0..self.bars.len() * 4)
            .map(|i| i as f32 * self.beat())
            .collect()
    }

    pub fn base(&self, voice: &str) -> Option<u8> {
        self.bases.iter().find(|b| b.0 == voice).map(|b| b.1)
    }

    /// In a call section's bar: whether the band calls (else the players
    /// answer), and the phrase. The generator does the same (`call_of`).
    pub fn call_at(&self, bar: usize) -> Option<(bool, &[(f32, usize)])> {
        let b = self.bars.get(bar)?;
        if b.kind != Kind::Call || self.calls.is_empty() {
            return None;
        }
        let pair = b.nth * 4 + b.index / 2;
        Some((b.index % 2 == 0, &self.calls[pair % self.calls.len()]))
    }

    /// The lobby loop's chord at loop time `t` (its four bars play the
    /// verse's chords).
    pub fn loop_chord(&self, t: f32) -> usize {
        let bar = (t.max(0.0) / self.bar_len()) as usize % 4;
        self.verse[bar % self.verse.len()]
    }
}

/// The pads, lowest note first: the knees, the middle, the high pads
/// (left below right).
pub const PITCH_ORDER: [Pad; ANCHORS] = [
    Pad::LowL,
    Pad::LowR,
    Pad::MidL,
    Pad::MidR,
    Pad::HighL,
    Pad::HighR,
];

/// Where `pad` is in `PITCH_ORDER`.
pub fn rank(pad: Pad) -> usize {
    PITCH_ORDER.iter().position(|&p| p == pad).unwrap_or(0)
}

/// A chord's first six tones from `base` up (the generator's
/// `anchor_notes`; it renders exactly these).
pub fn anchor_notes(pcs: &[u8], base: u8) -> [u8; ANCHORS] {
    let mut out = [0u8; ANCHORS];
    let (mut n, mut k) = (base, 0);
    while k < ANCHORS && n < 127 {
        if pcs.contains(&(n % 12)) {
            out[k] = n;
            k += 1;
        }
        n += 1;
    }
    out
}

/// The drum kit's pieces, in `PITCH_ORDER`: the kick and the floor tom on
/// the knees, the snare and a rack tom at the middle pads, the hi-hat and
/// a big crash up high. Each pad's picture is its drum (atlas.rs).
pub const DRUM_PIECES: [&str; ANCHORS] = ["kick", "tom_low", "snare", "tom_high", "hat", "crash"];

/// A voice a player can choose.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    /// Its samples' prefix (and the chart's voice id).
    pub id: &'static str,
    pub name: &'static str,
}

impl Voice {
    pub fn drums(&self) -> bool {
        self.id == "drums"
    }
}

/// Six, one card each round a player's body (three a side).
pub const VOICES: [Voice; 6] = [
    Voice {
        id: "drums",
        name: "Drum Kit",
    },
    Voice {
        id: "marimba",
        name: "Marimba",
    },
    Voice {
        id: "trumpet",
        name: "Trumpet",
    },
    Voice {
        id: "bass",
        name: "Synth Bass",
    },
    Voice {
        id: "lead",
        name: "Synth Lead",
    },
    Voice {
        id: "laser",
        name: "Laser Synth",
    },
];

/// The sample a strike plays: (voice, note) where the note is a drum
/// piece's index for the kit, else a MIDI note. Hashable, so the mixer
/// can merge doubles without strings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Sample {
    pub voice: u8,
    pub note: u8,
}

impl Sample {
    /// What `pad` plays in `voice` over the chord at time `t`.
    pub fn of(chart: &Chart, voice: usize, pad: Pad, t: f32) -> Sample {
        Sample::on_chord(chart, voice, pad, chart.bar_at(t).chord)
    }

    /// What `pad` plays in `voice` over chord `chord`.
    pub fn on_chord(chart: &Chart, voice: usize, pad: Pad, chord: usize) -> Sample {
        let v = &VOICES[voice.min(VOICES.len() - 1)];
        let r = rank(pad);
        if v.drums() {
            return Sample {
                voice: voice as u8,
                note: r as u8,
            };
        }
        let pcs = &chart.chords[chord.min(chart.chords.len() - 1)].1;
        let base = chart.base(v.id).unwrap_or(60);
        Sample {
            voice: voice as u8,
            note: anchor_notes(pcs, base)[r],
        }
    }

    /// Its file in the package.
    pub fn asset(&self) -> String {
        let v = &VOICES[self.voice as usize];
        if v.drums() {
            format!("drums_{}.ogg", DRUM_PIECES[self.note as usize % ANCHORS])
        } else {
            format!("{}_{}.ogg", v.id, self.note)
        }
    }
}

/// When a strike at time `t` plays, on a grid of `step`: at once if on
/// the grid or just past it, else on the next step (or at once, if that
/// is further than `MAX_DELAY`: only on a very slow grid).
pub fn quantise(t: f32, step: f32) -> f32 {
    let prev = (t / step).floor() * step;
    if t - prev <= ON_GRID {
        return t;
    }
    let next = prev + step;
    if next - t <= MAX_DELAY { next } else { t }
}

/// A strike's loudness (0.6..1) from how fast the limb moved (torso
/// lengths a second): a gentle tap is still heard well, a big swing louder.
pub fn velocity(speed: f32) -> f32 {
    0.6 + 0.4 * ((speed - 2.2) / 5.0).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    at: f32,
    sample: Sample,
    vel: f32,
}

/// A note to start now, and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub sample: Sample,
    pub volume: f32,
}

/// Holds strikes until their grid step, then lets them out, limited.
#[derive(Default)]
pub struct Mixer {
    pending: Vec<Pending>,
    fired: Vec<Fired>,
    level: f32,
    last: f32,
}

impl Mixer {
    /// A strike at time `t` on a grid of `step`. Returns when it will play.
    pub fn strike(&mut self, t: f32, step: f32, sample: Sample, vel: f32) -> f32 {
        let at = quantise(t, step);
        self.at(at, step, sample, vel)
    }

    /// A note at exactly time `at` (a preview phrase, on the beat).
    pub fn at(&mut self, at: f32, step: f32, sample: Sample, vel: f32) -> f32 {
        // The same note in the same step plays once (the louder).
        if let Some(p) = self
            .pending
            .iter_mut()
            .find(|p| p.sample == sample && (p.at - at).abs() < step * 0.5)
        {
            p.vel = p.vel.max(vel);
            return p.at;
        }
        self.pending.push(Pending { at, sample, vel });
        at
    }

    /// The notes due by time `t` (a frame of `dt`: anything due before the
    /// middle of the next frame starts now), limited. The slice lives
    /// until the next call.
    pub fn due(&mut self, t: f32, dt: f32) -> &[Fired] {
        self.fired.clear();
        // The running level fades.
        self.level *= (-(t - self.last).max(0.0) / LEVEL_FADE).exp();
        self.last = t;
        let cut = t + dt * 0.5;
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].at <= cut {
                let p = self.pending.swap_remove(i);
                self.fired.push(Fired {
                    sample: p.sample,
                    volume: p.vel,
                });
            } else {
                i += 1;
            }
        }
        if self.fired.is_empty() {
            return &self.fired;
        }
        // The loudest few; together each a little quieter.
        self.fired.sort_by(|a, b| b.volume.total_cmp(&a.volume));
        self.fired.truncate(MAX_PER_STEP);
        let together = 1.0 / (self.fired.len() as f32).sqrt();
        for f in &mut self.fired {
            let v = f.volume * together;
            // Over the ceiling, everything new is scaled down to fit.
            let room = (LEVEL_CEILING - self.level).max(0.0);
            let v = v.min(room.max(v * 0.35));
            self.level += v;
            f.volume = v;
        }
        &self.fired
    }

    /// Strikes waiting (between screens: none).
    pub fn clear(&mut self) {
        self.pending.clear();
    }

    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }
}

// ---- power: the players drive the band -----------------------------------

/// Each hit adds this much power (by one player; two together fill it
/// faster), and it fades by `FADE` a second when nobody plays.
pub const HIT: f32 = 0.07;
pub const FADE: f32 = 0.03;
/// The band layer joins at this power, the hook at `HOOK_AT`, and the
/// crowd goes wild at `WILD_AT`.
pub const BAND_AT: f32 = 0.2;
pub const HOOK_AT: f32 = 0.5;
pub const WILD_AT: f32 = 0.85;

/// Something joined in (once each time it does; said on screen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Joined {
    Band,
    Hook,
    Wild,
}

/// The band's power (0..1): every hit pushes it up, it eases down slowly
/// when nobody plays (never on a miss), and a section's floor holds it up
/// (the drops and the finale are big for everyone). It sets the band and
/// hook stems' volumes.
#[derive(Clone, Debug, Default)]
pub struct Power {
    pub level: f32,
    /// The band and hook stems' volumes (0..1), eased.
    pub band: f32,
    pub hook: f32,
    /// Which layers are in (for the announcements).
    joined: [bool; 3],
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Power {
    /// The least power a section holds.
    pub fn floor(kind: Kind) -> f32 {
        match kind {
            Kind::Intro | Kind::Verse => 0.0,
            Kind::Call | Kind::Break => 0.1,
            Kind::Build => 0.25,
            Kind::Drop => 0.45,
            Kind::Finale | Kind::End => 0.6,
        }
    }

    /// A hit, from one of `players`.
    pub fn hit(&mut self, players: usize) {
        self.level = (self.level + HIT / (players.max(1) as f32).sqrt()).min(1.0);
    }

    /// One frame in a section of `kind`. Returns what just joined in.
    pub fn update(&mut self, dt: f32, kind: Kind) -> Option<Joined> {
        self.level = (self.level - FADE * dt).max(Self::floor(kind)).min(1.0);
        let band = smooth(BAND_AT - 0.06, BAND_AT + 0.06, self.level);
        let hook = smooth(HOOK_AT - 0.06, HOOK_AT + 0.06, self.level);
        // Volumes ease over about a quarter of a second (no clicks).
        let k = 1.0 - (-dt / 0.25).exp();
        self.band += (band - self.band) * k;
        self.hook += (hook - self.hook) * k;
        let mut out = None;
        for (i, (at, what)) in [
            (BAND_AT, Joined::Band),
            (HOOK_AT, Joined::Hook),
            (WILD_AT, Joined::Wild),
        ]
        .into_iter()
        .enumerate()
        {
            if !self.joined[i] && self.level >= at {
                self.joined[i] = true;
                out = out.or(Some(what));
            } else if self.joined[i] && self.level < at - 0.12 {
                // Gone quiet a while: it can join (and be cheered) again.
                self.joined[i] = false;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charts() -> Vec<Chart> {
        SONGS.iter().map(SongInfo::chart).collect()
    }

    #[test]
    fn every_song_is_a_full_round_in_one_key_that_builds() {
        for (s, c) in SONGS.iter().zip(charts()) {
            assert!((100.0..=130.0).contains(&c.bpm), "{}: {}", s.id, c.bpm);
            // About two minutes (active levels run two to three).
            assert!(
                (100.0..=150.0).contains(&c.duration()),
                "{}: {}",
                s.id,
                c.duration()
            );
            // Every chord is diatonic to C major.
            for (name, pcs) in &c.chords {
                assert!(
                    pcs.iter().all(|p| [0, 2, 4, 5, 7, 9, 11].contains(p)),
                    "{name}"
                );
            }
            // It builds: a build straight into a drop, the finale near the
            // end, the final hit last.
            let kinds: Vec<Kind> = c.bars.iter().map(|b| b.kind).collect();
            let drop = kinds.iter().position(|&k| k == Kind::Drop).unwrap();
            assert_eq!(kinds[drop - 1], Kind::Build, "{}", s.id);
            let fin = kinds.iter().position(|&k| k == Kind::Finale).unwrap();
            assert_eq!(kinds[fin - 1], Kind::Build, "{}", s.id);
            assert_eq!(*kinds.last().unwrap(), Kind::End);
            assert!(kinds.contains(&Kind::Call) && !c.calls.is_empty());
            // Every melodic voice has its lowest note.
            for v in VOICES.iter().filter(|v| !v.drums()) {
                assert!(c.base(v.id).is_some(), "{}", v.id);
            }
            // The call phrases fit the pads and the bar.
            for call in &c.calls {
                assert!(
                    call.iter()
                        .all(|&(b, r)| (0.0..4.0).contains(&b) && r < ANCHORS)
                );
            }
        }
    }

    #[test]
    fn call_bars_alternate_call_and_answer() {
        let c = Chart::bundled_test();
        let calls: Vec<usize> = (0..c.bars.len())
            .filter(|&i| c.bars[i].kind == Kind::Call)
            .collect();
        for &i in &calls {
            let (call, phrase) = c.call_at(i).unwrap();
            assert_eq!(call, c.bars[i].index % 2 == 0);
            // The answer is the same phrase as its call.
            if !call {
                assert_eq!(c.call_at(i - 1).unwrap().1, phrase);
            }
        }
        assert!(c.call_at(0).is_none());
    }

    impl Chart {
        fn bundled_test() -> Chart {
            SONGS[1].chart()
        }
    }

    #[test]
    fn pads_play_chord_tones_climbing_with_height() {
        let c = Chart::bundled_test();
        for (name, pcs) in &c.chords {
            for v in VOICES.iter().filter(|v| !v.drums()) {
                let notes = anchor_notes(pcs, c.base(v.id).unwrap());
                assert!(
                    notes.windows(2).all(|w| w[0] < w[1]),
                    "{name} {}: {notes:?}",
                    v.id
                );
                assert!(
                    notes.iter().all(|n| pcs.contains(&(n % 12))),
                    "{name}: {notes:?}"
                );
                // Within about two octaves.
                assert!(notes[5] - notes[0] <= 26, "{name} {}: {notes:?}", v.id);
            }
        }
        // Knees low, high pads high.
        assert_eq!(rank(Pad::LowL), 0);
        assert_eq!(rank(Pad::HighR), ANCHORS - 1);
        assert!(rank(Pad::HighL) > rank(Pad::MidR));
    }

    #[test]
    fn every_sample_the_game_can_ask_for_is_in_the_package() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for (s, c) in SONGS.iter().zip(charts()) {
            for voice in 0..VOICES.len() {
                for chord in 0..c.chords.len() {
                    for pad in Pad::ALL {
                        let smp = Sample::on_chord(&c, voice, pad, chord);
                        assert!(dir.join(smp.asset()).is_file(), "missing {}", smp.asset());
                    }
                }
            }
            for part in ["core", "band", "hook", "loop"] {
                assert!(dir.join(s.stem(part)).is_file(), "missing {}", s.stem(part));
            }
        }
        for fx in [
            "fx_cheer.ogg",
            "fx_roar.ogg",
            "fx_applause.ogg",
            "fx_pyro.ogg",
            "fx_pick.ogg",
        ] {
            assert!(dir.join(fx).is_file(), "missing {fx}");
        }
    }

    #[test]
    fn strikes_snap_to_the_grid_within_the_latency_budget() {
        for c in charts() {
            let step = c.step();
            assert!((0.11..=0.15).contains(&step), "{step}");
            for i in 0..2000 {
                let t = 10.0 + i as f32 * 0.00137;
                let at = quantise(t, step);
                let delay = at - t;
                assert!(
                    (0.0..=MAX_DELAY + 1e-4).contains(&delay),
                    "t {t}: delay {delay}"
                );
                if delay > 0.0 {
                    let k = at / step;
                    assert!((k - k.round()).abs() < 1e-3, "t {t} -> {at}");
                } else {
                    let since = t - (t / step).floor() * step;
                    assert!(since <= ON_GRID + 1e-4, "t {t}");
                }
            }
        }
    }

    #[test]
    fn velocity_follows_the_strike() {
        assert!((velocity(0.0) - 0.6).abs() < 1e-4);
        assert!(velocity(4.0) > velocity(2.5));
        assert!((velocity(20.0) - 1.0).abs() < 1e-4);
    }

    fn s(note: u8) -> Sample {
        Sample { voice: 1, note }
    }

    #[test]
    fn the_mixer_plays_each_note_once_on_its_step() {
        let step = 0.15;
        let mut m = Mixer::default();
        // Two players strike the same note between two steps (1.05 and
        // 1.2): one sound, on the next step.
        let a = m.strike(1.09, step, s(60), 0.6);
        let b = m.strike(1.12, step, s(60), 0.9);
        assert_eq!(a, b);
        assert!((a - 1.2).abs() < 1e-4, "{a}");
        assert!(m.due(1.12, 1.0 / 30.0).is_empty());
        let fired = m.due(1.19, 1.0 / 30.0).to_vec();
        assert_eq!(fired.len(), 1);
        assert!((fired[0].volume - 0.9).abs() < 1e-4);
        assert_eq!(m.waiting(), 0);
    }

    #[test]
    fn many_strikes_at_once_stay_musical() {
        let step = 0.15;
        let mut m = Mixer::default();
        let mut at = 0.0;
        for n in 0..10 {
            at = m.strike(2.0, step, s(60 + n), 1.0);
        }
        let fired = m.due(at, 1.0 / 30.0).to_vec();
        assert_eq!(fired.len(), MAX_PER_STEP);
        let total: f32 = fired.iter().map(|f| f.volume).sum();
        assert!(total <= 2.05, "{total}");
        let mut loud = 0.0f32;
        for i in 0..200 {
            let t = 3.0 + i as f32 * step;
            let mut at = t;
            for n in 0..4 {
                at = m.strike(t, step, s(60 + n), 1.0);
            }
            let sum: f32 = m.due(at, 1.0 / 30.0).iter().map(|f| f.volume).sum();
            loud = loud.max(sum);
        }
        assert!(loud <= LEVEL_CEILING, "{loud}");
        let at = m.strike(100.0, step, s(70), 1.0);
        assert!((m.due(at, 1.0 / 30.0)[0].volume - 1.0).abs() < 1e-3);
    }

    #[test]
    fn drums_play_their_pieces() {
        let c = Chart::bundled_test();
        assert_eq!(Sample::of(&c, 0, Pad::LowL, 0.0).asset(), "drums_kick.ogg");
        assert_eq!(
            Sample::of(&c, 0, Pad::HighR, 40.0).asset(),
            "drums_crash.ogg"
        );
        assert_eq!(Sample::of(&c, 1, Pad::LowL, 0.0).asset(), "marimba_60.ogg");
    }

    #[test]
    fn hits_power_the_band_up_and_nothing_punishes_a_miss() {
        let dt = 1.0 / 30.0;
        let mut p = Power::default();
        // Nobody plays in the verse: nothing joins.
        for _ in 0..300 {
            assert_eq!(p.update(dt, Kind::Verse), None);
        }
        assert!(p.band < 0.01 && p.hook < 0.01);
        // One player hitting about one cue a second: the band joins within
        // a few seconds, then the hook.
        let mut joined = Vec::new();
        for f in 0..30 * 20 {
            if f % 30 == 0 {
                p.hit(1);
            }
            if let Some(j) = p.update(dt, Kind::Verse) {
                joined.push((j, f as f32 * dt));
            }
        }
        assert_eq!(joined[0].0, Joined::Band);
        assert!(joined[0].1 < 6.0, "{joined:?}");
        assert!(joined.iter().any(|j| j.0 == Joined::Hook), "{joined:?}");
        assert!(p.band > 0.9);
        // Stopping (a miss, a rest) only eases it down, slowly.
        let before = p.level;
        p.update(1.0, Kind::Verse);
        assert!(before - p.level <= FADE + 1e-4);
        // The finale is big for everyone, even with nobody playing.
        let mut q = Power::default();
        for _ in 0..60 {
            q.update(dt, Kind::Finale);
        }
        assert!(q.band > 0.9 && q.hook > 0.5, "{q:?}");
        // Two players together fill it faster than one.
        let (mut one, mut two) = (Power::default(), Power::default());
        one.hit(1);
        two.hit(2);
        two.hit(2);
        assert!(two.level > one.level);
    }
}
