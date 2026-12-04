# Splat Squad: design note

**Splat Squad** is a 1–2 player co-op motion game on the 3D tier (docs/SDK3D.md in DadTainment). The squad throws paint balloons at a place gone grey, and it gets its colour back. There are four places: the Town Square, Sunny Harbour, Playground Park and the Castle Courtyard. The look is Comic Graffiti.

## The playtest that shaped this version

In play, a round took too long for one or two players, the throws mostly went straight, there was only one place, and the birds added nothing. So:
- **Aim with the body:** turning the torso aims the throw across the whole place, as in Lily Hop and Mech City, with an aim ring and arc in the player's colour.
- **Length:** a level takes about two minutes, with one player or two. The amount to paint scales to the squad. Splats are bigger. The goal is always reachable, and the rest floods with colour at the end.
- **Three new places,** picked on the title's carousel.
- **No birds.**

## Play

| Move | Body | Read as |
|---|---|---|
| Aim | Turn the body on the spot (not a lean) | The SDK's `Turning`, one per seat, calibrated as the countdown starts and when a player sits down (`aim.rs`). Facing the TV aims at the middle of the main building. A quarter turn (about 25°) reaches its corners, and a full turn (50°) the buildings either side: 1.15 radians of aim per unit of turn. The aim is held through a throw: a pitch twists the torso, so while an arm is wound up the aim is the one from 0.35 s before the wind-up, until 0.5 s after. |
| Throw | A natural overhand pitch with either hand: wind up with the hand by the head, then throw at the screen. Sidearm works, and so does a straight-down chop (it has to be quicker) | Wind-up: the wrist well above the shoulder (or a little above it with the elbow up), or, sidearm, the arm out to the side at shoulder height. Whip: within half a second the wrist comes at least about a forearm's length from there, fast, down from the head and in across the body to in front of the shoulder (or, sidearm, in past the shoulder). The whip's speed → power → how far: a soft lob lands on the plaza, a big throw reaches the walls and climbs them. Where the hand lets go no longer aims (the body does). Not throws: a raised hand put down again, waving, clapping. Body units: the shoulder width, or ¾ of the torso if more, so children and grown-ups throw alike (`gesture.rs`). |
| Paint wave | Both hands at the chest, then pushed straight out | The camera sees the arms foreshorten: the wrists end up in front of the shoulders. The wave rolls the way the player faces. |

- **The aim indicator:** a ring the size of a splat, in the player's colour with ink rims, sits where the paint would land. A dotted arc runs from the hand to it. The ring follows the aim smoothly (0.12 s), shows each player's own typical throw strength, and stays still while a throw is held. It is drawn over the town (`assets/mark.wgsl`, no depth test), so a wall's relief or a tree never hides it. It shows on the title, in the countdown and in play.
- **Aim assist** (`aim::resolve`): the throw is pulled towards the nearest grey within 0.24 radians of the aim, 80% of the way in direction and 55% in strength. "Grey" means mostly grey 1 m blocks of the parts that count, which a throw can actually reach (not under a building, not behind a wall). When nothing grey is that way, the throw goes where it's aimed.
- Paint is endless: each player's tap keeps their bucket full (2026-11-12).
- Players are told apart by colour, never by number. Feedback is positive only: no misses, no ranks.
- A lone player stands in the middle of the plaza; a pair stand side by side, Red on the left and Blue on the right, each in the middle of their own half.

## The places (`level.rs`)

Every place is built in the same frame: the players on the plaza at z = 4, a main building facing them at z = −8, one building either side, a background. So the camera, the throws, the aim and the timings work alike everywhere. Each has six landmarks that wake when their part is painted: the colour floods into them, flowers bloom, and moving parts start moving. The camera (lib.rs `CAM_POS`) stands at (0, 3.8, 10.2) looking at (0, 3.5, −8) since 2026-11-23 (it was (0, 3.4, 9) and (0, 3.6, −8), which cut the painters off at the chest): the painters show from the shins up.

