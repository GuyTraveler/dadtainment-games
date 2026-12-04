# DadTainment Games

The full-body motion games for DadTainment, the phone-based motion-game
console in the [dadtainment](https://github.com/GuyTraveler/dadtainment)
repository. Each game is a Rust crate built
to WebAssembly and packed as a game package that the app loads. Games run
sandboxed: they receive the players' poses and answer with scene changes,
and never touch the camera, the network or the GPU directly.

Some package ids keep a game's earlier working name (`number-garden` is
Sprout Quest, `play-place` Activity Land, `game-room` Leisure Lounge;
the table below lists each folder).

<table>
  <tr>
    <td><img src="game-modules/sky-show/assets/card.jpg" alt="Sky Show: two players at the end of a jetty painting the night sky with fireworks"><br><b>Sky Show</b></td>
    <td><img src="game-modules/lily-pond/assets/card.jpg" alt="Lily Hop: a red frog and a blue frog on lily pads"><br><b>Lily Hop</b></td>
  </tr>
  <tr>
    <td><img src="game-modules/splat-squad/assets/card.jpg" alt="Splat Squad: a town hall splashed with red and blue paint"><br><b>Splat Squad</b></td>
    <td><img src="game-modules/holiday-cheer/assets/card.jpg" alt="Holiday Cheer: two players decorating a tree in a snowy village"><br><b>Holiday Cheer</b></td>
  </tr>
</table>

## Games

All games take one or two players; one player always gets the full
screen. Every game is played and improved continuously, so expect
changes from release to release.

| Game | Package id | Folder | What you do |
|---|---|---|---|
| Activity Land | `play-place` | `game-modules/play-place` | Balloons, ball pit, bubbles and a bounce house |
| Beat Dojo | `neon-knockout` | `game-modules/neon-knockout` | Be the band: pick a song and an instrument, play the pads round your body |
| Francci | `francci-redux` | `game-modules/francci-redux` | Dance to the music on a 3D stage |
| Happy Camper | `happy-camper` | `game-modules/happy-camper` | A day at camp: fishing, a canoe trip, a trail hike and a campfire |
| Holiday Cheer | `holiday-cheer` | `game-modules/holiday-cheer` | Snowballs, sledding, a tree and a snowman |
| Kitchen Crew | `kitchen` | `game-modules/kitchen` | Chop, cook, bake and grill a meal together |
| Leisure Lounge | `game-room` | `game-modules/game-room` | A retro lounge of games: bowling, table tennis, hoops (with the Glow Net finale) and mini golf |
| Lily Hop | `lily-pond` | `game-modules/lily-pond` | Hop your frog home across the pond |
| Lost Temple | `lost-temple` | `game-modules/lost-temple` | Explore at your own pace and find the treasure |
| Mech City | `mech-city` | `game-modules/mech-city` | Walk giant mechs through a city and rebuild it |
| Peak Pursuit | `climb` | `game-modules/climb` | Read the rock, reach and climb to the top |
| Pet Pals | `pet-pals` | `game-modules/pet-pals` | Vet, grooming and play care for a puppy, kitten, lop bunny, guinea pig and duckling, close up with your hands |
| Phantasma | `zombie-party` | `game-modules/zombie-party` | Wake sleepy friendly creatures for a party and lead their procession |
| Sky Show | `sky-show` | `game-modules/sky-show` | Paint the night sky with fireworks, on the music's beat |
| Skybound | `skybound` | `game-modules/skybound` | Spread your arms and fly through floating islands |
| Slipstream | `racing` | `game-modules/racing` | Kart racing on three original circuits: march to drive, turn to steer (builds as its own workspace) |
| Splat Squad | `splat-squad` | `game-modules/splat-squad` | Throw paint balloons to bring colour back to a grey town |
| Sprout Quest | `number-garden` | `game-modules/number-garden` | A learning adventure: answer questions at your own level and raise a pet together |
| Steel Showdown | `bot-arena` | `game-modules/bot-arena` | Drive a combat machine in an arena: 1v1 or co-op vs AI robots (builds as its own workspace) |

Popcorn Party, the app's built-in four-player game, lives in the
`dadtainment` repository. Design notes for most games are in `docs/`.

## Setup

Check both repositories out side by side, with these folder names:

```
git clone https://github.com/GuyTraveler/dadtainment.git
git clone https://github.com/GuyTraveler/dadtainment-games.git
```

```
repos/
  dadtainment/          the app, engine and SDK
  dadtainment-games/    this repository
```

