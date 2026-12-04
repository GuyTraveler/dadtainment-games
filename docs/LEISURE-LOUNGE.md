# Leisure Lounge

A pack of four classic games in a retro 1960s family lounge (package `game-room`, title Leisure Lounge): **bowling**, **table tennis**, **hoops** and **mini golf**. Each is a complete round for one or two players, chosen on the shared Play Card. The lounge is one place with four rooms: the bowling alley, the rec room with the table, the gym corner and the putting room. A grown-ups' setting turns the lights down for **Glow Night**.

- Crate: `game-modules/game-room`.
- Sounds: `tools/assetgen/src/bin/game_room_sounds.rs`. Music: `tools/assetgen/src/bin/game_room_music.rs`.
- Tests: `cargo test -p game-room` runs 99 tests.

## The four games

| Game | Body | Round |
|---|---|---|
| **Bowling** (`swing.rs`, `physics.rs`, `score.rs`) | Hold the ball up in both hands, swing it back and forward, let it go. Where you stand is where the ball starts; turning the body angles it. | 3 or 10 frames, real ten-pin scoring |
| **Table tennis** (`pong.rs`, `grip.rs`) | Swing the paddle hand at the ball. Brushing up, chopping down or sweeping across puts spin on it. | 5 or 11 rallies, shared |
| **Hoops** (`hoops.rs`) | Both hands up near the head (the set), then push one hand up while the other stays up beside it. The body turn aims. | 2 or 3 minutes, one shared basket count |
| **Mini golf** (`golf.rs`) | Hands together and low, as if holding a putter; swing to the side and back through. The body turn aims. | 3 or 6 holes, one shared star count |

Every game reads the body in the player's own torso lengths (TL), so a small child near the TV and a grown-up at the back read alike.

- **Joining** is the core's ready check: raise a hand.
- **Pause** is the core's hands-on-head pose.
- **No salute-like poses.** No move asks for one arm raised alone. Hoops' one-handed push needs the guide hand up beside it: one arm raised alone is not a shot, and nothing happens. The results pose is the SDK's `cheer` pose, with both arms.

## Bowling

Alone, the bowler gets one lane full screen. The camera eases down the lane towards the pins as the ball rolls, and back as the pins are swept. Two players get a lane each, side by side, each lane in front of its own half of the screen, and each bowls at their own pace.

### The delivery (`swing.rs`)

The bowler faces the TV, so the camera sees the swing from the front.

| Move | Body | What happens |
|---|---|---|
| Pick up | Both hands together, about chest high, held a moment | The ball shows in the avatar's hands, in the player's colour. Cue: "Hold the ball up with both hands!", then "Hold it...". |
| Aim | Stand where the ball should start; turn the body towards the pins | A row of dots in the player's colour shows the ball's line, angling as they turn. A glow ring marks their feet. |
| Swing back | One hand leaves the ball going down, past the hip and up behind | That hand is the bowling hand. Cue: "Swing it back...", then "...and forward...". |
| Roll | Down again past the hip and up in front | The ball leaves the hand as it starts to rise. Cue: "...and roll!". |
| Granny roll | Both hands stay together through the swing | Counts as one hand: a roll the same as any other. |
| Approach | A step or two before the swing | Allowed, never needed. |

The rules, as read:

| Part | Rule |
|---|---|
| **Cradle** | Both hands within 0.5 TL of each other, between 0.15 and 1.5 TL above the hips, within 0.9 TL of the body's middle, held 0.35 s. A hand lost for up to 0.25 s doesn't break it. |
| **Push-away** | The hands 0.6 TL apart, the lower one 0.3 TL below where the ball was held. |
| **Bottom and backswing** | The hand goes below 0.05 TL under the hips, then rises 0.2 TL, or goes out of sight behind the body for 0.12 s. |
| **Release** | Down 0.15 TL from the top of the backswing, past the bottom again, then up 0.18 TL rising at 0.8 TL/s or more. |
| **Give-ups** | A part of the swing that takes over 2 s, or a hand out of sight over 0.9 s, drops the swing. A wave or a hand raised to join never has the cradle and the double dip, so it never bowls. |
| **New ball** | A release in the first 0.9 s of a new ball is ignored (the hand may still be up). |

The release decides the whole roll, and nothing steers it afterwards (`physics.rs`):

