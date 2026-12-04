# Slipstream (package `racing`)

Kart racing: open-wheel racing sized down to go-karts, realistic and
gritty. The name is set in one place: `manifest.json` ("title") and `TITLE` in
`src/lib.rs`.

## The race

- Each player races as an individual against three computer challengers
  (Amber, Silver, Graphite). There are two players at most, each in their
  own half (Red on the left), and a solo player gets the full screen.
- Nothing shows a position, an order or a gap, and players are never
  compared. The cheers are OVERTAKE!, GREAT LINE!, USED THE KERB!, CLEAN
  SECTOR!, SLIPSTREAM!, PERSONAL BEST! and FINISH!. Each player's finish
  card lists only their own highlights, in words only with no counts, such as GREAT OVERTAKES! or LOVELY LINES!,
  and only for something they did.
- **The start:** five red lights, then LIGHTS OUT, after the core's
  count-in.
- **The ride cards** (Gentle and Lively) are kart close-ups captured from
  the game.
- **Throttle:** march in place. Without a march the kart cruises at about
  three quarters pace, so nobody is ever stuck.
- **Steering:** turn the body (the SDK's `Turning`, never a lean). With
  the body square to the TV, the kart follows the road. Turning moves the
  kart across the road, so nothing ever pulls the player.
- **The skill is the line.** Every named corner has yellow chevrons at
  the turn-in, green ones at the apex by the inside kerb, and white ones
  at the exit, with a matching TURN IN / APEX / EXIT cue at the bottom.
  Off the line in a corner the tyres scrub, and the inside of a curve is
  shorter.
- **The ride** is picked by each player on the Play Card:
  - Gentle: calm sideways steering, a wider tolerance on the line, and
    when the body is square the kart eases toward the line.
  - Lively: quicker steering and a tighter line.
- **Fair play:**
  - The challengers keep a steady pace of their own, with no
    rubber-banding.
  - They never block, and they make room side by side.
  - Now and then one makes an honest mistake at the signature corner: a
    lock-up and running wide.
  - Karts never crash: a barrier slows a kart, and a kart catching
    another follows it until it steers round.
- **Length:** each race is 2–3 laps, about 2–2.5 minutes (`race::laps_for`).

## Circuits

| Circuit | Length | Conditions | Signature corner |
|---|---|---|---|
| Harbour Street Circuit | 836 m | Bright afternoon, dry | Breakwater Hairpin (the lighthouse) |
| Oakwood Parkland Circuit | 1001 m | Golden hour, dry | Oakwood Esses |
| Ridgeback Hill Circuit | 746 m, climbing about 18 m | Overcast, wet: rain and spray | Quarry Hairpin |

## Files

| File | What it holds |
|---|---|
| `track.rs` | The circuits: spline, racing line, speed profile, corners |
| `race.rs` | The simulation, the challengers and the events (tested natively) |
| `driver.rs` | The pose reader: march and turn |
| `kart.rs` | The modelled kart (about 10k triangles) |
| `scenery.rs` | The circuits' worlds |
| `hud.rs` | The 2D layer |
| `fx.rs` | Smoke and spray |
| `quality.rs` | Tiers and the governor |

The sounds come from `tools/assetgen/src/bin/racing_sounds.rs`. The road, verge
and wall textures in `assets/tex/` are CC0 photo textures from Poly Haven
(`assets/tex/SOURCES.txt`).

## Open work

- a live session on the S21 FE, to tune the steer slew and the march threshold;
- profiling the two-player split on Low on the S10e and S21 FE under ThermalGuard;
- less haze in the Harbour town section;
- each player's sounds panned to their half, with a slight engine pitch offset each;
- a little more per-circuit variety;
- in two-player mode, each player's own kart kept inside their half at the finish.
