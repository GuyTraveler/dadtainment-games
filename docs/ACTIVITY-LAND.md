# Activity Land

A backyard play day for one or two players (package `play-place`, title Activity Land). Four short activities sit on one Play Card carousel: **Balloons**, **Ball Pit**, **Bubbles** and **Bounce**. Every one is played with the whole body in a bright 2D summer scene (a deep blue sky, a sun with rays, drifting clouds, rolling green hills), and every count is shared by the family. A round lasts 75 s (Bounce: 30 s).

- Crate: `game-modules/play-place` (the game type in the code is still called `BalloonBop`).
- Sounds: `tools/assetgen/src/bin/play_place_sounds.rs` (the balloon sounds and the music; see Sounds).
- Tests: `cargo test -p play-place` runs 5 tests.

## How it plays

| Activity | Card | Move | Body | What happens |
|---|---|---|---|---|
| Balloons | BALLOONS | Bop | A hand or the head touches a falling balloon | The balloon flies up, away from the touch, carrying some of the hand's swing. |
| Ball Pit | BALL PIT | Splash | Arms, legs, torso and head move through the pit | The balls are pushed aside and flung with the limb's speed. A ball that flies into a star catches it. |
| Bubbles | BUBBLES | Pop | A hand, the head or a foot touches a bubble | The bubble pops in a ring of droplets. A surprise inside floats free. |
| Bounce | BOUNCE | Jump | Jump in place | The trampoline's mat dips and springs back, launching the toys on it towards the stars. |
| Bounce | BOUNCE | Tap | A hand touches a toy in the air | The toy gets a push up and away from the hand. |

Each card has one line under it on the Play Card:

| Card | Line under the card | Count-in line (alone / two) |
|---|---|---|
| BALLOONS | Bop the balloons up with your hands or head! | Bop the balloons! / Bop the balloons together! |
| BALL PIT | Splash the balls up to catch the stars! | Get ready to splash! / Splash together! |
| BUBBLES | Pop the bubbles as they float down! | Here come the bubbles! / Pop the bubbles together! |
| BOUNCE | Jump on your trampoline! | Bounce sky high! / Bounce sky high together! |

Nothing in any activity is a fail. Balloons and bubbles that reach the grass are not lost, nothing is subtracted, and there is no MISS text. The game asks for no held pose and no single raised arm.

### Balloons (75 s)

Balloons drift slowly down from the sky, and everyone keeps them up together.

- **A bop.** A wrist or the nose within 98 px of a balloon's centre (its 64 px radius plus 34) bops it. Only a falling balloon takes a bop, so a balloon resting on a still head doesn't keep counting. After a bop the balloon can't be bopped again for 0.3 s.
- **The flight.** A bop sends the balloon up at 640 px/s, mostly upwards, plus 35% of the hand's sideways swing. Gravity is gentle (150 px/s²) and a balloon never falls faster than 230 px/s. The balloons sway a little and tilt as they drift. The top of the sky stops a balloon softly, and the side walls bounce it back.
- **The grass.** A balloon that reaches the grass bounces softly back up, and drifts across towards the nearest player, so it comes back within reach. Only that balloon's "flight" (its bops in a row) starts again.
- **More balloons.** The round starts with one balloon over each player. Another comes every 18 s alone (every 9 s for two), over the player with the fewest balloons near them, with "Another balloon!" on screen. It stops at four each, eight in all, which is reached by 54 s.
- Players can bop balloons across to each other.

### Ball Pit (75 s)

The bottom of the screen is a pit of glossy balls in the classic primary colours, with a striped padded wall behind and a soft rim in front.

- **The body is the collider.** Ten limb segments (upper and lower arms, upper and lower legs, and each side of the torso) and the head push the balls out and send them off with the limb's own speed. Their thickness scales with the player's torso length, so a small child and a grown-up both fill the pit.
- **Stars.** Three stars float over the pit. A ball moving faster than 220 px/s that touches a star catches it. The star reappears 0.8 s later somewhere new, on each player's side in turn.
- **Credit.** A limb moving faster than 500 px/s marks the ball as sent by that player, and a star it catches counts for them.
- **The pit stays playable.** Balls in the bottom layers more than 260 px from every player roll gently towards the nearest one. A ball resting high on a pile slides off it, and one stuck higher still drops in again from the sky over the open part of the pit (a gentle ball rain).
- **Ball count** follows the phone's heat: 150 balls, 115 when warm, 85 when hot.

