# Sky Show

A fireworks game: a calm, creative "paint the night sky" toy for the whole family (package `sky-show`, title Sky Show). The family stands at the end of a wooden jetty on a still bay at night, and every move they make sends a firework up from their own barge out on the water. It bursts on the music's beat, in key, lights the town and the clouds, and shines in the water. A show lasts about two and a half minutes and ends in a grand finale that everyone builds together.

- Crate: `game-modules/sky-show`.
- Sounds and music: `tools/assetgen/src/bin/sky_show_sounds.rs`.
- Tests: `cargo test -p sky-show` runs 50 tests.

## How it plays

| Move | Body | Firework |
|---|---|---|
| Launch | Both arms down, then thrown up together above the head | A shell: peonies and chrysanthemums in turn, in the player's colour with a gold or silver heart |
| Aim | Turn the body on the spot (not a lean) | Where it bursts: left, middle or right of the player's barge. A soft dashed ring in the player's colour shows where the next one will go |
| Circle | Both arms swept out wide and up overhead (a big circle) | A ring, tipped a little this way or that |
| Clap | A clap in front of the chest | Crackles: stars that pop and fizz at the end |
| Jump | A jump in place | Comets: seven fanned out from the barge with glittering tails, each splitting in four |
| Spring | Crouch down low, then spring up (with a jump, or by throwing the arms up) | The giant golden willow, the biggest firework, its trails hanging down |

- **Joining** is the core's ready check: raise a hand. One raised hand never launches anything (both arms are needed).
- **Pause** is the core's hands-on-head pose. No move is held, and a launch needs the hands well above the head and fast, so the pause pose stays on all the time.
- **No salute-like poses.** Every arm move uses both arms. Nothing on screen or in a demo raises a single arm. The bots' avatars thrust both arms up, or clap.

### Combos

