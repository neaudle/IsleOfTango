# Isle of Tango 2

From the workspace root, use a current stable Rust toolchain with Cargo.
The game uses Bevy and needs a graphics adapter and driver. The simulation
and its tests can run without graphics.

## Build and play

```sh
cargo build --locked -p tango_game
cargo run --locked -p tango_game
cargo run --locked -p tango_game -- --help
```

`cargo run` also builds the game. Add `--release` before the separator for an
optimized build. With dependencies already cached or vendored, use
`cargo build --locked --offline -p tango_game`.

**Controls** · [Keyboard, mouse, controller and launch flags](crates/tango_game/src/help.rs)
are also printed by `--help`. Drive with WASD or the arrow keys. Escape closes
a panel or opens the menu. On a controller, Menu lists the buttons. Windows
uses XInput. Linux needs read access to `/dev/input/js*`.

## Saves

The game continues the last selected slot. Choose **Games** in the pause menu
to switch or start another game, or run `cargo run -p tango_game -- --new`.
For an isolated session, set `TANGO_SAVE_DIR` to a separate directory before
launching. The default is `.isle-of-tango/tango2` under your home directory.
The first slot uses `save.json`, later slots use folders such as `game-2/`,
and `current-game` records the selection.

F6 saves and F9 reloads. If loading fails, the game protects the existing
file. Check the seed or restore a backup before retrying. Switching away
from a protected game discards unsaved changes. If saving fails, retry
before choosing Quit Unsaved.

## Test

```sh
cargo test -p tango_core              # simulation and physics, no GPU
cargo test -p tango_game              # game session, controls and harness
cargo test --workspace                # both crates
```

Plain `cargo test` runs only `tango_core`. Use the relevant package or test
while iterating. Check player-facing changes in play.

- [Captures, mailbox request format and playtest commands](docs/PLAYTEST.md)
- [Code layout, save compatibility and extension points](docs/DEVELOPMENT.md)

Update these guides when a run, control, test or automation interface changes,
or when architectural guidance changes how someone should work. Keep gameplay
descriptions and progress reports out of the run guide.
