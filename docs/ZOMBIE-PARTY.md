# Phantasma: Wake the Fiesta

A family celebration with friendly spooky creatures. The package is `zombie-party` (kept for compatibility); the title is **Phantasma**. One or two players are the party starters: they turn to light sleepy friends, wake each one with a move, and the band they wake builds a song and a procession. The round ends with the players leading everyone they woke in that procession, and with a curtain call.

On the title the players pick a place on a carousel. There are five, and all play the same loop ("Wake the Fiesta"); each brings its own figures, setting, song, gift, surprises, signature move, procession and giant leader:

| Place | Who | Song (five stems) | Gift | Signature move | Procession | Giant leader |
|---|---|---|---|---|---|---|
| **Day of the Dead** | Skeletons in a colonial plaza at dusk | A son in the mariachi style: guitarrón, vihuela, big drum, violins, trumpets | Marigolds | None (the first place: the plain moves) | The parade round the kiosk | Mojigangas: a catrina and a catrín, by turns |
| **Monster Ball** | Friendly monsters in a castle ballroom | A waltz in G: double bass, harp, timpani, violins, horns | A red rose | **Freeze:** the band stops; hold still like a statue | The grand promenade round the last salon | The patchwork host (the giant himself) |
| **Mummies** | Mummies in a torch-lit tomb | A dance on D in the hijaz mode: oud, harp, frame drums, fiddles, horns | A golden scarab | **The wall's pose:** arms out wide, held | The walk to the great door | A giant pharaoh puppet in a striped nemes |
| **Ghosts** | Warm, glowing ghosts in a moonlit manor garden | A lullaby in F: cello, harp, chimes, violins, flutes | A moonflower | **Hide and seek:** turn right away, then back | The lantern walk round the glass gazebo | A giant friendly ghost puppet |
| **Zombies** | The party zombie (round head, sleepy eyes, party hat) on a dusk town square | A street-band tune in C: tuba, banjo, drums, saxophones, trombones | A cupcake | **The groove:** dance the chicken wings | The conga line round the bandstand | A giant tuba-player puppet |

- **Crate:** `game-modules/zombie-party`.
- **Tests:** `cargo test -p zombie-party`. Two more are ignored: the stem generator and the camera-rig search.
- **House rules:**
  - positive only (no misses, no scores to compare);
  - players by colour (Red, Blue);
  - one or two players, solo full screen;
  - no salute-like pose;
  - respectful to every tradition (the Day of the Dead's catrinas and mojigangas, Egypt's pharaoh).

## A round (about 2:40–3:00)

**Three spots, then the procession, then the curtain call.**

### A spot (`wake.rs`)

Six to eight sleepers doze round the spot (one more with two players), in one of **five shuffled layouts per spot** (a different one each round).

