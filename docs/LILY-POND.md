# Lily Hop

A frog game for a small child (package `lily-pond`, title Lily Hop). The brief: a frog and lily pads, simple enough for the youngest players. Each player is a little crowned frog in their colour, hopping across a pond of lily pads to the frog family's home lily. It plays alone or as a pair, in about two to three minutes a pond.

- Crate: `game-modules/lily-pond`.
- Sounds: `tools/assetgen/src/bin/lily_pond_sounds.rs`.
- Tests: `cargo test -p lily-pond` runs 53 tests.

## How it plays

| Move | Body | What happens |
|---|---|---|
| Aim | Turn the body on the spot (not a lean) | The pad the frog would land on lights up with a dashed ring in the frog's colour, and a dotted arc runs to it. The frog turns to face it. Facing the TV aims straight ahead. |
| Hop | Jump in place | The frog hops to the lit pad in the next row (up to 5 m). |
| Big leap | Crouch down low, then jump | The frog leaps two rows on, or over wide water (up to 8.3 m), through any fireflies on the way. While the crouch is held, the ring and arc turn gold and the frog squashes down with the player. |
| Croak | Clap in front of the chest | The frog puffs its throat and says "rib-bit". It's just for fun. |

- **Joining** is the core's ready check: raise a hand.
- **Pause** is the core's hands-on-head pose. No move in the game asks for the hands on the head, so the pause pose stays on all the time.
- **No salute-like poses.** No move needs one arm raised, and nothing on screen asks for a pose.

### What a pond holds

- **Buds** sit on most pads. Landing on one opens it into a water lily in the frog's colour, so the pond fills with the family's colours behind them.
- **Choices.** Rows hold one, two or three pads, about 35 degrees apart. Every choice has a bud on a side pad, so turning is always worth it.
- **Wide water** comes two or three times a pond, with a golden lotus beyond it. The prompt says "Wide water! Crouch down low... then jump BIG!", and the dragonfly hovers over the lotus.
- **Splashes.** A hop into open water, or one too short for wide water, is a splash: a playful plop, ripples and bubbles, "Splash! Swim, little frog!" The frog bobs up, swims to the pad and climbs on, and the bud there still blooms. It is never a miss.
- **Meeting lilies** are big lilies across both lanes, three a pond. They bloom into a golden lotus when every frog is on one. Alone, a frog's meeting lily blooms as soon as it lands.
- **Fireflies** come out on the evening ponds. They hover over pads (caught by landing there) and over wide water along a big leap's arc. Caught fireflies fly to the frog and circle it.
- **Home** is the family's giant lily at the far bank: a big frog and three froglets, all with crowns, and a golden lotus that opens when everyone is home.

### The three ponds

The ponds are chosen on the title's carousel (three options).

| Pond | Look | Its twist |
|---|---|---|
| **Sunny Pond** | A golden afternoon, the sun low ahead, soft clouds | The basics: buds, choices, wide water |
| **Sunset Creek** | Orange and pink, the sun on the horizon, long reflections | Pads in the middle stretch drift slowly on a current, and fireflies appear in the second half |
| **Firefly Night** | A storybook night: moon, stars, glowing flowers | Fireflies everywhere |

Each pond has 27-28 rows and is about 100 m long, with three meeting lilies and two or three stretches of wide water. The rows are the same every time, while the buds, the fireflies and each pad's small wiggles change from round to round.

### Nobody gets stuck, nobody loses

- **No fail states.** There are no misses, no timer, and no scores comparing players. A splash is a swim.
- **Forgiving aim.** The pad nearest the aim within 36 degrees is the target. The target only changes when another pad is clearly nearer the aim (7 degrees), so a wobble never flickers it.
- **The guide leads.**
  - A dragonfly with a soft teal glow hovers over the pad that the frog furthest behind should hop to next.
  - If nobody jumps for 14 s, the frog hops on by itself toward that pad. That drops to 8 s while the other frog waits on a meeting lily.
  - The prompt names what to do: "Jump to hop!", "Turn your body to choose a lily pad", "Wide water!...", "Blue, hop to the big lily!".