- **Where it starts** is the bowler's hips across the lane, at most 0.42 m from the middle.
- **Speed** comes from the forward swing: 8 TL/s gives 5.5 m/s, rising to 9 m/s at 17 TL/s. Slower swings (children) go down to 5 m/s, which still reaches the pins.
- **Line** comes from the body's turn, read while the ball is held and kept from the moment the swing starts (the swing itself twists the body). Facing the TV at pick-up refreshes the bowler's neutral. The turn's heading is kept to what still reaches within 0.42 m of the lane's middle at the head pin. A sideways lean of the forward swing beyond the ordinary adds a little more angle.
- **Hook** comes from a sideways sweep of the hand through the release, beyond the ordinary (1.5 TL/s): side spin of 15 to 30 rad/s. A right-hander sweeping across the body hooks left, a left-hander right. A straight swing rolls straight.
- **The lane** is a real rolling ball on boards: nearly no friction on the oiled front, more on the dry back end, so a spinning ball skids, then hooks, then rolls on straight. Pins knock pins and bounce off the kickbacks. The same release always rolls the same way (fixed time steps).

### A frame

Aim, rolling, a 1.4 s look at the result, then the sweep (1.7 s). Once or twice a frame; three times in the last frame after a strike or a spare.

- **Strike:** "STRIKE!" in gold, a fanfare and a cheer.
- **Spare:** "SPARE!" in gold.
- **Some pins:** "7 pins! Nice roll!" (or "1 pin! Nice roll!") in the bowler's colour.
- **No pins:** "Here comes another ball!" when a ball is left in the frame, else "Great effort!".
- **Pin close-up:** as the ball comes within 2 m of the head pin, a second view of the pins pops up (top right alone; each lane's top outer corner for two), labelled "Red's ball". It stays 1.2 s after everything is at rest.
- **The panel** over each lane shows "Red · Frame 2 of 3" (or "Last frame") and the cue under it. While the bowler is aiming, the cue sits beside them.
- **When one lane finishes first,** it shows "All done!" and the cue "Cheer on Blue!".

### Players

- `max_players` is 2. One bowler, on either seat, gets one lane full screen. The lane slides under where they stand, between frames only, and only if they have moved 40 px or more.
- When a second player sits down, their lane opens at once ("Welcome, Blue!"). If the first bowler is mid-swing, it opens as soon as the ball is away ("Welcome, Blue! Your lane opens in a moment").
- When one player leaves for good (the core gives the seat up), the other lane is laid out alone, full screen, as soon as its bowler isn't mid-swing or watching their ball roll.
- A bowler out of view: after 15 s the game rolls that ball for them, straight down from their spot ("Rolling for Red!").
- The ball, the dots, the ring, the panel and the close-up label are in the bowler's colour.

### Results

"What a game!" in large gold letters, a fanfare and a cheer, and every seated player's avatar in the `cheer` pose. Alone: over the lane, the bowler's colour's name, then their strikes and spares ("2 strikes and 1 spare!") or "Great bowling!", and their pin total (when above 0), small and muted. With two, the strikes and spares are one shared tally under the headline ("3 strikes and 2 spares together!", left out when there were none), and over each lane only the bowler's colour's name and "Great bowling!", the same for both: no counts or totals side by side. The spoken line is "What a game! Great bowling!".

## Table tennis

A shared rally. Two players share one table on a split screen: each has their own half (Red left, Blue right), showing the table from their own end, just behind them. The two halves are the same table turned round, and each player sees the other at the far end in their colour. Alone, the player gets their own view across the whole screen (zoomed 1.4 times, no divider) with a friendly computer player at the far end: a robot with a cream shell, teal trim and a glowing face.

### Playing (`pong.rs`, `grip.rs`)

| Move | Body | What happens |
|---|---|---|
| Hold | Either hand | The paddle goes in the first hand to swing (at least 2.5 TL/s), and stays there. |
| Return | Swing the paddle at the ball as it arrives (2 TL/s or more over 0.2 s, just before contact or in the 0.15 s after) | The ball goes back over the net onto the other half. A fast swing drives it deep; a sideways one sends it that way. |
| Spin | Brush up through the ball, chop down, or sweep across | Topspin dips and kicks on low, backspin floats and checks, sidespin curves. "Big topspin!", "Super backspin!", "Wicked curve!" (at most every 6 s). |
| Backhand | The paddle hand crosses the body | The paddle turns over. |
| Serve | Swing at the tossed ball, or a big fling of the paddle hand | The serve goes in. A still hand's serve goes in by itself after 4 s. |
| Block | The paddle held still on the ball | The ball pops up gently and drops on the blocker's own side, ending the point. "Swing to hit it back!" |

- **The paddle hand stays put.** The hands are followed by where they are, not by the camera's labels (which swap now and then). The paddle moves to the other hand only when that hand is clearly the one playing: swinging, swing after swing, for 2 s in all while the paddle hand is idle.
- **Kids get a hand.** The hit radius is generous (130 px on screen). Every return is aimed over the net onto the other half and partly towards the other player, at a catchable speed, with the spin's bend allowed for. So a point usually ends when a ball isn't reached.
- **A friendly nudge.** A player standing still for 6 s, while it was theirs to play, gets "Give it a swing, Red!" over their half (at most every 12 s).
- **The computer player** reaches 84% of the balls it should.

### The match

- A match is 5 or 11 rallies, played together. The serve starts on a random side and changes every two rallies.
- The HUD has a pill at the top with "5 RALLIES" at the start, then "HITS n" counting the hits in the rally under way. Under it, "Rally 2 of 5" counts the match's rallies (two different words, so the hits and the rallies never read as the same count). Each player's chip, at the bottom corner of their half, shows their colour and name.
- After each rally there is one shared call: "Here comes the next one!" (0-1 hits), "Nice rally!" (2-3), or "Great rally! 6 hits" with a cheer (4 or more). Every 8 hits in a row: "8 in a row!". "Last rally!" opens the last one.
- Points per side are kept inside the game for the serve order and the log, and never shown.
- **Players coming and going** change the layout that same frame. A rally being played then is played again ("Let's play that point again!"). A newcomer is welcomed ("Welcome, Blue!").

### Results

"Great match!" in large gold letters, "Well played, Red and Blue!" (or one name alone), a handshake picture, and "Longest rally: 9 hits!" small and muted (from 2 hits). The computer steps away so the cheer is the player's. Spoken: "Great match! Well played!".

## Hoops

Basketball in the gym corner, one hoop, co-op: every basket goes into one shared count. The rim is 2.75 m high and a little wide (0.25 m radius), and every spot is the same friendly 3.4 m from it, on the floor's painted arc. Two players stand 1.4 m either side of the spot in one shared view, each in the middle of their half of the screen. Alone, the player stands in the middle.

### The shot (`hoops.rs`)

| Move | Body | What happens |
|---|---|---|
| The ball | It comes to the hands 0.9 s after each shot | It sits between the avatar's hands. Cue: "Ball up with both hands...". |
| Set | Both hands up near the head, held 0.15 s | A dotted arc in the player's colour shows where the ball will go. Cue: "Now push one hand up!". |
| Aim | Turn the body | The aim moves across the rim (a full turn: 1.2 m). Facing the TV aims at the rim's middle. The aim is held once the push starts. |
| Shoot | One hand pushes up fast while the other stays up beside it | The ball flies on its arc with a dotted trail in the player's colour. |
| Two-handed shot | Both hands push up together from the chest, fast, to well over the head | A small child's shot: it counts too. |

The rules, as read (heights from the shoulder line, up positive):

| Part | Rule |
|---|---|
| **Up** | A hand higher than 0.15 TL below the shoulders. |
| **Push** | The shooting hand rises faster than 1.4 TL/s, 0.22 TL above where the set held it, to over 0.3 TL above the shoulders. |
| **Guide hand** | Still higher than 0.22 TL below the shoulders, and within 0.6 TL across, when the push ends. Dropped, there is no shot and no sound, only a quiet cue for 3 s: "Keep the other hand up!". |
| **Two hands** | Both hands faster than 1.68 TL/s and over 0.7 TL above the shoulders, starting from the chest. |
| **Drop-out** | Wrists out of view for 0.35 s drop the set. |
| **Where it lands** | The aim against where the hoop will be when the ball gets there. Within 0.16 m of the rim's middle: a swish. Within 0.4 m: in off the rim or the board. Further: off the rim, rolling away quietly (no word, no sound sting). A loose push (the hand drifting, the guide hand moving) lands up to 0.3 m off its aim. |

### The round (2 or 3 minutes)

| Part | Length | What happens |
|---|---|---|
| Warm-up | 30 s | At the centre spot. |
| Round the arc | the middle, about 20 s a spot | The spot moves to the wings, then the far wings, and the camera glides round behind it ("New spot!"). The last stretch is back in the middle with the hoop sliding 0.55 m each way on its track: "The hoop is on the move! Turn to follow it!". |
| Finale | last 30 s | At the centre: the big Glow Net, every basket counting double, and the balls coming quicker. |

- **Lamps and the Glow Net.** Every basket lights one of five lamps under the board, and nothing puts one out. All five light the **Glow Net** once before the finale, for 12 s: "GLOW NET! Every basket counts double!". The finale's Glow Net shines to the end. It is a shining gold net with ribbons of light round the rim, a halo and sparkles, and the room's lamps dimmed.
- **Calls** match the shot: "Swish!", "Swish! Nice shot, Red!", "Nothing but net!", "Off the rim and in!", "Off the board and in!"; in the Glow Net, "Glowing!", "Shining bright!", "Sparkly swish!". Both players scoring within a second: "Two in!" or "Double swish!".
- **The HUD:** "BASKETS n", the clock left (m:ss), and a chip per player.
- **Joining mid-round** gets a ball and "Welcome, Blue!". A player who leaves has their ball put back on the rack.

### Results

"24 baskets together!" with two (or "24 baskets!", "1 basket!", or "Great shooting!" with none), then "Great shooting, Red and Blue!" (or "Red and Blue, glowing bright!" if the Glow Net was lit), and "Best run: 5 in a row!" from 3. Everyone seated takes the `cheer` pose. Spoken: "What a game! Great shooting!".

## Mini golf

The lounge's putting room, with twin fairways, one per player, each at their own pace. Every ball in the cup is a shared star. There are no strokes, no par and no scorecard.

### The putt (`golf.rs`)

| Move | Body | What happens |
|---|---|---|
| Address | Hands together (within 0.75 TL) and low (below 0.25 TL under the shoulders), still for 0.3 s | The avatar stands side-on beside the ball like a real putter. Cue: "Hands together, low!", then "Swing to the side... and back through!". |
| Aim | Turn the body | Dots in the player's colour show the line. Facing the TV putts along the line to the cup, or off the rail where a bumper is in the way. Turning swings the line (up to 0.21 rad each way). |
| Backswing | The hands' middle moves off to the side (at least 0.18 TL), held at least 0.15 s | A power line grows with it (full at 0.55 TL). |
| Putt | Back through: most of the way to the rest, faster than 0.45 TL/s | The ball rolls. Power is 55% how far back and 45% how fast through. |

- **Damped power.** The putt's speed is 0.6 to 1.4 times what the hole needs, so a wild swing is still a sensible putt. A small swing stops short; a big one runs on, and the cup and back rail forgive it.
- **Give-ups.** A backswing held at the top for 2.5 s, or brought back slowly, starts again without a putt.
- **The cup** is wider than a real one. A ball slower than 1.7 m/s over it drops.
- **A helping roll.** After four putts, the fifth rolls home by itself: "Here comes a helping roll!".
- **Calls** follow what the ball did, never how many putts: "In the cup! A star for Red!", "Off the rail and in!...", "Through the gate and in!...", "Round the loop and in!...", "Home it goes!...". When one player is home and the other is still putting, the cue says "Cheer on Blue!". Both home: "Both home!".

### The holes

Each hole is its own room along the putting room, and the view cuts to the next. The 3-hole round plays holes 1, 4 and 6; the 6-hole round plays all six.

| # | Hole | Its twist |
|---|---|---|
| 1 | Straight and gentle | Straight at the cup. |
| 2 | Off the rail | A bumper in the middle: bank off the rail. |
| 3 | Over the hump | A hump in the felt. |
| 4 | The windmill gate | Two gateposts in front of the windmill, its sails sweeping over the fairways. |
| 5 | Between the jukeboxes | Through the jukebox arch. |
| 6 | The big loop | A loop-the-loop into a funnel cup. A ball faster than 2.2 m/s at the entry rides the loop ("Loop-the-loop!"); slower, it rolls part way up and back ("A bigger putt goes round!"). |

### What you see

- Each hole opens with the view over the cup, looking back down the hole, then glides to the tee. The hole's name pops up, and "Hole 2 of 3" (or "Last hole!") shows at the top.
- At address the camera is raised behind the ball, on the line to the cup, so the cup, its flag and a soft beacon in the player's colour are in view. After the putt it leans in after the ball, and comes back for the next.
- **Two players:** a split view, each centred in their half, Red on the left fairway and Blue on the right (mirrored). **One player:** one view, full screen. With one player, the empty fairway's flag goes.
- **The HUD:** "STARS n".
- Between holes there is a 2.6 s cheer. A player joining mid-round starts at the tee ("Welcome, Blue!"). A player who leaves has their ball put away, and the other plays on full screen.

### Results

"3 holes, 5 stars together!" (alone: "3 holes, 3 stars!"), then "What a round, Red and Blue!", and the `cheer` pose. Spoken: "What a round! Great putting!".

## Players: one or two

`max_players` is 2 (the manifest's `zones` is 2). Players are named by colour, Red and Blue, on every label, chip, call and ball.

| Game | Alone | Two |
|---|---|---|
| Bowling | One lane, full screen, sliding under the bowler | A lane each, side by side, each at its own pace |
| Table tennis | Their own view full screen, against the computer | Split screen, a half each, one shared rally |
| Hoops | In the middle of one view | Side by side in one shared view, one shared count |
| Mini golf | One view, full screen | Split screen, a fairway each, one shared star count |

- The layout changes the frame a seat is taken or given up. Bowling waits for a swing in progress to finish; table tennis plays a rally in progress again.

## Flow

1. **The Play Card** over the bowling alley, with a slow camera drifting along it (see Setup).
2. **The core's count-in**, with the start line. No game runs a 3-2-1 of its own.
3. **The game**, in its room. The players are the Cartoon avatar, solid, with a rim and outline in their colour and a ground shadow.
4. **Results** in the game's own words (above). About 2.5 s later, the core's end band: **KEEP PLAYING** (the same game again, after the count-in) or **GO BACK** (home). Nobody choosing for 45 s goes home.

## Setup: the Play Card

The setup is the shared Play Card (`docs/SETUP.md` in DadTainment).

- **Title:** LEISURE (gold) LOUNGE (cream). **Goal line:** "Classic games in the lounge!".
- **Start line:** "Let's play!" alone, "Let's play together!" for two.

| Step | Question | Options (default first visit in bold) | Asked when |
|---|---|---|---|
| `game` | Which game? | **BOWLING**, TABLE TENNIS, HOOPS, MINI GOLF (four cards: a carousel) | always |
| `frames` | How many frames? | **3 FRAMES**, 10 FRAMES | game is bowling |
| `rallies` | How many rallies? | **5 RALLIES**, 11 RALLIES | game is table tennis |
| `minutes` | How long? | **2 MINUTES**, 3 MINUTES | game is hoops |
| `holes` | How many holes? | **3 HOLES**, 6 HOLES | game is mini golf |

Each game card has its key art (`assets/cards/*.jpg`), a blurb and a "how" line:

| Card | Blurb | How |
|---|---|---|
| BOWLING | 1 or 2 bowlers, a lane each | Swing the ball and let it go! |
| TABLE TENNIS | Keep a rally going together | Swing to hit the ball back! |
| HOOPS | Shoot baskets together | Both hands up, then push the ball up! |
| MINI GOLF | 1 or 2 golfers, a fairway each | Hands together, swing to putt! |

**Grown-ups' setting:** LIGHTS, behind the GROWN-UPS chip, with LIGHTS ON (the default) and GLOW NIGHT. It changes the whole lounge at once, the card's backdrop too.

The card keeps the answers for the session, and the end band's KEEP PLAYING replays the same game and length.

## The look

All four rooms are built once at start-up, in code, and stay; the camera goes to the one in play (`world.rs`, with `tex.rs` and `mesh.rs`).

- **The lounge (lights on):** a 1960s family bowling alley and rec room, with polished maple lanes, walnut panelling, amber pendant lamps, starbursts on the masking unit over the pins, a teal dotted carpet and red vinyl settees. The table tennis table has its own rec room with a dartboard and posters. The gym corner and the putting room use the same fittings, so the lounge reads as one place.
- **Glow Night** ("Cosmic Glow"): the same rooms with the lights down. Every material has a night look, a night-only mural (a ringed planet on each room's back wall) shows, the stripes take a cyan, violet and magenta palette, and the scene glows by emission and bloom. No lights are added. The players' avatars get a dark body with a neon edge.
- **Bowling** (`alley3d.rs`): ten lathed pins, the ball (on the return, in the bowler's hands, laid down and rolling on a trail of light), the sweep bar, the aim dots and the glow ring at the bowler's feet.
- **Table tennis** (`table3d.rs`): the paddles (rubber in the player's colour), the ball and its shadow. A seam and a printed mark on the ball turn with its spin. Each paddle is pinned to its player's avatar's hand.
- **Hoops:** the hoop and its board, the net that kicks as a ball drops through, the five lamps, the Glow Net's ribbons, halo and sparkles, and a ring at each player's feet.
- **Mini golf:** the fairways' felt and rails, the windmill, the jukebox arch, the loop, the cups and flags, the beacon, and sparks at the cup.

## Phone budget (`quality.rs`)

| Tier | 3D scale | MSAA | Sun shadow | Lamp point lights | Pin close-ups at once | Bloom |
|---|---|---|---|---|---|---|
| high (desktop start) | 0.75 | 4 | 1 cascade, 30 m | 2 | 2 | 0.22 |
| **medium (phone start)** | 0.667 | 2 | none | none | 1 | 0.18 |
| low | 0.55 | 1 | none | none | 1 | 0.12 |

- The governor is Mech City's: it steps down when `ctx.frame_load()` averages above 0.5 over 3 s, after a 4 s settle, and never steps up.
- Heat steps down at once: thermal level 1 to Medium, 2 to Low.
- **Split screen** (two players in table tennis or mini golf) draws the room twice, so it caps the tier: Medium on a desktop, Low on a phone.
- On the phone tiers, the avatars keep their contact shadow and the pins a baked dark ring. The lamps glow by emission on every tier.
- `quality=0..2` pins a tier (and is never stepped).

## Sounds

`tools/assetgen/src/bin/game_room_sounds.rs` synthesises every effect from code, so nothing is sampled:

| Game | Sounds |
|---|---|
| Bowling | `roll.wav` (the ball's low rumble), `crash.wav` (into a full rack), `knock.wav` (a few pins), `sweep.wav` (the pinsetter) |
| Table tennis | `paddle.wav` (a soft woody tock), `bounce.wav` (a muted tick-tock on the table) |
| Hoops | `swish.wav`, `toss.wav` (the ball leaving the hands), `rim.wav` (a damped "donk"), `dribble.wav` (a bounce on the boards) |
| Mini golf | `putt.wav`, `rail.wav`, `cup.wav` (a rattle round the lip, then a plop) |

`tools/assetgen/src/bin/game_room_music.rs` makes `music.ogg`, a warm 60s rec-room lounge loop: 108 bpm, swung, C major, about 71 s, with walking bass, brushed snare, vibraphone and a twangy lead. It plays low (0.22) under the card and every game. The core supplies the fanfare, cheer, combo, golden, pop, join and go sounds.

### Spoken lines

The lines are in `say-lines.txt`, pre-rendered with Kokoro into `assets/say/` by DadTainment's `tools/tts` (all 15, Hoops and Mini Golf included), so the phone plays clips. The game speaks sparingly (`Pops::speak` in `lib.rs`):

- only at real moments;
- at least 22 s since the last line;
- never the same line twice running;
- the results line always speaks.

| Game | Lines (voice) | When |
|---|---|---|
| Bowling | "Strike! Wow!", "Another strike! Amazing!", "Strike! What a roll!" (bright) | A strike: the three in turn, at most two a game. |
| | "A spare! Nice!" (bright) | A spare. |
| | "What a game! Great bowling!" (guide) | Results. |
| Table tennis | "What a rally! Keep it going!" (bright) | The 8th hit of a rally. |
| | "Great match! Well played!" (guide) | Results. |
| Hoops | "Swish! Nice shot!" (bright) | A swish among the first two baskets. |
| | "Glow net! Every basket counts double!" (bright) | The first Glow Net. |
| | "Last thirty seconds! The glow net is on!" (bright) | The finale. |
| | "What a game! Great shooting!" (guide) | Results. |
| Mini golf | "In the cup! A star!" (bright) | The first ball in a cup. |
| | "Loop the loop!" (bright) | A ball riding the loop. |
| | "Here comes a helping roll!" (bright) | The fifth putt rolling home. |
| | "What a round! Great putting!" (guide) | Results. |

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `game=bowling\|pingpong\|hoops\|minigolf` | The game the card's first visit opens on. `pong`, `tabletennis`, `golf`, `mini_golf` and `basketball` are accepted too. |
| `frames=3\|10` | Bowling's length on the first visit. |
| `to=5\|11` | Table tennis's rallies on the first visit. |
| `minutes=2\|3` | Hoops' length on the first visit. |
| `holes=3\|6` | Mini golf's holes on the first visit. |
| `night=1` | The lights setting opens on Glow Night. |
| `quality=0..2` | Pins a tier (0 high, 1 medium, 2 low). |

Desktop check: `DAD_GAME=game-room DAD_AUTOPLAY=1|2`. On the keyboard, Enter bowls on the left lane, serves for whoever is serving, and shoots or putts for Red.

## Files

| File | What it holds |
|---|---|
| `manifest.json` | Id `game-room`, title Leisure Lounge, subtitle "1-2 players - bowling, table tennis, hoops, mini golf" (short enough to fit the home screen's focused card uncut), `max_players` 2, `zones` 2. |
| `say-lines.txt` | The spoken lines, for pre-rendering. |
| `src/lib.rs` | The pack: the Play Card (`GAMES`, `play_card`, `Presets`), the lights, the avatar look, the music, `Pops` (calls and spoken lines), and bowling's game (lanes, layout, turns, calls, camera, close-ups, results). |
| `src/swing.rs` | The bowling delivery reader and the bowler's aim (the body's turn). |
| `src/physics.rs` | The lane from above: the rolling, hooking ball and the ten pins. |
| `src/score.rs` | Ten-pin scoring for any number of frames. |
| `src/turns.rs` | Whose turn it is on a lane, and rolling for someone away. Dormant for two bowlers a lane: it is from the old three- and four-player games (bowling still keeps four seat slots, `SEATS = 4`, but only Red and Blue are used). |
| `src/lane.rs` | The bowlers' view of their lane: foul line and scale on screen, one lane or two. |
| `src/alley3d.rs` | Bowling's moving parts in 3D: pins, ball, sweep, aim dots, foot ring, the close-up frame. |
| `src/pong.rs` | Table tennis: the spinning ball's flight, the swing-to-hit, serves, blocks, layouts, the computer player, calls, results. |
| `src/grip.rs` | Which hand holds the paddle, steady through the camera's jitter and swapped wrists. |
| `src/table3d.rs` | Table tennis in 3D: paddles, ball, shadow, the computer player, the cameras. |
| `src/hoops.rs` | Hoops: the shot reader (`Shooter`), the round's arc, the Glow Net, the gym, calls, results. |
| `src/golf.rs` | Mini golf: the putt reader (`Putter`), the six holes, the ball's roll and the loop, the views, calls, results. |
| `src/arms.rs` | A player's hands in torso lengths from the shoulders, for hoops and mini golf. |
| `src/world.rs` | The lounge in 3D: the alley and rec room, the shared fittings for the gym and the putting room, day and Glow Night looks. |
| `src/quality.rs` | The quality tiers and the governor. |
| `src/mesh.rs` | Mesh helpers: lathed pins and shades, boxes, the bowling ball, glow quads. |
| `src/tex.rs` | Textures made in code: lane boards, walnut, the teal carpet, the masking unit's stripes. |
| `src/paint.rs` | Painting helpers shared with the kitchen game. |
| `src/testkit.rs` | Synthetic phone-scale players for the tests. |
| `assets/` | The sounds and music, the four card pictures (`cards/`) and the pre-rendered spoken clips (`say/`). |

## Tests

99 tests. By file: `pong.rs` 19, `swing.rs` 14, `turns.rs` 10, `hoops.rs` 9, `physics.rs` 8, `score.rs` 8, `golf.rs` 6, `lib.rs` 6, `quality.rs` 5, `grip.rs` 4, `mesh.rs` 3, `table3d.rs` 2, `tex.rs` 2, `alley3d.rs` 1, `arms.rs` 1, `lane.rs` 1. They cover:

- the delivery reader and aim on noisy phone-scale bodies;
- the ball's physics and ten-pin scoring;
- the lanes laid out the frame a player joins or leaves;
- the Play Card's steps and options;
- table tennis's spin, swing-to-hit, blocks and layouts;
- the paddle grip through swapped wrists;
- the hoops shot reader;
- the mini golf putts;
- the quality governor.

## Status

All four games are on the card. The readers are tested on synthetic phone-scale bodies (`testkit.rs`: S21 FE scale, 0.02-0.07 TL jitter a frame, swapped wrists). Bowling's release-to-roll mapping was set from real deliveries on the phone (2026-10-31, one adult).
