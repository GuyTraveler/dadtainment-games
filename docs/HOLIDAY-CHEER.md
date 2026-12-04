# Holiday Cheer

Four wintry mini-games in a snowy village at dusk, for one or two players (package `holiday-cheer`, title Holiday Cheer). The title's carousel picks the game (four cards, the card in the middle is the one; the core's ready check starts it):

| Mini-game | One player | Two players | About |
|---|---|---|---|
| **Snowball Fight** | full screen, against Flurry the penguin | versus, split screen: each behind their own fort | 2 1/2 minutes |
| **Sledding** | full screen | side by side on one hill; the screen splits if they drift apart | 2 minutes |
| **Tree Trimming** | full screen, the whole tree | together: each decorates their half | 1 1/2-3 minutes |
| **Snowman Builders** | full screen | one snowman each, side by side | 1 1/2-3 minutes |

- Crate: `game-modules/holiday-cheer` (Rust, WebAssembly, the 3D tier).
- Sounds and music: `tools/assetgen/src/bin/holiday_cheer_sounds.rs`, all synthesised in code (our own melodies; no samples, no licensed tunes).
- Voice: `say-lines.txt`, pre-rendered with Kokoro (`tools/tts` in DadTainment) into `assets/say/` (33 clips, 0.48 MB).
- Tests: `cargo test --release -p holiday-cheer` (49 tests, about 2-8 s).

## The look

Everything is built in code on the title screen (`art.rs`, `world.rs`, `shaders.rs`): nothing is loaded but the card art, and nothing is built during play.

- **A village square at dusk**: sixteen cottages round the square (plaster in cream, brick red, teal, rose, ochre and timber; snow deep on their roofs with rounded lips at the eaves, icicles, drifts at the walls, wreaths on the doors, shutters, frosty sills), fairy lights sagging along every front eave, six iron lamp posts with glowing lanterns and soft halos, a ring of pines and gentle hills beyond, and the big tree at the north end of the square.
- **The light**: the sun has just set. A low rose-gold light from the afterglow (the scene's only "sun"), a blue sky ambient, so snow is warm where it faces the glow and blue in its own shade; an indigo sky with a rose-amber band low in the west, faint stars and a small moon; blue-violet distance fog with the glow in it. The warmth comes from emissive windows, lanterns and bulbs that bloom. One or two real warm lamps hang over the stage being played (none on the lowest tier).
- **Snow that sparkles** (`SNOW`): a stochastic glint per small world cell, a tiny crystal facet with its own random normal that flashes when its mirror direction lines up with the light and the eye (after Zirr and Kaplanyan, "Real-time rendering of procedural multiscale materials", I3D 2016, reduced to one discrete scale). Glints fade with distance so none is smaller than a couple of pixels (no shimmer) and twinkle slowly (never a strobe). Wrap lighting and a blue scatter term give snow its translucent, blue shade.
- **Warm windows** (`WINDOW`): one emissive material for every window; each draws its own cosy room (a lamp glowing low, curtains drawn back with folds, mullions, frost in the corners, a slow candle flicker; some rooms dark).
- **Fairy lights** (`BULBS`): one instanced draw per string; each bulb picks its colour and twinkle from its own position. The big tree's lights come on from the bottom up as it's decorated.
- **Falling snow** (`FLAKES`): one static mesh of 1,800 quads moved entirely in the vertex shader, in a box that travels with whichever camera draws it, so split screen gets snow in both halves from one draw. Finales add more.
- **Puffs and sparkles**: two pools of instanced particles (120 puffs of snow, 96 gold sparkles), simulated on the CPU and sent as one instance update each, only while any are alive.
- **The players** are the engine's 3D avatars in the realistic finish (`AV3_PLAIN`, `AV3F_REALISTIC`), from behind, a subtle rim in their colour, no costumes; their clothes are their own (the core's player look). Opaque in the fight and on the hill; a little see-through while decorating (0.62) and building (0.72), so the tree and the snowmen show through.

