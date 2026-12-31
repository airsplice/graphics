# Development

## Building

The `.airsplice` file crate, the OMT, Syphon and Spout crates, the
packaging code `xtask` calls, and the patched GPUI, `blade-graphics` and
`xattr` every Airsplice tool is built on are in
[airsplice-common](https://github.com/airsplice/common), which Cargo fetches by
the tag or branch in `Cargo.toml`. Nothing needs checking out beside this
repository. That repository's README says how to change a crate there
and this tool together.

```sh
git clone git@github.com:airsplice/graphics.git
cd graphics
cargo run --release
```

The Rust version is pinned in `rust-toolchain.toml`. Text uses the
system's fonts.

## Icons and packages

The icon is `assets/icon.svg`. `cargo xtask icons` draws the two icons the
build uses from it, committed beside it: `icon.png`, the Dock icon when
run with `cargo run` on macOS, and `icon.ico`, which `build.rs` embeds in
the Windows exe with the title. Rerun it after changing the SVG.

On macOS `cargo run` goes through `xtask/macos-run.sh` (the runner in
`.cargo/config.toml`), which starts the app from a bare bundle beside the
binary so the menu bar and Dock say "Airsplice Graphics".
`cargo xtask bundle` builds a release and packages it in `target/bundle`:
`Airsplice Graphics.app` on macOS (signed for this Mac only), and on Linux a `bin`
and `share` tree with the desktop entry and icons, to copy into `~/.local`
or `/usr/local`.

## Before a push

Run each of these once, after the last edit, and push only when all pass:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

and on Linux, in airsplice-player's Docker image (`cargo xtask linux`
there builds it), from the folder holding this repository:

```sh
docker run --rm -v "$PWD/graphics:/work/graphics" \
  -v airsplice-graphics-linux-target:/target -e CARGO_TARGET_DIR=/target \
  -e CARGO_PROFILE_DEV_DEBUG=0 -w /work/graphics \
  airsplice-player-linux sh -c "cargo clippy --all-targets -- -D warnings && cargo test"
```

A change to airsplice-common's crates also needs that repository's gates.

Each sample set in each theme, drawn as a contact sheet with each
graphic's name above it, to look at (a set and a theme to draw only
those, `all` for every one; `seconds` to draw each that long into playing
it once and not fully in, anything that is not a number for fully in;
`columns` for how many go side by side, 3 when left out). `plate` is what
the graphics are drawn over: `checker` (a grey checkerboard, to see the
alpha), or `bright` or `dark`, two pictures made in the example that
stand in for video, one bright and busy and one dark: a lower third has
to read over both. With an `id` (or `each`), graphics are written one to
a file at the full 1920 by 1080, and `both` as the plate writes one over
each:

```sh
cargo run --release --example samples -- <folder> [set] [theme] [seconds] [columns] [plate] [id]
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
  Airsplice tool may be listening.
