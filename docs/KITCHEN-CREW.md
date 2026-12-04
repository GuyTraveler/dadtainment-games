# Kitchen Crew

A cooking game for one or two cooks (package `kitchen`, title Kitchen Crew). Each cook has a whole kitchen station of their own, drawn close up in a realistic style, and the family cooks one dish at a time: a salad, pancakes, cookies or burgers with corn. The round ends with the dish on the dinner table and what everyone made together.

- Crate: `game-modules/kitchen`.
- Sounds: `tools/assetgen/src/bin/kitchen_sounds.rs`.
- Tests: `cargo test -p kitchen` runs 24 tests.

## How it plays

The camera sees wrists and elbows, not fingers, so every station except the salad uses one rule for picking things up and putting them down (`grab.rs`):

| Move | Body | What happens |
|---|---|---|
| Pick up | Hold a free hand over a thing | A ring in the cook's colour fills round it (0.5 s by default; quicker at some stations), then the thing is in that hand and follows it. |
| Put down | Hold what you carry over where it goes | A quicker ring fills (0.22 s by default) and it drops in, snapped into place. Targets are big. |
| Wander off | Move the hand away | The ring empties again slowly (1.5 times as fast as it filled), so a camera's jitter doesn't restart it. Moving between two close things carries half the fill over. |

**Reach is read from each cook's own body.** A hand is measured from that cook's shoulders, in their own torso lengths, and placed round a reference grown-up's reach. Near the body it moves one to one. Past 0.45 torso lengths, a reach out to the side goes 2.2 times as far, so a small child standing at their spot reaches the ends of the station. A small cook's reach is grown up to the reference's (at most 2.5 times). Only the boosted part of a reach is smoothed (50 ms), so there's no lag near the body and nothing is predicted.

While cooking, the cooks are seen from behind, see-through in their own colour. At the pancakes, cookies and burgers the body is drawn faint and the station draws the cook's hands and forearms solid in their colour where they reach, so the body never covers the work.

### The four dishes

| Dish | Station | Body | Round |
|---|---|---|---|
| **Salad** (`stations.rs`) | A cutting board, with a salad bowl behind it | Swing a hand down to chop | 40 s |
| **Pancakes** (`stove.rs`) | A flat-top griddle with four places for batter | Pick up the jug and hold it over the griddle to pour; flick the spatula up under a pancake (or hold it under) to flip; slide under and carry to the plate | 60 s |
| **Cookies** (`bake.rs`) | A counter with six ingredients round a mixing bowl, then a baking sheet, then the oven | Carry each ingredient to the bowl; stir with big circles; scoop dough onto the sheet | Ends when the cookies come out of the oven |
| **Burgers** (`grill.rs`, `dress.rs`) | A gas grill in the backyard, then a picnic table | Tongs in hand: grill, flip and turn; then build each burger and butter and salt each cob | Ends when everyone has made 3 burgers and 3 ears of corn |

### Salad

- Every cook starts with a head of lettuce on their board. The vegetables come round in order: lettuce, tomato, cucumber, carrot, then lettuce again.
- **Chop:** a hand swung down. It counts when a wrist moves down faster than 4 shoulder widths a second, and more down than sideways. Speeds are in the player's own shoulder widths, so a small child far from the camera chops as easily as a grown-up close to it. After a chop, 0.32 s pass before the next counts, so one swing is one chop.
- Each chop slices one piece off and the knife comes down in a flash. A tomato takes 4 chops; lettuce, cucumber and carrot take 5.
- All chopped, the slices fly into that cook's own salad bowl, the heap in it grows, and the next vegetable plops onto the board 0.9 s later.
- "CHOP!" bobs over a board in the cook's colour if they haven't started on a vegetable for 2 s.
- Every fourth vegetable finished (counted for everyone together), a word pops up: "Crunchy!", "Fresh!", "Yum!", "So colourful!".

### Pancakes