## Snowball Fight (`fight.rs`)

Two snow-brick forts face each other across the south-west of the square (the forts 7.2 m apart, the players 9.2 m: the other side fills the view, the throw stays fair), set 5.5 m left of the big tree so the far fort stands in front of the cottages, clear of the tree's lights. Alone, the player stands behind the near fort, full screen, and Flurry the penguin (our own character: a round little penguin in a red bobble hat and a green scarf) plays from the far fort. Two players: split screen, Red's camera behind Red's fort on the left, Blue's behind Blue's on the right; each sees the other across the square (Red sees the big tree behind Blue, Blue sees the south cottages behind Red).

| Action | Move | Read with |
|---|---|---|
| **Aim** | turn the body (Splat Squad's aim) | the SDK's `Turning`, 2.2 m of aim at the other fort per full turn; the aim from 0.35 s before a wind-up is held through the throw (a pitch twists the torso) |
| **Throw** | an overhand throw: wind up by the head, fling | `Gesture::Throw`, or our own reader (a hand up beside the head, out to its own side, then down fast; body.rs) |
| **Duck** | squat behind the fort | `Gesture::Squat`; a snowball that would hit sails over ("What a dodge!") |
| **Make snowballs** | scoop: both hands low, lifted | `Gesture::Scoop`: three snowballs; an empty hand also gets one by itself after 3 s |
| **Move** | step along the fort | the avatar's follow (2.6 m across the picture), kept within the fort |

- A gentle pull: an aim within 1.1 m of the other player is drawn half the way to them. A snowball arriving within 0.5 m of someone standing is a hit.
- **Kind**: a hit is a soft poof of snow, a "snow hat" on the head for a few seconds, a giggle; Flurry spins round, plops down and flaps happily. Calls are positive only: "Great throw!", "Poof! Right on target!", "Snowtastic!", "What a dodge!", "Nice duck!", "Snow hat!", "Brrr, chilly!", "Snowballs ready!". A test (`every_word_is_kind`) keeps every word free of miss, lose, fail, ouch and the like.
- **Flurry reads clearly** from the player's end: a big friendly cartoon, 2.2x life size (about 2.5 m, roughly a third of the solo picture's height from its hat to its heap), standing on a heap of snow just behind its wall (higher than the wall, so its orange feet show), a matte mid-navy coat with a white belly patch on its front only, flippers held a little out, the orange beak and red bobble hat: a clear penguin, never a snowman. The phone's one warm stage lamp hangs over its fort. Between throws it crouches a little, peeking; a wind-up pops it up with a small hop to throw.
- **No zeros, ever.** The corner counts ("Red 3", "Flurry 2") are small, and each shows only from that side's first hit. The end cheers both: "Snow champions!", with a small muted detail under it: "Red 3, Blue 2" when both scored, a fun fact when only one did ("Flurry gave out 2 snow hats"), nothing when neither did. Never a winner or a loser named (`the_scores_never_show_a_zero`). Flurry hops and flaps at the end either way.
- **Flurry adapts** so a small child wins about half the time (`Ai`): its skill follows the score with a proportional part (each hit of lead takes 0.15 off at once) and an integral part (a lead held wears it down further over time), so the score stays close whoever plays. Skill sets how often it throws (every 7.5 s at the least skilful, 1.8 s at the most), how true (an aim error of 1.9 m down to 0.3 m) and how often it ducks a throw (4% to 60%).

| Bot (tests: `a_small_child_wins_about_half`, `older_children_and_grown_ups_still_get_a_close_game`) | Wins against Flurry | Flurry's biggest lead |
|---|---|---|
| A small child (throws every 3-6 s, aim error 1.1 m, ducks 10%, never scoops) | 45% | 4 |
| A child (every 2-4 s, 0.7 m, ducks 30%) | 46% | 3 |
| A big kid (every 1.6-2.8 s, 0.4 m, ducks 50%) | 69% | 2 |

