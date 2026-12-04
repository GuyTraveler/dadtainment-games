# Steel Showdown

Heavy combat machines in a televised steel pit: 1v1 or co-op vs AI robots, split screen for two. It is the rewrite of an earlier prototype, in the **Pit Lights** style.

- **Package:** id `bot-arena`; the crate is `game-modules/bot-arena`.
  - It builds on its own (its own `[workspace]`).
  - It is in `pack.sh`'s default list, so it goes into phone builds.
  - Its home-shelf entry is in the engine's `src/launcher.rs` (`KNOWN`).
- **Sounds and music:** `tools/assetgen/src/bin/steel_showdown_sounds.rs`, synthesized (no samples). The music ships as OGG.
- **Spoken lines:** `game-modules/bot-arena/say-lines.txt`, pre-rendered with DadTainment's `tools/tts` (Kokoro).
- **Lettering:** Barlow Condensed (SIL OFL 1.1, `assets/BARLOW-OFL.txt`), set from glyph images made by `tools/assetgen/src/bin/barlow_glyphs.rs`. The SDK only has the core's own round display font.
- **Card pictures:** `assets/cards/*.jpg`, rendered from the game (`DAD_GAME_ARGS="shot=card still=1 tool=<n> paint=<n> quality=0"`, cropped).

## The look (Pit Lights)

