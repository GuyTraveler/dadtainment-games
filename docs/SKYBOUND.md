# Skybound

You spread your arms and fly together through a night sky of floating islands, alone or as a pair (two seats: Red flies on the left of the guide line, Blue on the right; a lone flyer flies the line itself). This note covers how Skybound works.

## Controls

The code is in `pilot.rs`. Every measure is in the player's own torso lengths, so a small child and a grown-up control the flyer the same way.

| Move | Body | What the camera reads |
|---|---|---|
| Glide | Arms out wide | The wrists are more than ~2 torso lengths apart; flies level, and the flock eases the flyer back to the path |
| Turn | Tip the arms (the wrist on the side you turn to goes lower), or lean that way | The tilt of the wrist line plus the lean; both add up past a small dead zone. With the arms down, their tilt counts for less (it's mostly by accident) |
| Climb | Big flaps | A fast downstroke of open arms gives lift that fades over ~0.55 s, so a steady rhythm keeps climbing |
| Dive | Arms down by the sides | The camera has no depth, so arms "swept back" and arms "down" look the same; both tuck the wings. Arms out again, and the pull brings the flyer back up to the path |

Other rules:
- Each player's neutral is calibrated from their first 2½ s of flight (frames that look like steering are left out), then drifts slowly while they fly near it. Someone who stands a little crooked, or holds one arm lower, flies straight.
- If the camera loses a body, that flyer's wings ease back to level within about half a second, and the flock takes them back to the path.
- Wrists are taken by where they are on screen, not by their labels, so a mirrored camera steers the same way.
- The controls are smoothed, so keypoint jitter never steers.
- No move needs a single arm raised.
- No move puts the hands on the head, so the pause pose stays on.

## The flight

The route is in `course.rs`: about 3.5 km and 2½ minutes, the same every time. Its parts:

1. **Flap to climb:** out of the cloud bank. The flock climbs faster the harder everyone flaps.
2. **The Wisp River.**
3. **The Ring Arches.**
4. **Under the Great Island:** a dive through its glowing grotto.
5. **The Aurora Run.**
6. **Home to the nest.**

The flock moves along the route. Each flyer roams a corridor around it:
- 26 m to either side;
- 16 m up and down;
- up to 16 m ahead of or behind the flock.

Nobody can get lost or stuck:
- **The guide line.** A smooth path through the corridor (`Course::line`), swaying at most about 2½ m/s across. The bird flies it, every ring sits on it, and every wisp pattern sits within 6 m of it (a flyer reaches 5 m). Only the 40 strays lie further out, 7–12 m to the side, for the curious.
- **The pull.** The line always pulls a little. When a flyer isn't steering (gliding with level arms, or the body lost) it pulls firmly and they sway along with it, so a resting flyer glides back onto the path within a few seconds. In a flock each flyer has a small lane beside the line, so nobody sits inside anyone.
- **Soft walls.** From 8 m inside the edge, a bank or flap toward the wall fades out and a gentle push turns the flyer back. Nobody gets pinned there.
- **Level gliding.** Gliding doesn't sink: arms out flies level, and after a dive the pull brings the flyer back up.

The course is checked against what a family can actually do: a test flies a gentle, late, wobbly player through the real body reader (banks of at most 0.6, 0.4 s to react, the phone's keypoint jitter, the camera losing them now and then). They catch about 85% of the wisps and 10 of the 11 rings. Just gliding the whole way, arms out, still catches about 65% and every ring.

## Together

The code is in `flock.rs`.

- **Slipstream.** Tuck in a few metres behind someone, close across and in height, and their wake carries you. You speed up, you can reach wisps from further away, and your ribbon widens and brightens. A lone flyer drafts the guardian bird the same way.
- **The guardian bird.** A big glowing bird flies the guide line well out in front (24 m ahead of a lone flyer, 60 m ahead of a flock) and 3 m above it, so it leads in view without covering them. Its slipstream is long: a lone flyer following it is in it. It banks early into turns, calls before the line swings to the other side. It reads by its own glow, aura and wingbeats: no trail of loose sparkles (they looked like wisps). It never strays more than 9 m across or 5 m up and down from the flock.
- **Wisps.** They are big and easy to catch: within 5 m (more in a slipstream or together), and from 12 m they drift toward you.
- **Together.** When everyone is linked to everyone else within 11 m (a chain counts):
  - the flock flies 3 m/s faster;
  - every wisp counts double;
  - the ribbons braid into one bright trail.
- **Flock rings.** When everyone flies through the same ring within 3 s, the ring turns gold and adds 5 wisps to the total.
- **A catch.** Each catch shows, without a sound of its own:
  - a twinkle: a burst of sparks in the catcher's colour sweeping from the wisp to them, and a quick flash of light on their flyer;
  - catches in a row grow a soft glow round the flyer, from the third on, full by the tenth;
  - a soft shimmer (a loop) swells with the catch rate while you sweep through a cluster and fades after it; a run of four or more ends with one gentle two-note bell. Rings keep their own sound.
- **Counting.** The main count is shared: "N wisps together". Each flyer also sees their own count in their colour. Counts are never compared, and nothing is missed or lost.

## The family photo

At the nest, everyone lands. Each player's live camera cut-out (`PLAYER_CARD`) stands on the island, with a warm key light from the camera's side and the moon and aurora behind them. Then:
1. a flash;
2. a paper frame and a caption;
3. "What a flight!".

With `photo=avatar`, the photo uses the 3D flyers instead: a version with no camera imagery of the players, safe to share.

## The look: Aurora Night

The code is in `sky.rs`, `world.rs` and `islands.rs`, with the shaders in `assets/shaders`.

**Split screen when apart.** Two flyers close together share the one flock camera. When they drift more than 14 m apart (the shared camera then stands about 19 m back and they're small at its edges), the screen splits: a slim divider (dark, with a moonlit line) slides in from the side of the right-hand flyer over 0.9 s, eased, and each half's camera eases from the shared one to its own, close behind its flyer (`own_chase`), so there is never a cut. Back within 8 m, the divider slides away again and both cameras ease back into the flock's. At least 2 s pass between changes (hysteresis), so it never flickers. Who is on the left is fixed for the split (the one further left as it began). Each half has its own clouds: a second cloud pass follows camera 1 (its three views with `View::camera` 1, its composite on a layer only camera 1 draws, `L_COMP1`), made as the screen splits and taken down as it merges, so there are two passes only while split. The slipstream and "Together!" happen with the flyers close, so they are on the one shared view. A lone flyer always has the whole screen. `apart=<m>` (with `apart_until=<secs>`) makes the bots fly that far apart, to test it.

**Sky.** `sky.wgsl` draws a moonlit gradient, the last glow of dusk, stars and the full moon. Aurora curtains are additive ribbons (`aurora.wgsl`).

**Clouds.** Three views follow the camera at 0.375 of the 3D target, which is the phone setting (480×270 on a 1080p TV):
1. The **occluder view** draws the islands' far meshes and writes each pixel's distance (`depth.wgsl`).
2. The **cloud view** raymarches the cloud sea and the start's bank on one quad (`clouds.wgsl`):
   - 48 steps, starting at a new offset each frame;
   - noise from the engine's tiling texture, two slices blended;
   - four light taps toward the moon, sky-visibility ambient occlusion and a teal glow from below;
   - temporal accumulation with last frame's view, reprojected using the previous `clip_from_world` the game sends in params 8–11.
3. The **history view** copies the cloud view (`cloud_copy.wgsl`) for the next frame.

`composite.wgsl` then lays the clouds over the scene from 40 m out, depth-tested, so the islands further out sit in the clouds. Its node sorts 5 km out, and everything you fly for is transparent (the rings, wisp cores and the bird blend at full alpha, so they look solid), so the flyers, ribbons, wisps, rings and bird all draw after it: clouds never hide them. Islands still can. All four pass quads place themselves from the view's own `clip_from_world`, so they never lag the camera.

**Islands.**
- Procedural, unlit, with moonlight baked into the vertex colours.
- Glowing parts: mushrooms, crystal drips and veins of light in the moss.
- Each island has a near mesh (streamed in on approach, one per frame) and a far one of about 220 triangles. They swap at 700 m plus 2.5 radii.

**Other effects.**
- Wisps are instanced: a core plus a camera-facing halo with a sparkle (`halo.wgsl`).
- Wind streaks are one static mesh moved round the camera by `streaks.wgsl`.
- Ribbons are one dynamic mesh.

## Performance

The quality tiers are in `quality.rs`. The phone starts at Low: on the S21 FE, Medium missed frames (24–27 fps, frame load up to 0.57), while Low held 30 fps with none late. A desktop starts at High. The governor only ever steps down, after a sustained frame load or at once when the phone runs warm.

Nothing is rebuilt mid-flight:
- A step down during the flight applies only the cheap settings (cloud steps and light taps, aurora curtains, ribbon length, wind streaks). The render-target sizes (the 3D target and the cloud views) reallocate textures, so they wait for the next screen change.
- The islands' near meshes are built ahead, one a frame, on the title screen. The flight only shows and hides them. (With `skip=1` it still streams them, one every quarter second.)

## Tests

Run `cargo test -p skybound`. The tests cover:
- the gestures: gliding, banking both ways and mirrored, leaning, diving with the arms down (and cheering arms not diving), a crooked stance calibrated out, flapping versus slow arm moves, jitter, a lost body easing to level, and the bot pilot;
- the flock: climbing by flapping, the corridor walls, a resting or lost flyer gliding back to the path, together and apart, wakes (including the bird's), the bird flying the line, double wisps, flock rings, missed rings costing nothing, and joining mid-flight;
- what a family can do: the gentle, late, wobbly player and the one who just glides (above), over the whole route;
- the route: determinism, the climb out of the bank, staying above the cloud sea, rings and wisps inside the corridor and within reach of the guide line, the line's gentle sway, islands clear of it, and the Great Island arching over the dive;
- the island meshes and their LOD;
- the reprojection matrix.

The shaders were checked with naga against a stub of the engine's material contract.

## Sounds

Every sound is made by code in `tools/assetgen/src/bin/skybound_sounds.rs`:
- the catch shimmer: a seamless loop of soft, sparse high twinkles over a faint airy wash, turned up and down with the catch rate;
- the end of a run of catches: one gentle two-note bell;
- the guardian bird's call before a turn;
- the ring and the flock ring;
- "together";
- the slipstream whoosh;
- the swell out of the clouds;
- the camera shutter;
- a wind loop;
- a night-music loop.