- A round is 2 1/2 minutes (`ROUND_SECS`), with one or two players (`a_round_lasts_two_and_a_half_minutes_with_one_or_two`).
- Someone joining or leaving mid-round starts a fresh round at once (Flurry steps in or out).
- **The snowball is held in the hand**: it sits in the avatar's palm (the SDK's `attach3d_hand`, the Cartoon body's hand centre, not the wrist) through the wind-up, and the thrown one leaves from where the hand was (`ctx.avatar_hand`), the hand empty for 0.4 s before the next shows.

## Sledding (`sled.rs`)

A 600 m run down the hill north of the village: from the top through a snowy pine forest, winding gently, over little ramps, into a meadow and home to the edge of the square at dusk, the village's lights ahead.

| Action | Move |
|---|---|
| **Steer** | turn the body (the house rule: a body turn steers, not a lean): up to 4.2 m/s sideways, eased (0.3 s) |
| **Go faster** | crouch (squat): +55% |

- **Stars** (arcs across the track, lines down one side, over ramp landings) and **presents** to collect, counted together ("23 stars together").
- **Ramps** give a soft, small airtime ("Whee!").
- **Nothing crashes**: a heap of snow on the track slows the sled to 40% with a puff and a wobble; the banks push back softly; the speed never drops below 2 m/s.
- **Two players** ride side by side (Red on the left) with one camera behind both; the one behind gets a gentle tailwind (+15%), the one ahead a little less (-10%), so they mostly stay together. If they drift apart (more than 16 m), the screen splits, each half following its own sled (Skybound's `SplitView`: a sliding divider over 0.9 s, back together within 9 m, at least 2 s between changes). A test checks two bots riding together never split and two riding apart do.
- About 1:50 from the top to the village with one or two bots (`a_run_takes_two_to_three_minutes_with_one_or_two`); real players, steering for stars and crouching now and then, take a little longer.
- **Seated like a real sledder**: the engine's `AV3F_SIT | AV3F_SIT_HOLD` avatar flags put the hips on the sled's deck (the back half), the legs forward along it with the soles to the front, and the hands holding the sides; the upper body is still the player's, so the body turn shows. The rider pitches and wobbles with the sled.
- **The finish**: past the 600 m mark the sled glides on into the village and stops within 6 m (however fast it came: `RUN_OUT`), on top of the snow (the village's ground is kept under the run's snow there: it rose over the last stretch, and the sleds used to sink under it; `the_run_ends_gliding_to_a_stop_on_top_of_the_snow`), then the finish plays.
- The hill is built in nine stretches of 75 m (ground, near and far pines, what lies along the run), shown only from 15 m behind to 120 m ahead of the riders; the village (without its own ring of pines) shows for the last 120 m.

## Tree Trimming (`decor.rs`)

Calm, creative and satisfying. The players stand before the big tree; alone, the whole tree is theirs, and two each decorate their own half.

| Action | Move |
|---|---|
| **Pick up** | hold a hand over the box at your side (low, to the side, 0.4 s) |
| **Hang it** | reach: your hand's place in your own comfortable reach (waist to head height, arm's length either side) maps onto your part of the tree, shown by a glow in your colour; hold still a moment (0.55 s) |
| **The star** | both arms up together (everyone at once) |

- **Three stages**: the fairy lights (each coil lights more of the tree, bottom up), the baubles, then tinsel, candy canes and bells. Each stage ends with the tree glowing brighter, a sparkle running up it, and a line ("The tree is starting to glow!").
- **The finale**: the star floats down in front of the tree; both arms up together and it rises to the top, every light switches on and pulses, a magical glow, gold sparkles at the top, a flurry of snow and the warmest grade.
- **Within a child's reach**: nothing needs a hand above head height; the very top is the star, with both arms (never one arm raised alone). A resting hand by the hip does nothing.
- **Gentle help**: a decoration nobody picks up comes to the hand after 12 s, one held 11 s hangs itself in a free spot, the star goes up by itself after 22 s.
- Five decorations a stage alone, eight with two (four each): about 1:50 alone at a small child's pace, 1:35 for two (tests).

