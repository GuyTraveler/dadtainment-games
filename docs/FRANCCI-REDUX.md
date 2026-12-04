# Francci: design

Francci is a 1–2 player dance game on a 3D stage (package id
`francci-redux`, module `game-modules/francci-redux`; its title on the
home screen is **Francci**). It is the rewrite of the original Francci
(`game-modules/francci`), and is called Francci Redux in the code. Two
visual styles were explored for it and both were kept, so the game has
two stages: **Prism Hall** and **Synthwave Drive**. The stage follows the
song: there is no stage choice.

- Sounds: `tools/assetgen/src/bin/francci_redux_sounds.rs`.
- Tests: `cargo test -p francci-redux` runs 39 tests.

## Why a rewrite

The original game kept disappointing, and small corrections had not
improved it. The game felt flat for these reasons:

- The 2D visuals were flat.
- The camera showed the player from behind, which works against
  performing.
- The notes were badges that came from nowhere.
- The feedback swung between too loud and too quiet.
- The music wasn't visible on screen.
- Each song had no arc, and there was no high point.

## The game

- **The stage and the dancer.**
  - You face the TV like a performer.
  - Your dancer stands on the stage: the engine's Cartoon avatar, which
    mirrors you.
  - The avatar's finish matches the stage: realistic in Prism Hall, neon
    in Synthwave Drive.
  - Its face is live through `ctx.avatar_mood`:
    - happy while grooving;
    - joy on every met move and at the high points;
    - focus while the pose is cued.
- **Moves.**
  - Each move is an original symbol in the stage's own language:
    - Prism Hall: a crystal arrow (a faceted head with notched barbs on a
      short shaft, with a spectral streak behind it), in a hexagon;
    - Synthwave Drive: a bold neon arrow in a diamond tile.
  - The symbol keeps the direction-family colours chosen for it (up
    cyan, down pink, sideways yellow, diagonal green). Its frame is in
    the player's colour.
  - It flies in from the stage on an arc and lands on the beat at a halo
    spot round the dancer's chest, at arm's reach. Spots never sit on the
    head.
  - Readable in flight:
    - at least about half its landed size from launch;
    - a comet tail in its direction colour;
    - a small faint frame (the ghost) waiting at the landing spot from
      halfway in, so a child knows *where* before *when*. It's 42% of a
      landed note, and never drawn over the body: spots beside the hips or
      the chest show none.
  - A white timing ring closes onto it on the beat.
  - The eight halo spots breathe on the beat round each dancer, so even
    the gaps on GENTLE move with the music.
  - **Swaying is answered.** Between moves, a player's sway or
    bounce makes their halo spots swell and glow. It's unjudged and never
    counted: something for a young child to do in GENTLE's gaps. In the
    quiet start of a GENTLE song, the cue band says "Sway to the
    music!" once.
  - In two-player songs each player's notes launch from their own side of
    the set, a little bigger in flight. Each floor ripple stays inside its
    own player's half.
- **Judging** (`motion.rs`, Francci v4's slash judging, unchanged except
  for the window per level).
  - Hand strokes are tracked relative to the body, in torso lengths, so a
    child and a grown-up are judged alike.
  - A move needs a whole stroke in the symbol's direction:
    - within its 22.5° bin, or 35° for up and down;
    - long enough;
    - fast enough;
    - peaking within the level's window of the beat.
  - Either hand may meet any move.
  - One stroke meets one move.
  - A flailing hand meets nothing.
  - A full swing the wrong way on the beat spends the move, quietly.
- **A met move.**
  - Visuals: a burst at the hand, a ribbon along the swing, and a ripple
    over the floor, all in the player's colour.
  - Sound: a bell on a note of the A-major pentatonic, one per direction
    family, so a run of moves plays a little tune.
  - Face: joy.
  - HUD: the count goes up. It only ever goes up.
  - A move nobody met fades away. No words, no misses.
- **The stage answers the music** (`stage.rs`, `React`).
  - Beat pulses.
  - On the chorus the world blooms:
    - Prism Hall: all its spectral shafts, and the spectrum bars rise.
    - Synthwave Drive: lasers from the horizon, brighter stars, and arches
      chasing the beat towards the dancer.
  - The cue "Here comes the chorus!" shows once.