- **Together, not apart.**
  - A frog three rows behind the other gets helper leaps: every jump becomes a big leap, with a chime.
  - Meeting lilies hold the frog in front: a jump there is a happy hop on the spot.
  - The camera follows the frog furthest back, so nobody leaves the picture.
- **The count is shared.** The headline is "N flowers" (with fireflies on the evening ponds). Each frog's own count shows in its colour, and the counts are never compared.

## Players: one or two

`max_players` is 2. Why not four:
- The pond is one shared view from behind the frogs. With a lane each, two frogs sit centred in their own halves, and each lane still offers two pads a row at big-target sizes (1 m radius pads, 2.7 m apart).
- Three or four lanes would halve that. The pads and frogs would shrink on screen for a small child, and the aim arcs would cross.
- It matches Skybound and Mech City, the other shared-world 3D games.

The layout follows the house rules:

| Case | Layout |
|---|---|
| Alone | The whole pond, centred, with three pads a row in the wider rows. No second lane or empty half. |
| Two | Red's lane on the left and Blue's on the right (left to right by seat), each centred in its half. They meet on the big lilies. |
| Joining mid-pond | The newcomer takes the free lane beside the other frog's row. On a solo pond they share the other frog's pads, sitting side by side, until the next pond lays out for two (the 7f.5a rule). |
| Leaving | The frog goes. A frog waiting for it on a meeting lily blooms the lily at once. |

Players are told apart by colour only: the frog, its rim, its aim ring, its blooms, its HUD dot and its count.

## Flow

1. **Title.** Take a seat and choose the pond on the carousel (the card in the middle is the pond). The frogs are already on their start pads: turning turns them, crouching squashes them, and a jump is a hop on the spot. Raise a hand to start.
2. **Countdown** (3.6 s). The turn reader is calibrated here, with everyone facing the TV.
3. **The hop.** About two to three minutes. The bots finish within 50-130 s (a test asserts it); a small child takes 3-4 s a hop, which makes it 2-3 minutes.
4. **Home** (6 s). The camera swings round to the home lily, where the family bounces for joy and the frogs croak.
5. **End.** Over the home lily: "What a hop!", the flowers, the fireflies, the golden lilies, and each frog's flowers in its colour. Two choices side by side: HOP AGAIN and NEXT POND. After 45 s it returns to the title.

There is no photo at the end (a house rule: no "take a photo" moment in any game). The players' 3D avatars (`AVATAR3D`) are switched on, so the core's 2D avatars stay hidden, but they wait out of sight under the pond. The camera cut-outs (`PLAYER_CARD`) stay off.

## Reading the body (`gesture.rs`)

Every measure is in the player's own torso lengths (TL), and the hips and shoulders get a short low-pass (35 ms) against the phone's jitter.

| Gesture | Rule |
|---|---|
| **Hop** | The hips rise more than 0.17 TL above standing and the shoulders more than 0.6 of that. A stretch, a shrug or arms up move the shoulders only. A march bobs about 0.03 TL. |
| **Crouch** | The hips and shoulders both drop more than 0.24 TL (a bow drops only the shoulders). Held 0.22 s, it charges a big leap, which stays charged for 1.2 s after rising. A crouch, a stand, then a jump still leaps. |
| **Spring** | From a charged crouch, a rise of 0.08 TL rising faster than 0.9 TL/s is enough. Small children barely leave the floor. Standing up slowly never jumps. |
| **Re-arm** | After a jump, the hips come back within 0.08 TL of standing, and 0.4 s pass, before the next jump counts. |
| **Baseline** | It follows standing (1.2 s). A stance held 3 s off it becomes the new baseline, such as after stepping nearer the camera. |
| **Turn** | Read by the SDK's `Turning`, one per seat (calibrated at the countdown), smoothed again over 0.2 s. Mapped -1..1 to ±60 degrees. It is read only while standing calmly, and held through a crouch and a jump, because a squat tips the torso and the turn reader would misread it. A turned body's far shoulder and hip are faint; they still count. |
| **Clap** | The wrists more than 0.75 TL apart, then within 0.3 TL inside 0.5 s, in front of the chest (below the shoulders plus 0.45 TL, so hands on the head never croak). |