- **Together:** two players launching within 0.9 s burst on the same beat, and a heart in both their colours follows a beat later ("Together! A heart!").
- **A chain:** launches in quick succession (anyone's, under 2.4 s apart) build a chain. Every third launch from the fourth sends a fan of five little bursts sweeping low across the water on the half-beats.
- **One action, one firework:** a jump with the arms thrown up is one firework, not two. A move read twice within 0.45 s is the same firework, and a bigger one upgrades the shell still climbing (a launch, then a spring, is the giant one).

### The show's arc

1. **Open sky** (115 s): launch anything. A gentle guide under the top bar suggests what to try next, per player in their half (alone: in the middle): launch, aim, circle, clap, jump, spring, then the combo (together for two, a chain alone). It moves on when they try it (with a little praise) or after 13 s.
2. **Grand finale!** (20 s): "Launch everything!" Every launch is echoed a beat later from another barge, and each one builds the finale. The full music is all the way up.
3. **The finale** (14 s): a cascade of 16 to 40 shells (as many as the family built), quickening towards the end, closing with three giant willows across the sky and a heart in both colours (alone: a big ring).
4. **Afterglow** (5 s), then **"What a show!"**: the fireworks the family lit, how many kinds, the hearts, the chain, the finale, and each player's own count in their colour (never compared). Two choices side by side: SHOW AGAIN and NEXT PLACE. After 45 s it returns to the title.

If nobody launches for 9 s, the show sends a little gold one up from far across the water itself (not counted), so the sky is never empty. Nothing can fail.

## Players: one or two

`max_players` is 2, like the other shared-world 3D games. Why not four:
- Each player has a launch barge and an aim range. With two, each has a half of the sky (about 145 m of it); with four, each would have a narrow strip, and the aims would overlap.
- The players' avatars stand at the end of the jetty, each centred in their half. Four would crowd the bottom of the picture and hide the water.
- Big arm circles need room between players.

| Case | Layout |
|---|---|
| Alone | One barge in the middle, the aim reaching across the whole sky; the avatar in the middle. No second barge, guide or half. |
| Two | Red's barge on the left, Blue's on the right; each avatar centred in its half; each guide line in its half with a dot in its colour. |
| Joining mid-show | The newcomer's barge appears at once and the first one moves to its half (the shells in the air fly on). |

Players are told apart by colour only: their fireworks, their barge lamps, their aim rings, their avatars' rims and their counts.

## Flow

1. **Title.** Take a seat, choose the place on the carousel (three places), and try the moves: the title is a warm-up show that counts nothing. Raise a hand to start.
2. **Countdown** (3.2 s). The turn reader is calibrated here, with everyone facing the TV.
3. **The show.** About two and a half minutes (154 s).
4. **End.** "What a show!" (no photo, no camera cut-outs: the players' engine 3D avatars are on, `PLAYER_CARD` off).

## Reading the body (`gesture.rs`)

Every measure is in the player's own torso lengths (TL), smoothed lightly (35 ms) against the phone's jitter.

| Move | Rule |
|---|---|
| **Launch** | Both wrists more than 0.5 TL below the shoulders, then both more than 0.7 TL above them within 0.6 s. Holding them up does nothing more; they come down again before the next. A slow stretch (3 s) never launches. |
| **Circle** | The wrists more than 2.0 TL apart near shoulder height (the arms out to the sides), then both above the head within 1.6 s. A launch goes up in front, the wrists about a shoulder apart, so it never looks wide. |
| **Clap** | The wrists over 0.75 TL apart, then within 0.3 TL inside 0.5 s, in front of the chest, the hands not rising (a launch with the hands together passes the chest on its way up). |
| **Jump** | Lily Hop's: the hips more than 0.17 TL above standing and the shoulders more than 0.6 of that. |
| **Spring** | Lily Hop's leap: a crouch (hips and shoulders 0.24 TL down) held 0.22 s charges it for 1.2 s; a quick rise (0.08 TL at 0.9 TL/s), or a launch or circle, then springs. |
| **One action** | A second move within 0.45 s of the first is the same action, unless it springs. |
| **Aim** | The SDK's `Turning`, one per seat (calibrated at the countdown), smoothed over 0.2 s, read only while the body is calm and the hands are down; held through every move. |

The tests drive the reader with a 3D body whose arms are posed by elevation and plane (out to the side, or forward), turned, crouched and lifted, projected flat with the far side faint. The poses include a grown-up near the camera and a small child far away, with 0.03 TL jitter and visibility noise at 27 fps. The cases:
- standing for 30 s does nothing;
- arms down then up launches once (fast or slower, child or grown-up), half-way up still launches, and repeated launches count once each;
- one arm raised (a join, a wave overhead, a salute-like arm forward and up) never launches;
- hands on the head, or a slow stretch, never launch;
- a big circle is a circle, and arms held out wide do nothing;
- a clap crackles, and a launch with the hands together doesn't clap;
- a jump is comets, and a crouch then spring is the giant one;
- crouch then throw the arms up is one spring;
- jumping with the arms up is one move;
- marching and waving do nothing;
- turning aims both ways and holds through a launch, and facing the TV aims ahead;
- a lost body lets the crouch go.

## Rules (`show.rs`, `music.rs`)

- **`show.rs`**: kinds, colours, the barges and aims, the pool of 16 shells (a shell still climbing is never replaced while a finished one exists), merging and upgrading, together, chains, the arc, the finale, the idle launch, the counts, the bots (`Autopilot`) and the guide.
- **`music.rs`**: 90 bpm, a 16-bar loop in D major, one chord a bar. A shell bursts on the first beat after its shortest climb (1.5-1.9 s). Each burst rings chimes from the bar's chord: one tone by height for shells, an arpeggio for a ring, the chord for a heart, a run for comets, two high tones for crackles, the two lowest for the willow. At most four chimes start together, each quieter the more there are, under a running level ceiling. The full stem fades in as the family launches (four launches in about 8 s fill it) and is all the way up for the finale.
- **Tests:**
  - a launch bursts on a beat, where it was aimed, in its colour;
  - every move has its own firework, and the giant one is bigger;
  - alone the barge is centred; two each have a half and their aims stay on their side;
  - one action read twice is one firework, and a spring upgrades a launch;
  - launching together bursts on one beat, and a heart bursts between them;
  - a chain of quick launches sends a fan, and a pause breaks it;
  - the pool never replaces a shell still climbing;
  - a whole show, alone and as a pair with bots, runs its phases in order, ends on time, has a finale of 20+ bursts, sees all six kinds and counts every firework once;
  - a quiet sky gets a little one that nobody is counted for;
  - the title counts nothing;
  - the guide suggests what is left to try, then the combo;
  - every chord is in D major and every chime the game can ask for is in the package;
  - every voice plays chord tones, higher bursts sing higher;
  - bursts land on the beat, the mixer keeps a busy sky musical, and the music gets fuller as the family launches.

## The look

Everything is built in code on the title screen (`art.rs`), with WGSL in `shaders.rs`.

- **Fireworks** are stateless GPU particles. Each shell is one static mesh of camera-facing quads: its flash, the 28 sparks its climb sheds, its smoke puffs and its stars (110-260 by tier). The `SHELL` vertex shader flies every quad from the shell's params and the clock alone: the climb slowing as it rises with a little wobble, then each star under gravity, wind and air drag in closed form (the velocity relaxing towards the drift). The CPU sends a shell's params once, at its launch (again only if it changes). Each star is a capsule from where it was a moment ago to where it is, so it streaks; the tail end takes a different colour (chrysanthemums trail gold, willows trail embers). Stars start white-hot, fade to embers, glitter, or crackle. Peonies and chrysanthemums are even spheres of stars (a Fibonacci sphere) with an inner sphere of a second colour; rings and hearts lie in a plane facing the audience. No star is ever thinner than about 1.5 pixels (thinner would twinkle), keeping its light as it widens. Additive, HDR, with bloom.
- **The bursts' light.** The last four bursts (position, time, colour, strength) light the clouds, the water, the shores, the trees and the town from their shaders: bright for a moment, then fading, with a longer afterglow on the clouds. The ambient light takes a little of their colour, which lights the avatars.
- **Smoke** drifts off on the breeze from every burst, lit in its colour at first, then faint grey in the moonlight.
- **The water.** A mirror view (`VIEW_MIRROR` at y = 0) reflects the sky, the shores, the town, its lamps, the jetty and the fireworks. The ripples smear it into columns, as lights on water are. A second, steeper set of wave slopes makes the moon's glitter path and each burst's glitter on the water beneath it (these stay at the lowest tier, where the mirror is off).
- **The sky.** A gradient, the moon with its halo and faint maria, the Milky Way with dark lanes, twinkling stars, a warm glow of town light low down, and a thin cloud deck lit by the moon and by the bursts.
- **The places** (chosen on the title's carousel):

| Place | Look |
|---|---|
| **Moonlit Lake** | A village of coloured houses and its white church on the far shore, rowing boats, cabins round the bay, wooded hills, far mountains |
| **Harbour Lights** | Tall coloured houses shoulder to shoulder along the quay and rows up the hill, a church with a green copper spire, sailboats with mast lights, a breakwater and its lighthouse, the harbour mouth's red light, a warm glow of town light in the sky |
| **Mountain Lake** | Pines down to the water, chalets and a lakeside hotel, snowy peaks behind, a sky full of stars and the Milky Way |

- **The shores** are a fan of ground round the camera, fine at the water and coarse at the mountains, its heights a plain function shared with the trees and the town (`place.rs`, tested). Windows are lit warm from the town shader (some dark), with lamps along the shore.
- **The jetty** is wooden boards, posts and a low rail, with two warm lanterns (real point lights) on posts at the end. The players' avatars stand behind the rail, seen from behind, their rims in their colours.
- **Visual stability.** The camera never moves. The aim ring follows calmly. The flashes are soft, short and local (no full-screen flash), and the bloom stays natural.

## Phone budget (`quality.rs`)

| Tier | 3D scale | MSAA | Mirror | Stars a shell | Smoke a shell | Trees |
|---|---|---|---|---|---|---|
| high (desktop start) | engine default | 4 | 0.5 | 260 | 8 | all |
| medium | 0.6 | 2 | 0.4 | 200 | 6 | 75% |
| **low (phone start)** | 0.55 | 1 | 0.33 | 150 | 4 | 55% |
| lowest | 0.5 | 1 | off (glitter only) | 110 | 2 | 40% |

- The governor is Lily Hop's: it steps down when `ctx.frame_load()` averages above 0.5 over 3 s, after a 4 s settle, and never steps up. Heat steps down at once: warm goes to Low, hot to Lowest. `quality=0..3` pins a tier.
- Nothing is built during play; a place's shores, trees and town are rebuilt only on the title or between shows.
- No shadows (the moon casts none, the lanterns neither).
- A shell costs one draw (two with the mirror), its vertex work is flat, and idle shells are hidden. Sixteen at most.
- **Not measured on a phone yet.** On the desktop the frame load stays at 0.00.

## Sounds

`tools/assetgen/src/bin/sky_show_sounds.rs` synthesises every sound from code (nothing sampled, nothing recorded):

| Group | Sounds |
|---|---|
| Music | `music_calm.ogg` (a warm pad and a celesta) and `music_full.ogg` (soft drums, a plucked bass, strings, a bell line): 90 bpm, 16 bars, D major, looping seamlessly, started together |
| Chimes | `chime_<midi>.ogg`: a bell-like celesta for every D major note from D4 to D6 |
| Fireworks | soft low booms (`boom`, `boom_big`), a soft rising whoosh (`launch`), the comets' sizzle (`comet`), quiet popping (`crackle`), the willow's long soft hiss (`willow`) |
| Moments | a warm chord for a heart (`together`), a sparkling run for a chain (`chain`), the finale's swell (`swell`) |

The booms are soft and low on purpose: a family's living room, young ears. The core supplies the go, beep, cheer and fanfare.

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `place=lake\|harbour\|mountains` | The place the carousel starts on. |
| `quality=0..3` | Pins a tier. |
| `stats=1` | Logs the tier, frame load, phase, fireworks, shells up and music level every 2 s, plus the screen changes. |
| `skip=<secs>` | Starts the show that far in (`skip=133`: just before the finale). |
| `title=<secs>` | How long the desktop's bots wait on the title (default 3). |
| `bot=launch,circle,...` | The desktop's bots make only these moves, in turn (for screenshots of one kind). |

Desktop check: `DAD_GAME=sky-show DAD_AUTOPLAY=1|2` with `DAD_SCREENSHOT` and `DAD_SCREENSHOT_AT`.

## Launcher card

`assets/card.jpg` (1088 x 512) is the game's own rendering: Red and Blue on the jetty from behind, their peonies and a heart in both colours over the harbour town, all shining in the water (captured with `place=harbour bot=launch` and two bots). It was captured with `DAD_WINDOW=2560x1440 DAD_NO_TEXT=1` and graded lightly, so the card shows the game as it plays. `src/launcher.rs` `KNOWN` places the card after Lily Hop. `CardArt::SkyShow` in `src/home.rs` is a procedural fallback for the browser build.

## Open, for the phone

- **The arm thresholds** (launch 0.5 TL down to 0.7 TL up within 0.6 s; circle 2.0 TL wide) are tuned on synthetic poses with phone-scale jitter. They need a living-room check with a small child, particularly how high small children throw their arms and how wide they circle; `stats=1` logs the fireworks.
- **Real frame cost on the S21 FE** at Low, with the mirror view and a busy finale (16 shells, all additive).
- **The music's sync on the phone**: the bursts are on the game's beat clock, which starts with the music; Android's audio start latency could put the backing a little behind the chimes.
- **Loudness** of the booms and chimes against the backing on a TV.