The games use the SDK straight from that checkout (relative paths in each
game's `Cargo.toml`), so an SDK change and the games that use it build and
test together. Use matching commits of the two repositories.

Needs:

- Rust (stable, edition 2024) with the WebAssembly target:
  `rustup target add wasm32-unknown-unknown`. Nothing else: `pack.sh`
  builds the engine's packer (`tools/dadgame`, Rust) on first use, and
  the asset generators in `tools/assetgen` are Rust too.

## Build

```
cargo test                 # every game's tests (native)
./pack.sh                  # build and pack all games into ../dadtainment/bundled/games
./pack.sh sky-show lily-pond   # or only some of them
```

`pack.sh` builds each game with
`cargo build --release --target wasm32-unknown-unknown` and zips
`manifest.json`, `game.wasm` and the game's `assets/` into
`<id>.dadgame` in the engine's `bundled/games/`. The app bundles every
package found there.

Steel Showdown (`game-modules/bot-arena`) and Slipstream
(`game-modules/racing`) each have their own Cargo workspace for now: test
them with
`cargo test --manifest-path game-modules/bot-arena/Cargo.toml` and
`cargo test --manifest-path game-modules/racing/Cargo.toml`
(`pack.sh` builds them like the others).

To play a game on the desktop, from the `dadtainment` checkout:

```
DAD_GAME=sky-show cargo run --release
```

The mouse moves Red's hands, hold **H** to raise both hands, **2** adds a
bot player, **Enter** starts. To put the games on a phone, build and
install the app from `dadtainment` (see its README).

## Writing a game

A game is a crate under `game-modules/<id>/`:

- `Cargo.toml`: `crate-type = ["cdylib", "rlib"]` and a path dependency on
  `dadtainment-sdk` from the engine checkout. Add it to the workspace
  `members` in the top-level `Cargo.toml` and to the default list in
  `pack.sh`.
- `src/lib.rs`: a type implementing `dadtainment_sdk::Game` (`new`, `update`)
  and `dadtainment_sdk::export_game!(YourGame);`. Each frame it reads the
  input (players' poses, gestures, buttons, time) from `Ctx` and answers
  with scene changes: meshes uploaded once, nodes spawned once and moved,
  text, sounds and spoken lines.
- `manifest.json`: `id`, `title`, `subtitle`, `version`, `protocol` (1),
  `max_players` (2 at most) and `zones`; `crate` when the crate name
  differs from the folder name.
- `assets/`: sounds, music, images and WGSL materials, stored in the
  package by name.
- `say-lines.txt` (optional): the game's spoken lines, pre-rendered to
  `assets/say/` with the engine's `tools/tts` (a Rust tool).

The SDK and its documentation are in the `dadtainment` repository:
`crates/dadtainment-sdk/src/lib.rs` (the API, with a minimal example),
`docs/PLATFORM.md` (the game contract), `docs/SETUP.md` (the shared setup
screen), `docs/PLAYERS.md` (seats and joining), `docs/SDK3D.md` (the 3D
tier), `docs/SDK-SPEECH.md` (spoken lines), `docs/SDK-PROFILES.md`
(profiles and saves) and `docs/GESTURES.md` (the gesture library).

House rules for every game:

- positive feedback only: no ranks, grades, accuracy figures or "MISS",
  and no comparison of one player's results with another's;
- players are named and shown by colour (Red, Blue), never by number;
- one or two players at most, and a single player gets the full screen;
- the setup screen is the shared Play Card, and the round ends with the
  engine's KEEP PLAYING / GO BACK choice;
- spoken lines only at real moments, with long gaps and no repeats;
- original names, characters and art: no recreations of existing games or
  brands;
- only assets you made, or ones under a licence compatible with
  Apache-2.0, recorded in `THIRD_PARTY.md`.

## Tools

`tools/assetgen` holds the asset generators, in Rust, as one crate with
its own workspace (so `cargo test` here never builds it); run them from
that folder:

- `cargo run --release --bin <game>_sounds` (`src/bin/*_sounds.rs`, and
  `game_room_music`): synthesise each game's sound effects and music
  from code (no samples), writing `.wav` and Ogg Vorbis files into the
  game's `assets/` (`-- --out DIR` writes elsewhere). Their random
  noise follows NumPy's generator exactly, so they rebuild the shipped
  sounds. A few games generate theirs from Rust tests instead (see
  `src/sfx.rs` or `src/sounds.rs` in `climb` and `number-garden`).
- `cargo run --release --features music --bin prepare_music`: downloads
  Francci's public-domain recordings from Wikimedia Commons, checks their
  hashes, cuts and loudness-matches them (credits in
  `game-modules/francci-redux/assets/MUSIC-CREDITS.txt`).
- `cargo run --release --features fonts --bin barlow_glyphs -- <font dir>
  ../../game-modules/bot-arena`: renders the Barlow Condensed glyph
  images used by Steel Showdown's lettering (needs the font files from
  the Barlow project).
- `cargo run --release --bin compare -- --dirs <shipped> <new>`: compares
  regenerated sounds with the shipped ones.

## Licence

Apache License 2.0 (`LICENSE`), for the code and the original art, sound
and music. Third-party components keep their own licences; they are
listed in `THIRD_PARTY.md`, and `NOTICE` carries the required notices.