### Bubbles (75 s)

Three bubble blowers stand on the grass, one in the middle and one at each edge. Their wand wheels turn through the soap and their fans shoot giant soap bubbles up in arcs.

- **A pop.** A wrist, the nose or an ankle within 24 px of a bubble's edge pops it. A bubble grows out of the wand wheel over 0.35 s and can be popped once it is half grown.
- **The rhythm.** The blowers never shoot on a beat. A run is a flurry both ways (9-15 bubbles, quickly), a burst mostly to one side (3-7), or a lone bubble or two, with a short or long pause between runs. Up to 20 bubbles are in the air at once. The sides are kept even: the side that has had fewer is more likely to get the next one.
- **Sizes and arcs.** Most bubbles are middling; now and then one is tiny or giant. The middle blower's shots go high and lean well out; the edge blowers' are sometimes low lobs. They float down wobbling, steered to where they were blown.
- **Surprises.** One bubble in five carries a fish, a star, a heart or a rubber duck, which floats up when the bubble pops.
- **Rainbow bubbles.** The 14th bubble, then one in every 40, is a shimmering rainbow bubble, going to each side in turn, one at a time. Popping it counts 5 pops, shows "Rainbow!", and for 5 s a rainbow rises out of the hills, a band of colour sweeps across the scene and sparkles shower down.
- **The grass.** A bubble that reaches the grass pops by itself (a surprise still floats free). It isn't counted and nothing is lost.

### Bounce (30 s)

Each player has their own trampoline (padded frame, springs, a safety net behind, legs on the grass) with toys on it (a beach ball, a duck, a teddy, a swim ring, a block, a ball), a row of dim stars in the sky over it, and a bouncy-castle tower beside it.

- **A jump** is the core's jump gesture (its thresholds live in the core, not in this crate). The mat dips under the jumper and springs back, and 0.09 s later every toy resting on that mat flies up, each aimed so the top of its arc passes a dim star.
- **Higher in a row.** Jumping again within 1.6 s of a toy landing sends it higher, up to four bounces in a row. The words over the trampoline say "Higher!", "Super high!" and "Sky high!".
- **Together.** When both players jump within 0.45 s of each other, both trampolines' toys go up extra high, with "Together!".
- **Stars.** A toy that reaches a star lights it. When every star is lit, "All the stars!" shows with a fanfare, and a new row comes 1.5 s later, a little higher or lower than the last.
- **The tower** has seven lights that light up as high as the toys fly.
- **The end.** The last 5 seconds are counted big in the sky with a tick. At time's up every toy goes up in one last big bounce, with "Hooray!" over each trampoline.

## Players: one or two

`max_players` is 2. The manifest sets `zones`: each player keeps to their own side of the floor, and the core holds the round while someone is at the line. Players are told apart by colour only (Red and Blue); nothing on screen names a player by number.

| Activity | Alone | Two |
|---|---|---|
| Balloons | Up to four balloons over the one player. | Up to four over each, eight in all. |
| Ball Pit | The whole pit; the stars stay near the player. | The stars come up on each player's side in turn. |
| Bubbles | The whole screen and all three blowers; bubbles come down as close as 120 px to the middle. | Each player has their own half. Nothing comes down within 300 px of the middle line, and a bubble within 280 px of it can't be popped, so nobody reaches across. |
| Bounce | One big trampoline in the middle (1.5 times the size), five toys, five stars, and a tower at each edge. No second, empty trampoline. | A trampoline each, three toys and three stars each, a tower beside each. |

- **Bounce layout changes only between rounds.** On the title, the trampolines are set out again 0.6 s after the number of seated players changes between one and two. During a round nothing moves: a second player who joins shares the big trampoline, and a player left alone on two trampolines bounces both.
- A chime plays as each player sits down on the title.

## Flow

