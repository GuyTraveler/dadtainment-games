# Pet Pals: design note

Pet Pals is a family game for 1–2 players on the 3D tier (dadtainment docs/SDK3D.md): looking after adorable animals with your hands, as real owners, groomers and vets do. The same five animals in every part of it: **Biscuit** the puppy, **Pepper** the kitten, **Clover** the lop bunny, **Peanut** the guinea pig and **Sunny** the duckling, in the look chosen on the title (**Cosy**: chubby pastel toon beans with a soft outline; **Fluffy**: shell fur).

The title's carousel has four cards (a carousel: four choices):

| Card | What it is |
|---|---|
| **Vet clinic** | Weigh, listen to the heart, each animal's own check (a thorn, an itchy ear, teeth), a treat |
| **Grooming** | The muddy puppy's bath; brushing, nails and cuddles for the rest (cats and rabbits are never bathed) |
| **Play time** | Fetch, the feather wand, hand-fed greens and hay, peas in the splash pool |
| **Pet Paradise** | A walk round the animals' own sunny paradise (below) |

The three visits are close up, an animal in front of each player, a few quick care steps each (plans.rs, care.rs, react.rs; the module's header in lib.rs has the details). The two looks are chosen under the carousel (two cards side by side, not a carousel: two choices).

## The rules of the house

- **Positive only.** Nothing fails, nothing is timed on screen, nobody is ranked. A goal is met or simply still to come; the friendship meter only fills.
- **Players by colour** (Red, Blue), never by number.
- **A specific gesture for each action**, read by the SDK's shared gesture library (`dadtainment_sdk::gestures`, dadtainment docs/GESTURES.md), each player listening only for what makes sense where they are.
- **Body turn steers** (the SDK's `Turning`, never a lean). Nothing asks for a single arm raised (no salute-like pose): helping Pepper down is *both* arms up.
- **Solo is full screen.** Two players get a dynamic split only when apart.
- **Visual stability first**: the cameras ease (and never glide faster than 8 m/s), the levels of detail swap with margins, the split has hysteresis.

## Pet Paradise

A sunny paradise to walk round at your own pace, where the Pet Pals animals live. About three minutes, ending with a calm sunset picnic with everyone.

### The place (paradise/map.rs, paradise/build.rs)

A meadow about 48 × 42 m inside a ring of hedges, lollipop trees beyond and rolling hills on the horizon:

- **The pond** west of the middle, lily pads and pink lotuses, reeds and cattails round its shore, a **sandy beach** on its east side (pebbles, a little sandcastle), the **ducklings' nest** on its north-west bank.
- **The stream** from the pond's north-east shore out past the hedges, crossed by a little **arched bridge**; north of it the far meadow and **Clover's burrow** (also reached round the pond's west side).
- **Flower gardens**: four beds of tulips in every pastel, low stone edges.
- **The play area** in the east: a **ball pit**, two striped **tunnels**, an agility hoop and a basket of toys.
- **Shady trees** round the edge, the biggest in the west with **Pepper on a branch**.
- **The picnic blanket** by the start: gingham, a basket, cupcakes and lemonade.
- Little flowers and grass tufts everywhere, swaying (a little wind in the leaves, flowers and grass), butterflies.

The art is the Cosy look's language for the whole world: soft rounded shapes in toon shading with one gentle highlight and soft outlines (`assets/shaders/paradise.wgsl`), animated water with ripples, glints, the sky's reflection and a soft shore edge (`water.wgsl`), a painted sky dome with a sun glow (`sky.wgsl`), and distance haze melting the hills into the sky. With the Fluffy look the same world is lit by one sun (no shadows) like its furry animals, without outlines.

### Moving around (paradise/sim.rs, paradise/read.rs)

- **March on the spot to walk** (`March`): the comfortable march walks at 1.9 m/s, marching harder up to 2.4. Standing still, you stop (and the world waits).
- **A body turn steers** (`Turning`, the player's own neutral, calibrated as play starts): up to 75°/s at a full turn while walking, gentler standing still, and not at all while caring for an animal.
- People walk anywhere on the grass and the paths, round the trunks and the play area's things; the pond and the stream are crossed only by the bridge. Ducklings swim.
- **The camera** (paradise/cam.rs) is third person, behind and a little above your avatar (the engine's 3D avatar, from behind), looking a few steps ahead; it follows your heading smoothed. With an animal it comes closer and lower, over your shoulder on the animal's side, so both show (the animal stands in front a little to one side, never hidden behind you). Since 2026-11-23 the chase camera sits 6.0 m back and 3.4 m up (it was 3.7 m and 2.15 m: the avatar filled the middle and hid the animals). To keep a view under 100k triangles from there, at most two animals use the near model (`NEAR_MAX`, was three) and the far model is built at 0.2 detail (`FAR_DETAIL`, was 0.3). A parade walks beside and a little behind you, one side then the other, never in the line between the camera and you.
- **Two players**: one shared view behind the pair while they're close (backing off as they spread). Further apart than 8 m for 0.6 s, the screen **splits**: the divider slides in over 0.8 s, each half following its player (the one further left on the left), both halves starting from the shared view. Closer than 4.5 m for 1 s, it **joins** again. Between the two distances it stays as it is (no flicker). **Solo is always full screen.**

### The animals (paradise/sim.rs)

Ten live in the paradise: the five friends, Clover's two babies and three ducklings from the nest. Each has a home and idle behaviours of its own:

| Animal | Where | Idle | Nature |
|---|---|---|---|
| Biscuit the puppy | the play area | chasing butterflies, playing chase with Peanut, digging, wandering | **playful**: notices you from 9 m and bounds straight over |
| Pepper the kitten | up the big tree (see *Discoveries*), then the shade | napping (a little z drifts up), chasing butterflies, wandering | **curious**: a peek first, then trots over |
| Clover the bunny | in the burrow, then the far meadow | digging, nibbling, wandering; her babies hop after her | **shy**: comes only while you stand still, slowly, stopping to look on the way |
| Peanut the guinea pig | the flower gardens | nibbling the flowers, playing with Biscuit | **curious** |
| Sunny the duckling | the pond | paddling round, splashing (rings spread on the water) | **playful**: paddles to the shore and waddles over |
| The babies | the burrow and the nest | follow their mum in a line (the ducklings swim behind Sunny) | **shy** |

Once an animal is your friend it comes like a curious one. At most two come to one player at a time.

### Meeting the animals

With an animal in front of you (standing still), the care moves are the visits' own, and each animal answers each its own way, all the way through (react.rs: the same reactions and continuous feelings as the visits: leaning into a stroke, dipping its head with each pat, wagging faster as the pats come faster, purring, munching; a reaction every second or so, never the same twice in a row):

| Move | Gesture | What happens |
|---|---|---|
| Pet | `Pat` or `Stroke` | Nuzzles, flops, slow blinks; hearts |
| A treat | `Offer` (a hand held out, still) | A bone-shaped treat appears in your hand; it munches |
| Fetch | `Throw` (overhand) | The ball flies off 5 m; it watches, a spin or a bow, runs after it and trots back with it in its mouth |
| The feather toy | `Wiggle` (a raised hand shaking) | A feather wand appears in your hand; swats (the kitten pounces) |
| A cuddle | `Hug` | Nuzzles in, eyes closed |
| Tickles | `Tickle` (hands fluttering low) | Giggly squirms, rolls, foot thumps |

When you've just met an animal and stand still, a strip of six little pictures under you shows these moves (each with its little figure doing it). Each move counts as **hello** (about a second of it, or a hug or a fetch); a few seconds of care and it's **your friend**: it follows you when you walk on, a **pet parade** behind you along the way you walked. Stop with your parade and do a care move: the nearest steps forward for it.

While marching, the hands' moves are ignored (the arms swing along), so walking up to an animal never pets it by accident.

### Discoveries

Each shows itself as you come near, says what it wants (spoken, and a picture of the move with a ring filling round it), and after 15 s with you beside it, helps itself along.

| Discovery | The move | What happens |
|---|---|---|
| **Pepper up the tree** | **Both arms up** (`ArmsUp`, never one) | Pepper stretches and hops down into your arms' reach: "Hooray, Pepper is down!" |
| **The burrow** | Hold out a treat (`Offer`) | Ears peep, then Clover and her two babies pop out: "You found Clover and her babies!" |
| **The ducklings' nest** | Scoop up some peas (`Scoop`, twice) | Peas fly into the nest; three ducklings hop out and paddle after Sunny |
| **Biscuit's tug toy** | Both hands tugging side to side (`Towel`) | The first time you meet Biscuit he brings his rope: tug it (the rope runs from his mouth to your hands) and he spins with joy |

### Goals and the friendship meter

Three gentle goals, top-left, each ticked with a pink heart: **say hello to every animal** (five paw prints light up, one for each family), **find the hidden bunny**, **make a pet parade** (three following one player). The **friendship meter** (top middle) fills with every friendship, discovery and goal, and never goes down; at the picnic it fills to the top. A hint is spoken after 25 s with nothing new ("Someone is meowing by the big tree.").

### The sunset picnic

The light warms over the last minute (the sky to gold, peach and lilac, the world's grade warmer). At 160 s a soft warm fade, "The sun is setting. Time for a picnic with all your friends!", and everyone is at the blanket: the animals hop in one after another (the babies in front), turned to the players on the blanket's east side, a happy hop now and then; the camera looks over the players' shoulders at them and the sunset. After 8 s, "What a perfect day in Pet Paradise!" and the core's end choice (`ctx.game_over()`): KEEP PLAYING walks the paradise again.

**Timing:** count-in 3.4 s, exploring 160 s, gathering 8 s: about **2 min 51 s** to the end choice, whatever the players do (`round=<secs>` changes the exploring). The autopilot meets every animal and finds everything by about 76 s alone, 42 s with two, so there is room for children to take their time.

### Speech and sound

- Spoken lines (`ctx.say`; `say-lines.txt` lists them for DadTainment's tools/tts, a test keeps it up to date): the welcome, the goals, each hello, each discovery's prompt and its happy ending, the parade, every animal met, the picnic, the end, and four hints. The guide's voice for prompts and hints, the bright voice for hellos and cheers (`sim::bright`, marked `bright|` in the list). Every line is pre-rendered with Kokoro into `assets/say/` (`cargo run --release --manifest-path ../dadtainment/tools/tts/Cargo.toml -- game-modules/pet-pals/say-lines.txt game-modules/pet-pals/assets`), so the phone plays clips, never its own text-to-speech.
- Ambient loops (synthesised: tools/assetgen/src/bin/pet_pals_sounds.rs): **birds.wav** (little whistled phrases, a trill, a far-off dove; softer at sunset) and **water.wav** (a babble with little bubbles, louder near the pond and the stream). The animals' own voices are the visits' (yip, meow, purr, squeak, wheek, peep), the ball's toss, munching, chimes and sparkles.

### Performance

**Built on the title** as soon as Pet Paradise is the card in the middle ("Getting the paradise ready..."): the world (build.rs, about 71k triangles in all) in 56 chunks of 12 m, sent four chunks a frame, merged into three meshes each for the look; then the look's animals. Nothing is built during play.

- **Levels of detail** (pets3d.rs `Zoo::paradise`): each animal near (built at half the visits' detail, with its outline: 5–7k triangles Cosy) and far (a third of the detail, no outline or fur, merged on its root into 3–5 meshes: 0.9–2.8k). The nearest three within the tier's distance use the near model, with a metre's and a rank's margin either way, so nothing flickers.
- **No real-time shadows and no point lights**: soft blob shadows under the animals and the trees; the Cosy look's shaders light themselves; the Fluffy look has one sun, never casting shadows.
- **Quality tiers** (the visits' governor picks the index; split drops a step, since the scene is drawn twice):

| Tier | Render scale | MSAA | Near model within | Fluffy shells |
|---|---|---|---|---|
| high (desktop start) | 0.75 | 4 | 9 m | 4 |
| medium | 0.667 | 2 | 7.5 m | 3 |
| **low (phone start)** | 0.6 | 2 | 6 m | 2 |
| lowest (split on the phone) | 0.55 | 1 | 5 m | 1 |

The phone's Low is the visits' Cosy Low (0.6, 2× MSAA, no lights, no bloom), where Pet Pals runs cool on the S10e (39% GPU); split, each half has half the pixels at Lowest.

**The budget test** walks the whole round with the autopilot (1 and 2 players, both looks, the desktop's and the phone's tier), culling by each view's frustum as the engine does: at most **97k triangles a view** (mean 58k; Fluffy 80k), at most 165 draws, every split view included. Avatars are the engine's and not counted.

### Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `station=paradise` | The carousel starts on Pet Paradise. |
| `style=cosy\|fluffy` | The look. |
| `round=<secs>` | How long the exploring goes on (160). |
| `quality=0..2` | Pins a tier. |
| `shot=walk\|meet-<biscuit\|pepper\|clover\|peanut\|sunny>\|tree\|burrow\|nest\|tug\|parade\|split\|picnic\|card` | Desktop screenshots: sets the moment up (with `DAD_AUTOPLAY`). `move=pet\|stroke\|treat\|fetch\|feather\|hug\|tickle` picks the care move for `meet-`. |
| `hud=0` | No goals or meter (the title card's key art). |
| `finish=comic\|lowpoly` | The avatar's finish (realistic by default; comic's halftone shading read as a dotted screen on the back of the avatar). |

### Code map (game-modules/pet-pals/src/paradise)

| File | What it does |
|---|---|
| `map.rs` | The layout, where people and animals can go, the bridge's arch, the waypoints the autopilot and the hints use. |
| `sim.rs` | The rules: walking, the animals' lives and natures, meeting and caring, fetch, the parade, the discoveries, the goals, the meter, the picnic, the spoken lines, the autopilot. |
| `read.rs` | Each player read: `March`, `Turning`, and the care and discovery moves, listening narrowly. |
| `cam.rs` | The chase, shared and picnic cameras, easing; the views and the split (`Rig`); projecting effects into a view. |
| `split.rs` | When to split and join (hysteresis) and the divider's slide. |
| `build.rs` | The world's meshes in chunks. |
| `mod.rs` | Building on the title, the per-frame drawing (animals, levels of detail, props, butterflies, splash rings), sounds and words, the HUD, quality, screenshots; the budget tests. |

Also: pets3d.rs (`Zoo::paradise`, `far_model`, `Pet3::set_far`), mesh.rs (`with_detail`), lib.rs (the fourth card, the flow), `assets/shaders/{paradise,water,sky}.wgsl`, `assets/{birds,water}.wav`, `assets/cards/paradise_{cosy,fluffy}.jpg`.

### Tests

`cargo test -p pet-pals` (all of Pet Pals: 66 tests; the visits' 37 unchanged).

| Area | Tests |
|---|---|
| The autopilot plays it | `sim::the_autopilot_meets_every_animal_and_finishes_alone_and_together` (Red alone, Blue alone, both: everyone met before the picnic, every discovery and goal, the picnic at 160 s, finished) |
| The timing | `sim::it_takes_about_three_minutes` (160–200 s; standing still the whole time, the picnic still comes and the meter fills) |
| Gestures on noisy phone poses | `read::each_care_move_reaches_the_animal_on_noisy_phone_poses`, `read::each_discovery_hears_its_own_move_on_noisy_phone_poses`, `read::marching_walks_and_standing_or_caring_does_not` (the SDK's synthesised takes: a small child far, a child, a grown-up near; 2 px jitter, the ultra-wide's distortion, the core's filtering and latency) |
| Meeting | `sim::each_care_move_is_answered_and_counts_as_hello`, `sim::biscuit_wants_to_play_tug`, `sim::a_friend_follows_in_a_parade`, `sim::shy_animals_come_only_while_you_stand_still`, `sim::each_discovery_wants_its_own_move_then_helps_itself`, `sim::the_meter_only_fills` |
| Walking | `sim::marching_walks_and_a_turn_steers_and_still_waits`, `map::*` (the bridge is the only way over the stream; everywhere is reachable; ducklings swim) |
| Split and merge | `split::*` (hysteresis, no flicker at the edge, the divider slides), `tests::two_players_split_apart_and_join_together_smoothly` (no camera jumps; Red on the left; solo full screen), `cam::*` |
| The budget | `tests::every_view_stays_under_100k_triangles_on_the_phone_and_the_desktop`, `tests::the_phone_budget_stays_with_the_visits`, `build::*` |
| Players joining and leaving | `sim::the_players_leaving_lets_their_parade_go` |
| Spoken lines | `sim::every_spoken_line_is_listed`, `sim::every_spoken_line_has_a_clip` |

### Still to check on the phone

- The frame rate and heat on the S10e at Low (and split at Lowest): the scene has about a hundred to a hundred and seventy draws a view, more than the visits; the governor steps down if frames are late.
- How long the title takes to get the paradise ready (the world is built in one go, 36 ms natively; slower in WebAssembly on the phone), and whether the carousel stutters while it's sent.
- Marching to walk and turning to steer in a free meadow (Lost Temple's reading, here with free steering, not choices): whether 75°/s feels calm for children, and whether a parent's march moves too fast.
- Whether children stand still long enough for the shy animals, and whether the care strip's pictures are clear at sofa distance.
- `Towel` as tugging the rope (side to side with both hands), and `Scoop` for the peas, at sofa distance.
- The treat and the feather toy at the avatar's wrist (attached; are they where the hand is?), and the tug rope reaching the hands.
- The spoken lines' loudness against the music and the birdsong.
- The water and sky shaders on Adreno (desktop only so far).