| Step | Body | What happens |
|---|---|---|
| Pick up the jug | Hold a hand over the jug on the counter | The jug comes into the hand. |
| Pour | Hold the jug over the griddle | The jug tips by itself over the nearest free place and pours while it's held there; a ring round that place fills as the pancake grows (1.8 s for a full one). Full, it moves on to the next free place after a short pause, so holding it over the griddle fills all four. A hand hanging by the side never pours (a test checks it). |
| Jug back | Hold it over its place, or just move away | It goes back to the counter by itself after 1.6 s away from the griddle, or when there's nowhere left to pour. |
| Cook | Nothing | Bubbles rise and pop, the edge sets, steam rises. After 4.2 s the pancake glows and "FLIP!" bobs over it. |
| Spatula | Nothing | Once a pancake is ready, the spatula jumps from its crock into a free hand (the one nearer the griddle); else hover over the crock. |
| Flip | Blade near the pancake, then flick the hand up, or just hold it under for 1 s | The pancake flies up, turns over and lands golden side up. The flick counts at 2.2 shoulder widths a second upward, gentler than a chop, and up to 0.3 s after the blade leaves the pancake. Anywhere near a ready pancake counts as under it. |
| Second side | Nothing | 2.8 s, then it glows again and "PLATE!" shows. |
| Lift | Slide the blade under and hold a moment (0.22 s) | The pancake is on the spatula. |
| Plate | Carry it over the plate | It slides onto the cook's stack, with a pat of butter on top, and the place on the griddle is free again. |

- Nothing burns: a ready pancake waits, glowing, as long as it takes.
- If the camera loses the hand while it carries a pancake, the pancake goes on the plate.
- The spatula goes back in its crock after 2.5 s with nothing to flip or lift.
- A line under each griddle, in the cook's colour, says what to do: "Pick up the jug!", "Hold over the griddle to pour!", "Keep holding to pour!", "Flick up, or hold it under!", "Slide under to lift it!", "Onto your plate!".
- After some flips a word pops up in the cook's colour ("Great flip!", "Golden!", "Nice one!", "Flip-tastic!"), and every third pancake plated (everyone's together) one in gold ("Stack it up!", "Golden!", "Yum, pancakes!", "Flip-tastic!").

### Cookies

The ingredients stand on the counter round the cook's bowl: flour, sugar, butter, eggs, milk and chocolate chips. A recipe card over the station shows each one.

| Part | Body | What happens |
|---|---|---|
| **Fill the bowl** | Hold a hand over an ingredient (0.35 s), then hold it over the bowl (0.15 s) | In it goes the way that thing goes in: the flour puffs, the egg cracks, the chips sprinkle. Its picture on the recipe card gets a tick. After 45 s, whatever is left goes in by itself. "Everything's in!" |
| **Stir** | Hands moving round (big circles) | Hand travel counts while a hand moves faster than 1.2 shoulder widths a second. A meter fills and the batter thickens; 14 shoulder widths of travel make dough, and after 22 s it's dough anyway. "Cookie dough!" |
| **Scoop** | The scoop jumps into a hand that's seen; dip it anywhere in the bowl, then hold it over a spot on the sheet (0.15 s) | Dipped in the bowl, the scoop is full at once. Over a free spot, a ball of dough drops on. Six spots per sheet. After 40 s, the rest of the dough goes on by itself. |
| **Ready** | Nothing | The sheet glows and "READY!" shows over it. |
| **Oven** | Nothing | When every cook's sheet is full, "Into the oven!": the counters go and the oven fills the screen with all the cookies inside. They bake golden, the timer bell rings, "Cookies are ready!", and the station ends 6.5 s after the oven opened. |

- The bowl, the sheet's spots and the dip are big; the ingredients' pick-up areas don't overlap, and hands at rest pick nothing up (tests check both).
- A hint in the cook's colour shows for the first 4 s of each part: "FILL THE BOWL!", "STIR!", "SCOOP!".
- Words pop up as ingredients go in ("Yum!", "In it goes!", "Nice!").

### Burgers

Every cook makes three burgers and three ears of corn. A strip over each station shows that cook's three and three, pale until made, each filling in with a pop.

**1. The grill.**