- **"Strike a pose!"** happens on the beat before the second chorus, and
  again before the final chorus when that's over 25 s later
  and more than 15 s before the end: two peaks in most songs.
  - A white ring closes round each dancer over two beats.
  - The body decides the praise. Round the beat, the game
    watches each player for:
    - an open body: hands wide (well over a torso apart), or up, and a
      wide stance helps;
    - held still for about 0.2 s.
  - A real pose: "Fabulous pose!", a big sparkle ring, joy, and "Picture
    perfect!" at the finish.
  - No pose: "Nice groove!" and a small sparkle. Positive either way.
  - On the beat: a camera punch-in, a soft flash (at most 1.5% linear over the
    frame: no grey wash), and a shutter with a rising chord.
  - No moves come during it.
  - The game never shows or asks for a particular pose. The desktop bots
    pose with their arms out wide; the V over the head is the core's
    take-over gesture.
- **The finish.**
  - A cheerful headline, which is also the line spoken.
  - "N moves together!".
  - For each player, in their colour: a cheer.
    - Two players never get ranked cheers: their levels may
      differ, so they get different lines of equal warmth ("Smooth
      moves!", "Great rhythm!"), and no runs are shown side by side. A
      test checks a GENTLE child beside a WILD grown-up.
    - Alone, the cheer grows with the player's own best run ("Great
      dancing!", "Smooth moves!" from 8, "On fire!" from 20), and a run
      of 5 or more is shown too ("N in a row!").
    - A real pose earns "Picture perfect!".
  - A dancer standing still at the finish cheers by itself: arms bent up,
    bouncing (`avatar3d_pose`; never the V over the head). Moving gives
    the body back at once. The faces show joy.
  - Everything sits in the top half. After 2.5 s the Play Card hands
    over to the core's end band, the only choice: KEEP PLAYING plays the
    same song at the same paces again after the core's count-in, and GO
    BACK goes home. If nobody chooses for 45 s, the game goes home. The
    game has no buttons of its own here.
  - Nothing is graded or compared.
- **Sounds.**
  - A bell per direction family on a met move.
  - A shutter and chord on the pose.
  - A riser when the chorus comes.
  - The core's fanfare and cheer at the finish.
  - All from `tools/assetgen/src/bin/francci_redux_sounds.rs`, apart from the
    core's.

## Levels

The speed of the moves coming at you matters most: three levels (the
card calls them paces) set the pace at which moves arrive. The old
Francci had NORMAL, HARD and EXPERT. This version has **GENTLE** ("Slow
and calm"), **LIVELY** ("Dance along") and **WILD** ("Fast feet"),
because the gentlest level must be relaxed enough for a young child.
Each player chooses their own on the Play Card (see below).

| | GENTLE | LIVELY | WILD |
|---|---|---|---|
| Chart | normal | normal | hard |
| Shortest gap between moves | 2.4 s | 0.95 s | 0.45 s |
| In view before the beat (approach) | 2.6 s | 1.9 s | 1.4 s |
| Timing window | ±0.45 s | ±0.34 s | ±0.28 s |
| Pairs (both hands) | none | every 8th chorus move | every 4th chorus move |
| Quiet start | 8 s | 5 s | 3 s |
| Directions | 4 (no diagonals) | 8 | 8 |
| Note size | 115% | 100% | 95% |

Can-Can, for example, has about 80 moves on LIVELY. A song's tempo
matters too: under about 133 BPM a WILD move can land on every beat, so
the march-tempo Stars and Stripes (121 BPM) is the busiest song on
LIVELY and WILD.

The moves come from the chart engine's v2 charts (`dadtainment-chart`), the
same files the old Francci plays. Body moves become slashes, as in Francci
v4. Each level then thins them to its shortest gap (`levels::shape`). In a
pair, the second note mirrors the first. In two-player rounds each player
has their own move list, so each player dances at their own level.

## Flow, seats and screens

- **Setup: the shared Play Card** (DadTainment's `docs/SETUP.md`). The
  title FRANCCI sits top left, with the goal line "Swing through each
  shape on the beat!". The card has two steps:
  1. **"Which song?"**: all eight bundled songs on a carousel, each card
     showing the title and the composer, chosen with the host's cursor.
     Holding the middle card chooses it. The card opens on the song
     chosen last in this session (else the `song=` start option, else
     Can-Can).
     - When a turned-to song has rested for 0.5 s, its stage appears
       behind the card and its music plays quietly from its start, so
       turning quickly through the songs doesn't flash the room. Each
       turn ticks.
     - The stage follows the song: Can-Can, Radetzky March, Hungarian
       Dance and Fifth Symphony play in Prism Hall; Mountain King, Gran
       Partita, Stars and Stripes and William Tell in Synthwave Drive.
  2. **"How fast?"**: each player's own pace, GENTLE, LIVELY or WILD (in
     that order, no wrapping), on cards in their own half of the screen
     (alone: the middle). Each player holds their own card with their
     hand, and that hold is also their ready, so a child on GENTLE can
     dance next to a grown-up on WILD. The first visit opens on GENTLE;
     later visits open on that colour's last answer. The dancers on the
     stage are the players' own figures, so the card shows no ghost
     body, only the hand rings.
  - A second visit in the same session opens on the card's summary of
    the last answers, so one raised hand plays the same again.
  - Then the core's single count-in, "Starting in 3", under "Let's
    dance!" (alone) or "Let's dance together!" (two). The game runs no
    count-in of its own.
  - Seats are open on the card: up to two players.
- **The song.**
  - A solo song hides the seats (`SEATS_HIDDEN`): no free-seat spot on
    the stage, and joining waits for the finish. Two players keep round
    seats.
  - Each player is held in the middle of their own half (`zone_centre`).
  - Alone, the camera is close and the stage is the whole screen.
  - With two, the camera is wider and the players stand side by side
    2.5 m apart.
- **The finish**, then the core's end band (above). Seats open again at
  the finish, so a newcomer can join for the next song.
- **HUD.**
  - The song title and the moves met: "N moves", or "N moves together"
    with two players.
  - A progress line along the top.
  - The cue words in the top band, above any move, one at a time: "Let's
    dance!" for the first 2.5 s of every song, then the pose before the
    chorus.
  - The count never shows a zero: it appears with the first move.
- **Speech.** Kept rare (the speech-sparing rule). The game speaks:
  - "Strike a pose!" (at most once every 20 s);
  - the finish's headline, whichever is shown.

  Nothing is spoken on the card: "Let's dance!" is only shown, in the
  count-in and the cue band. The clips are pre-rendered with Kokoro
  (`say-lines.txt`, then the `tools/tts` prerender tool in DadTainment), so the
  phones play clips. `say-lines.txt` still lists "Let's dance!", and a
  test checks that it and every line spoken have their clips.

## Look and cost

- **Stages.**
  - Each is built once, the first time it is shown, under its own root
    node.
  - Switching hides one root, shows the other, and re-sends the scene's
    globals: render scale, MSAA, ambient, fog, grade and tonemap.
  - The trade-offs per tier are in `quality.rs`.
- **Quality governor.** The same as Beat Dojo's and Skybound's:
  - A phone starts at Low; a desktop starts at High.
  - It steps down, never up, when the core's frame load averages over 0.5
    across 3 s.
  - It steps down at once to the thermal floor.
  - **Fewer chorus shafts at Low:** every other chorus-only
    shaft stays off, to spare the S10e the overdraw.
  - **Never mid-song:** a step that comes during a song waits
    for its end, and the log says so. A mirror vanishing in the chorus
    was the most visible glitch of the first playable version.

| Tier | Render scale | MSAA | Mirror floor pass | Motes | Bloom |
|---|---|---|---|---|---|
| High | 0.667 | 4 | 0.5 | on | 100% |
| Medium | 0.6 | 2 | 0.33 | on | 85% |
| Low | 0.5 | 2 | off: the floor fakes it | off | 70% |

- **Low keeps each stage's look.** The floor shader (`MIRROR`) draws, at
  no extra pass:
  - a grid anti-aliased by its screen footprint (`fwidth`), so it stays
    crisp at the phone's half resolution;
  - Prism Hall's fake reflection: a spectral streak from each glass
    blade's foot towards the camera (the floor points that line up with
    the blade from the eye), and the shafts' coloured pool;
  - Synthwave Drive's fake reflection: the sun's streak down the black
    glass, shimmering.

  With the mirror off, the floor's texture slot is bound to a plain
  texture before its view is removed (a removed view's texture left the
  floor unable to draw).

- **Not yet measured on the S10e or S21 FE.** The main costs:
  - Prism Hall: 23 glass blades (transparent, tall) and 9 additive
    shafts.
  - Synthwave Drive: the sky dome, the sun slices and the arches.

## Judging and the clock

- **The song clock** is the game's own: steady, never going
  back, and gently pulled onto the music's reported position, which an
  audio device gives in coarse steps. Judging, notes and bots all read
  it.
- **A test** judges the same swings (a smooth swing and a desktop bot's
  jump, in all eight directions) at 30, 60, 110 and 153 game frames a
  second, against a 30 Hz pose stream. Every rate meets every direction
  within the Perfect window.
- **Desktop autoplay with two bots.** Two bots once met
  almost nothing in 2 of 6 runs. The cause was the simulator, not the
  judging:
  - The core's zone hold (`zone_centre`) shifts each seated body into its
    seat's half for the game.
  - The simulator aims a bot's hand at the guides near where the bot
    really stands.
  - When the two bots stood on the opposite sides from their seats, each
    followed the other's moves. The log showed the player on the gentlest
    level making the fastest level's 56 strokes.

  With autoplay, the game now leaves `zone_centre` off. Real players
  never use the guides.
- `judgelog=1` logs every stroke: who, which hand, when, how long, which
  way, how fast, and its timing against the nearest move.

## Files

| File | What it holds |
|---|---|
| `src/lib.rs` | The songs, the Play Card, flow, the finish, seats, lanes, camera |
| `src/play.rs` | A song being danced: notes, judging, effects, the pose, the world's reactions, faces, HUD, desktop bots |
| `src/levels.rs` | The three paces (GENTLE, LIVELY, WILD) and how they shape a chart |
| `src/motion.rs` | Stroke tracking and slash judging (from Francci v4) |
| `src/stage.rs` | The two stages and the note, burst and trail kits |
| `src/kit.rs` | Procedural meshes |
| `src/shaders.rs` | Game WGSL (checked against the engine's stub in tests) |
| `src/quality.rs` | Tiers and the governor |
| `say-lines.txt` | The spoken lines (pre-rendered to `assets/say/`) |

Assets:

- Francci's bundled recordings, charts and fingerprints, built by
  `tools/assetgen/src/bin/prepare_music.rs` and the engine's `francci_chart --v2`.
  All are public domain (compositions and recordings; audited
  2026-11-28). For the open-source release, Can-Can became a
  public-domain piano four-hands rendering, Stars and Stripes the US
  Marine Band's 2017 recording, and Eine kleine Nachtmusik was replaced
  by Mozart's Gran Partita finale (US Marine Band, 2021; song id
  `gran_partita`), as no public-domain recording of the Nachtmusik exists
  in usable quality.
  The credits are in `assets/MUSIC-CREDITS.txt`.
- Sounds from `tools/assetgen/src/bin/francci_redux_sounds.rs`.

Start options for testing:

| Option | Effect |
|---|---|
| `song=<id>` | The song the card opens on, on a first visit (its stage follows) |
| `short=<s>` | End the song early |
| `from=<s>` | Start the round's clock part-way in; the music still plays from its start |
| `quality=0..2` | Pin a quality tier |
| `sfxlog=1` | Log every sound, spoken line and card song preview, so captured clips can be given the game's sounds |
| `judgelog=1` | Log every hand stroke and its timing against the nearest move |

## Status

Experimental. Eight songs, both stages (each song has its own), three
paces (one per player), 1–2 players, set up on the shared Play Card.
Still to do: frame-rate measurements on the Snapdragon 855 phones, and a
check of the GENTLE judging with real players.

On the desktop, `DAD_AUTOPLAY=1 DAD_GAME=francci-redux` walks the card
and dances with bots (the start options go in `DAD_GAME_ARGS`).
