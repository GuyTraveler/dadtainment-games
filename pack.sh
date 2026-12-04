#!/usr/bin/env bash
# Builds every game (or the ones named) and packs it into the dadtainment repository's
# bundled/games, so the next app build includes it.
#   ./pack.sh                 all games
#   ./pack.sh kitchen game-room some of them
# The packer is DadTainment's tools/dadgame, a small Rust tool built here
# on first use.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
engine="$here/../dadtainment"
packer="$engine/tools/dadgame"
if [ ! -f "$packer/Cargo.toml" ]; then
    echo "The dadtainment repository isn't checked out beside this folder ($engine)" >&2
    exit 1
fi
cargo build --quiet --release --manifest-path "$packer/Cargo.toml"
games=("$@")
if [ ${#games[@]} -eq 0 ]; then
 games=(play-place kitchen game-room pet-pals splat-squad neon-knockout skybound lost-temple mech-city lily-pond sky-show number-garden zombie-party holiday-cheer francci-redux climb bot-arena racing happy-camper)
fi
for g in "${games[@]}"; do
    "$packer/target/release/dadgame-pack" "$here/game-modules/$g" "$engine/bundled/games"
done