| Step | Body | What happens |
|---|---|---|
| Tongs | Hold a hand up | The tongs are already in the hand that's seen (the right one first). Lift the other hand while the tongs' hand hangs down, for 0.8 s, and they change hands. If the tongs' hand is out of sight for 0.6 s they go to the other hand, or back on their hook. |
| Take raw food | Hold the tongs' jaws over a raw patty or cob on the platter (0.35 s) | It's in the tongs. The platter fills up again while more is needed. |
| Onto the grill | Hold it over the grate (0.22 s) | On it goes, sizzling. The grate holds two patties and one cob. |
| Cook | Nothing | A patty's edge browns as its underside sears; after 4.5 s it glows and "FLIP!" shows. A cob glows after 2.2 s and "TURN!" shows. |
| Flip or turn | Hold the tongs on it (0.35 s), or flick the tongs' hand up anywhere near it | A patty flips with a flare-up of flame; a cob turns. A patty's second side takes 3.5 s; a cob is turned twice. |
| Off the grill | When it shows "DONE!", hold the tongs on it, then over its plate | Patties go on the patty plate, corn on the corn plate below it, and the strip fills in. |

- A line under each grill says what to do: "Patties and corn onto the grill!", "Onto the grill!", "Onto the patty plate!", "Onto the corn plate!".
- Nothing burns: food waits, glowing, until it's turned. If the tongs are lost mid-carry, what they held goes where it belongs (raw food back on the platter, cooked food on its plate).
- A cook who has grilled everything sees "All grilled! Cheer on Blue!" (the other cook's colour), or "All grilled!" alone.
- When everyone is done: "All grilled! Time to dress them up!", and 1.8 s later the scene changes to the picnic table.

**2. The dressing table** (`dress.rs`). "Time to dress them up!"

| Step | Body | What happens |
|---|---|---|
| Patty | Hold a hand over a grilled patty on its plate (0.4 s), then over the bun | The patty goes on the bun. |
| Toppings | From the board, in any order: cheese (it melts), lettuce, tomato | Each goes on the burger. A hand that has just put something on the burger picks nothing up until it moves away (or 0.6 s pass), so the top bun only goes on when it's fetched. |
| Top bun | Fetch it and put it on | The burger is finished and joins the serving platter. |
| Butter | Take the butter knife from its dish and hold it over the cob | The cob glistens. |
| Salt | Take the shaker and hold it over the cob (0.45 s) | Salt falls from the holes; the cob joins the burgers on the platter. |

- The line under each station: "Put a patty on the bun!", "Onto the bun!", "Add toppings, then the top bun!", "Onto the burger!", "Top it off!", "Butter the corn, then salt it!", "Butter the corn!", "Now a little salt!", "Hold it over the corn!".
- Words pop up as burgers are finished ("Burger time!", "Looks delicious!", "What a burger!").
- A cook who is done sees "All done! Cheer on Blue!" (the other's colour), or "All done!".
- When everyone is done, "Burgers and corn for everyone!", and the station ends 2.5 s later.

**Nobody gets stuck.** After 120 s at the grill (90 s at the dressing table), "Let's finish up together!", and the station finishes one thing for each cook still going every 1.5 s until everyone is done. A test plays a whole Burgers round as a small child far from the camera, with jittery hands that aim a little off, and checks they finish unhelped in a reasonable time.

### Nothing is lost, nobody loses

- Nothing burns, spills or is lost: food waits until it's flipped or turned, and every move helps.
- There are no stars, grades, misses or rankings.
- Counts on screen are shared, and blank until the first one is made, so a "0" never shows.

## Players: one or two

`max_players` is 2. Each cook gets a complete station of their own, right in front of where they stand. Nothing is shared that one could take from the other.

| Case | Layout |
|---|---|
| Alone | One big station in the middle of the screen, drawn larger (close up, the work surface fills the screen). No second station or empty half. |
| Two | One station each, in their own half (about 30% in from the sides), drawn smaller to fit. The stations go left to right by where the cooks stand. |

Cooks are told apart by colour only: their see-through figure, their hands and forearms, the filling rings, an accent on their own griddle or grill, their hints and lines, and their name on the dinner table.

How two share the work: each cooks the same dish at their own station. The salad, pancakes and cookies counts are added together; the cookies go into one oven when both sheets are full; at the burgers, the dressing table comes when both have grilled everything, and a cook who finishes first is asked to cheer the other on.

## Flow

1. **The Play Card** (the SDK's shared setup; see `docs/SETUP.md` in the DadTainment checkout). The kitchen is behind it. Take a seat, choose the dish (the middle card on the carousel), and raise a hand to start.
2. **The core's count-in**, with the dish's start line.
3. **The station**: cooking, at once. The salad runs 40 s and the pancakes 60 s, with a clock at the top (the core's tick sounds over the last 5 s). Cookies and burgers end when they're made.
4. **The dinner table.** The timer bell, the core's cheer and fanfare. The dish sits on the table: a bowl of salad, a stack of seven pancakes with butter, a plate of six cookies, or two burgers and a cob. Over it, a headline for the dish ("Dinner is served!" for the salad, "Yum, dinner time!" for pancakes, "What a feast!" for cookies, "Chefs together!" for burgers when two cooked, "Hot off the grill!" for a cook alone), the shared line "Together you made 6 pancakes!" (alone: "You made ..."; left out if nothing was counted), and each cook's name in their colour with the same title for everyone: "Red Chef", "Blue Chef" (or whichever colours played), so nothing reads as a ranking.
5. **The end**, after 2.5 s: the core's band. KEEP PLAYING cooks the same dish again (the station is set out behind the count-in); GO BACK, or the quiet 45 s time-out, goes home. The core's back choice goes from a station back to the card.

## Setup (the Play Card)

| Step | Kind | Question | Options | Default |
|---|---|---|---|---|
| `dish` | Group (four cards on a carousel, the last and only step) | "What shall we cook?" | SALAD, PANCAKES, COOKIES, BURGERS | SALAD (or the `station=` start option; after that, the last dish chosen this session) |

- **Title:** "KITCHEN" (orange) "CREW" (gold).
- **Goal line:** "Cook a yummy dinner with your hands!"
- **Each card** shows its key art (`assets/cards/*.jpg`, captured from its station) and a "how" line:

  | Card | How line | Start line (alone / together) |
  |---|---|---|
  | SALAD | "Swing a hand down to chop!" | "Let's make a salad!" / "Let's make a salad together!" |
  | PANCAKES | "Hold the jug over the pan to pour, then flip!" | "Let's make pancakes!" / "Let's make pancakes together!" |
  | COOKIES | "Fill the bowl, stir, then scoop the dough!" | "Let's bake cookies!" / "Let's bake cookies together!" |
  | BURGERS | "Make 3 burgers and 3 ears of corn!" | "Let's grill burgers!" / "Let's grill burgers together!" |

- The card's own start line ("Let's cook!" / "Let's cook together!") is replaced by the chosen dish's line.
- **No per-player steps and no grown-ups' settings.** The card is called with `ghosts(false)`, since the cooks are their own figures on screen.
- Turning the carousel to another dish plays the core's join sound.

## The look

Everything is drawn in code at load (`art.rs`, `pieces.rs`, `paint.rs`), in a realistic rather than cartoon style: no ink outlines, light from a window at the upper left, soft contact shadows, specular highlights, and surface texture (wood grain, marble veins, brushed steel, char) baked into each vertex. Detail costs vertices once at load, not work each frame.

- **The kitchen:** a sunny home kitchen with subway tile, a marble counter and sage cabinets. Behind the Play Card it shows the cutting board with fresh produce.
- **The salad:** each cook's board, knife and salad bowl; lettuce, tomato, cucumber and carrot, each with its own slices.
- **The pancakes:** each cook's griddle with a splash guard, the batter jug, the spatula in its crock, and a plate. Pancakes show batter, bubbles, a setting edge, steam and a golden side.
- **The cookies:** the bowl and the six ingredients, the recipe card, a stirring meter, the baking sheet and the scoop, then the oven with the cookies baking behind its glass.
- **The burgers:** a backyard (sky, trees, fence, lawn and patio) with a gas grill on its cart for each cook (lid up, glowing coals, side shelves), the platter, the tongs and plates; then a picnic table with buns, toppings, the butter dish and the salt shaker.
- **The dinner table:** a wooden table under a warm lamp.

There are no quality tiers in the game.

## Sounds

`tools/assetgen/src/bin/kitchen_sounds.rs` synthesises every sound from code, so nothing is sampled:

| Sound | What it is |
|---|---|
| `chop.wav` | A knife through a vegetable onto a wooden board (a crisp snap and a woody knock) |
| `sizzle.wav` | Something landing in a hot pan (a burst of hiss); also a quiet sizzle every couple of seconds while food cooks |
| `flip.wav` | A quick whoosh (pancakes and burgers in the air) |
| `plop.wav` | Soft dough on a tray, an ingredient into the bowl, a tool put back |
| `pour.wav` | Batter, flour or sugar poured in (a soft sandy hiss); also the salt |
| `stir.wav` | A spoon scraping round a bowl |
| `ding.wav` | The kitchen timer bell |
| `music.wav` | An easy kitchen-radio loop in C major, 100 bpm, swung: walking bass, brushed snare, warm electric-piano chords and a whistled tune in the second half |

The core supplies the pick-up catch, pops, ticks, the cheer and the fanfare.

**No spoken lines.** The game calls no `ctx.say`; the words it shows ("Into the oven!", "Great flip!", and so on) are on-screen pop-ups only.

## Start options (`DAD_GAME_ARGS`)

| Option | What it does |
|---|---|
| `station=salad\|pancakes\|cookies\|burgers` | The dish the card opens on, the first visit. The older names `chop`, `stove`, `bake` and `grill` still work. |

Desktop check: `DAD_GAME=kitchen DAD_AUTOPLAY=1|2`. The bots play with simulated hands that reach where the station wants them and step over to reach the ends of the station; at the pancakes the first cook's bot flicks and the second's holds the blade under, and at the burgers the second cook's bot starts 6 s later.

## Tests

`cargo test -p kitchen` runs 24 tests:

- the Play Card asks only for the dish, on a carousel of four, and opens on the start option's dish; every dish has an id, card art and start lines, and the older names still work;
- the table line celebrates what was made together, with no grade, and never shows a "0"; the goal line fits on one line;
- "Chefs together!" is the headline only when two cooked (alone: "Hot off the grill!"), and no headline for a cook alone says "together";
- hovering fills a ring then picks up, wandering off drains it, and only hands in reach count;
- a flick counts once, and a slow lift isn't a flick;
- at the pancakes, cookies, grill and dressing table, every grab point is within easy reach (a bent arm, between hip and shoulder height, never above the shoulders) for a grown-up, a child, and a small child, close up and at living-room distance;
- hands at rest never pour, pick anything up or touch anything;
- the pancake places sit on the griddle; the cookies' targets are generous and their pick-up areas don't overlap; the toppings sit apart from the burger;
- a jittery small child far from the camera finishes a whole Burgers round unhelped;
- every scene and piece builds without bad numbers.

## Files

| File | What it holds |
|---|---|
| `src/lib.rs` | The game: the four dishes, the Play Card, the states (card, count-in, cooking, dinner table), the stations' layout for one or two cooks, the HUD and the dinner table |
| `src/stations.rs` | What the stations share (things in flight, the pop-up words, the mesh library, each cook's lane, hints and lines, the drawn hands and forearms) and the salad's cutting board |
| `src/stove.rs` | The pancakes: the griddle, jug, spatula and plate |
| `src/bake.rs` | The cookies: ingredients, stirring, scooping and the oven |
| `src/grill.rs` | The burgers' grill: tongs, platter, grate, plates, the three-and-three strip, the help after a long while |
| `src/dress.rs` | The burgers' dressing table: buns, toppings, butter and salt |
| `src/grab.rs` | Picking up and putting down by hovering, each cook's reach from their own body, the filling ring, the bots' hands |
| `src/motion.rs` | The hands' moves: a chop, a flick, stirring, where each hand is |
| `src/art.rs` | The scenes: the kitchen, board, griddle, oven, backyard, grill and picnic table, and the food's drawing |
| `src/pieces.rs` | The pieces the cooks handle: produce and slices, tools, pancakes, the bowl and baking things, patties and corn, plates, the dinner table |
| `src/paint.rs` | Painting helpers for the realistic look: lit surfaces, shaded discs and cylinders, noise |
| `manifest.json` | Id `kitchen`, title, subtitle "1-2 players - chop, cook, bake and grill a meal together", `max_players` 2, zones on |
| `assets/` | The sounds and music, and `cards/` with each dish's card art |

## Open items

None. (Fixed 2026-12-02: the `grill.rs` header now says corn is turned twice, as the code does; "Chefs together!" shows only when two cooked; both cooks get the same "Chef" title; `Cargo.toml` and `manifest.json` both say version 0.3.0.)
