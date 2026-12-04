# Sprout Quest (package `number-garden`)

An adaptive learning adventure for one or two children, from kindergarten to about grade 6. It used to be called Number Garden; the package id is unchanged, so saves carry over.

The whole family raises **one pet together**, a little sprout creature that they name and dress. Each child answers their own questions, at their own level, standing side by side. Every question they finish is one of the pet's moves on a **pet adventure**: shy creatures come along the garden trail, and the moves cheer them up until they become the family's friends. Every skill a child masters blooms in **their own garden bed** for good. A warm voice reads the questions to the youngest players.

Everything is original: the names, characters, art, sounds and screens are all made in code. The genre (a learning game with a pet and creature encounters) is shared with others, but nothing is borrowed.

## What makes a learning game compelling (the research behind the design)

| Finding | What Sprout Quest does |
|---|---|
| **Challenge at the edge of ability.** Learning is fastest when about 85% of tries succeed (Wilson et al., 2019, *Nature Communications*, "The Eighty Five Percent Rule"). Adaptive difficulty is the best predictor of learning gains in game meta-analyses (Clark, Tanner-Smith & Killingsworth, 2016, *Review of Educational Research*). | A 33-rung ladder per child, plus a level knob within each skill that settles where they're right most of the time (learner.rs). A placement step finds an older child's rung within a couple of rounds. |
| **Spaced retrieval beats re-study** (Cepeda et al., 2006, *Psychological Bulletin*; Roediger & Karpicke, 2006, *Psychological Science*). | Leitner boxes per skill. Mastered skills come back after 2 and then 5 sessions, and a quarter of questions are due reviews. |
| **Autonomy, competence and relatedness drive play** (self-determination theory: Ryan, Rigby & Przybylski, 2006, *Motivation and Emotion*). | Autonomy: the family names and designs the pet. Competence: immediate success, with a hint always on the way. Relatedness: one shared pet, co-op adventures and friends made together. |
| **Collaboration raises interest without the costs of competition.** In Plass et al. (2013, *Journal of Educational Psychology*), collaborative maths play was the most enjoyed, and competition helped only the already-confident. | A single friendship meter that both children fill. Nothing is ranked, compared or lost. |
| **Praise effort and process, not ability** (Mueller & Dweck, 1998, *Journal of Personality and Social Psychology*). | Every finished question is a sunbeam and a move, first try or not. Praise differs for a first try ("Great thinking!"), after a hint ("Great trying!") and once shown ("Now you know it!"). |
| **Collections, growth and a long arc keep players coming back** (gamification review: Hamari, Koivisto & Sarsa, 2014, HICSS). Pets that grow and creatures to befriend are the genre's proven loop. | The pet grows through 6 stages and 6 things to wear. A Friends Book holds 12 creatures over 4 regions, and the regions open as the pet grows. |
| **Bodily movement linked to the content helps young learners** (embodied learning: Johnson-Glenberg et al., 2014, *Journal of Educational Psychology*). | One clear gesture per answer, towards where the answer floats. |
| **Pre-readers need the question spoken.** Audio support lets children work on maths before reading fluently. | Questions, hints and praise are read aloud for the youngest rungs. Everyone hears the adventure. |

Short sessions: a round is **2½ minutes**, with 2–4 creature meetings in it.

## Play

