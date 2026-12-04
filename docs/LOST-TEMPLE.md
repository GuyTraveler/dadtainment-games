# Lost Temple: design note

Lost Temple is an **at-your-pace** adventure for 1–2 players on the 3D tier (dadtainment docs/SDK3D.md), seen from behind as the engine's plain low-poly avatars. Each of its **three regions** is a level made of short scenes (about 20–40 s each, every one with a build-up and a payoff):

1. **The trail** (about 75 s following the hints): dangers that show themselves first and wait for you, a fork with two ways, the Pot Tumble, a ride on the pump trolley, and the temple's sealed door.
2. **The temple** (about 60 s): dark halls and rooms, a torch in every hand, junctions and dead ends, a cracked wall hiding a secret passage, a sealed door whose switch hides in the dark, and a mirror statue that sends a sunbeam to the treasure's door.

The level ends with **the celebration**: the family's 3D avatars at the open chest, the treasure glowing over it. There is no end-of-game photo.

Following the hints, a level takes about **2½ minutes** (the autopilot: 153–155 s in every region, one or two players; about 11 s of it are the discoveries' reveals, see *Discoveries*). Curious explorers take longer, and nothing hurries them.

| Level | The way in | The fork: left / right | The chase | Its treasure |
|---|---|---|---|---|
| **Jungle Ruins** (Golden Ruins; `look=midday` for the midday variant) | Stone wind faces, a cracked wall, a crumbling floor | The river on a raft (a log swings over it) / a falling rock and the vine over the gorge, by the waterfall | The Pot Tumble (painted gourd pots), a crumbling floor | The Jade Jaguar |
| **Desert Tomb** | A swinging log, a falling rock, a cracked wall | The canal on a raft (wind faces on its banks, blowing sand) / a cracking rope bridge and a wall to climb | A crumbling floor, the Pot Tumble (sandstone jars), a falling rock | The Golden Scarab |
| **Ice Monastery** | Cracking ice, frosty wind faces blowing snow, a cracked wall | The meltwater river on a raft (a falling snowball) / a cracking rope bridge and a zip-line | An icy swinging log, a giant snowball, cracking ice | The Crystal Lotus |

Every region ends its trail with the **pump trolley** (a sled on icy rails in the snow) and **the seal**. The level is picked on the title screen from a **carousel** (three choices); the start is the core's ready check (everyone seated raises a hand).

## The rules of the house

- **At your pace.** A party moves only while someone in it marches or jogs on the spot. Stand still and the world waits: no danger comes to you, nothing is timed, there is no clock.
- **Positive only.** Nothing fails. A danger that touches you is a **close call** (a stumble, a dust puff) and just that moment plays again. Relics are the family's, counted together. During play the count is a small muted line top-left ("12 relics", blank until the first), and at the end a small detail under the celebration; a zero is never shown, nobody is ranked, and nobody has their own score. A caught relic gives a small golden twinkle (the gem, a third of its size, spinning up and away in under half a second), never a flash.
- **Body turn steers** (the SDK's `Turning`, never a lean), and every action has its own gesture, all within a child's reach.
- **Players by colour** (Red, Blue, Green, Purple), never by number.
- **No salute-like poses:** the carved poses always use both arms (or none), and the torch is a hand raised over the head, never a pose to copy.

## Gestures (gesture.rs)

| Gesture | Read as | Used for |
|---|---|---|
| March or jog on the spot | The stepping rhythm (see *Reading the steps*) | Walking; pumping the trolley |
| Jump | The hips rise 0.2 torso lengths over their baseline | A crumbling floor |
| Duck | The shoulders drop 0.3 torso lengths, the hips not | A wind face's gust, a swinging log |
| Step aside (or lean) | The hips off their spot, or the shoulders off the hips | A falling rock |
| Turn the body | `Turning` (own neutral, calibrated at the countdown) | Peeking, choosing a way, picking a track, turning the mirror |
| A hand over the head | Either wrist above the nose (the higher one holds the torch) | The torch: dark corners, cracked walls, the hidden switch |
| Both arms up (a V) | Both wrists above the head | The vine, the zip-line; a carved pose |
| Arms out wide | Both wrists 0.45 TL beyond the shoulders, within 0.5 TL of their height | A carved pose |
| Crouch | The duck, held | A carved pose |
| Hand over hand | Both wrists up, moving in turn | The climb |
| Paddle | The hands sweeping side to side at chest height, or stroking in turn | The raft (marching moves it at half speed) |

The pause pose is the core's hands on the head (`leave::hands_on_head`). None of the gestures above triggers it, and Lost Temple never turns it off, so a family can pause anywhere.

## The trail (course.rs, trail.rs)

The trail is about 245 m of path in metres along `s`. A **party** (everyone together, or one player apart) walks it at 3.2 m/s at the comfortable march, up to 4 m/s marching harder. Standing still, it stops.

### Dangers wait for you

Every danger is a **hold point**: the path stops the party 1.6 m short of it.

1. **Approaching** (the last 10 m), the first signs: dust, a creak.
2. **At the hold point**, the danger shows itself:
   - the wind faces' eyes glow and their cheeks puff up;
   - the log is drawn back on its ropes;
   - dust rises from the cracking floor;
   - a rumble, and a shadow grows where the rock will land.

   The prompt says what's happening ("The stone faces are puffing their cheeks..."), then after 0.5 s what to do ("Duck!").
3. **It waits** 2.2 s for the action, plus the party's **ease**.
4. When everyone has acted (or the time is up), **it goes**:
   - whoever acted is through, with a glide past it and a word of praise;
   - anyone who didn't has a **close call**: a stumble, then just that moment again;
   - every close call gives the party 1 s more at every danger after (up to 2.5 s);
   - the third time, the danger lets them through anyway ("Phew - made it!").

| Danger | The warning | The action |
|---|---|---|
| A wind face's gust | The faces' eyes glow (orange, or ice blue) and their cheeks puff up; then each blows a gust across at head height: leaves in the jungle, sand in the desert, snow in the snow. Nothing is fired. | Duck |
| A swinging log | Drawn back on its ropes, creaking | Duck |
| A crumbling floor | Dust rises, the floor shakes | Jump (it drops away behind you) |
| A falling rock (a snowball) | A rumble; its shadow grows on one side | Step to the other side |

The **rope bridge** holds while you stand on it: its planks crack and fall only behind you, once you're past them.

### Moving: only the way you face, only while you march (2026-11-29)

The explorers go where the family's bodies take them, and nowhere else:

- **Forward only, while marching.** On the trail a party moves only while someone marches (paddles on the raft); nothing ever moves it backwards, and nothing drags it sideways (a step aside is the player's own step). `tests::on_the_trail_they_go_the_way_they_face_and_never_back` walks every region solo and two apart and checks every frame.
- **Facing the way they go.** The explorers always face the way their path runs where they are: round the fork's bends, at a trolley's switch (the trolley and the raft turn with their way too). At the fork, while choosing, they turn with the family's own body turn (smoothed), looking down that way.
- **A wrong way ends gently, and they turn themselves.** In the temple the dead ends are the wrong ways: each ends at its discovery. Then the words ask them to turn round ("Turn round to go back - turn your body!", both side arrows on the HUD, the guide light waiting in the doorway behind them). Nothing turns them: the explorers turn the way the family's bodies turn, as fast as they turn (damped), and only once round does marching walk them back, facing the way they walk. (Before, the game turned them round and walked them back by itself.) A soft assist for small children: after 12 s with nobody turning, a slow turn (0.7 rad/s), as a puzzle helps after a while; it never moves them. `tests::after_a_find_they_turn_themselves_and_walk_the_way_they_face`.
- **On rails, by design.** The pump trolley (the sled in the snow) runs on its rails and the raft on its river: the family's marching (paddling) drives them, and the body turn picks the trolley's track at a switch, but they can't leave the rails or the water. The vine and the zip-line, too, carry the family across once anyone grabs them (after 10 s they come to whoever is waiting).

### The fork

The path splits round a rock spine for about 60 m, then the two ways meet again.

- **Peeking:** turn your body and the camera looks down that way.
- **Choosing:** a choice held for 0.7 s stays chosen, so you can face the TV again; march to take it.
- **Together**, one person turning while the other faces the TV: the one turning leads.
- **The hints:** the guide light floats at the suggested way. After 5 s, footprints show it. After 9 s, the light leads ("Follow the light!").

| Way | Jungle | Desert | Snow |
|---|---|---|---|
| Left: the river | A raft on the river, a log swinging low over it | A raft on the canal, wind faces on its banks | A raft on the meltwater, a falling snowball |
| Right: on foot | A falling rock, then the vine over the gorge | The cracking rope bridge, then a wall to climb | The cracking rope bridge, then the zip-line |

- **The raft** moves while you paddle (marching moves it at half speed).
- **The vine** and **the zip-line** wait for both arms up (anyone's). After 10 s they come to you.
- **The climb** is hand over hand; nobody climbing, it still rises slowly. Then up and over.

### The Pot Tumble

A rumble builds over the last 12 m (dust falls, the camera trembles very slightly, the rumble loop rises). Then an old storehouse's **giant clay pots** come tumbling after the family: six of them, each a little over 2 m tall. Four hop along upright, each at its own rhythm, rocking from side to side and squashing a little as they land; two roll along on their sides. The jungle's are round gourd pots with a painted band of leaves; the desert's are broad sandstone jars with red-ochre bands. The snow keeps its **giant snowball**.

- They follow 8.5 m behind, and everyone moves 30% quicker.
- Standing still, they close slowly to 4.5 m and no nearer: they never catch anyone (they bob gently in place while the family stands).
- During the chase the camera is a high three-quarter view from over the path's edge, looking down and back across the family at the pots. It keeps this framing at a danger during the chase (the danger is between the camera and the family), and holds it 2.6 s after, for the bursts.
- At the chase's end the pots hop off the path one after another, each bursting into a puff of petals (snow, for the snowball), golden glints and a relic that spins up and twinkles away: "The pots tumbled away - phew!"
- Sound: the clonking of hollow clay (`tumble.wav`) takes over from the rumble; a soft pop and a sparkle as they burst (`pop.wav`).
- The rules (`trail.rs`: `p.tumble`, `TUMBLE_MIN`, `the_tumble_never_catches_them`) are unchanged; the code names follow the set pieces (`Kind::Tumble`, `Kind::Gust`, `Kind::Trolley`).

### The pump trolley

An open plank handcar on iron wheels, its see-saw lever rocking up and down in front of the riders as the family marches (a stroke every 6.2 m it rolls; it rests where it stopped). The snow keeps its sled. The trolley rolls at 6 m/s while anyone marches (pumping it). At each of its two **switches**:
- the body's turn on the way up to the switch picks the track (left by default);
- one of the two tracks carries relics.

### The seal

The temple's door is sealed with two poses carved on it. Copy them, one after the other: anyone's pose counts, held 0.8 s. Each pose glows as it's matched. Then the seal's reveal (1.4 s): light runs up both pillars of the gate, a glow wakes between the carvings ("The carvings wake..."), and the door grinds up over 2.8 s, dust sifting from the lintel ("The seal opens").

| Region | The poses |
|---|---|
| Jungle | Arms out wide, then both arms up |
| Desert | Both arms up, then crouch |
| Snow | Crouch, then arms out wide |

The hint appears after 15 s (the carving on the HUD and its words). After 30 s the seal opens on its own.

### Secrets on the trail

Each trail has a **cracked wall** beside the path. Lift your torch within 5 m of it and its cracks glow in the region's light, then it sinks into the ground with dust sifting down, and the hidden alcove glows: 3 relics and a secret found. The party walks on meanwhile. There's no prompt: it's for curious players. The autopilot lifts its torch there.

## The temple (temple.rs, temple3d.rs)

The layout is fixed for each region (a seed), on a grid of **12 m cells**. Rooms sit on cells and halls run along the grid, so nothing overlaps; a test checks this.

- From the entrance, the way on passes through **4 junctions** to the **treasure chamber**, with one **dead end** off each junction.
- The way on turns left and right, never straight ahead more than twice.

| What | Where | What it does |
|---|---|---|
| **The torch** | Everyone's hand (`Torches`, attached to the avatar's wrist) | Raise a hand to lift it: brighter and further. Inside it lights; outside, the flame shows only when lifted. Held up for 0.8 s in a junction, it shows the room's dark corners: 2 relics. The first time in the second junction, a bat flock startles (friendly: "Bats! They're just saying hello"): nine dark silhouettes, wings nearly a metre across, flutter out of the room's lit far side and past the camera's shoulder in about 1.6 s. |
| **The cracked wall** | Over one dead end's doorway | Hidden until a torch is lifted in its room. Then its cracks glow and it sinks slowly into the floor (3.6 s, the party stays to watch): a secret passage to a big cache (8 relics). A new way resets the room's choice, so it can be taken. |
| **The sealed door** | On the way on from the second junction | Its switch hides in the dark beside it. Lift the torch (1 s in all) and the switch is found, glows and clicks; light runs from it along the wall and round the door's frame (1.2 s), then the door grinds up (2.6 s). |
| **The mirror** | Before the treasure's door | A statue with a mirror, a sunbeam dropping onto it from the ceiling. Turn your body and the mirror turns with you (70° for a full turn), and its beam sweeps the hall. On the door's gem (within 9°, held 1 s) the gem blooms, light runs round the door's frame, then the door rises. The targets: Jungle 30° right, Desert 30° left, Snow 35° right. |

Walking and choosing:

- **Walking:** marching walks at 2.6 m/s, a little faster for marching harder. Standing still, the party waits.
- **Peeking and choosing:** the view turns with the body. Each player's clear turn (over 0.3) votes for the exit on that side. A choice held 0.7 s stays chosen; march to take it. Together, the one who chose leads.
- **You can't get lost:**
  - the **guide light** floats in the doorway that leads on;
  - **footprints** show the way after 5 s without a choice (or once a dead end there is explored; the map lights them for 40 s);
  - after 9 s the **light leads**;
  - **dead ends** each hold a discovery (an animal stone, a mural, a map, the secret cache); then the family turns their bodies to turn round, and marching walks them back (see *Moving*), and that way closes;
  - the temple is a tree, so any choices reach the treasure, no hall is walked more than twice, and the way on only once.
- **The treasure:** the biggest reveal (7 s, then the celebration); see *Discoveries*.

## Discoveries (reveal.rs)

Every discovery has a short reveal: mysterious, ancient and calm, with awe rather than a party (no cheer, no fanfare, nothing scary). Each kind of find has its own reveal, and each region its own light: **jade** in the jungle, **gold** in the desert, **ice blue** in the snow.

Each reveal is built from a few parts:
- **Light.** A shaft of light comes down onto the find, dust hanging in it. Carved glyphs light one by one, running along the walls towards it. A glow wakes inside it, and motes spiral up.
- **Motion.** The find itself moves slowly: it rises, turns, unfolds or sinks.
- **Camera.** A slow push-in over the explorers' shoulder frames the find, then eases back. It is eased in and out, with no cut and no shake.
- **Sound.** A low choir hum swells, a shimmer of bells plays as it wakes, stone grinds, and a soft breath of air comes as the light releases.
- **Words.** A first line as it stirs, then the payoff in the region's colour. Both fade in and out softly (never the pop-in announcer). The guide's voice speaks the payoff for the bigger moments.
- **Music.** The adventure music steps back during a reveal.

| Discovery | How it wakes | Words | Length |
|---|---|---|---|
| **Animal stone** (dead end) | A carved animal in the region's own stone (no gold), on a low carved rock: the Parrot Stone (grey-green, mossy) on its perch, the Fox Stone (a fennec curled up, sandstone), the Owl Stone (blue stone, frost). Its inlaid gem eyes open with the region's light and it wakes in character: the parrot ruffles and lifts its wings a little, cocking its head; the fox lifts its head off its paws and its ears twitch; the owl turns its head to one side and back and blinks. Glyphs light round it (no shaft from above). | "Something stirs in the stone..." then "The Parrot / Fox / Owl Stone awakens" | 4.5 s |
| **Mural** (dead end) | Its tiles unfold over the faded painting, left to right, the top row first; light runs along its top | "The old walls remember..." then "The mural tells its story" | 4.5 s |
| **Map** (dead end) | The scroll unrolls on its lectern (the roll travelling along), then light traces the paths drawn on it to a bright mark. The footprints light the way on (as before). | "An old map unrolls..." then "It shows the way on" | 4.5 s |
| **Secret cache** (behind the cracked wall) | Its 8 relics rise one by one from the gold into a slow ring of light, then drift up and fade (to the count) | "Something glints in the dark..." then "A secret cache of relics" | 5 s |
| **Secret passage** (cracked wall) | Cracks glow, light runs up the doorway's jambs and over it, the wall sinks with dust falling, light breathes out of the passage | "The cracks begin to glow..." then "A secret passage opens" | 3.6 s (the party watches, then walks on by itself) |
| **Hidden carvings** (the torch in a junction) | The frieze's glyphs wake one after the other round the room; the corner relics rise into the torchlight | "Carvings wake in the torchlight" (words only) | 3.4 s, play goes on |
| **The switch** | Light runs from the switch to the door and round its frame, then dust falls as it grinds up | "The switch glows..." then "The door opens" | 1.2 s lead + 2.6 s rise |
| **The mirror's gem** | The gem blooms, light runs round the frame, then the door rises | "The gem drinks the sunlight..." then "The way to the treasure opens" | 1.2 s lead + 2.6 s rise |
| **The seal** (trail) | Light runs up the gate's pillars and a glow wakes between the carvings, then the door grinds up, dust sifting from the lintel and motes rising on the threshold. The camera pushes in and tilts up, then eases back. | "The carvings wake..." then "The seal opens" | 1.4 s lead + 2.8 s rise |
| **The trail's alcove** | Cracks glow, the wall sinks, the alcove's relics glow, motes rise | "The cracks begin to glow..." then "A hidden alcove" (words only) | 3.4 s, the party keeps walking |
| **The treasure** | The biggest. A shaft of light comes down onto the chest, dust hanging in it, and glyphs run along both walls and arch over it. The lid lifts slowly (1.6–4 s) and a glow wakes inside. The treasure rises out of the chest (2.6–5.2 s), turning slowly, motes spiralling round it, and its own light comes down as the reveal's light goes. The camera moves over the explorers' shoulder and a little higher while it wakes, then settles where the celebration's camera begins. | "Something shines in the dark..." then "The Jade Jaguar / Golden Scarab / Crystal Lotus awakens" | 7 s |

**Pacing.** A small find is 3.6–5 s and the treasure 7 s. Nothing waits longer; walking resumes on its own (marching walks you back from a dead end, as before). Tests: `temple3d::tests::every_reveal_ends_on_its_own_within_the_budget` (every region, everything explored, two players), `temple::tests::a_discovery_plays_its_reveal_then_turns_back`, `temple::tests::a_secret_passage_is_watched_then_play_goes_on`, `reveal::tests::*`.

**Cost.** A reveal is a `reveal::Stage`, built with the level and reused. It holds:
- one instanced draw of up to 40 glints;
- 70 motes and 56 dust specks (stateless particles: `assets/shaders/reveal.wgsl`);
- one halo billboard;
- one shaft cone;
- **one temporary point light**, which can't be dimmed. It comes down through the ceiling from beyond its range, so it fades in and out smoothly.

The temple keeps three stages (a torch can light the carvings and find a cracked wall in the same moment; two players apart can each find something), and the trail keeps one. A playing stage is about 1,100 triangles; the stages' triangles count in `Temple3d::tris` and in the budget test. The finds' moving parts (the animal stone, mural tiles, map, cache relics) are drawn with their room.

**Spoken lines.** `say-lines.txt` lists them (`reveal::all_spoken`). A test checks that the file is up to date; `SAY_LINES=1 cargo test -p lost-temple write_say_lines` rewrites it. Pre-render them with DadTainment's `tools/tts`: `cargo run --release --manifest-path ../dadtainment/tools/tts/Cargo.toml -- game-modules/lost-temple/say-lines.txt game-modules/lost-temple/assets`. A line without a clip is spoken by the phone's own text-to-speech, and the desktop logs `say: ...`.

## Puzzles (puzzle.rs)

Every puzzle is physical, short, and **solvable by one player**.

- With two or more, anyone may solve it and everyone may help: anyone's pose counts, anyone's torch counts, and the mirror follows the turns of everyone turning, averaged (someone facing the TV never holds it back).
- Nothing ever needs two people.
- **After 15 s** a hint says exactly what to do ("Copy the carving: arms out wide!", "Raise a hand - lift your torch up high!", "Turn your body to your right - slowly!").
- **After 30 s** the puzzle quietly solves itself.

## Two players: together and apart (split.rs)

**Together**, the family is one party with one shared camera, and the group moves as one: anyone marching moves everyone.

**Apart:** with exactly two players, they can go different ways:
- at the fork, each turning to a different way, held 0.7 s;
- at a temple junction, each turning to a different exit.

Each then moves only with their own marching, and the screen splits:

- **Splitting:** once the two are on different paths, or more than 4 m apart, for 0.4 s, the divider slides in from the right edge to the middle over 0.6 s. Each half follows its own player; the left half is the player further left (settled as it splits and kept).
- **Joining again:** once they're one party again (or within 2 m for 0.8 s), it slides out. The hysteresis means it never flickers; a test wobbles the distance across the edge.
- **Meeting again:**
  - on the trail, two parties on the same path within 2.5 m become one;
  - in the temple, one arriving in a room where the other is, or along the same hall;
  - **the trolley, the seal and the treasure wait for everyone** (gathering points: "Blue is on the way!"). After 10 s, someone far behind and walking is brought up ("Blue catches up!").
- **Quality:** split, the scene is drawn once per half, so the quality tier drops one step, and the trail's detail distances shrink (×0.6) and draw no further than 100 m.
- **The engine's split screen:** `ctx.camera3d_view` for each half (with `ctx.split3d_available()`). An older core without it keeps the one shared camera (the first party's).
- **Solo** is always full screen.
- **At most two play** (manifest `max_players: 2`, 2026-11-15). Apart, the scene is drawn once per half, so more players would only add views and heat; the rules in `trail.rs` and `temple.rs` still take any number (more than two: one party, the turns averaged), but the game never seats a third.

Each half has its own prompt in its own half (`hud_halves`); the relic count is shared.

## Suspense: sound and light

Every sound is synthesised by `tools/assetgen/src/bin/lost_temple_sounds.rs` (the new ones are appended last, so the old ones come out unchanged).

- **Loops:**
  - the heartbeat drum (`heartbeat.wav`) rises as a danger shows itself and through the chase;
  - the chase's rumble (`rumble.wav`: the build-up, and the snowball);
  - the Pot Tumble's clonks (`tumble.wav`);
  - the trolley's rattle (`cart.wav`).

  The adventure music steps back while the heartbeat plays.
- **Effects:**
  - `crack.wav`, `crumble.wav`;
  - `puff.wav` (a wind face blowing its gust), `hum.wav` (the eyes waking);
  - `pop.wav` (a pot bursting into petals, with a sparkle);
  - `creak.wav` (the log drawn back), `rumble_short.wav` (a rock about to fall);
  - `splash.wav` (the raft), `click.wav` (switches, the trolley's points);
  - `chime.wav` (a pose matched), `beam.wav` (the sunbeam on the gem), `bats.wav`;
  - the discoveries' reveals: `drone.wav` (a low choir hum swelling), `shimmer.wav` (soft bells), `grind.wav` (stone grinding), `whoosh.wav` (a breath of air as the light releases), `awaken.wav` (the treasure: a fuller choir over 7 s, a glimmer rising through it).
- **Light:**
  - the wind faces' eyes glow brighter as they wake;
  - inside, warm torchlight against cool shadow: a cool, dim ambient (blue-green in the jungle, dusky violet in the desert, icy blue in the snow, brightness 150), and every torch warm. Each player's torch has one dim light, and a brighter, further one when lifted; each room's torchlight hangs low, a warm pool on the floor and the reliefs, the corners left in shadow;
  - the room torches nearest anyone are lit (the tier says how many).

### The temple's interiors (temple3d.rs)

The inside has its own stone, not the outside palette, which read as flat coloured boxes in torchlight: weathered grey-green stone in the jungle, sandstone in the desert, blue stone in the ice monastery.

- **Every room:**
  - a deep-cut carved relief on each closed wall: a framed sun-face with rays, gold in the desert, lit from the side by the wall torch beside it;
  - a glyph frieze between two carved bands near the top;
  - a stepped ceiling (two inset tiers);
  - corner pillars with bases, carved rings and capitals.
- **Every hall:** ceiling beams every 3 m on pilasters, recessed panels between them with a carved glyph (gold in the desert), a carved band along both walls, and roots down the walls in the jungle.
- **By region:**
  - jungle: great roots forcing down the walls and winding round the pillars, with the creepers;
  - desert: the gold glyph band and gold reliefs;
  - snow: icicles from the ceilings, and ice crystals grown up the foot of the walls.

All of it is plain boxes and thin tubes, within the temple's budget.

## The camera: never blocked (2026-11-28)

Whole-level scripted runs (a frame a second, every region, solo with every dead end explored and two players apart) showed black screens, now fixed:

- **Every dead end's find** (an animal stone, a map, a cache): the close reveal camera was given the find's world height to the plan's `plan3` again, which adds the temple's depth a second time, so it went 200 m under the floor for the whole reveal (4–5 s of black). Now `reveal_cam` places it just behind and beside the explorers, a little above the find.
- **The walk in:** it started 6 m behind the entrance room's middle with the camera 3.6 m further back, in the rock (2 s of black). Now `walk_in` keeps the camera just inside the room's back wall, and exploring carries on from that camera (restarting it put it behind the wall for a frame). The step through is a 0.7 s fade up from dark, not a hard cut.
- **The swinging log** is tied back high once passed (it hung across a raft's camera as it glided under it).
- **The chase:** its camera keeps one framing throughout, dangers included (a cut-away to behind swung the camera over the pots, which then filled the view), and holds it 2.6 s after, for the bursts. In 2P one group of pots follows, behind whoever is further back, so it never tumbles through the other player's view.
- **The dangers' effects** (the gust, the swing, the drop, the landing) never played: nothing started their clock. `Trail::step` now starts it when a danger goes.

Exploring's camera stays 3.2 m behind (under a room's half-width), so from a room's middle it is inside the room.

Also (2026-11-28, the final round):

- **Where the fork's ways bend back together**, the camera straight behind a party on a side way sat in the rock spine between them: the trail's cameras now follow the way's own bend, behind and ahead.
- **The guide light** fades away within 1.5–3 m of a camera (it bloomed into a white disc over the lens), and steps aside while a find wakes or the treasure rises.
- **The bats** fly up and away past the camera's side, well clear of the lens, and are small when close.
- **The mirror's beams** are soft shafts of light (an additive glow tube with a brighter core, edges fading), not solid white bars.
- **Split, the words** show once in each half, fitted to it, never across the divider; joined again, they become one in the middle.
- **The seal's air clears** (`World::seal_air`) as the family nears the gate: the fog and the sun's glow in it step back, the bloom a little, so the carvings and the door read; and no canopy light shaft hangs before the gate.

## Players joining and leaving

Players joining or leaving are handled at once, the same frame, in every state. The check is `ctx.players_changed()`, or a change in `ctx.player_count()` for an older core.

| State | What happens |
|---|---|
| Title | Re-lays the party. |
| The trail | `Trail::set_slots`: those still here keep their place. A newcomer joins the party furthest on. One player is one party; two may be apart. |
| The temple | `Explore::set_slots`, the same way. |

In every state, each seat's `Turning` and reader start afresh.

## Code map (game-modules/lost-temple/src)

| File | What it does |
|---|---|
| `region.rs` | The three regions: names, blurbs, the dangers' words, the temple and the treasure. |
| `course.rs` | Each region's trail in metres: dangers, the fork's two ways, set pieces, the trolley's switches, relic trails (these vary by round), the cracked wall, the seal. |
| `trail.rs` | The trail's rules: parties, walking at your pace, hold points and close calls, the fork (peeking, choosing, splitting), set pieces, the raft, the trolley, the chase (`Kind::Tumble`), gathering and meeting again, relics, secrets, and the autopilot. |
| `puzzle.rs` | The seal's poses, the torch's switch, the mirror; hints and help. |
| `temple.rs` | The temple: its layout, parties walking and choosing (and going apart), the torch's reveals, the puzzle doors, dead ends, the treasure, the hints, and the autopilot. |
| `split.rs` | When to split the screen and join it again (hysteresis), and the divider's slide. |
| `steer.rs` | The group's turn from each player's `Turning`. Its tests use noisy, phone-scale poses. |
| `gesture.rs` | Reads each player: stepping, jump, duck, step aside, arms up, climbing, the torch, paddling, the carved poses. |
| `world.rs` | The trail on screen: the looks, the materials, the 10 m segments (all built on the title), the fork's spine and river, the rails, the levels of detail (per camera). |
| `props.rs` | The trail's moving things: the dangers and their warnings (the wind faces, their cheeks and gusts), the bridge's falling planks, the cracked walls, ropes, rafts, the pump trolleys and their levers (the sled), the Pot Tumble and its bursts (the snowball), the guide light and footprints at the fork, and the seal's glyphs and door. |
| `temple3d.rs` | The temple on screen: rooms and halls, torches (the room's, and `Torches` in every hand), the guide lights and footprints per party, the doors, the switch, the mirror and its beams, the cracked wall, the corners' relics, the bats, the chest, the animal stones; each discovery's motion and its staging (`reveal_*`), and the camera's focus during a reveal. |
| `reveal.rs` | The discoveries' staging (`Stage`: glints, shaft, dust, halo, motes, one light), the region's colour, and the words and spoken lines. |
| `quality.rs` | Quality tiers and the governor. |
| `art.rs` | Procedural meshes. |
| `lib.rs` | The flow: Title → Countdown → Trail → Inside → Explore → Celebrate. Also the HUD, the sounds, the cameras (one per party, split or shared), players joining, and the fallback when there is no 3D. |

## Reading the steps (tuned on recorded phone sessions)

The stepping detector reads a **rhythm**, not a size. At sofa distance, a torso is only about 60 px tall in the 640×360 ultra-wide image.

Four signals are measured in torso lengths, each band-passed to the stepping band (about 0.6–4 Hz), and their RMS taken over about a second:

| Signal | Score of 1 at |
|---|---|
| Hip and shoulder bob | 0.03 |
| Left−right knee difference | 0.08 |
| Left−right wrist difference (arm pumping) | 0.1 |
| Shoulder sway | 0.03 |

Any one signal is enough. With hysteresis:
- moving starts above a score of 0.4, held for 0.25 s;
- it stops below 0.22, held for 1 s.

These thresholds were tuned on the second recorded phone trace (S21 FE): standing scored 0.02–0.09, an easy jog 0.65–1.3, marching 1.4–2.1.

With the auto-runner gone, the pace no longer needs a counter to sprinting: walking speed is the comfortable march from the first steps, and marching harder adds only a little (up to 25%). The old "Nice easy pace!" lines are removed.

The trace (`trace=1`, see `trace.rs`) logs each new pose with its reading and the player's turn, so phone sessions bring back real keypoints:
- `replay_trace` replays a trace (`LT_TRACE=<logcat>`);
- `replay_recording` replays a core pose recording (`LT_POSES=<poses.csv>`).

## The art

`art.rs` and `props.rs` build everything from code:
- the regions' plants, stone, the temple outside and inside (as before);
- the fork's rock spine, the river's channel and surface, the rafts (lashed logs), the pump trolleys (a plank deck on iron wheels, a pump stand and its see-saw lever; a sled on runners in the snow);
- the wind faces (a round face on a pillar, cloud curls, puffing cheeks, pursed lips) and their gusts, the swinging logs, the crumbling floors, the falling rocks with their shadows, the cracked walls;
- the bridge's falling planks, the Pot Tumble's pots (turned on a lathe, with painted bands) and their bursts, the snowball;
- the animal stones (rounded carved forms, inlaid gem eyes);
- the seal's carved poses;
- the mirror statue and its beams, the temple's switch, the cracked doorway wall.

Each region's look sets the palette, the sun, the fog, the post-processing and the grade.

**Card pictures:** `assets/card.jpg` (1088 x 512, the launcher) and `assets/cards/{jungle,desert,snow}.jpg` (544 x 296, the level carousel) are wordless frames of each level's own set piece with two players and their plain avatars, captured from the game on 2026-11-28 (`DAD_AUTOPLAY=2 DAD_WINDOW=2560x1440 DAD_NO_TEXT=1 DAD_CLEAN=1`): the jungle's and the desert's Pot Tumble (`level=<region> start=110|116`, about 17-18 s), the snow's frosty wind faces (`level=snow start=24 react=2`, 11.5 s); cropped and graded lightly (contrast 1.05, colour 1.06).

## Phone budget

**Everything is built on the title screen**: the trail's segments with every level of detail, the props, and the temple's inside. Nothing is built during play. The title says "Getting the level ready..." until it's done.

| Test | What it checks |
|---|---|
| `world::tests::the_phone_budget_holds_along_each_regions_trail` | Runs the camera down every region's trail with 2 players at the top tier: under 215k scenery triangles a frame, under 72 MB of meshes built. |
| `world::tests::the_phone_budget_holds_split_in_two` | Two cameras wherever two players can be apart (from the fork to the trolley), at the phone's split tier: both halves together under 215k. |
| `temple3d::tests::the_temple_fits_the_phone_budget_in_every_region` | Walks each temple: under 160k triangles drawn together; apart (two views, the split tier) under 200k; at most the tier's torches lit. |
| `world::tests::lower_quality_draws_less`, `world::tests::the_title_builds_everything_in_a_few_seconds` | — |

### Quality governor (`quality.rs`)

| Tier | Render scale | MSAA | Detail distances | Torches | Sun shadow map |
|---|---|---|---|---|---|
| high (desktop start) | core default | 4 | 1.0 | 6 | yes |
| medium | 0.75 | 4 | 0.9 | 5 | yes |
| **low (phone start)** | 0.62 | 2 | 0.8 | 4 | no |
| lowest | 0.5 | 1 | 0.65 | 3 | no |

- **No shadow map on the phone's tiers (2026-11-28).** The sun's shadow map was the biggest single cost left on the phones (11-18: the S10e's GPU at 99–100 %). On the tiers without it, the sun is a second, shadowless light, and instead: each segment carries baked contact shadows (a soft pool, fading at its rim, at the foot of every stone on the ground and every trunk, drawn out the way the sun's shadow falls), the moving set pieces have soft blob shadows (the pots, the snowball: smaller as they hop), and the avatars keep their contact shadows. `quality::tests::the_phone_tiers_draw_no_shadow_map`.

- **Frame load:** the governor watches `ctx.frame_load()` and steps down one tier when it averages above 0.5 over 3 s. A new scene gets 4 s to settle first.
- **Heat:** `ctx.thermal_level()` steps down at once: warm goes one tier below the device's start (a phone: Low to Lowest), hot to Lowest. Before 2026-11-15 warm went "to Low", where a phone already was, so warm changed nothing and the S21 FE climbed on to the "cooling down" pause.
- **Back up, slowly:** after 5 minutes with the phone cool (level 0) and no late frames, one tier up, never above the start. Each step down that follows a step up doubles that wait (up to 30 minutes), so a phone on the edge settles on the lower tier instead of flipping. (Before, one moment of load kept Lowest for the rest of the session: on the S10e 3.5 minutes in.)
- **Split:** the tier in use is one lower than the governor's.
- **Pinning:** `quality=0..3` pins a tier.

## Tests

`cargo test -p lost-temple`: 105 tests pass; 3 replay tests are ignored, as they need private recordings.

| Area | Tests |
|---|---|
| The autopilot plays every level | `trail::the_autopilot_walks_every_trail_to_the_open_door` (every region: Red alone, Blue alone, both; 65–100 s, no close calls, the seal opened), `temple::following_the_light_finds_the_treasure_in_about_a_minute` (45–80 s, 72 s in practice with the reveals; both puzzles met, the bats) |
| The timing per level | `tests::a_level_takes_two_to_three_minutes`: trail + walk in + temple, 120–180 s following the hints (153–155 s in practice) |
| The reveals | see *Discoveries* |
| Each puzzle solves itself | `puzzle::every_puzzle_hints_then_solves_itself` (hint at 15 s, solved at 30–36 s), `temple::standing_still_waits_and_puzzles_solve_themselves`, `trail::set_pieces_wait_for_hands_then_help` |
| One player solves anything | `puzzle::one_player_solves_each_puzzle_quickly`, `puzzle::either_of_two_solves_it_alone` |
| At your pace | `trail::standing_still_nothing_moves_or_fires`, `trail::apart_each_moves_only_with_their_own_marching` |
| Close calls | `trail::a_missed_danger_is_a_close_call_then_more_time_then_through`, `trail::a_close_call_gives_the_next_danger_more_time` |
| Two players apart | `trail::two_players_split_at_the_fork_and_meet_again`, `trail::a_gathering_point_waits_then_catches_up`, `trail::one_chooser_leads_and_nobody_splits`, `temple::two_players_go_their_own_ways_and_meet_again`, `temple::the_treasure_waits_then_catches_up`, `split::*` (hysteresis, smooth divider) |
| The camera never blocked | `tests::the_reveal_camera_stays_in_the_room` (every dead end, every region), `tests::the_walk_in_camera_stays_in_the_entrance_room`, `props::tests::the_tied_back_log_clears_the_cameras`; a danger's effect plays: `trail::a_danger_that_goes_starts_its_clock` |
| The new set pieces | `props::tests::the_pots_stay_behind_and_leave_to_their_sides`, `props::tests::the_lever_rocks_with_the_rolling` |
| Never stuck, never lost | `temple::you_cannot_get_lost_whatever_you_choose`, `trail::nobody_choosing_the_guide_light_leads`, `trail::the_tumble_never_catches_them` |
| The phone budget | see *Phone budget* |

## Start options (DAD_GAME_ARGS)

| Option | What it does |
|---|---|
| `level=jungle\|desert\|snow` | The level the carousel starts on. |
| `look=midday` | The jungle at midday. |
| `start=<metres>` | Start further along the trail (screenshots of set pieces). |
| `temple=1` | Start inside the temple. |
| `apart=1` | The desktop's bots take different ways at the fork and in the temple (to see the split screen). |
| `react=<secs>` | The desktop's bots wait this long at a danger or a puzzle, so it shows itself (screenshots). |
| `goto=idol\|mural\|map\|cache\|passage\|switch\|mirror\|treasure` | With `temple=1`: the party starts a few steps before that discovery (`idol`: the animal stone; screenshots of its reveal; it starts about 6.5 s after launch on the desktop). |
| `curious=1` | The desktop's bots explore every dead end first, the torch up in every room. |
| `quality=0..3` | Pins a quality tier. |
| `stats=1` | Logs the triangles drawn, the tier, whether split, and where everyone is. |
| `trace=1` | Logs each new pose with its reading. On the phone use `--es gameargs "trace=1"`; the lines start with "lt-trace". |

## Still to check on the phone

- The torch (a hand over the head) and paddling (hands sweeping at chest height) at sofa distance: both are new readings, so far tested only on synthesised poses.
- The arms-out-wide pose, when the wrists are near the frame's edges.
- Whether the split screen's halves (two views) hold the frame rate at the lowest tier.
- Whether the torch's attached flame follows the hand.
- The darker temple, at the phone's exposure.
- The discoveries' reveals (desktop only so far):
  - whether the glints, the halo and the shaft read at the phone's render scale and bloom without blowing out;
  - the frame rate with a reveal's extra light (and three stages at once, when the carvings and a cracked wall wake together);
  - the new sounds' loudness against the music, which steps back;
  - the spoken payoffs' loudness (pre-rendered with Kokoro in `assets/say/`; `reveal::tests::every_spoken_line_has_a_clip`);
  - whether the camera's push-in feels calm on the TV.
