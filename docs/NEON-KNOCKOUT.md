# Beat Dojo (package id `neon-knockout`)

Be the band in a concert, 1–2 players, on the engine's 3D tier
(dadtainment docs/SDK3D.md). Pick a song, pick an instrument by
touching it, and play the pads round your body while the song builds,
drops and ends in a big finish.

**At most two players** (a house rule; manifest `max_players: 2`).
- **Alone:** centred, with the whole screen.
- **A pair:** Red on the left and Blue on the right, each in the middle of
  their own half, at the same distance from the middle and the same depth.
  The core's zones hold them there while choosing and playing.

## Why this rework (2026-11-15)

A playtest of the calm version found three problems: the top anchor
(strike target) had to go; players couldn't really choose their
instrument at the start; and the play was soothing and coherent but too
chill. It needs to be lively and engaging: every strike should click,
and players should feel actively part of an amazing musical production.

So:
- **The overhead pad is gone.** Six pads, all out to the sides.
- **Choosing an instrument is touch and hold**, each player in their own
  half, all at once (below).
- **It's a concert now**, not a practice room: real songs that build and
  drop, the players' hits powering the band, a crowd, lights and pyro.

Earlier history: it was "Neon Knockout" (orbs to punch), then "Neon Dojo"
(pads to a recorded song), then the calm Beat Dojo (a voice, free play or
follow, a soft backing). The package id stays `neon-knockout`, because
installs already reference it. Kept from that version: the player picks a
voice, the pads play it in key and on the beat, inactive pads are muted,
every pad's picture is its sound, and there's a free mode.

## What makes it lively (the research, applied)

What rhythm and music games that feel empowering do (Rock Band, Guitar
Hero, Beat Saber, Just Dance, Fuser, Rhythm Heaven, Patapon), and what we
took:

| What they do | Here |
|---|---|
| Your input *is* the music: a missed note drops your part out, a hit puts it back | Every pad plays your instrument, in key and on the beat (quantised). |
| Energetic backing that builds in sections, with builds and drops | Every song: intro, verse, call and response, **build** (riser, snare roll speeding up), **drop**, breakdown, call and response, build, **finale**, final hit. |
| Streaks bring in more of the band (Fuser's layers, Rock Band's overdrive) | **Power**: every hit pushes it up. The band layer joins, then the hook, then the crowd goes wild. It only eases down slowly when nobody plays, never on a miss. |
| Call and response (Patapon, Rhythm Heaven) | The band plays a phrase and its notes blink on your pads; then the same rhythm lights for you: "Your turn!" |
| A big chorus moment | The drop and the finale land on a **big hit** (both high pads together), with pyro, a crowd roar and the crowd jumping. |
| The stage and crowd react | Light beams sweep on the beat in the section's colour, the back wall gets a light show, flame jets and sparks fire on the big moments, confetti on the last chord, and a crowd bobs, jumps and throws both arms up. |
| Feedback that celebrates | Cheers over your head at streaks (Nice!, Groovy!, On fire!, Superstar!), banners for each moment ("Here it comes...", "EVERYBODY!", "THE BIG FINISH!"), and nothing that shames a miss. |

## Songs (music.rs, tools/assetgen/src/bin/neon_knockout_sounds.rs)

Three upbeat styles, all synthesised by the script (nothing recorded,
nothing to license), all in C major / A minor so the players' samples
serve every song:

| Song | Style | Tempo | Length |
|---|---|---|---|
| Funky Monkey | funk: horn section, slap-style synth bass, clav, congas, tambourine | 108 bpm | 2:09 |
| Neon Rush | dance: four-on-the-floor, supersaw stabs pumping under the kick, a lead synth | 124 bpm | 1:52 |
| Big Parade | marching band: bass drum and snare line, tuba, trombones, tenor drums, trumpets, glockenspiel | 116 bpm | 2:00 |

Each song is 58 bars in the same shape: intro 4, verse 8, call 8, build 4,
drop 8, break 4, call 8, build 4, finale 8, end 2. One chord a bar.

**Stems:** each song is three tracks the game starts together:
- **core** (always on): the beat, the bass, the chords, the band's calls,
  the builds' risers and snare rolls, the drops' impacts, the final hit;
- **band**: the extra rhythm section (funk: clav, congas and tambourine;
  dance: supersaw stabs, claps and shaker; parade: tenor drums, cymbals,
  glockenspiel and horn stabs);
- **hook**: the lead melody (funk: the horn riff; dance: the lead synth;
  parade: the trumpets in harmony, the glockenspiel doubling in the
  finale).