1. **The title** shows the family pet's name, stage and friends. **OUR PET** opens the pet screen; **GROWN-UPS** opens the progress view.
2. Children sit down and say who they are (who.rs, unchanged). Then a ready check and a countdown: "Let's go on an adventure!"
3. **The round.** Each child has their own board and four answer pads, at their own level. The family pet stands on the lawn: beside a lone player, or between two.
   - **A shy creature** walks along the trail ("A shy Puff Cloud is here! Let's cheer it up!"). It's grey, its eyes are half shut, and it sways.
   - **Every finished question** (by either child) is a **pet move**: the pet spins, and a glowing spark arcs over to the creature. Moves are Leaf Swirl, Petal Puff, Bubble Bounce, Sun Sparkle, Rainbow Bloom and Starlight Song, one more per stage, each its own colour. The spark lands in a burst of petals, the creature bounces, and its colours come back a step: it opens its eyes, blushes, then smiles.
   - **The friendship meter** (a row of stars at the creature's feet) only fills: 5 stars for one player, 8 for two.
   - **Full meter:** a fanfare, "Hooray! Puff Cloud is our friend now!" in the bright voice, and the creature dances, then skips off into the Friends Book. The next one comes along.
   - **A pick that wasn't it** goes gently pale. The right pad glows, and the board shows the picture and counts it out (the youngest hear the hint). Then it's on to the next question ("Now you know it!"). Every question still sends its move.
4. **The garden.** The camera rises over the beds and the new flowers bloom. The family's news shows in the middle ("23 sunbeams for Pip!", "New friend: Bumble Bean!", "Pip grew into a Little Bud!"). Each child's own news shows in their half ("12 questions finished!", "New flower: Adding within 10!"), never compared. Then **PLAY AGAIN** or **ALL DONE**.

### Answering (the pads)

The old middle answer (a push at the screen) was hard to choose, so the answers moved to four options on anchor blocks at the sides, up or down, as in Beat Dojo. So every question now has **four answers on four pads**, two each side of the player:

| Pad | Where (from the player's own shoulder) |
|---|---|
| High left, high right | out to the side and 30° up: about head height, never overhead |
| Low left, low right | out to the side and 50° down: about hip height, out beyond the hips |

Answers sit in reading order: high left, high right, low left, low right.

- **Reach out and hold.** A hand on a pad lights it, with a soft tick (the hover). Holding it there fills the pad with light from the bottom up. After **0.8 s** it's chosen: the pad pops with a whoosh. This is Beat Dojo's instrument-card hold (neon-knockout strike.rs `Picker`), copied into pads.rs. The games are separate packages, so the code can't be shared without an SDK change. A hand may slip off for 0.2 s (a lost wrist) without losing the hold.
- **Sized to each child.** Every pad sits along a reach from its own shoulder, 0.9 of the player's own arm out. The arm is measured from the pose (shoulder to elbow to wrist, the longest seen lately), and the shoulders' width too. A 4-year-old's pads sit closer in than a grown-up's. They're drawn round the avatar in 3D, eased so they stay still.
- **No accidental picks.** A wrist only counts on a pad when it's reached out: at least 0.4 of an arm beyond its own shoulder, and 0.55 of an arm from it. A hand at the hip, hanging, on the tummy, scratching the head, raised overhead or raised in front never touches a pad. Both hands on two pads (a stretch, or arms up in a V) is nothing. A hand already on a pad when the answers arrive must leave it first.
- **Read aloud.** For the youngest rungs, an answer is read as a hand rests on its pad for a quarter of a second: "seven", "cat", "circle", "B". Each answer is read at most once a question, and each read waits for the line before it, so there's no chatter.
- **A pick that wasn't it** goes gently pale (never red, and there's no buzzer). The right pad glows and pulses, and the board shows the picture and counts it out ("Let's count together!", read aloud for the youngest). Then on to the next question, with "Now you know it!" on the board. There's no try again: the answer is shown, and the question still counts as a pet move.
- Desktop keys: Left and Right move round the pads, and Enter chooses. Autoplay bots reach a simulated hand onto their pad and hold it.

**Four answers, adjusted** (skills.rs): every rung offers four. The near misses stay ones a child really makes:
- counting and adding: a step or two away at easy levels, one away when harder, never past 10 for counting;
- words: three real look-alike words each (cat: cut, hat, cap);
- shapes: four plainly different shapes at first (circle, square, triangle, star), then one look-alike (circle and oval);
- "Which is most?" (four dot groups: the biggest stands out by two, then by one);
- "Which is the biggest?" for numbers to 100 (the digits swapped, the same tens, a ten less) and fractions (the same bottom, or the same top);
- halves become at least sixths in equivalent fractions, so there are four believable answers.

## The family pet (pet.rs)

- **One pet per family**, named from 12 friendly names (Pip, Mossy, Clover, Pebble...). It has 8 colours and 3 kinds of ears: leaf, round or floppy. On the pet screen each button turns its choice when held, and the pet says hello in the bright voice. The family chooses from lists because there's no typing at sofa distance.
- **Sunbeams:** one for every finished question by anyone.
- **Stages:**

| Stage | Sunbeams | New look |
|---|---|---|
| Seedling | 0 | a round seed with a sprout |
| Sprout | 12 | arms and ears |
| Little Bud | 40 | a bud on its head |
| Bloomer | 90 | a flower on its head |
| Blossom | 170 | a leaf tail and petal collar |
| Grove Guardian | 280 | a leafy mane and glowing branch tips |

- **Things to wear**, by the family's sunbeams: a bow (10), a scarf (30), sunglasses (60), a flower crown (100), a cape (160) and a golden crown (250).
- **Saved for the family.** The core keeps saves per profile, so the pet is written to every family profile (key `pet`: `1:rev:name:colour:ears:sun:friends:visits:adventures`). It is read back from all of them, and the newest revision wins. A family of guests keeps it for the session. Tested: round trip, merge, and growth through every stage.

## Pet adventures (adventure.rs)

| Region | Opens at | Creatures |
|---|---|---|
| Sunny Meadow | Seedling | Puff Cloud, Bumble Bean, Dewdrop Snail |
| Ripple Pond | Sprout | Puddle Hopper, Ripple Duckling, Pebble Pal |
| Mushroom Wood | Little Bud | Mushy Cap, Glow Moth, Prickle Puff |
| Crystal Hill | Bloomer | Crystal Kit, Comet Pup, Bloom Sprite |

- The pet meets the first creature it hasn't befriended in an open region. Once all of those are friends, old friends come back to play ("Comet Pup came back to play!"). Nobody is met twice in one round.
- **Positive-only rules, tested:**
  - no hit points, and the meter never empties;
  - there's no "win" or "beat": the words are checked for them;
  - two children fill one meter together;
  - a wrong answer is a hint and a retry, and still sends a move.

## The skill ladder (skills.rs)

There are 33 rungs. Three are new, for the youngest, and are read aloud:

| Grade | Rungs |
|---|---|
| K | Counting to 5, **naming shapes**, counting to 10, **finding a word**, which is more, **first letters**, adding / taking away within 5 |
| 1 | Adding / taking away within 10, making 10, adding / taking away within 20, tens and ones |
| 2–6 | As before: comparing to 100 through multiplying decimals |

- **Naming shapes:** "Find the circle!". The pads hold drawn shapes: circle, square, triangle, star, rectangle, oval, diamond and hexagon. Four plainly different shapes come first, then one look-alike among them (circle and oval, square and rectangle). The hint says what makes the shape ("A triangle has 3 sides!").
- **Finding a word:** "Find the word cat!". The choices are real words that look alike (cat, cut, hat, cap), from 24 short sound-it-out words.
- **First letters:** the board shows "?un" and the voice asks "Which letter does sun start with?".
- New plants: **bluebells** for reading, and **gem flowers** for shapes. The beds now hold 4 rows.

Everything else about the ladder, the questions (generated, with real near-miss wrong answers) and the adapting (learner.rs: Leitner boxes, level, spaced review, placement) is unchanged.

## Speech (talk.rs, the SDK's `ctx.say`)

- **Read aloud:** the young rungs' questions ("What is 3 + 2?", "How many?", "Find the word cat!"), their hints, and praise. Each answer is read as a hand rests on its pad, once a question.
- **For everyone:** the welcome, "Let's go on an adventure!", the first "Reach out and hold your answer!", every creature's hello and friendship, and the pet growing and saying hello.
- Two children's lines queue; they never talk over each other.
- **Every line is pre-rendered** into the package (`assets/say/`, Kokoro-82M through `tools/tts` in DadTainment), so the phone only plays sounds. A test checks that everything the game can say is on the list (`say-lines.txt`, written by `SAY_LINES=1 cargo test -p number-garden write_say_lines`).
- Nothing in this game needs the phone's TTS today. A child's name would go to it.
- On an older core (no `FLAG_SPEECH`) the game plays silently, as before.
- The engine side and the choice of voice are covered in dadtainment docs/SDK-SPEECH.md.

## Adapting to each child (learner.rs)

This is unchanged; see the ladder's mastery, level, review and placement rules in the code's comments. Per-child **seeds** still count each finished question for the grown-ups' view. The buddy's growth and things to wear moved to the family pet.

## Who's playing (who.rs)

This is unchanged: guess and confirm, a picker, Guest and New player, asked once a session. It uses the engine's profiles and saves (dadtainment docs/SDK-PROFILES.md).

## The grown-ups' view

One child at a time:
- questions answered and rounds played;
- the family pet's stage;
- **Learning now**, **Next**, and "Mastered N of 33";
- the whole ladder (3 columns of 11) with each skill's state.

## Layout and house rules

- **1 player:** full screen, standing in the middle. The pet is on their left and the creature walks on at the right.
- **2 players:** each is centred in their own half, with their own board and four pads. The pet stands between them and the creature comes along the trail between their beds. Each player's pads stay in their own half, even for the broadest body (tested).
- **Positive only:** no MISS, no red X, no ranks, no comparisons, no losing. Tests check the words.
- **No salute-like poses:** the high pads are out to the side at head height, reached by an arm out to the side. A hand raised overhead or up in front never touches a pad (tested).
- **Visual stability:** the pads ease after the body and bob only slightly. Slow bobs and short eased animations elsewhere (a 0.5 s spin, a bounce, a dance). Nothing flashes.

## The swipe reader (swipe.rs)

The questions no longer use it; the who's-playing screens still do (yes or no, turning the picker).

Everything is measured in the player's torso lengths, from the middle of their shoulders.

- **A swipe:**
  - at least 0.42 torso sideways within 0.6 s, peaking at 1.5 torso/s or more;
  - more across than up;
  - ends past the body's middle on its side;
  - arrives, slowing at or below shoulder height.
- **A push:** the upper arm points at the camera (the elbow comes in close to the shoulder), the wrist is at chest height in front of its shoulder, held two frames. A clap never counts.
- **Reach and hold** (new):
  - the wrist at least 1.0 torso out to a side, between chest and shoulder height, about still, for **0.4 s**;
  - both arms out (a stretch) is nothing;
  - a hand already out when answers begin, or still out after an answer, must come back in first, so a hand left out never answers the next question.
- **It ignores:**
  - anything before the question has arrived, and the cool-down;
  - walking, clapping, raising a hand, scratching the head, stretching;
  - the swing back after a swipe.

### The bug a child met (fixed)

**Symptom:** swiping lit the answer bubble but the game never moved on.

**Cause:** the reader was fed twice a frame. During play, the identity screen's handler (`identity_input`) updated the seat's `SwipeReader` every frame, before checking whether an identity screen was even open. When a swipe completed, that first update fired it and dropped it, since there was no identity screen mid-round, and started the reader's 0.6 s cool-down. The question's own update (`step_seat`) then saw a reader in cool-down. Every swipe was consumed this way, so no swipe ever reached the question. The glow came from the reader's `lean`, so the bubble lit as if chosen. Desktop keys and autoplay bypass the reader, which is why it never showed there.

**Fix:**
- The reader is fed exactly once a frame per seat (`Seat::swipe`, cached by frame time).
- The identity screen reads it only while one is open.

**Regression test:** the lesson carried over to the pads. `a_childs_reach_and_hold_chooses_the_answer_and_the_game_moves_on` runs the whole game (title, ready, countdown, four questions) with a synthetic 4-year-old reaching onto each right pad. It asserts that each pad fills, chooses and is counted. The pad reader is likewise fed once a frame (`step_seat`).

## Tests

`cargo test -p number-garden` runs 57 tests:
- the pads (pads.rs), for a grown-up, a child of 8 and a child of 4, near and far:
  - every pad is reachable, with a straight arm or a lazy bent one;
  - the pads follow each body's measured arm and shoulders, high ones at head height and low ones at hip height, out to the side;
  - resting hands choose nothing (hanging, on the hip, on the tummy, scratching the head, overhead, raised in front, out level);
  - a stretch onto two pads, a quick pass, a hand left on a pad, and anything before the answers arrive choose nothing;
- the whole game: a child's reach and hold chooses; resting hands never answer; a pick that wasn't it shows the answer and moves on;
- the swipe reader (who's playing);
- the pet's growth and saves;
- the adventure's rules and words;
- the ladder's questions, including shapes, words and letters;
- the spoken-line coverage;
- art integrity, the learner and who's playing.

## Desktop

    DAD_GAME=number-garden DAD_AUTOPLAY=1 DAD_PROFILES=<scratch>/profiles.txt dadtainment.exe

Start options (`DAD_GAME_ARGS`):

| Option | What it does |
|---|---|
| `who=guess\|pick\|guest\|new` | What the bots answer "who are you?" with. |
| `round=<secs>` | The round's length. |
| `accuracy=0..1` | The bots' right first tries. |
| `skill=<key> level=0..1` | Every question from one skill (`shapes`, `words`, `letters`, `add10`...). |
| `garden=<n>` | A guest's garden starts with n skills grown. |
| `pet=<sunbeams>` | The session's pet starts grown, with friends and a colour, for screenshots. |
| `screen=grown\|pet` | Opens the grown-ups' view, or the pet screen. |
| `quality=0..3`, `stats=1` | As before. |

Left and Right move round the first seat's pads, and Enter chooses. On the pet screen, left and right turn the colour.

## What needs the phone

- **The pads with real children:**
  - that a small child reaches all four pads at sofa distance, and that 0.8 s feels right;
  - that nobody picks one by resting a hand at the hip;
  - that the measured arm length settles quickly and holds steady on the camera's pose.
- **Speech:**
  - clip loudness against the music;
  - whether queued lines feel too chatty with two young players.
- **Frame rate** on the S21 FE at Low, with the pet, the creature and up to 6 sparks.
- **Saves:** that the family pet appears for every family profile the next day.