The tests drive the reader with a 3D body that is turned, crouched and lifted, projected flat. The camera loses joints as they go behind the body. The poses include a grown-up near the camera and a small child far away, with 0.03 TL jitter and visibility noise at 27 fps. The cases:
- standing for 30 s does nothing;
- a jump is one hop, a child's 0.2 TL jump included, and a tiny bounce isn't;
- crouch and spring is a leap, and so is crouch, stand, then jump;
- standing up slowly doesn't jump;
- a countermovement dip is still a hop;
- marching, shrugging and stretching never hop;
- repeated jumps count once each;
- stepping nearer settles;
- claps croak, and hands on the head don't;
- turning aims both ways and holds through the crouch;
- facing the TV aims ahead;
- a lost body lets the crouch go.

## Rules (`pond.rs`, `frog.rs`)

- **`pond.rs`** builds each pond from a row plan.
  - Rows are spaced so that neighbouring pads never touch, even with the big lilies.
  - It places the lanes, buds, golden lotuses, drift, fireflies (including along each lane's leap over wide water), and small decorative pads clear of the course (over 60 a pond).
  - The banks are a fixed function per pond, which the terrain and the water shader share.
- **`frog.rs`** holds the frogs' phases: sit, air (an arc), splash, swim and climb.
  - Targeting has the cone and the hysteresis. A big leap never passes a meeting lily, and the drift is predicted at landing.
  - It also covers meeting, helping, joining, leaving, skipping ahead, and the `Autopilot` for bots.
- **Tests:**
  - every pad is reachable by a hop from the row before, and every wide water by a leap and never by a hop, at the worst of the drifts;
  - lanes keep apart and pads never overlap;
  - every choice has a side bud;
  - the turn picks left, middle and right, and the lit pad holds through a wobble;
  - a hop over wide water splashes, swims and still blooms, and a big leap clears it;
  - a big leap flies through the fireflies, goes two rows on, and stops at a meeting lily;
  - two frogs meet and bloom together, and their lanes never cross;
  - a frog left behind gets helper leaps, and an idle frog is led on;
  - a creek frog rides its drifting pad;
  - late joiners take the free lane or share;
  - the bots finish every pond, alone and as a pair.

## The look

Everything is built in code on the title screen (`art.rs`), with WGSL in `shaders.rs`.

- **Water.**
  - A mirror view (`VIEW_MIRROR` at y = 0, on its own render layer) reflects the sky, banks, willows, reeds, flowers, frogs, family and dragonfly.
  - It is blended by Fresnel over a deep green body that lightens in the shallows near the analytic bank line.
  - Slow ripples come from the engine's noise, with up to 8 spreading rings from landings and splashes, plus a ring now and then from a fish or a water bug.
  - The sun or moon glints on it.
  - At the lowest tier the mirror is off and the water reflects the sky's colours.
- **Lily pads** are one instanced draw. Each is a notched, gently domed disc with an up-turned red-brown lip, radial veins and a waxy mottle. Each bobs and tips its own way in the vertex shader. A pad dips 2 cm when a frog lands (it never sinks below the water) and rings spread from it.
- **Flowers.**
  - Buds, golden buds and blooms are instanced, with one slot per pad in each group.
  - A bud blooms by shrinking while the bloom opens, with a little overshoot and a burst of petals in the frog's colour.
  - Petals run from a cream base to the frog's colour, with light through them from behind; at night they glow softly.
  - Meeting lilies and home bloom into a large golden lotus.
- **Frogs** are four nodes each: the body (with big glossy eyes, a smile, rosy cheeks and a little gold crown), two back legs, and a throat.
  - They squash as the player crouches and stretch their legs back in the air.
  - They pitch up on take-off and down on landing.
  - They paddle when they swim and puff the throat to croak.
  - They breathe while sitting.
  - Each has a rich version of its player's colour, soft spots, a cream belly, and a Fresnel rim in a lighter tint.
- **Family:** the same frog, green, one big and three small.
- **Dragonfly:** a teal-and-blue body with a smooth tail, big eyes and iridescent see-through wings. It moves on a calm spring and hovers side-on.
- **Banks.**
  - Terrain is one grid, finer near the water, with grass, dry patches, wet earth at the edge and tiny flowers in the meadow.
  - Weeping willows by the water have 64 swaying strands each.
  - There are round trees, boulders, a tree line all round, reeds and cattails at the water's edge, and grass tufts.
  - All of it sways in a breeze by the wind weight in the vertex alpha, with sunlight through the leaves.
- **Sky:** a gradient, the sun's warm glow and disc (or the moon), drifting clouds, and stars at night.
- **Motes:** pollen floats in the golden light, and fireflies at night. They are stateless and wrap round the camera.
- **Visual stability.**
  - The camera follows on a 0.6 s ease toward where each frog is headed, never the arc itself.
  - The guide's wings flutter softly, and the aim's target is held through wobbles.
  - Bursts are short and soft, and there is no camera shake.

## Phone budget (`quality.rs`)

| Tier | 3D scale | MSAA | Sun shadow | Mirror | Plants | Motes |
|---|---|---|---|---|---|---|
| high (desktop start) | engine default | 4 | 1 cascade, 30 m | 0.5 | all | 90 |
| medium | 0.6 | 2 | 1 cascade, 22 m | 0.4 | 75% | 60 |
| **low (phone start)** | 0.55 | 1 | none | 0.33 | 55% | 40 |
| lowest | 0.5 | 1 | none | off (sky colours) | 40% | 24 |

- The governor is Mech City's and Skybound's: it steps down when `ctx.frame_load()` averages above 0.5 over 3 s, after a 4 s settle, and never steps up.
- Heat steps down at once: warm goes to Low, hot to Lowest.
- `quality=0..3` pins a tier.
- Nothing is built during play. The course's groups are rebuilt only between rounds.
- **Not measured on a phone yet.** The mirror view draws only the reflected layer (sky, banks, trees, reeds, flowers, frogs). On the desktop the frame load stays at 0.00.

## Sounds

`tools/assetgen/src/bin/lily_pond_sounds.rs` synthesises every sound from code, so nothing is sampled:

| Group | Sounds |
|---|---|
| Moves | a springy hop, a rising "wheee" leap, a wet plip for landing, a playful splash with bubbles |
| Rewards | a harp-like bloom, a warm chord for together, a firefly twinkle |
| Characters | the "rib-bit" croak, a marimba run for home, the guide's chime |
| Loops | a pond ambience (lapping water, birdsong, breeze), a night one (crickets, far-off frogs), a gentle kalimba music loop in G major |

The core supplies the go, beep, cheer and fanfare.

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `pond=sunny\|creek\|night` | The pond the carousel starts on. |
| `quality=0..3` | Pins a tier. |
| `stats=1` | Logs the tier, frame load, blooms, fireflies and rows every 2 s, plus the screen changes. |
| `skip=<row>` | Starts the frogs further along (`skip=26` reaches home). |
| `splash=1` | The bots hop into wide water instead of leaping, to see the splash and the swim. |

Desktop check: `DAD_GAME=lily-pond DAD_AUTOPLAY=1|2` with `DAD_SCREENSHOT` and `DAD_SCREENSHOT_AT`.

## Launcher card

`assets/card.jpg` (1088 x 512) is the game's own rendering: Red and Blue on their pads at golden hour, their aim rings lit, blooms in their colours, and the dragonfly. It was captured with `DAD_WINDOW=2560x1440 DAD_NO_TEXT=1` and graded lightly, so the card shows the game as it plays. `src/launcher.rs` `KNOWN` places the card after Mech City. `CardArt::LilyHop` in `src/home.rs` is a procedural fallback for the browser build.

## Open, for the phone

- **The jump thresholds** (0.17 TL, and the spring from a crouch) are tuned on synthetic poses with phone-scale jitter. They need a living-room check with a small child; the `stats=1` log shows the rows hopped.
- **Real frame cost on the S21 FE** at Low, with the mirror view.