The script levels them so all three together stay under full scale.

**Power** (music.rs `Power`): each hit adds 0.07 (by one player; two
together fill it faster), and it fades 0.03 a second when nobody plays.
The band layer joins at 0.2, the hook at 0.5, the crowd goes wild at 0.85.
Each section holds a floor, so the big moments are big for everyone: the
drop holds 0.45 (the band is always in), the finale 0.6 (everything). The
stems' volumes ease over a quarter of a second. One player hitting about
one pad a second brings the band in within about 4 s and the hook within
about 11 s (tested).

**The lobby loop:** four bars of each song's verse groove loop on the
Songs and Instruments screens; instrument previews play over it, in time.

**The chart** (assets/song_<id>.txt): the tempo, the sections (kind, bars,
chords), the call phrases, the chords' notes and each voice's lowest note.
The script writes it and renders the stems from it; the game compiles the
same file in, so the two always agree.

## Instruments (voices)

Six, one card each round a player's body (three a side):

| Left (top to bottom) | Right (bottom to top) |
|---|---|
| Drum Kit | Synth Bass |
| Marimba | Synth Lead |
| Trumpet | Laser Synth |

Choir and Chiptune were dropped: six fit round a body at a size a child
can hit, and the choir was the calmest voice.

What each pad plays:
- **Melodic voices:** the **current chord's tones**, climbing from the
  voice's lowest note. The knees are lowest, then the middle pads, then the
  high pads. Left sits below right.
- **The drum kit:** kick (left knee), floor tom (right knee), snare and
  rack tom (middle pads), hi-hat and crash (high pads).

The voices were made punchier for this version: a brass stab for the
trumpet, a brighter synth lead, a snare with a clap layered in, a big
crash. They're loudness-matched, a little louder than the song's core so
your hits sit on top.

**The picture is the sound** (atlas.rs): each drum pad shows its drum or
cymbal; each melodic pad shows its instrument's part, tinted by pitch from
red (lowest) to violet (highest), like children's coloured bells. A small
mark at the bottom says the limb: a dot for a hand, a bar for a knee. The
pad's shape says it too: round or square.

## Choosing instruments (the Instruments screen)

Each player's six cards float round their own body, three a side, about
an arm's length out (strike.rs `CARD_SPOTS`). The camera moves in a little
for this screen so the cards are big (it eases there and back).

- **Rest a hand on a card:** it lights, and you hear that instrument play
  a short phrase over the groove, on the beat.
- **Keep it there (0.9 s):** a ring closes in on the card as the hold
  fills; then it's picked: a chime, a ring bursting out in your colour, the
  card popping and glowing in your colour, a flourish in the instrument,
  and your line over your half reads "Red: Trumpet!".
- **Change your mind:** hold another card.

Everyone chooses at once, each in their own half. A wrist lost for a frame
or two keeps the hold. The nearest card to the hand wins, so a child
doesn't have to be precise.

**Starting:** once everyone seated has picked, "Everybody ready? Here we
go!" shows and the song starts 1.6 s later (3 s for one player: someone
else may be on the way to a seat). There's no raise-a-hand check; the pick
is the "ready". Enter starts on the desktop; Left/Right pick Red's
previous or next instrument.

**Late joiners pick too:** someone who takes a free seat mid-song gets
their cards round them while the song plays on (previews on the song's
beat), and "Blue joins on Synth Bass!" when they pick. Their pads appear
then, and the cues include them.

Reach (tested): every card is within a child's arm of its shoulder, none
needs an arm raised straight up (each is out to the side, no higher than a
diagonal), they don't overlap, and each stays 0.2 torso lengths clear of
the body. Standing in guard or with arms by the sides picks nothing.

## Modes

Two buttons side by side under the song carousel (a carousel is only for
three or more); the chosen one is ringed in gold.