1. **The Play Card.** Take a seat and turn the carousel; the middle card is the activity, and it is set out live behind the card, so it can be tried before starting. Balloons shows two balloons to bop (there is always at least one), Ball Pit fills the pit, Bubbles runs the blowers gently (an occasional few bubbles, the motor hum quieter), and Bounce sets out the trampolines, which already bounce. Nothing is counted yet. A raised hand (the core's ready check) starts.
2. **Count-in.** The core's count-in shows the card's start line for the chosen activity.
3. **The round.** 75 s, or 30 s for Bounce. A whistle ends it.
4. **Results.** The players' figures fade, a cheer and a fanfare play, and the results show (below). After 2.5 s the core's end band comes up: **KEEP PLAYING** plays the same activity again after the count-in, **GO BACK** goes home, and if nobody chooses for 45 s it goes home quietly. In Ball Pit and Bounce the pit and trampolines keep moving under the results.

## Setup (the Play Card)

The game uses the SDK's shared Play Card (`docs/SETUP.md` in DadTainment).

| | |
|---|---|
| Title | ACTIVITY LAND, in two balloon colours (pink-red and yellow) |
| Goal line | Bop, splash, pop and bounce together! |
| Steps | One: `Step::group("mode", "What shall we play?")` |
| Options | `balloons` BALLOONS, `pit` BALL PIT, `bubbles` BUBBLES, `bounce` BOUNCE, each with its card image (`assets/cards/*.jpg`, shown at 336 x 200), its line, and its own start lines |
| Default | Balloons, or the `mode=` start option on the first visit; after that, the session's remembered answer |
| Fallback start line | Here we go! / Here we go, together! (each option has its own, so this isn't shown) |
| Per-player steps, conditions | None |
| Grown-ups' settings | None |

Four options, so they sit on a carousel. With a single step, the question line isn't shown, and a return visit in the same session opens on the live carousel at the remembered activity.

## What the screen shows

- **During a round:**
  - top left: the shared count, "N bops", "N stars" (Ball Pit and Bounce) or "N pops". It stays blank until the first one, so it never shows a zero;
  - top middle: the time left as m:ss in gold (larger in Bounce);
  - short words that pop up and fade: "Another balloon!", "Rainbow!", "All the stars!", and the trampoline words ("Higher!", "Super high!", "Sky high!", "Together!", "Hooray!"), which appear only during the round, never over the card, the results or the count-in.
- **Results:**
  - a headline in gold, one of four per activity, picked per round without grading (never a rating; "Great teamwork!" only when two played): for Balloons "Nice bopping!", "Great teamwork!", "Sky-high family!", "What a balloon party!", and the same pattern for the others ("Star splashers!", "Bubble busters!", "Sky-high bouncers!", "What a bounce party!" and so on);
  - the shared count in a small muted line, "N bops together" for two players, just "N bops" for one (left out when it is zero);
  - Balloons only: "Longest flight: N bops in a row", when the longest is more than one;
  - for each player who played, the round's friendly title in their own colour. Everyone gets the same title (one picked per round from four per activity, e.g. "Balloon buddy", "Sky lifter", "Cloud catcher", "Bop pal"), so it never goes by seat or reads as a ranking. Each player's own count is not shown (it is only written to the log), so nothing is compared side by side.

## The look

Everything is drawn in code as 2D shapes with bold ink outlines (the crisp look of Popcorn Party).

- **The scene:** a blue sky gradient, a sun with 16 soft rays and a glow, two rolling hills with ink edges, a lawn with a lit edge, and four puffy clouds drifting right and wrapping round.
- **Balloons:** six saturated colours, none of them a player's colour, each lit from the top left with a shine, a glint, a knot and a curving string. Bops leave a quick star sparkle.
- **Ball Pit:** glossy balls in six primary colours, a blue-and-white striped padded wall with a yellow top rail, and a coral rim in front. Stars glow, bob and turn gently. Only balls that moved are redrawn.
- **Bubbles:** soap bubbles with a faint fill, a rainbow rim and a window highlight, squashing and stretching slightly. The blowers are glossy blue machines with a purple soap window, a spinning fan and a turning pink wand wheel; each hops a little and puffs air as it shoots. Rainbow bubbles glow and their colours swirl while the shine stays upright.
- **Bounce:** a blue mat with a yellow target ring, a blue-and-yellow padded frame (its front is drawn over the players' feet, so they stand in it), striped net poles, toys that squash on landing and stretch when fast with a glowing trail, and the white towers with red and yellow lights. A big launch (three in a row, together, or a full row of stars) gives the trampolines and towers one soft dip, down by up to 4 px and back over about 0.4 s (a single smooth bob, not a shake, for visual stability).

## Phone budget

There are no quality tiers. The game scales down by the phone's thermal level:

| | Cool | Warm | Hot |
|---|---|---|---|
| Ball Pit balls | 150 | 115 | 85 |
| Rainbow sparkles | 28 | 12 | 12 |
| Rainbow colour wash | on | off | off |
| Pauses between bubble runs | as set | 1.5 times longer | 1.5 times longer |

Everything else is built once and moved by transforms. The pit's ball-against-ball checks use a grid of one-ball cells, in two substeps a frame.

## Sounds

`tools/assetgen/src/bin/play_place_sounds.rs` synthesises from code:

| Sound | Use |
|---|---|
| `bop.wav`, `bop2.wav` | A rubbery "bwop" at two pitches, alternating, for each balloon bop |
| `boing.wav` | A balloon bouncing off the grass; also the smallest trampoline launch |
| `music.wav` | A light, bouncy loop (F major, 108 bpm: ukulele strums, a round bass, a glockenspiel tune, a shaker), playing all session |

`boing2.wav`, `boing3.wav` and `boing4.wav` play for bigger trampoline launches (the boing rises with the bounces in a row, and together). No generator in `tools/` makes these three (`play_place_sounds` makes only `boing.wav`); their origin is not recorded yet. The core supplies the rest: the join chime, the pops (bubbles, and a few a second at most for hard whacks in the pit), the golden chime (a star caught or lit, a surprise or a rainbow bubble), the combo sound (a rainbow bubble, a launch together), the tick, the whistle, the cheer and fanfare, and the blowers' motor hum.

The game speaks no lines (there is no `ctx.say`, and no `say-lines.txt`).

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `mode=pit\|bubbles\|bounce` | The card's default on the first visit (anything else: Balloons). |
| `rainbow=<n>` | Bubbles: the n-th bubble is the first rainbow bubble (default 14). |

## Files

| File | What it holds |
|---|---|
| `manifest.json` | Package id `play-place`, title Activity Land, `max_players` 2, `zones` |
| `src/lib.rs` | The game: the Play Card, the states (title, playing, results), the HUD and results, the scene, Balloons and Ball Pit, and the hooks into Bubbles and Bounce. 2 tests. |
| `src/bubbles.rs` | Bubbles: the blowers, the runs and side fairness, the flight, pops, surprises, rainbow bubbles and their celebration. 3 tests. |
| `src/bounce.rs` | Bounce: the trampolines, mats, toys, stars, towers, combos, jumping together, the words and the finale. No tests. |
| `assets/cards/` | The four card images: `balloons.jpg`, `ball_pit.jpg`, `bubbles.jpg`, `bounce.jpg` |
| `assets/*.wav` | `bop`, `bop2`, `boing` to `boing4`, `music` |

### Tests

- The Play Card asks one question, the mode, with four options; each has an image, a line, and its own different start lines alone and together, and no blurb. It opens on Balloons, or on the `mode=` start option.
- Every mode's id comes back to the same mode, and an unknown id doesn't.
- Bubbles: over many runs the two sides stay within a few bubbles of each other.
- Bubbles: the rainbow bubbles take turns between the sides, one at a time, never while the sky is still celebrating.
- Bubbles: for two players, a bubble from any blower comes down clear of the middle line, at the spot it was blown to, and is out of the middle band before it is head high.

## Open items

- Bounce has no tests of its own, and Balloons and Ball Pit have none beyond the Play Card's.
- Where `boing2.wav` to `boing4.wav` came from is not recorded (no generator makes them).
- The sound generator's header (`tools/assetgen/src/bin/play_place_sounds.rs`) still says "Play Place".