## Snowman Builders (`snowman.rs`)

Each player builds their own snowman, side by side (alone, one); at the end they come alive together.

| Step | Move | What happens |
|---|---|---|
| Roll the base, the middle, the head | busy hands low in front: circling (stir), pushing, rubbing | the snowball rolls to and fro and grows |
| Lift the middle, then the head | scoop: both hands low, lifted | it hops up onto the snowman |
| Face | a hand to the sparkle by its face (about chin height) | coal eyes, a coal smile and the carrot nose |
| Buttons | a hand to the sparkle on its tummy | three coal buttons |
| Scarf | a big hug | the scarf wraps round (red for Red, blue for Blue) |
| Stick arms | both arms out wide | its arms pop out |
| Hat | a hand to the sparkle over its head (head height) | the top hat |
| Wake up | both arms up, everyone together | the snowmen come alive: they hop, sway, blink, nod and wave a stick arm |

- Rolling is read from how busily the hands move low in front (over a 0.4 TL/s jitter floor), plus the SDK's `Stir`, `Scrub`, `Towel` and `Stroke`, so any rolling motion counts; standing still rolls nothing (tested on the corpus).
- **Gentle help**: a snowball rolls a little by itself once no rolling has come for 9 s; any other step does itself after 13 s; they wake by themselves after 20 s. A child who does nothing still gets a snowman (tested).
- About 1:30 at a small child's pace (tests).

## Controls and the house rules

