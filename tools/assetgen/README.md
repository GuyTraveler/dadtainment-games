# assetgen

The games' asset generators, in Rust: every game's synthesised sound
effects and music, Francci's bundled public-domain music, and Steel
Showdown's Barlow Condensed glyphs. One crate with its own workspace, so
the games' `cargo test` never builds it. Run everything from this folder.

## Sounds and music

```
cargo run --release --bin kitchen_sounds              # writes game-modules/kitchen/assets
cargo run --release --bin kitchen_sounds -- --out DIR # or somewhere else
```

One binary per game, `src/bin/<game>_sounds.rs` (plus `game_room_music`),
each writing that game's `.wav` and Ogg Vorbis files. Everything is made
from code, no samples. The noise and random choices follow NumPy's
`default_rng` stream exactly (`src/rng.rs`) and the filters are SciPy's
Butterworth designs with the same arithmetic (`src/filter.rs`), so the
generators rebuild the shipped WAV files byte for byte. Ogg files are
encoded with aoTuV, the tuned libvorbis, as ported to pure Rust by
`vorbis-enc`, at quality 0.4 (they were first made with the C aoTuV through
`vorbis_rs`; the two differ only by float rounding, so re-encoded files are
not byte-identical but are the same size and quality). Ogg files are read
back with `lewton` and MP3 sources with `nanomp3`, both pure Rust: nothing
here needs a C compiler.

To check a change against what ships:

```
cargo run --release --bin lily_pond_sounds -- --out ../../target/check
cargo run --release --bin compare -- --dirs ../../game-modules/lily-pond/assets ../../target/check
```

`compare` says IDENTICAL for byte-equal files and otherwise prints the
length, peak, level, the difference's level and how closely the loudness
envelopes follow each other. With `ASSETGEN_WAV_TOO=1` set, every Ogg is
also written as `NAME.ogg.wav` (the signal before encoding), and
`compare` checks that against the shipped `NAME.ogg`.

## Francci's music

```
cargo run --release --features music --bin prepare_music [-- --only ID,ID] [--cache DIR] [--out DIR]
```

Downloads each recording from Wikimedia Commons (cached in
`target/music_src`, SHA-1 checked), cuts the excerpt, fades and
loudness-matches it and writes `game-modules/francci-redux/assets/music_<id>.ogg`
and `MUSIC-CREDITS.txt`. The manifest and the licence audit are in
`src/bin/prepare_music.rs`.

It replaced the earlier Python script (`tools/music/prepare_music.py`,
retired 2026-12-04). Rebuilding all eight songs from the same sources gave
the same length to the sample, the same gain and the same RMS level
(within 0.1 dB) as the committed files, with the waveform difference
17-25 dB below the music (two different Vorbis encoders) and loudness
envelopes correlating at 0.9998 or better; `MUSIC-CREDITS.txt` is the
same apart from the line naming the tool. The committed `.ogg` files are
still the Python-made ones.

## Steel Showdown's lettering

```
cargo run --release --features fonts --bin barlow_glyphs -- <dir with BarlowCondensed-*.ttf> ../../game-modules/bot-arena
```

Renders every glyph to `assets/g{b,m}XXXX.png` with a soft shadow and
writes `src/glyphs.rs`. The fonts are the Barlow project's
(github.com/jpt/barlow, also Google Fonts' `ofl/barlowcondensed`).