- **The pit:** a sunken square of bolted steel plates, each a touch out of true and hammered. It has seams, scuff swirls, skid marks and scorching, grime toward the walls, and painted start lines. Around it are a hazard-striped kerb, scratched polycarbonate walls on steel posts, and the drivers' platforms behind the glass.
- **The rig:** a truss round the top with lamp cans on every side, and four big top lights over the middle throwing columns of haze. This is the televised-event signature.
- **The crowd** is atmosphere, not a feature: dark, varied silhouettes set back in the haze, with gaps, hoods, caps and some arms raised. There are scattered phone lights and a few team-colour scarves and flags. No faces are lit.
- **The machines** are low and heavy:
  - chamfered armour, bolts, weld beads, chrome hydraulic rams;
  - wheels that turn with the machine's speed;
  - muted paint (Gunmetal, Olive drab, Desert sand, Slate, Primer), chipped at the edges;
  - **the team colour on one big panel** (the flipper's lid, the top plates) plus the stripes and the LED bar.

  In two-player the second driver's paint changes if it matches the first, so the two machines never look alike.
- **One material** (`shaders::METAL`) draws every opaque surface, by a material id per vertex.

## The machines

| Machine | Weapon | Gesture |
|---|---|---|
| Drum Spinner | A toothed drum across the nose: it bites and uppercuts | Arms out wide (spins it up) |
| Flipper | Its whole lid fires up on two rams and throws the other machine over | A scoop |
| Hammer | A long box-section arm and a heavy head on a low pivot tower at the back, swung over onto the other machine in a flat arc that clears its own chassis (tested at every point of the swing) | Both hands up, then down (slam) |
| Rammer | A V plough on a push frame that punches out as it rams | March in |
| Grabber | Forks on a four-bar link slide under and lift; a clamp closes on top | A hug |

Every machine braces with a squat: a striped steel plate rises in front of it.

## Modes: Versus and Team up (2026-11-28)

- **Two players choose** on the title: **VERSUS** (Red against Blue, as before) or **TEAM UP** (together against the computer's machines). Two steel plates at the top, pressed with the host's hand (1.2 s); the chosen one is edged in amber. Default: Team up. The answer is kept for the session (the Play Card's memory, key `mode`).
- **Solo always teams up**: the choice isn't shown; one driver takes on the computer's machines.
- **The seam for the Play Card** is `src/mode.rs`: the same choice as one group step, shown only with two players seated. The card's `Step::when` can't see the seat count yet, so the title draws it itself until the SDK has a seat condition (see `mode.rs`).

### Team up (co-op), `src/coop.rs`

- **Who you meet:** bout one **Ironside** (the patient flipper), bout two **Grinder** (the quick drum), and in the final bout **Big Iron**, the boss: a Hammer built 1.45× as big, slow to turn, gunmetal with the computer's amber.
- **Beating a machine:** the computer's machines run their power right down and **power down** (a gout of steam, sparks, the machine settles nose-down). A moment later the bout ends with a shared **"Together!"** (solo "Powered down!", the boss "Big Iron is down!"), in slow motion beside the player who landed the last hit. If the bell comes first, it's still "What a bout!". Players' machines are never out: they vent and rejoin as in versus.
- **Tag team:** a second player's hit on the same machine within 1.0 s of the first lands 1.3× harder, with a second spark fountain and the crowd up; "TAG TEAM!" shows in both halves at most every 8 s and is spoken once a match. At the bell, co-op with two shares one line ("4 tag-team hits together!") instead of two counts side by side. Drivers can earn the **Tag Team Hero** title.
- **Big Iron:**
  - **Telegraph:** its hammer rises for 1.1 s with a warning lamp flashing over it and a hydraulic rev and whine; every player in reach gets the "squat to brace" card (up to three times a bout).
  - **Slam:** it hits everyone in reach all round its front, then stands **open** for 2.2 s, steam venting from its sides ("IT'S OPEN! HIT IT!" the first two times): hits land 1.5× harder.
  - **Plated face:** hits from in front take less (×0.45 against two, ×0.7 solo).
  - **Needs both in 2P:** it goes after one player at a time and turns to the other every 7 s, or at once if its target is venting or on its back; the other gets round to its side.
  - **Solo can beat it:** less armour, and brace-then-hit-it-open works.
  - **Second wind:** knocked below 30% before three quarters of a bout's length, it powers back up to 65% once ("BIG IRON POWERS UP!", steam and a flash) and slams sooner after. Its armour also rises with the coach's skill, so the finale is the biggest fight for quick players too: 35–71 s on average across every tested child and pair (it was 16–25 s for busy and expert players before).
  - **No bell:** after most of a bout's length it tires (takes more from every hit), so the team always beats it. No clock in the HUD for that bout.
- **Difficulty:** the coach adapts the computer between bouts (eases after a bout the team didn't clear, rises after one it did). No per-player level: tested children (calm, busy, expert; solo and with a grown-up) all clear bouts and always beat Big Iron, and nobody is ever out.
- **Framing:** two players in co-op keep the split screen (each half chases its own machine against the machine it's after); the computer's power bar sits centred under the clock; both drivers' platforms are at the players' end.
- **The finish:** "CHAMPION TEAM!" with two, "CHAMPION DRIVER!" solo (beside the powered-down Big Iron).
- **Mid-match:** a newcomer joins the team (the bout restarts); if one driver leaves a versus match, the other teams up from bout one.
- **Phone budget:** three machines in the pit at Medium is about 97k triangles a view by the budget sum (`world::budget_n`), still under 100k; Big Iron is one machine drawn bigger. Not yet measured on a phone.

## How it plays

The rules are the earlier prototype's (tested), with these changes:

- **Launches tumble.** A flip throws the other machine up and over; a drum's uppercut tips it. One that lands on its back rights itself after 0.8 s.
- **Nobody is ever knocked out.**
  - Power never drops below one segment.
  - At that floor a machine overheats: it vents steam behind its brace plate, and no hits land for 2 s. Then it rejoins with a segment back.
  - Every bout ends on the bell.
- **Damage you can see:**
  - a top panel tears off below two-thirds power, and is welded back on in the repairs (it flies home);
  - below a third, dark smoke trails from the rear vent;
  - nuts and shards bounce and settle flat.
- **Hit-stop and slow motion:**
  - every clean hit freezes the bout for about two frames;
  - the biggest launch (a flip, or a drum uppercut that lifts) plays at 0.3× for 1.3 s with a punch-in beside the player who threw it;
  - it comes at most once every 9 s, so it stays special.
- **Positive only:**
  - Cheers are only for the players' good moves ("Sparks fly!", "Huge flip!", "Big slam!", "Nice block!", "Over it goes!", "Back on its wheels!", "Back in it!").
  - Every bout ends on a shared headline ("What a bout!"); who took it is only a small muted line.
  - The finish, "Champion drivers!", shows each driver's own title from their play (Launch Master, Big Hitter, Iron Wall, Comeback Kid, Steady Driver) and their highlights ("10 hits · 4 launches"). There is never a tally of bouts.
- **The voice is rare** (Holiday Cheer's Talk rules, `talk.rs`):
  - the bout titles;
  - the weapon's gesture once, at the first GO;
  - at most one standout cheer a bout, and only after 22 s of quiet;
  - never a repeat in a bout;
  - "Champion drivers!".
- **The driver card** (bottom left of each player's half) shows a figure doing the move that would help now, and its words. It picks the move from what the driver is doing:
  - the weapon after 8 s without it;
  - "turn to steer" after 3 s facing away;
  - "march to drive" after 3 s standing still;
  - "squat to brace" once, when a weapon is coming.

  It clears as soon as the move is done, and it works in every bout. In bout one's countdown it teaches the weapon.

The controls are the earlier prototype's gesture reader: turn the body to steer, march to drive, the machine's own gesture, squat to brace, and hands on head to pause.

**A player's machine never moves on its own** (it must never seem to play by itself). Standing still, it stands still: it doesn't creep in, the aim assist helps only while the player marches, and the Rammer rams only when marched in. The computer's machines still creep in to meet the players, and "march to drive" shows after 3 s standing still.

**The camera** sits low over the machine's shoulder, aimed between the two machines.
- Its heading follows the machine only while it's on its wheels; it holds while the machine flies, lies on its back or vents.
- Launches raise it and pull it back, more when your own machine is thrown.
- Each countdown opens with a crane down from high over a corner; the final bout comes from the other side, to its own music.

**The words** go in one cue band per half, one line at a time, with no pile-ups. The countdown's digit is in each half, never on the seam.

**The title and the finish** use the game's own steel pick plates (images, Barlow names, amber edge, arrow plates the host's hand can press). The machine turns on show, big; the driver stands back on the left. A steel cover with the name hides the first second while shaders warm up.

**Sound:**
- the motors (grains by speed) and the drum's whine (by its spin);
- metal impacts, a pneumatic flipper, heavy landings and steam;
- a crowd that swells on hits and launches;
- two music stems: the arena loop (about 92 s, with a lift and a breakdown over a crowd bed), and the final bout's faster stem.

## Rendering and the phones

| Tier | 3D scale | MSAA | Sun shadow | Rig spot lights | Crowd | Haze shafts |
|---|---|---|---|---|---|---|
| High (desktop) | 0.667 | 4 | 1 cascade | 5 real spots | full | all 12 |
| Medium (phone start) | 0.6 | 2 | none | baked floor pools | light | all 12 |
| Low (phone split) | 0.5 | 1 | none | baked floor pools | light | 8 |
| Lowest | 0.5 | 1 | none | baked floor pools | light | 6 |

**Triangles** (the test `pit::the_pit_fits_the_phone_budget`):

| Part | Triangles |
|---|---|
| The pit set | 11.3k |
| The light crowd | 17.2k |
| The full crowd | 103k |
| The haze cones | 0.4k |
| Each machine | 5–8k |

That makes a Medium view about 41k, so **split at Medium is about 82k a frame**, under the 100k budget. High is about 132k on the desktop.

Overdraw comes from the haze cones: 12 additive cones over the middle. Low drops to 8 and Lowest to 6. **Not yet measured on the S10e or S21 FE**: that is a phone check (`stats=1`, frame load per tier).

## Start options

- `DAD_GAME=bot-arena DAD_AUTOPLAY=1` (solo) or `=2` (split) plays matches with bots.
- `DAD_GAME_ARGS` options:
  - `stats=1`, `quality=0..3`, `bout=<s>`;
  - `tool=0..4`, `paint=0..4`;
  - `mode=versus|team` (pins the two players' choice);
  - `shot=slam view=side|chase tool=<n>` (the first machine loops its weapon on the title, for frame-by-frame captures);
  - `still=1`, `shot=card`;
  - `slow=<k>` and `stamp=1` (frame-accurate desktop captures).

## Tests (72 with co-op, `cargo test --release`)

- **Co-op (`coop.rs`, `mode.rs`, `lib.rs`):** simulated children (calm, busy, expert) solo and in pairs (calm + calm, a child with a grown-up, busy + expert) play whole co-op matches: they clear bouts, always beat Big Iron within about 75 s, and tag-team; players are never out; Big Iron raises its hammer before every slam; the plated face, the open moment and the tag team; the computer takes turns between two players and leaves a venting one alone; the machine powers down and the bout clears a moment later; each bout meets its own machine; the mode step only with two players, solo teams up; the bell is always shared; the split camera keeps your own machine (and clear of your teammate) through random co-op bouts; three machines fit the phone budget.

- **Rules:**
  - the computer's creep, and a still player's machine staying put (never ramming by itself);
  - the aim assist while marching;
  - steering and driving;
  - each machine fires only its own weapon;
  - the rammer;
  - out of reach;
  - the brace;
  - **at the floor it vents and rejoins, never out**;
  - **a flip overturns and self-rights**;
  - **a drum only tips**;
  - the kerb;
  - weapon balance;
  - a match.
- **The AI's fairness** with simulated children (calm, busy, expert) and every machine.
- **The gesture mapping** on noisy phone-scale poses.
- **Timing:** 2–3 minutes a match.
- **Matches:** autoplay matches finish; nobody ever out, never below the floor.
- **The camera** keeps your machine in view through a launch.
- **The finish:** no tally, titles from play.
- **The voice:** gaps and no repeats; the speech list is kind.
- **The art:**
  - machines stand on their wheels, low and wide;
  - muted paints;
  - tiers cost less;
  - loose panels settle flat;
  - lettering;
  - the phone budget.

## Status

Experimental: 1v1 or co-op vs AI robots. Known open items:

1. **Audio:** a listen on a TV (the new telegraph rev and power-down included).
2. **Phones:** frame load not yet measured on the S10e or S21 FE. Co-op with two players draws three machines in split: about 97k triangles a view by the budget sum.
3. **A real-body playtest:** steering, split play, and bracing on Big Iron's telegraph; whether a family wants per-player difficulty.
4. **The Play Card:** the mode choice waits for a seat-count step condition in the SDK (`mode.rs`); the title still uses the all-hands ready check while the plates are up.
5. **The 2P finish's first frame:** the BACK chip can cover Blue's head while the camera settles.


## Polish

**Fixes:**
1. **Split camera keeps your own machine.**
   - `chase_cam` checks where your machine lands in your half. If the usual framing would lose it, the camera leans toward it, pulls back and rises (up to six steps) until it sits in the lower part of the view.
   - The camera stays inside the walls.
   - It also pulls back while the other machine is tipped or on its back.
   - New test: `the_split_camera_keeps_your_own_machine_through_random_bouts` (6 random 60 s autoplay split bouts; your machine in your half in ≥ 99% of frames, never lost for more than 6 frames running).
2. **The pale dust ghost:** landing, self-righting and hit dust now spawn round the machine's footprint or between the machines, never inside a hull.
3. **The title:**
   - The pick plates sit higher, clear of the core's "Starting in" and "READY!" lines over the seat rings.
   - Solo, the instructions and paint name sit under the title, top left.
   - The machine on show sits higher.
   - Solo, the machine is the star: no driver on the title (the driver shows on the platform and at the finish). In two-player, each driver stands whole behind their machine.
   - In two-player, the pick plates are smaller, so the two pickers never overlap. The paint name is the paint the machine actually wears.

**Refinements:**
- **The punch-in** swings out to the side of the throw and frames the flying machine.
- **Fewer launch-and-right cycles:**
  - only a worn machine (under 60% power) goes right over;
  - a fresh one tips and lands on its wheels;
  - the computer's flippers fire 35% less often;
  - slow motion comes at most every 15 s.
- **"Comeback Kid"** is now "Never Gave Up", counting rejoins after venting, never being flipped. The highlights' "comebacks" are rejoins.
- **Stereo music** at 44.1 kHz: two takes of the noise, left and right.
- **Motor and whine grains** are 0.6 s with long fades, re-fired every 0.45 s, so they crossfade.

  Regenerated with `tools/assetgen/src/bin/steel_showdown_sounds.rs`.
- **The drivers on the platforms** are dark figures with a thin rim (realistic finish, rim 0.15), no longer neon.
- **The crowd:** a dim amber step light along every row, and more phone lights.
- **The finish:** the drivers' lines sit clear of the seat rings.
