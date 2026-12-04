# Mech City

One or two players walk giant mechs through an old city and make it over together. The mechs knock down the grey condemned blocks, the lot is cleared, and a bright new building rises in its place. It was built from an earlier prototype, to a brief of up to two players walking around a city as giant mechs, where every collision has an effect.

- Crate: `game-modules/mech-city`.
- Sounds: `tools/assetgen/src/bin/mech_city_sounds.rs`.
- Tests: `cargo test -p mech-city` runs 85 tests.

## How it plays

- **Players:** 1–2 (`max_players` 2, `zones` true).
  - A lone pilot always gets the whole screen and the shared camera behind and above the mech (never a split).
  - Two pilots side by side share the one camera, full screen; it frames both, looking across the line between them as they drift apart. **The screen splits only when they're apart** (since 2026-11-28; before, two pilots were always split):
    - It splits past 42 m apart and merges again within 28 m, at most once every 2.5 s, so it never flickers (`SplitView`, Skybound's split pattern).
    - The divider (slim and dark with a gold line, over the 3D and under the HUD) slides in from the right edge over 1 s, while each half eases from the shared view to its own (`CAMERA3D_VIEW` rects).
    - Split: the first seat (Red) on the left half, the second (Blue) on the right, each with their own chase camera behind their own mech, so each can roam without the other's camera pulling them back.
    - While the divider slides there are no words in the middle (the shared prompt hides, and a cheer showing goes as it starts). Once it has settled in the middle, each half has its own prompt line and its own cheers ("Together!", "Knocked it down!", "Up goes a new one!"), centred in it; the counts sit in the top-left corner and the clock in the top-right.
    - Each camera turns with its own mech slowly (0.9 s), and shakes with the stomps and slams like the shared one.
  - **No rooftop in the way:** a building standing between a camera and a mech, or right round the camera (its roof just under or beside it), turns see-through: it steps over about 0.3 s through three faded copies of its material (a fixed 4x4 screen-space dither keeping 55 %, then 22 %, then none of it: at the last step it is gone from the picture, its shadow kept), and back when it's clear. A building already faded stays so until it is 1.5 m clear of the way, and a fade changes direction at most every 0.6 s, so nothing flickers at the edge of a view. Only buildings in the way fade, and only those faded copies carry the `discard`; the building a mech is punching never fades. So the cameras never climb over buildings: the chase height stays steady (a pilot's own split camera still rises over the other mech). The grand rebuild and the results look on from high over a street crossing near the pilots (never over a rooftop), drifting slowly along the street.
  - **Two mechs never pass into each other:** their centres stay 11 m apart (a mech's full span, arms included). Only the one walking is held back, so nothing jitters.
  - **The mill and its silo:** in their half-minute, a pilot within about 60 m of the grain silo or the old mill, still standing, has it framed in their half too (the camera's aim drawn to it at 7 m, the camera a little higher), so both halves show what they punch together.
  - The title, the grand rebuild and the results use the one shared camera, full screen. If one pilot leaves, the screen is whole again at once.
  - On an older core (no `FLAG_SPLIT3D`) two pilots always share the one camera.
  - Players are told apart by colour: Red and Blue trim, plus a Fresnel rim in their colour.
  - The pilot rides on their mech's shoulder as the engine's sculpted avatar, mirroring them.
- **Controls** (`gesture.rs`). All thresholds are in torso lengths, measured against the player's own neutral.
  - **Walk:** march in place. This is Lost Temple's cadence reader, copied as is because its thresholds were validated on the S21 FE playtest.
  - **Turn:** turn the body on the spot, as in Lost Temple. A lean does nothing.
    - It is read by the SDK's `Turning`, one per seat (docs/PLATFORM.md in DadTainment).
    - It is calibrated when the round starts, a moment after everyone raised a hand facing the TV.
    - It uses the helper's dead zone, then is damped again over 0.3 s. The mech turns at a rate proportional to the turn, at most about 50° a second.
  - **Kick:** one foot thrust fast toward the camera (it rises near the knee's height) or out to the side.
    - A marching step never does this: the foot stays under the knee, about 0.85 TL below the hips.
    - With the ankles cropped, the knee alone counts: faster than a step, and up to hip height or out wide.
    - A hop (both legs at once) is not a kick, and there is a cooldown per leg.
    - The mech's own leg swings out the same way, mirrored. It hits the ground floor of the building it reaches (7.5 m ahead, or 7 m to that side) and knocks over every prop within 4.5 m of the foot.
  - **Punch or swing:** one wrist moving fast (above 2.4 TL/s, filtered) at or above shoulder height or well out to the side.
    - Arms pumping while marching stay low and close, so they never punch. This is tested with heavy jitter.
    - There is a cooldown per arm.
  - **Slam:** both wrists above the head (never one arm), then both below the shoulders within 0.9 s.
  - **Stomp:** comes from the walking cadence. Each step of the stride clock is a foot coming down, which knocks small props over.
  - **Pause:** the core's hands-on-head pause is only held off while a slam is coming down. "Arms up" means wrists 0.5 TL over the nose, so hands on the head never wind up a slam.
  - **Seats:** a player who sits down or leaves is applied in the same frame (`ctx.players_changed()`). On the title or during the countdown the round is set up afresh. Mid-round, a newcomer's mech walks in beside the other one, and a leaver's mech goes.
- **Upper body** (`rig.rs`): the mech's torso and arms mirror the pilot.
  - A One-Euro filter runs on each joint.
  - Depth is guessed from foreshortening (only clearly short bones count).
  - A critically damped spring on each bone at 3.5–6.5 rad/s gives it weight.
  - Punch and slam animations blend over the mirrored pose.
- **Destruction** (`city.rs`):
  - Buildings are stacks of 4 m floors with hit points (the mill and its silo: parts, below).
  - A hit damages the floor it touched (and a third as much on the floors beside it). The floor shows as intact, then cracked below 80 %, then holed below 45 %, on the side that was hit.
  - When a floor gives out, or the building has lost half its strength, it collapses from the top, one floor every 0.28 s. Each floor brings a debris burst and a dust plume.
  - The rubble then clears, and a new bright building rises one floor every 0.32 s, but only once no mech is standing on the lot.
  - **The old mill and its grain silo** come down in their own staged beats (`Building::collapse_step`), with brick-and-concrete debris (a dull brown brick, never ember-orange) and pale straw grain-chaff puffs from their own pools (no sparkles, no boom: nothing in the finale looks or sounds like fire, gas or a blast; 2026-11-28, it replaced the old gasworks for that reason):
    - **The grain silo** (a round weathered-concrete grain silo of 5 stages, each one floor tall and a little narrower than the one below, with a cone roof, a little head house and a railing on top, a service ladder up its side, on a round concrete footing; 25 m to the top): a hit damages the stage at its height (cracked and spalled, then broken open with the rebar showing); with each stage of damage the top stage sits 2.5 m further down into the one below (by the second stage it is right down in it) and tips 6° toward where it was hit, eased, so the damage reads from across the city. Its stages are weaker than the mill's bays (2.2 against 3.0), since punches spread over two or three stages. It sinks: each 0.55 s beat the top stage slides down into the one below (dust and grain chaff from the joint, bits of concrete, a thud); then, over 1.4 s, the whole nested silo sinks into its footing, leaning and rocking toward where it was hit, starting with dust and chaff bursting from round the footing and a low rumble, and ending in a rolling ring of dust, a cloud of chaff and a heavy crash (thuds and crumbles layered). Nothing falls over. Its footprint (13 m) takes in the footing and ladder with a margin, so a mech's arms never pass into it. Its cone roof is left sitting low in the footing, with broken concrete, heaps of spilt grain and the ladder lying round it.
    - **The old mill** (a long, low brick mill building, 40 × 19 m, 11.5 m to its sawtooth ridges, 6 roof bays, a 26 m brick chimney at its east end): a hit damages the bay along its length where it lands (high up by the chimney: the chimney). It caves in bay by bay from its far (west) end, 0.45 s each, slow to start and then down (a plume over each bay, brick out of both long sides), and the chimney tips over last, over 1.4 s, gathering speed toward the far end and landing along the mill's own lot (a line of dust down its length, a shower of brick, grain chaff, a heavy crash).
    - Once the lot is cleared, a square new building rises on it (8 m half size: inside both old footprints, so the mechs that punched them stand clear and it can rise at once), as on any lot.
  - Walking into a building pushes the mech out and knocks the building lightly (with a cooldown).
  - A slam hits the lower floors of everything within 22 m and knocks every prop in range over.
  - Lamps, trees and billboards tip over away from the hit; the empty toy cars squash flat.
- **Family framing:**
  - It is a demolition-and-rebuild site. Nobody is in the city, and the cars are rounded, empty toys.
  - New buildings are sturdy: a hit on one just sparkles.
  - The count is shared, in the order things happen: "3 knocked down, 2 built new" in the corner, "48 old blocks knocked down, 48 new buildings up together" on the results. There are no ranks, no MISS and no "+1" pop-ups.
  - **The words follow what happens** (2026-11-28): the player knocks the old block down, the lot clears, then a new building rises. A cheer comes when a block's last floor comes down ("Knocked it down!", "Down it goes!", "What a knock-down!"), and that block's own cheer for its new building as it finishes rising ("Up goes a new one!", "A new building!", "Brand new and bright!"). Each list goes round in turn (never one line twice running).
  - Cheers are on-screen words (the game has no voice of its own) at most every 7 s; a knock-down's cheer may be followed by its own new building's, and then the gap is 9 s. The set piece's own moments ("Down goes the grain silo!", "Down goes the old mill!") always show; "Together!" shows the first time on each, then only within the usual gap (its sound plays on every paired hit).
  - Each sound kind is rate-limited (footsteps 0.22 s, impacts 0.12 s, crumbles 0.3 s, the rebuild chime 1.6 s).
- **Co-op:**
  - The old mill and its grain silo in the middle are a deliberately mismatched pair: the round concrete grain silo on the north-west lot, the long, low sawtooth-roofed brick mill with its chimney on the south-east lot (`Kind::OldWorks(Works::Silo | Works::Mill)`). The prompt names what is still standing: "Knock down the mill and silo - together!" (two pilots) or "Knock down the mill and silo!" (one), then "...the grain silo..." or "...the old mill..." once one is down; once both are down, "Mill and silo down! Find more old blocks!". They hold against one mech; hits from both mechs within 2 s count fully, and a "Together!" fires (with a puff of chaff, not sparkles).
    - Until 2026-11-23 they were two 10-floor towers, then two squat grey factory blocks, then (2026-11-28, briefly) the old gasworks, a gas holder and a hall, replaced by the old mill because demolishing a gasworks reads to a child as a fire or explosion hazard; the 2026-11-28 look-alike review asked for a pair that could never read as two matched blocks coming down top first (`_publishing/lookalike-lost-temple-mech-city.md`, MC-1 and MC-2).
  - A solo pilot can still bring them down, at 0.55 damage per hit.
  - Each of the old works still standing gives way at the next hit once a pilot has been within 9 m of it for 3 s (its first damage notch shows meanwhile), and everything does in the set piece's last 9 s anyway (early enough to finish coming down and be cheered before the round ends), so pilots who reached it always see it come down. The way-pointer leads to whichever is still standing. From the start line, the autopilots bring both down by about 27–28 s (a test keeps it under 28 s).
  - The autopilots aim a little to their own side of the old works, so two never queue behind each other.
- **Round (2½ min):**
  - Title (take a seat, raise a hand), then a countdown.
  - Play: 150 s.
    - The tutorial prompts run over the first 36 s.
    - The last 32 s are the mill and silo's set piece.
  - The Grand Rebuild (8 s): every old block left comes down ("Down come the last old blocks!"), then the new city rises ("Up goes the new city!", at 3.6 s) while the crane pulls up over the city.
  - Results celebrate together: one shared line of what was done, and a title for each pilot named for the move that pilot really used most ("Super Puncher", "Super Kicker", "Super Slammer"; "Mech Pilot" if none), with no per-pilot counts to compare.
  - Raise a hand to play again.

## Rendering, and what the phone can take

Everything is built once on the title screen; play never rebuilds a mesh or allocates a texture.
- Meshes:
  - floors: 3 footprints × 3 looks × with or without a roof;
  - stand-ins: 3 footprints × 1–10 floors;
  - rubble, props, two debris chunks (concrete; brick and rust), a dust quad;
  - the mill and its silo: 5 silo stages × 3 looks (the top one with the cone roof), the footing, the silo's remains; 3 bay kinds (middle, either end) × 3 looks × 2 sides, 2 caved-in bays, the chimney × 3 looks, the fallen chimney.
- Every building's floor nodes, up to its tallest, plus its stand-in and its rubble pile; the old works' 8 nodes each.
- Instanced groups for the props (8) and the pools (5), at their largest size.

During play the game only sends TRANSFORM3D, SET_MESH3D, VISIBLE, INSTANCES3D_SET and MATERIAL_PARAMS (the rim flash), and only for what changed.

- **Shaders** (inline WGSL, in art.rs):
  - **Mech:** PBR by vertex class (paint, bare metal, dark joints, glow), procedural panel seams, and the player-colour rim.
  - **Buildings:** a procedural window grid. Old buildings get dark glass with some windows boarded up, and after lighting go 72 % of the way to a cool grey, so they read as grey under the warm dusk light; new ones keep their colours and get warm lit windows. Both have faded copies for the see-through fade.
  - **The way-pointer:** a pilot with no old block within 30 m (in the set piece: none of the old works within 22 m) gets three glowing chevrons on the street 20 m ahead, pointing to the nearest; they grow in and out over 0.4 s (no blinking or bobbing). Each pilot's are on their own render layer, so a split half shows only its own pilot's; the shared camera shows both.
  - **The mill and its silo:** by vertex class: weathered poured concrete (pour lines and joints, rain streaks, mottling), staggered brick with soot higher up, worn painted iron, stone and slate, old small-paned glass. The fine patterns fade out by their screen size (`fwidth`), so they never shimmer at the phone's scale.
  - **Ground:** procedural streets, kerbs, lane dashes and crossings.
  - **Sky:** a dusk gradient with the sun.
  - **Particles:** soft dust, golden grain chaff (the mill and silo's), and additive sparkles (only for new buildings rising and sturdy hits).
- **Quality tiers** (`quality.rs`):
  - The phone starts at **Low** and a desktop at High.
  - The tier steps down, never up, when `ctx.frame_load()` averages above 0.5 over 3 s (after a 4 s settle).
  - Thermal level 1 forces Medium or lower, and level 2 forces Low. `quality=0..2` pins a tier.

| Tier | 3D scale | MSAA | Sun shadow | Per-floor detail within | Debris cap | Dust cap | Pieces per hit |
|---|---|---|---|---|---|---|---|
| High | 0.667 | 4 | 1 cascade, 140 m | 150 m | 160 | 48 | 14 |
| Medium | 0.6 | 2 | 1 cascade, 100 m | 110 m | 110 | 32 | 10 |
| Low (phone) | 0.5 | 1 | none | 80 m | 64 | 20 | 7 |

Further than the detail distance, an undamaged building is one stand-in node (a single draw). The debris pool recycles its oldest piece when full, and so do the dust and sparkle pools.

### Measured on the desktop (`DAD_GAME_ARGS="stats=1"`, two autoplay bots)

| | High | Low |
|---|---|---|
| Triangles a frame | 135k–230k (peak in the Grand Rebuild) | 85k–92k |
| Draws a frame (counted from the nodes shown) | 218–316 | 158–166 |
| Live debris / dust at their busiest | 160/160, 43/48 | 64/64, 20/20 |
| Engine frame load | 0.00–0.07 | 0.00 |

- One mech is about 9k triangles in 13 part draws.
- One floor is under 1k triangles; a stand-in is under 800.

### Phone budget (S21 FE / Pixel 9a at Low; estimates, not measured on a phone)

- **Triangles:** about 90k. That is well inside what Lost Temple draws (~250k).
- **Draws:** about 165.
  - Most are floor nodes that share one mesh and one material per footprint and look, so the engine can batch them.
  - Without batching that is still about 165 draws: comparable to the other 3D games, and the reason Low's detail distance is 80 m.
- **Overdraw:**
  - 20 dust puffs (alpha-blended quads up to ~10 m) and 40 additive sparkles at most.
  - Debris is opaque (64 instanced chunks).
- **Passes:**
  - the main pass at 0.5 scale with no shadow map;
  - bloom and tonemapping (the engine's);
  - the grade and upscale.
- **Frame:** camera-paced at about 30 fps. The governor only has room to drop, so it starts at the bottom.
- **Risk:** hundreds of hidden floor nodes exist on the engine side (about 470). They cost nothing to draw, but they do cost entity bookkeeping. If that shows up on the phone, the fix is to pool floor nodes per nearby building instead.

## Honest quality notes

- The look is the mechs at dusk: bevelled hard-surface plates, vertex-baked shading, a reactor glow and a coloured rim.
  - At the phone's 0.5 render scale and with no shadow on Low, it reads as clean and toy-like rather than detailed.
  - The silhouettes hold up well, because the mechs are big and have a strong rim.
- Floors break in three pre-built looks, not true fracture.
- Debris is boxy chunks with ballistic physics: no rigid-body stacking, and the pieces shrink away after about 3 s.
- Blocks come down floor by floor rather than toppling sideways; the silo sinks and the mill caves in along its length (only its chimney tips over).
- Split screen draws the city twice (each camera its own shadow pass and post), so while split the tier is Medium at most (`Governor::split`; a pinned tier stays, and the phone already starts at Low); the governor still steps down from there on load.

## Start options and checks

- `DAD_GAME=mech-city DAD_AUTOPLAY=2` plays rounds with two bots.
- `DAD_GAME_ARGS`:
  - `stats=1`: logs the tier, triangles, draws and pool use every 2 s, plus where the mechs and camera are;
  - `quality=0..2`: pins a tier;
  - `secs=<n>`: sets the round's length (the mill and its silo are always the last 32 s);
  - `skip=<n>`: starts the round n seconds in.
- Tests (85) cover:
  - the controls, against synthetic noisy poses at the phone's 27 Hz:
    - marching walks, and vigorous arm pumps never punch;
    - standing in heavy jitter does nothing;
    - a punch fires once, and repeated jabs respect the cooldown;
    - a slam fires once and is not also a punch;
    - one arm up is not a slam, and holding the arms up is not a slam;
    - a lean turns with a dead zone and damping;
    - an off-centre stance calibrates to neutral, and twisting turns;
  - the rig: jitter doesn't shake the arms, mirroring, the weight, and returning to rest;
  - the damage rules: crack, then hole on the hit side; the collapse order; rebuilding; sturdy new buildings; the mill and its silo: a mismatched pair, needing both pilots (each of them) while a solo pilot can still win, the mill's hits landing on the bay they touch, the mill caving in bay by bay with its chimney last, the silo sinking stage by stage from the top, a new building rising on each lot, the round silo pushing a mech out round it; bumps; props; slams; the makeover; lots staying clear;
  - the words: the counts in the order things happen, each cheer naming its own moment, no two alike;
  - the mechs: walking and stomps, heavy turning, never walking through buildings, two mechs walking into each other never overlapping or jittering, punches hitting or whiffing, the leash, the autopilot;
  - the split screen: splitting and merging with hysteresis (never flickering), the divider's eased share; only buildings in a camera's way turning see-through;
  - the pools: caps, recycling the oldest, lowering the cap, ballistics, sending only what changed;
  - the governor: starting tiers, stepping down never up, camera pace, warm-up, heat, pinning, the tiers' order;
  - the art: the mech, floor and old works' triangle budgets, the silo's stages nesting inside each other within its footprint, the chimney standing and lying along its lot, the hole in a holed floor, outward winding.
