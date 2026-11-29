# Development

## Building

airsplice-graphics needs airsplice-player checked out beside it: the
`.airsplice` file crate, the OMT, Syphon and Spout crates and a patched
`xattr` live there.

```sh
git clone git@github.com:techiemac/airsplice-player.git
git clone <this repository> airsplice-graphics
cd airsplice-graphics
cargo run --release
```

The Rust version is pinned in `rust-toolchain.toml`. Text uses the
system's fonts.

## Before a push

Run each of these once, after the last edit, and push only when all pass:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

and on Linux, in airsplice-player's Docker image (`cargo xtask linux`
there builds it), from the folder holding both repositories:

```sh
docker run --rm -v "$PWD/airsplice-player:/work/airsplice-player" \
  -v "$PWD/airsplice-graphics:/work/airsplice-graphics" \
  -v airsplice-graphics-linux-target:/target -e CARGO_TARGET_DIR=/target \
  -e CARGO_PROFILE_DEV_DEBUG=0 -w /work/airsplice-graphics \
  airsplice-player-linux sh -c "cargo clippy --all-targets -- -D warnings && cargo test"
```

A change to airsplice-player's crates also needs that repository's gates.

Each sample set in each theme, drawn as a contact sheet over a
checkerboard, to look at (a set and a theme to draw only those):

```sh
cargo run --release --example samples -- <folder> [set] [theme]
```

The renderer's timings at 1920×1080:

```sh
cargo test --lib render::draw::tests::timings -- --ignored --nocapture
```

## Conventions

- Never run `cargo fmt`. Match the surrounding style by hand.
- UI copy is short and plain: a label and its value, no hint lines. No em
  dashes in anything a user reads.
- Never commit hosts, keys or passwords.
- Tests that use the network listen on ports of their own (46400 to
  46499), never on 8100 (OSC), 8000, 6454 or 5568, where a running
  AirSplice tool may be listening.