- **Choosing a sleeper:** each player has a lantern in their colour, a glow from their feet to a disc under the sleeper it lights.
  - **Turning the body** sweeps it (calm and damped, never a lean; a child who doesn't turn still has the nearest one lit).
  - The lit sleeper stirs. Rest on it a moment and it gets up, comes to its player (to one side, never behind their figure), and asks for its move with a bubble and a chip.
- **The moves:**
  - a high five on its side;
  - three stomps;
  - a catch (it tosses the place's gift: cup your hands);
  - arms wide, then a hug (one a spot, later on);
  - from the second spot on, the place's signature move.
- **Each wake stays:**
  - a musician brings in its part of the song (all five stems play as one loop, each as loud as its musicians awake);
  - a lights sleeper lights the place (string lights, chandeliers, windows);
  - a candles sleeper lights the place's candles (the ofrendas' candles, the sconces, the torches, the lanterns, the windows), spot by spot.
- **One surprise a round,** at a changing spot, marked with a gold star chip:
  - **a trio:** wake one and all three wake;
  - **a guest of honour:** a hug lights every candle;
  - **a bell, gong or chime:** stomps light the whole spot.

  Each place names its own.
- **A spot ends by progress, not a clock.** When its band is woken, the **Big Sleeper** comes: the place's giant leader. Each player has their own short combo of the moves so far, at once. Then the camera glides on and the band walks along. Nobody is ever woken *for* the players: an unwoken sleeper dozes on, content, and joins the procession.
- **Help for small children** (never shown): the longer since a player's last wake, the sooner the lantern chooses; either hand counts for a high five and two stomps do; the guide's spark comes earlier. After a long while the nearest sleeper comes by itself.

### The procession

The players lead everyone woken in the round (so its size is the round's) once round the place's ring.

- **Leading it:** marching in place moves it on, and turning steers its head towards sleepy friends sitting by the way (passing near wakes them, and they join). Both arms up together bursts petals, confetti, ribbons, sparkles or streamers.
- **Its form:** the band follows two by two (the zombies: single file, a conga).
- **The ending:** after a while it sets its own gentle pace, so it always ends gracefully.

### The cameras

All of these are tested every metre of every route (plaza and square, Ball, tomb, garden), solo and 2P, steering both ways.

- **The chase:** high behind the players and to one side. They're at least ¼ of the height, Red on the left, with the band's first rows low in the picture beside and under them, never covering them. Indoors it sits inside the smaller ring and inside the walls; the tomb asks 30%.
- **The look-back** (3 s on each burst and each friend gathered; at most one per 9 s): a crane up behind the players, looking along the whole column. The players stay in the picture and keep their sides.
- **Bounds:** every procession camera stays inside the place (`cam_bounds`): inside the walls, short of the manor's front, inside the park.
- **Nothing stays near the lens:** within 3 m of a procession camera there's nothing that can't hide. Nearer pieces hide in every state (`world.rs` `Near`):
  - the park's arch and ofrendas (from 4.8 m), benches, trees, lamps and their halos;
  - the last salon's pilasters, columns, chandeliers and bats;
  - the tomb's columns, torches, sarcophagi and steles;
  - the gazebo's sides;
  - a Big Sleeper the camera passes.

### The curtain call

On arrival the band gathers in staggered rows of nine behind the players. The players step out in front, in the middle, and everyone faces the camera and cheers.

- **Where:** outdoors just outside the ring; indoors just ahead of where the players stopped, facing back the way they came.
- **The swing** to it (2.2 s, eased) moves the camera and its aim together, by way of a point a little further back. Every frame keeps the players whole and at least three of the band in shot (tested).
- **The final frame:** players at least 30% of the height, centred, at least eight of the band wholly in shot (tested).

Then the end card: one line for the round ("Our fiesta: 26 friends, 4 instruments, and the petals flew!") and each player's own moment in their colour, never compared.

## The giants (`fiesta.rs`)

All the puppets are 2.95 m tall, carried by a dancer hidden inside, with arms that swing loosely. Asleep they slump and nod; carried along they bob; awake they stand tall and sway.

| Giant | Look |
|---|---|
| **Catrina** | Painted calavera, wide hat heaped with marigolds, rebozo, flounced gown. |
| **Catrín** | Moustache, frock coat, top hat with a marigold band. |
| **Pharaoh** | Golden smiling face, nemes with lappets, broad collar, pleated linen. |
| **Ghost** | Round smiling face, sheet in soft folds, a crown of glowing flowers. |
| **Tuba player** | The party zombie's green head and party hat, a red bandsman's coat, its tuba held low beside it. |

Tests: every giant is the Big Sleeper's size; nothing (hat, headdress, instrument) covers a giant's face; the giant faces within 60° of the camera when it asks.

## The music (`stems.rs`)

- **Made in Rust:** each place's song is generated as five WAV parts of one loop by an ignored test (`cargo test -p zombie-party make_stems -- --ignored`, written to `target/stems/`).
- **Encoded:** the parts are encoded to Ogg Vorbis for the package (`ffmpeg -c:a libvorbis -q:a 4`), as in Beat Dojo.
- **Tested:** each place's five parts are one loop, sample-exact (each file's last granule position).
- The parts start together, silent, and rise as their musicians wake.
- **The procession and the end** play the whole band.
- **The freeze** stops the band while someone holds still.

## Reading the body (`gesture.rs`)

Every measure is in the player's own torso lengths (TL). Joints get a 50 ms low-pass for the slaps; the dance measures use 120 ms positions and a 350 ms average, so the phone's jitter (0.03 TL a frame) never reads as dancing.

| Gesture | Rule |
|---|---|
| High five | The wrist from its shoulder: out -0.15..1.4 TL, up -0.35..0.6 TL. It counts once held 0.2 s in the zone, or on leaving it (not over the top) after 0.05 s. A hand that carries on up over the head never counts: no move rewards a straight arm raised. |
| Low five | The wrist 0.34..1.6 TL out from its shoulder, -0.65..0.4 TL from the hips' height. Resting, swinging and hands-on-hips stay outside it. |
| Double | Both wrists within 0.95 TL of the middle, -0.45..0.5 TL from the shoulders, at least 0.35 TL apart, held 0.25 s. |
| Hug | Both wrists more than 0.95 TL out (wide), then within 0.6 TL of each other or crossed, in front, within 2.2 s. |
| Dance | Wiggly arms: the wrists' speed against the shoulders, with the hands up off the hips. Hip shake: the hips against the shoulders (or the whole body swaying, counted at 60%). Chicken wings: the elbows' up-and-down with the hands tucked by the chest. |
| Both arms up (the finales) | Both wrists 0.55 TL below the shoulders for 0.12 s arms it for 1 s; both then 0.15 TL above the shoulders, at least 0.6 TL apart (never hands on the head), rising faster than 1.4 TL/s. |
| Stomp | A knee rises 0.22 TL above where it rests, then comes back down (each one counts). |
| Clap | The wrists 0.9 TL apart, then within 0.9 s closer than 0.32 TL, in front of the body. |
| Freeze | Stillness (0..1): one minus the strongest of the dance measures, the hands' speed over its jitter floor (0.45..0.9 TL/s), the hips' (0.3..0.55) and the elbows' flapping (0.5..0.9); after the music stops, above 0.65 for 1.5 s answers. The phone's jitter alone reads still. |
| Twist | The turn past 0.4 one way, then past 0.4 the other way (each swing counts). |
| Pull | Both hands forward together (the double's zone), then within 1.4 s both down at the tummy. |
| Arms out | Both arms out wide at about shoulder height, held 0.45 s (the wall's poses take it and the double in turn). |
| Catch | Both wrists within 0.3 TL of each other, centred (0.6 TL), 0.75 TL below to 0.15 TL above the shoulders (the chest, above where hands rest clasped), held 0.3 s; the hat must have arrived (1.3 s). Resting, hands on the hips, one hand, a double high five or hands on the head never catch. |
| Mirror | Each wrist from its own shoulder in TL (the dance measures' 120 ms positions), eased again 0.1 s: the crew's and the ghost mirror's arms, reached with the elbow always bent 60 degrees or more. |
| Turn | The SDK's `Turning` per seat, calibrated at the countdown, smoothed again over 0.15 s; read only while the hands are below the shoulders. |

Zones have a margin to leave (no flicker), a move on the same hand counts again after 0.5 s, and a new stage waits for a hand already held in a zone to leave it.


The places' signature moves use these:
- **Freeze:** stillness above 0.65 for 1.5 s after the band stops.
- **The wall's pose:** arms out, held.
- **Hide and seek:** the turn past 0.65 to the ghost's side, then back within 0.3 of the middle.
- **The groove:** the chicken-wings dance measure above 0.5 for 2 s.

## Players

- **One or two players** (`max_players` 2), by colour.
- **One player** stands in the middle, full screen.
- **Two players** stand each in the middle of their half, with a top line each over their half.
- **Joining or leaving mid-spot** lays the lanes out again.
- **Bots:** `demo=1|2` seats bots without bodies. They play whole rounds (the phone's test mode); the end card replays after 8 s.

## Phone budget (`quality.rs`)

- **The phone starts at Low:**
  - render scale 0.43;
  - two glows per material, one per figure;
  - no reflection view where there are no puddles.
- **Lowest:** scale 0.38, one glow.
- **The governor** steps down on load, on heat (warm → Low, hot → Lowest), and on a phone averaging under 27 fps for 3 s. A pinned `quality=N` never changes.
- **Measured on the S10e:** the Day of the Dead holds 30 fps cool. The other four places aren't measured yet.

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `creature=<name>` | Starts with that place (`skeletons`, `monsters`, `mummies`, `ghosts`, `zombies`). |
| `demo=1\|2` | In-game bots play whole rounds with nobody in front of the camera. |
| `quality=0..3` | Pins a tier (2 is Low). |
| `stats=1` | Logs the tier, the frame load, the spot, the count, the stems and the procession every 2 s. |
| `spot=0..2`, `awake=1`, `card=1`, `closeup=1` | Pictures. |
| `zlook=0..4` | The zombies' look, desktop pictures only. A phone always uses 0, the party zombie. |

**Desktop check:** `DAD_GAME=zombie-party DAD_AUTOPLAY=1|2` with `DAD_SCREENSHOT` and `DAD_SCREENSHOT_AT`.

## Launcher card and the creatures' cards

`assets/card.jpg` and `assets/cards/<creature>.jpg` are from before "Wake the Fiesta". They're to be re-rendered once the game's look is final.

## Open

- **A living-room test** with an adult and a small child: the lantern turn, every move, and the signature moves.
- **Phone numbers** for every place on the S10e and the S21 FE, cool and hot.
- **The five songs** heard on a TV.
- **Should-fixes:** chains beyond the trio, the "two at once" wake, remembered unlocks per family profile, varied giants in every place.
