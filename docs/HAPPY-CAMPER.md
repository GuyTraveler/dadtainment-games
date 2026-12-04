# Happy Camper

A day at camp for one or two players, built like Holiday Cheer: one camp
world (the hub) and a carousel of four activities, each a complete round, in
the **Northern Pine** look. Package id `happy-camper`, module
`game-modules/happy-camper`.

- **Models and textures:** the canoe, paddle, axe, log halves, ferro rod and
  waterfall sheet (`models/*.obj`) and the bark, end-grain and split-face
  textures (`assets/*.png`) were generated procedurally by this project's
  own scripts for the game's design renders, and are original work.

## The hub

The real camp seen from above (no diorama): tents, the fire ring and its log
seats, the woodpile and chopping blocks, the dock, the canoe landing and the
trail to the lookout flag, on the south shore of a pine-ringed lake. The
shared Play Card lays the four activity cards over it in the day's order
(Fishing, Canoe Trip, Trail Hike, Campfire). The camera drifts to the middle
card's corner of the camp and the light follows its hour (dawn, morning,
midday, afternoon). Everyone wears a ranger hat (a band in their colour) and
the hiker's backpack.

## Activities and controls

| Activity | Hour | Body | Round |
|---|---|---|---|
| **Canoe Trip** (`canoe.rs`) | morning | both hands sweep down one side = a stroke (one-handed counts smaller); the body turn steers (held through a stroke, so paddling never steers by itself). The guide line is only a picture: nothing but the player moves the canoe sideways; a rock stops the bow softly until the player steers round (or the current eases it past after 2.5 s) | ~2 min: launch, rock garden, calm water, rapids, the gentle falls (the camera cuts to the side for the drop), the pool, the lake home to the landing |
| **Campfire** (`campfire.rs`) | afternoon, dusk, night | lighting and toasting are seated on the log seats (the upper body is the player's), chopping is standing; chop: both hands up high, then down fast (bite, then split; crouch to set the next log); light: a quick scrape down, low (three strikes catch the tinder), then a hand dips low to place each kindling stick; toast: the stick follows the hands' height (low is closer), busy hands turn it, hands up to the chest pull it back | ~2.5-3 min: 3 logs each, the fire, about 70 s of marshmallows |
| **Lakeside Fishing** (`fishing.rs`) | dawn, then evening, turn about | an overhand cast (a hand by the head flung forward), the body turn aims; lift the hands to strike a bite; busy hands reel | ~2.5 min, the big fish about 1.5 min in (both reel it) |
| **Trail Hike** (`hike.rs`) | midday | march in place to walk (Lost Temple's stepping reader, shared as the same file); the body turn steers across the trail; a turn held at the fork's approach picks the way (with two, the screen splits while they're on different ways and joins again after); knees up high over the log and the creek's stepping stones; duck under the branch; hands to the eyes (binoculars) zoom in to spot | ~2 min: a log, a deer, the fork, a branch, the creek, a woodpecker, the eagle at the lookout |

Never a fail, a MISS or a comparison: bumps are soft and the rock still
counts; a fish never gets away; a toasty marshmallow is a nudge ("A bit
toasty! Turn it"); every count is shared ("6 logs split together"). Speech
is sparing (common.rs `Talk`); lines are in `say-lines.txt`, pre-rendered
with Kokoro into `assets/say/` by DadTainment's `tools/tts` (23 clips), so the
phone plays clips, never its own voice.

House rule at the fire: nothing that reads as worship. No fanning, no
cheering at it, nobody asked to raise or hold their arms toward it; the only
arms-up move (the axe) is at the chopping block, away from the fire, and the
round ends calmly.

## Start options (DAD_GAME_ARGS)

`game=fishing|canoe|hike|campfire`, `quality=0..3`, `stats=1`,
`at=<m>` (the canoes start that far down the river), `beat=light|toast`
(the campfire starts at that beat), `card=1` (key art: no words, no card).

## Sound

`tools/assetgen/src/bin/happy_camper_sounds.rs` synthesizes everything (our own
camp tune, the river, birds and fire ambiences, and each cue).

## Status

All four activities are on the card. The knee lift and the split view
still need a check on the phones.