- **Showtime** (the default): pads light to the song (follow.rs):
  - verse: two a bar, side to side, now and then a knee;
  - call and response: the band's notes blink on your pads ("Listen to
    the band..."), then the same rhythm lights for you ("Your turn!");
  - build: two a bar, then four, faster into the drop;
  - drop: lands on a big hit (both high pads together), then three or four
    a bar with knees;
  - breakdown: one a bar;
  - finale: four a bar, a big hit every other bar;
  - end: the final hit, both high pads.

  Strike a pad as it lights (0.3 s early to 0.35 s late, allowing for the
  camera's lag). A pad nobody strikes just fades. Fair for children: pads
  at least 0.35 s apart (a big hit's two pads are one move), a knee at
  most every 2 s (either knee: every 1 s).
- **Free Jam:** strike any pad, any time. A pad sounds when a strike
  starts; it sounds again only after the limb has left it. The calls still
  come, to answer freely.

There are no scores, no misses, no accuracy and no comparisons. A streak
cheer never comes back down on screen (it quietly restarts after a missed
pad, or a pause in Free Jam). The results celebrate together: a headline,
"N notes played together" as a small detail (never "0": "ready for an
encore!"), then each player's colour, instrument and a cheer for it, with
applause and confetti.

**Flow:** Songs (carousel + modes) → Instruments → round → Results.
Results offers PLAY AGAIN (same song and instruments), INSTRUMENTS and
SONGS. The core's pause panel goes back to SONGS.

## Making it sound like music

**Every hit is in key and in harmony:** each pad plays a tone of the chord
sounding now. Any pads, in any order, by anyone, always fit.

**Quantised:** strikes snap to the 16th-note grid (0.12–0.14 s here).
- A strike on the grid, or up to 35 ms after it, plays at once.
- Otherwise it plays on the next 16th, at most 0.13 s later.
- The clock is the core stem's own position.

**Velocity:** a strike's speed sets its volume, from 0.6 for a tap to 1.0
for a big swing. Knees count as firm strikes.

**Limited, so it stays music, not noise:** the same note twice in one step
plays once (the louder); at most 4 notes start together, each scaled by
1/√n; a running level (fading over 0.35 s) caps a flurry.

## The show (stage.rs, show.rs, fx.rs)

The sound stage from before (warm slats, the oscilloscope trace, the
equaliser, the speaker stacks, light pools) is now a concert:
- **light beams** from a truss: six cones sweeping on the beat in the
  section's colour (verse teal-ish, calls violet, builds whitening, the
  drop alternating the song's two colours by bar, the finale cycling four
  colours by beat), swinging wider as the band powers up; in a chorus
  alternate beams take the off-beats;
- **a light show on the back wall** in the same colour, stronger with the
  energy and power;
- **pyro**: flame jets on both speaker stacks and two out wide at the back
  (never behind a player, where a flame would muddle their outline),
  with a fountain of sparks: on the drop's and finale's first beat, every
  other finale bar (all four jets once the crowd is wild), the final hit,
  and when the crowd goes wild;
- **confetti** on the final hit and on the results;
- **the crowd**: a row of 30 fans along the bottom of the screen, seen
  from behind: round, simple shapes (a round back, a head of hair, some
  with a bun, no faces) in bright warm shirts, children and grown-ups,
  warm-lit from the stage (a gold rim along their tops, tinted a touch by
  the section's colour; never lit from below). About half wave a glow
  stick and some hold up a phone light. Each fan has their own dance
  (bounce, sway, overhead clap, both hands waving) and loose timing, so
  nobody moves in lockstep; clappers and wavers lift their arms as the
  music fills. They jump on the drops, throw **both** arms up in a chorus
  or when the band is powered up, and every hit sends a cheering wave
  (a hop and arms up) rolling out from that player's side, stronger for
  big hits and streaks. In the middle, under the players, they stay low
  and their arms don't reach past the stage, so feet and knee pads stay
  clear. One instanced draw: the game only places each fan, and
  `shaders/crowd.wgsl` does the dancing from a per-fan seed (carried in
  the instance's z scale) and the music's params. (It replaced dark,
  single-colour head-and-stump silhouettes that read as a writhing mass.)
- **HUD:** the song and mode, a progress line, the band's layers (BEAT,
  BAND, HOOK, CROWD) lighting gold as they join, a small "N notes
  together", each player's instrument at their feet, and banners for the
  moments.

**Pads at rest are muted:** opaque slate, a paler rim, the picture faintly
drawn. A lit pad's rim glows in its player's colour and its picture in its
own; it charges over two beats with a ring closing in. A struck pad pops
(at most a quarter bigger) and sends a ring in the player's colour; a big
hit sends a bigger one.

No strobes: lights pulse with the beat and ease back. The avatars use the
neon finish.

**Where the pads are** (strike.rs, in the player's own torso lengths from
the shoulders' middle):

| Pad | Where |
|---|---|
| High | ±1.3 out, 0.5 up |
| Middle | ±1.3 out, 0.6 down |
| Knee / kick | ±1.3 out to the sides, 1.8 down (shin height) |

Pads are 0.42 torso lengths in radius; a hand pad catches a wrist within
0.5. Every pad's edge is at least 0.25 clear of the body, the knee pads
0.5 clear of the legs. The tests check, for a grown-up and a child: the
clearances, that hand pads are in a child's reach, that a child's side
kick lands in its pad, that each pad takes only its own limb, that a hand
raised over the head strikes nothing, and that standing, marching,
swaying and shuffling never strike a knee pad.

The pads and cards float 0.25 m in front of the body. The two lanes are
2.3 m apart, so one player's pads and cards never reach the other's half
(tested for the biggest body, at both cameras).

## Phone cost (quality.rs)

The phone starts at Low, a desktop at High. The governor steps down on
frame load or heat and never steps back up.

Draws: the stage about 12 (wall, floor, scenery, woofers, the equaliser
instanced, light pools); the pads or cards 2 instanced draws for both
players (one atlas); the show adds the 6 beams (4 at Low), 4 flames, the
truss and nozzles, 1 instanced draw for 72 sparks, 3 for the confetti and
1 for the crowd. Everything is built at start; a round allocates almost
nothing per frame (a bot node per cue in autoplay only).

Audio: three Ogg stems decode at once in a round (22 kHz mono), plus the
player notes.

| Tier | Render scale | MSAA | Rim lights | Equaliser bars | Bloom | Beams | Crowd |
|---|---|---|---|---|---|---|---|
| High | 0.667 | 4 | on | 32 | full | 6 | 30 |
| Medium | 0.6 | 4 | on | 24 | 85% | 6 | 24 |
| Low | 0.5 | 2 | off | 16 | 65% | 4 | 20 |

`quality=0|1|2` pins a tier.

## Sounds

Everything is synthesised by tools/assetgen/src/bin/neon_knockout_sounds.rs: no
samples and no recordings. Mono 22.05 kHz Ogg Vorbis:
- 3 songs × 3 stems (about 0.35–0.85 MB each) and a 4-bar lobby loop each;
- 70 melodic notes (14 per voice) and 6 drum pieces;
- effects: a crowd cheer, a crowd roar, applause (many synthesised voices
  through vowel formants over synthesised claps), a pyro whoosh, the pick
  chime.

The package is about 6.5 MB (Francci's is 16 MB). `--demo <file.wav>`
also writes a listening clip: Neon Rush's build, drop and final hit at
full power with a trumpet answering the cues.

## Start options

`mode=show|free` goes straight to Instruments; `song=funk|dance|parade`;
`you=1`, `short=<secs>`, `auto=1` and `quality=0|1|2` also work.
For screenshots: `stay=pick` holds the Instruments screen, `from=<bar>`
starts the song's clock at that bar (the picture only: the sound still
starts at the top), and `pyro=1` fires the pyro on every beat.

## Tests (`cargo test -p neon-knockout`)

- **Songs:** every song is about two minutes in one key, builds into each
  drop and the finale, ends on the final hit, and has call phrases that
  fit the pads; call bars alternate call and answer with the same phrase;
  every sample, stem, loop and effect the game can ask for exists.
- **Power:** nothing joins when nobody plays; one player brings the band
  then the hook in; a pause only eases it down; the finale is full with
  nobody playing; two players fill it faster.
- **Routine:** every cue on a beat after the intro; fair spacing; the drop
  busier than the verse, the finale busiest, the break calm; the drop
  lands on a big hit; every answer follows its call a bar later; the end
  is the final hit; the same chart gives the same routine.
- **Strikes and cards:** as above, plus resting a hand on each card picks
  it (adult and child), standing picks nothing, and a lost wrist keeps the
  hold.
- **Look:** pads and cards glow as specified; the atlas cells have
  pictures inside their outlines, differ by pitch and voice, and the
  shader's constants match the atlas; the WGSL passes the engine's naga
  check; the governor; streak cheers are words that only go up.

`DAD_ATLAS_PPM=<file>` writes the atlas out to look at.

## Still open (needs the phone and the living room)

- **Listening:** the songs, stems and voices were checked by measurement
  (levels per section, peaks, lengths), not by ear on the TV.
- **Stem sync:** the three stems start in the same frame and should stay
  together; if the engine ever starts them a frame apart, the band and
  hook would flam against the core. Listen for it.
- **Latency:** the camera's ~0.1 s lag plus up to 0.13 s of quantising.
- **Card picking with real children:** the hold time (0.9 s) and the
  cards' reach.
- **Phone frame time** at Low with two players and the full show (beams,
  crowd, pyro, three stems decoding).
- **The crowd's place:** it's framed for both cameras; check it never
  covers the knee pads on the TV.
- **Children's knee strikes** still want real recordings.
