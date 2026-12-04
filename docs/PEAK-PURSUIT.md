# Peak Pursuit (id `climb`)

A climbing game for the whole family. Each player's climber hangs on real holds; the player reads the route and climbs it with their own body, one hand or foot at a time. It's 1–2 players, and a level is one pitch of about 2–3 minutes.

## Levels

1. **Training:** an indoor gym, with the easy line only, big coloured holds and hints.
2. **Granite Gold:** a sunlit granite wall over a valley. Two lines start from one stance and fork, 1.2 m apart with the bolt line between them:
   - the easy line (yellow tape): jugs and slopers, about 0.55 m apart;
   - the harder line (blue tape): crimps, slopers and pockets, about 0.75 m apart.
3. Later: Sea Cliff Sunset, Ink Karst Mist, and an optional Exposure finale.

## How it plays

- **Preview.** Before each pitch, the camera looks up the route from the ground and pans it. The easy line's holds glow, then the harder line's, so the players plan.
- **Moving a limb.** The climber holds on with all four limbs, and one limb at a time leaves the rock (three points of contact).
  - The limb to move next is cued on the limb itself: a ring and a glow round the wrist or ankle in the player's colour. A banner in the player's colour names it ("Right hand: reach up!") for the first few moves and after 4 s without one.
  - Whichever hand the player reaches toward a hold it can take (nearer that hold than its own) leaves its hold and follows the player's. The other limbs hold on by themselves: nobody has to keep an arm up.
  - Every hold that limb can reach from here gets a ring in the player's colour.
  - Holding the reach on one for a moment (0.3 s easy, 0.42 s harder) grabs it. The engine carries the hand there in an arc and curls it round the hold.
  - On the easy line, a soft glow and a trail from the cued limb show the next hold of the line's beta (always for the limb that's cued or reaching), and the feet step up by themselves.
  - The player's reach is learnt as they move (`track.rs`): the long end of the last 8 s of arm lengths, so a spike never moves it and a first guess that was too long shrinks back.
- **The body.** The climber's body hangs where its four holds put it (`body.rs`). The demo climber, the hints and the tests use the same reach model.
  - The body can move to reach, but a stretched stance (a limb near its full reach, no feet on) shortens the next reach.
  - Nobody falls: an out-of-reach hold just doesn't light.
- **The leap (later levels).** A squat, then an explosive stand-up into a two-arm reach. The feet never leave the floor.
- **The top.** Outdoors: both hands on the lip, then a real mantle (`mantle.rs`): press up until the chest is over the hands, lean in and put a knee on the lip, step up and stand on the summit; one limb moves at a time. In the gym: both hands on the top holds, then lowered off on the rope.
- **The rope.** Led: from the harness down to the last quickdraw clipped (below the climber), down the bolt line beside the route to the belayer. The bolt line has a quickdraw on every bolt and an anchor (two bolts, chains, a ring) at the top, which the climber clips at the top-out. The climber wears a harness and a chalk bag.
- **Feedback.** Rare, warm praise ("Nice reach!", "Peak reached!"). A small height meter in the player's colour. No scores, no ranks.

## Routes (`route.rs`)

A route is set the way a setter does it: a climber's stances up each line, one move apart. At each stance:

- the opposite foot steps up first (onto a hand hold lower down when one is there: feet use the holds the hands left);
- then one hand takes a new hold, most of an arm's reach over its shoulder and a little outside it (the hands alternate sides);
- every third move (fourth on the harder line), a second hold for that hand: a side pull out wider, or higher and further in.

The moves in order are the line's **beta**. The demo climbs it, and the hints show it. The generator then climbs each beta with the body model and puts in any foot step a move needs. It resets a route (the next seed) that crowds or would fold an arm.

The tests (`body.rs`, `route.rs`, `mantle.rs`, `track.rs`):

- Every route reaches the lip by either line on 40 seeds, keeping three points of contact and never over-stretching. About one hand move in three has a second hold to choose.
- Few holds: at most 4 hand holds a metre on the easy line and 3 on the harder, with consecutive hand holds 0.45–0.75 m apart (easy) and 0.6–0.9 m (harder). The lines are 1.2 m apart, and no two holds are closer than 0.16 m.
- The arms: after each hand move, the arm the body hangs from is straight (≥ 120°, measured 180°). Every gripping wrist stays at least 0.20 m from the head (99% at least 0.24 m). The other arm, lower, is often a lock-off (median about 48°), never folded past 26°.
- The top-out mantle is on the rock every frame and never floats.
- The reach calibration ignores spikes and shrinks as well as grows.

## The engine's climbing pose

The pose uses the 3D tier's pinned limbs and body shape (op AVATAR3D_LIMB 90, op AVATAR3D_BODY 91; `dadtainment_sdk::scene3d::{Limb, LimbPin, Grip, BodyShape}`). The engine side is `dadtainment/src/scene3d/avatar2/limbs.rs`, with tests.

- **Limbs.** Each limb is solved with a two-bone reach that bends naturally:
  - elbows down and back from the surface, only a little out to the side (less still overhead: a hanging climber's elbows drop, they don't wing out);
  - a hand pinned by the face is kept clear of the head, and an elbow never folds past 26°;
  - knees out and a little forward;
  - the shoulder rises and comes forward on a long reach.
- **Moves.** A move to a new hold is an arc: it lifts off along the surface's normal, travels and places, eased.
- **Hands.** Each hand has its own joint at the wrist, turned so the palm presses on the surface, and a finger joint at the knuckles. The mitten's fingers curl round a hold (a pinch on crimps and pockets).
- **Body.** The upper body bends forward at the hips (lean), the hips move, and they shift over the foot that moved last.
- **Blending.** A limb that isn't pinned follows the player's tracked body, and a pin blends from it.

## Start options

`DAD_GAME_ARGS`:

- `level=train|granite|seacliff|karst`: the Play Card's first pick on a fresh start (the card then opens on the next level not yet climbed this session), or the demo's level
- `demo=1`: the climbers climb by themselves (no card)
- `players=1|2`: how many demo climbers
- `line=easy|hard`: the demo's line
- `seed=<n>`
- `preview=0`: no route preview
- `freeze=<secs>`: stop the demo then
- `trace=1`: log the next limb and its hold for a pose feed (`PP slot limb x y moves free`)

## Status

Experimental: a first playable version with Training and Granite Gold. Next:
- head clearance, judged from the game's camera (a gripping hand can still rest on the head as seen from the camera);
- an assist (the hold comes closer after about 4 s);
- a live camera run with an adult and a child;
- no float in the top-out (about 1 s today);
- the halos as soft chalk decals, and falling confetti.