| Place | Main building | Either side | What wakes |
|---|---|---|---|
| Town Square | The town hall | The bakery, the café | The hall's flower boxes, the fountain (it flows), the bakery, the café, the trees, the party flags |
| Sunny Harbour (`harbour.rs`) | A blue timber boathouse with barn doors, lifebuoys and a fish sign | A red net loft with a hoist and a hanging crate; a yellow ice-cream hut with a giant cone on its roof | The boathouse, the two moored fishing boats (they bob and rock; their sides take paint), the loft, the hut, the lighthouse across the basin (its beams appear and turn), the flags |
| Playground Park (`park.rs`) | A wooden play fort with two towers, a gate and a slide | A climbing wall with bright holds; an ice-cream kiosk | The fort (its flags climb the towers' poles), the merry-go-round (it spins), the climbing wall, the kiosk, the swings (they swing), the party flags |
| Castle Courtyard (`castle.rs`) | The keep, between two round towers, its gate behind a portcullis | The half-timbered stables; the feast hall with its shields | The keep (the portcullis rises), the fountain (it flows), the stables, the feast hall, the towers' flags (they climb), the pennants |

- Moving parts (`town::Mover`) are their own nodes in the town's material, so they turn grey→colour like everything else. Their motion grows with their landmark's wake: spin, swing, bob or rise. The lighthouse's beams appear from nothing.
- A landmark with a region wakes when its region is 40–55% in colour. A landmark without one wakes at a share of the way to the goal. Every landmark wakes by 85% of the way at the latest, so a corner nobody aims at still comes alive.
- Only what a throw can reach counts for the meter: the fronts facing the players and the plaza in front of them, from 1 m ahead of their feet back to the main building (`Town::plaza_part`). The town hall's sides and the ground behind the players no longer count. Those made the old 92% target unreachable.
- **Picking a place:** the title's carousel (four cards: 3+ options). The card in the middle is the place, and the start is the core's ready check, as in Lily Hop. A place is built when its card settles, on the title. The meshes are reused from place to place (`SplatSquad::mesh`: the engine can't free a mesh), and the last place's extra coverage regions are blanked. `level=square|harbour|park|castle` starts on one.
- **Card art:** `assets/cards/<level>.jpg`, each the place's own frame after a round, in colour with the squad's paint, captured wordless (`DAD_NO_TEXT=1`) from the desktop build and cropped to 512 × 270. Harbour and castle were recaptured on 2026-11-23 with two painters, from the new camera: `DAD_AUTOPLAY=2 DAD_WINDOW=2560x1440 DAD_NO_TEXT=1 DAD_CLEAN=1 DAD_GAME_ARGS="level=<place> stay=1 card=1"`, a results frame (about 170 s), cropped 2560 × 1350 from y 90 and scaled to 512 × 270.

## Flow and pace (`pace.rs`)

1. **Title.** Pick the place. Seats open. Players can already aim and throw: the paint is cleared at the start.
2. **Countdown** (3.6 s). Each painter's facing becomes their straight ahead.
3. **Playing**, at most 3 minutes (the last minute is golden: mega balloons). The squad paints its share of the place: **60% for one player, 78% for two** (Playground Park asks 10% more: its walls are smaller). Then the **finale**: the colour floods out over everything from the middle of the plaza (2.6 s, town.wgsl param 10), every landmark wakes, and "The whole harbour is in colour!" (and so on).
4. **Results** over the place they painted (no end-of-game photo, 2026-11-12). The cheer, the place's name and how much they painted as a small detail, each player's splats and waves. Everyone raises a hand to play again, or the core's game-over choice.

- A splat's paint is 1.45 m across its radius (it was 1.25 m), and a mega balloon's 1.9 m. The colour comes back 1.4 × that far around it. That's less spread than before, which had made the colour race far beyond the paint, but nearly every throw now lands on grey.
- The meter shows the way to the goal (0–100%), never a zero.
- Start options for tests and screenshots: `stats=1` (the meter and the engine-versus-model coverage in the log every 10 s), `aim=<-1..1>` (autoplay painters hold that turn), `stay=1` (autoplay stays on the results), `card=1` (the results without their panel, for the card art).

### Timings

Autoplay painters play like children (`pace::Bot`): they turn towards some grey (65%) or anywhere, throw every 1.6–3 s with power 0.35–0.95, and send a wave every sixth move.

`pace::tests::every_level_takes_two_to_three_minutes_for_one_or_two_painters` plays whole rounds of every place with one and two bots, without an engine: `greys.rs` draws every restore tile with the engine's splat brush and its coverage rule. It checks that a round reaches its goal in 105–165 s on average, never running out of time.

| Place | 1 player (test, mean of 3) | 2 players (test) | 1 player (desktop engine) | 2 players (desktop engine) |
|---|---|---|---|---|
| Town Square | 138 s | 138 s | 135 s | 142 s |
| Sunny Harbour | 135 s | 135 s | 141 s | 135 s |
| Playground Park | 128 s | 131 s | 123 s | 147 s |
| Castle Courtyard | 128 s | 124 s | 120 s | 117 s |

Add the 3.6 s countdown and the 4.2 s finale: a level is about 2:05–2:40. On the desktop, the engine's own coverage and the game's copy agreed to within 0.002 every time.

## Engine use

| Feature | Ops |
|---|---|
| Town material | `MATERIAL_SHADER` with `assets/town.wgsl`. One shader draws everything: grey→colour restore, the finale's flood, paint with relief, wet gloss and the glowing colour front, three flat light bands, halftone shade, and ink on paint edges, colour rims and silhouettes. The sky uses the same shader without fog. |
| Aim marks | `MATERIAL_SHADER` with `assets/mark.wgsl` (unlit, no depth test, one per player colour). The ring is one mesh with ink rims in its vertex colours; the arc is 9 instanced dots. |
| Paint | One `PAINT_TARGET` of 2048² for the players' paint, with one coverage channel per player. One of 1024² for the restore field. (The unused 256×512 photo targets are gone.) The engine doesn't clip stamps to a region, so every stamp is kept inside its surface's rectangle plus a 64-texel gutter. The colour that spreads from an impact is laid down as small tiles, never as one big disc. |
| Meter and landmarks | A `PAINT_REGION` per surface on both atlases, plus the place's parts of the ground: the reachable plaza (counts for the meter), the fountain's patch, the merry-go-round's and the swings'. |
| Players | `AVATAR3D` in the `PAINTER` style, `BEHIND` view, comic finish (`AV3F_COMIC`), placed with `AVATAR3D_PLACE`. The balloon in the hand uses `ATTACH3D` to the wrist. |
| Effects | Droplets and fountain water use `INSTANCES3D` (one draw per colour). Balloons, waves and the moving parts are 3D nodes. The comic sound words are 2D text projected from 3D. |

## Phone budget (proposal round 2: about 120k triangles a frame at 720p)

The plan is enforced for every place by `level::tests::every_level_fits_the_phone_budget`: under 100k static triangles (moving parts included), under 25k of ink hull, under 8k of flowers, and the background's low-detail version under half of the full one. The quality tiers are unchanged: the cheaper tiers swap in the low-detail background and thin out the ink.

| Place | Static (moving parts) | Ink hull | Flowers |
|---|---|---|---|
| Town Square | 70k (—) | 11k | 6.9k |
| Sunny Harbour | 40k (0.5k) | 4.9k | 1.6k |
| Playground Park | 46k (0.6k) | 10.5k | 3.0k |
| Castle Courtyard | 33k (0.4k) | 7.3k | 2.1k |

The trims that got the town there:
- Tile courses are a stepped pair of quads per course, not bevelled strips.
- Small chamfers (under 2 cm) are plain boxes.
- Shutter slats are plain boxes.
- AO cells are 1.6 m instead of 0.9 m.
- The ink hull covers only building shells, roofs, trees, the fountain, lamps and umbrellas.
- The houses get panelled shutters, not louvred ones.
- Flower heads are single round blooms.

Other costs:
- **Draw calls:** about 6 chunks + 6 hulls + sky + up to 6 flower groups + 5 drop groups + moving parts (up to 4) + taps, balloons and 2 aim marks ≈ 50.
- **Paint memory:** 16 + 4 MiB of atlases on the GPU, plus the engine's CPU copies.
- **Start-up and switching places:** the AO is baked 2,500 vertices a frame after a place is built (about 25 frames), so no frame freezes. A place shows without AO for that half second.
- **The aim assist** scans the grey blocks (about 600) per player per frame for the ring, and once per throw.

## Depends on the engine or the phone

- **Phone checks:**
  - The aim with real children and the phone's keypoints: the gain (a 50° turn reaches the side buildings), the hold through a pitch, and whether 0.24 radians of assist feels forgiving without feeling steered.
  - The ring over the town with no depth test (it draws over a foreground tree or an avatar when they overlap).
  - The time to build a place when a card settles on the title.
  - The moving parts' motion on the 30 fps phone.
- **Screenshots and tuning:**
  - the toon band thresholds (param 0.y)
  - the paint relief strength
  - the gutter size against the engine's real stamp sizes
- **Phone timing:**
  - the AO bake slice
  - CPU stamp rasterisation (a burst is about 3 splats plus about 60 restore tiles over 2.4 s, plus drips at 20 Hz)
  - the 70k-triangle town at 720p