- **One clear move per action**, from the reliable end of the SDK's gesture battery (docs/GESTURES.md): squat (100%), arms up (99%), hug (99%), scoop (90%), arms wide (84%), body turn. The overhand throw is the SDK's weakest (51%), so `body.rs` adds its own reader and either counts: **96% in good light and 100% in low light** on the corpus at phone scale (sizes 40-120 px, jitter 1-3 px), with no throws from standing, swaying, fidgeting, talking, touching the face or hands on hips (tests).
- **A body turn steers and aims**; nothing is a lean.
- **Within a child's reach**: decorations map from waist to head height; the snowman's sparkles are at chest, chin and head height in front; the forts are 0.65 m tall (below a small child's chest).
- **No salute-like poses**: nothing asks for one straight arm raised forward-up. Raising arms is always both together (the star, waking the snowmen).
- **A sparing voice** (2026-11-18: canned lines played back to back are what make a game's voice annoying; common.rs `Talk`): the voice speaks at the start, at a rare standout (the first hit, the first dodge, the first present, a new stage when it has been quiet), at the real calls (scoop when empty, the star, wake the snowmen) and at the finish. In-play lines come at least 22 s after any line, no two lines within 5 s (a key line waits its turn), and no line twice in a round; routine hits, stars and decorations have their sounds and pop-up words only. A fight round says 4-5 lines, a sled run 3 (`a_round_speaks_only_a_handful_of_lines_well_apart`, `a_run_speaks_only_a_handful_of_lines_well_apart`).
- **Positive only**: no misses, no losing, no ranks; players named by colour (Red, Blue), never numbers. The tests check every spoken and shown line.
- **Screen**: solo is always full screen; two players are each centred in their own half (tree, snowmen); split screen only for the versus fight and for sleds that drift apart.
- **Patient joining**: the core's seats and ready check; a player joining mid-game is laid out at once (the fight starts a fresh round; the sled appears beside the other; the tree and snowmen give the newcomer their own half).
- **Visual stability**: cameras ease, never shake; calls scale in and fade (no flashes); glints and lights twinkle slowly.

## Code map

| File | What |
|---|---|
| `lib.rs` | Screens (title carousel, countdown, play, end with the core's choice), seats and layout, speech, music, the quality governor, start options |
| `body.rs` | The players' moves from the pose (turn, squat, throw, scoop, arms up and wide, hug, hands, rolling); the corpus tests; a test poser |
| `fight.rs` | The snowball fight: rules (`Sim`), Flurry (`Ai`), bots, the stage (forts, Flurry, snowballs, snow hats, aim marks, calls) |
| `sled.rs` | The course, riders and bots, the split screen, the hill's stretches |
| `decor.rs` | Tree trimming: the reach mapping, picking and hanging, stages, the star |
| `snowman.rs` | Snowman building: steps, rolling, stacking, dressing, waking |
| `world.rs` | The village, sky, light, snow, fairy lights, particle pools, the piece registry for the budget |
| `art.rs` | Every prop's mesh (cottages, pines, the tree and its decorations, snowman parts, forts, Flurry, sleds, presents, ramps) |
| `mesh.rs` | The mesh kit (lathe, sweep, torus, star, displacement, baked snow and occlusion in vertex colours) |
| `shaders.rs` | The WGSL: snow, sky, windows, bulbs, halos, falling snow, puffs |
| `quality.rs` | Tiers and the governor |
| `budget.rs` | The per-view triangle budget test |
| `common.rs` | Randomness, easing, cameras, pop-up calls, the desktop bots' reach |

## Phone budget (`quality.rs`, `budget.rs`)

| Tier | 3D scale | MSAA | Moon/sun shadow | Real lamps | Snowflakes | Glints reach | Hill forest | Bloom |
|---|---|---|---|---|---|---|---|---|
| high (desktop start) | engine default | 4 | 1 cascade, 40 m | 2 | 100% | 22 m | 100% | 0.26 |
| medium | 0.6 | 2 | none | 2 | 80% | 16 m | 90% | 0.24 |
| **low (phone start; the cap while split)** | 0.55 | 1 | none | 1 | 60% | 12 m | 75% | 0.22 |
| lowest | 0.5 | 1 | none | 0 | 40% | 8 m | 55% | 0.2 |

- The governor is the other 3D games': it steps down when `ctx.frame_load()` averages above 0.5 over 3 s (after a 4 s settle) and never steps up; warm goes to Low at once, hot to Lowest; split screen caps it at Low (the scene is drawn twice). `quality=0..3` pins a tier.
- **Real-time shadows are off on every phone tier**; occlusion and settled snow are baked into vertex colours. Point lights: at most one on the phone's Low (two on medium), none on Lowest. All other light is emissive (windows, lanterns, bulbs, the star) and blooms.
- **Triangles in view**, tested for every mini-game's camera, each half of a split, and the hill every 10 m in a shared and both split views (`every_view_of_every_mini_game_fits_the_phone_budget`); budget 100,000 scene triangles per view, the engine's avatars on top (counted at an allowance of 12,000 each):

| View | Scene triangles | + avatars |
|---|---|---|
| Title | 62.8k | 86.8k |
| Fight alone | 73.3k | 85.3k |
| Fight split, Red's half / Blue's half | 62.3k / 44.4k | 86.3k / 68.4k |
| Tree trimming (and its finale) | 61.5k | 85.5k |
| Snowmen (and alive) | 71.3k | 95.3k |
| Sledding, worst view on the hill (490 m, the village coming into view) | 76.1k | 100.1k |

The heaviest parts: the hill's stretches (about 11k each, three in view), the cottages (about 1.8k each), the village's pines (35k, in eight groups that cull separately), the decorations and the falling snow (3.6k).

- Draw calls: the village is about 40 (16 cottages, the windows in one, eave lights, lamps, 16 pine groups, the tree, its lights and decorations), plus the mini-game's props (the fight about 30, the hill about 10 per stretch shown) and the shared sky, snow, puffs and sparkles.
- **Not measured on a phone yet.**

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `game=fight\|sled\|tree\|snowman` | The carousel starts on that game |
| `skip=1` | Straight into it (no title) |
| `quality=0..3` | Pins a tier |
| `stats=1` | Logs the game, tier, frame load and split every 10 s |
| `stay=1` | Autoplay stays on the end (else it goes on to the next game) |
| `apart=<m>` | The sled bots ride apart (one crouching, one not): the split screen |
| `at=<m>` | The sleds start that far down the hill |
| `stage=1..3` | The tree starts with that many stages hung |
| `step=<n>` | The snowmen start at that step (0 the base .. 10 ready) |
| `round=<s>` | A shorter snowball round (pictures of the end) |
| `card=1` | Key art: no words, no speech |

Desktop check: `DAD_GAME=holiday-cheer DAD_AUTOPLAY=1|2 DAD_GAME_ARGS="game=..."`, with `DAD_SCREENSHOT` and `DAD_SCREENSHOT_AT`. Autoplay plays all four in turn.

## Card art

- `assets/cards/<game>.jpg` (892 x 480; `fight`, `sled`, `tree`, `snowman`) are the carousel's key art, drawn on its cards with the SDK's `spawn_image` under a dark band with the game's name and line. Each is the game's own frame, wordless: `DAD_GAME=holiday-cheer DAD_AUTOPLAY=1|2 DAD_WINDOW=1600x900 DAD_NO_TEXT=1 DAD_GAME_ARGS="game=<game> card=1 ..."` (the fight alone at 24 s; two sledders at 150 m; the lit tree with two, `stage=3`; the snowmen alive with two, `step=10`), cropped to the card's shape clear of the engine's chip and seat spots, lightly graded (contrast 1.05, colour 1.06).
- `assets/card.jpg` (1088 x 512, the launcher's card; it prints the title) is the lit tree with two players from a 2400 x 1350 frame, cropped the same way.
- The game sits on the **Party** shelf with no engine change: the launcher puts packages it doesn't list there, with their own `card.jpg`.

## Test results

`cargo test --release -p holiday-cheer`: 49 passed.

| Area | Result |
|---|---|
| Throw (corpus, phone scale, 54 takes a light) | 96% good light, 100% low light; no throws from 6 kinds of standing about |
| Squat, scoop, arms up, arms wide, hug | 100% each (good light); scoop and duck never from standing about |
| Rolling | stir 98%, towel 100%, scrub 100%; standing, swaying or clasped hands 0% |
| Reaching (test poser at 40-90 px torso, 2-3 px jitter) | picks up from the box and hangs on the tree every time |
| Flurry's fairness | small child 45%, child 46%, big kid 69%; Flurry's lead never over 4 |
| Snowball round | 150 s with one or two; a child who never scoops still throws 20+ times |
| Sledding | 108-112 s with one or two bots; 55-58 stars, 7 presents; never under 2 m/s; split only when apart |
| Tree | bots 47-72 s, a small child's pace 94 s (two) and 113 s (alone) |
| Snowmen | bots 45 s, a small child's pace 91 s; a child who does nothing still gets a snowman |
| Budget | every view under 100k scene triangles (worst 76k, the hill near the village) |
| Words | every spoken and shown line kind; players by colour; `say-lines.txt` lists every spoken line |

## Open, for the phone

- **Frame cost on the S10e (Adreno 640) and S21 FE at Low**: the snow shader's glints over most of the picture, the window shader, the falling snow's overdraw (additive quads), the split fight (two views), the hill's forests. Budgeted and tiered, not measured.
- **The throw** with real children: our wind-up-and-fling reader and the SDK's, together, on real phone keypoints (the corpus says 96-100%); the aim gain (2.2 m per full turn) and the pull towards the other player.
- **Rolling** on real hands: the jitter floor (0.4 TL/s) against a small child's gentle rolling.
- **The reach mapping** for the tree: whether waist-to-head height and arm's length feel right for a 3-year-old and a grown-up alike; the hover times (0.4 s pick, 0.55 s hang).
- **Flurry's fairness** with real children (the bots say about half).
- **Speech**: the pre-rendered clips' loudness against the music.
- **The avatars from behind** at 0.62 and 0.72 alpha with the tree and the snowmen beyond.
