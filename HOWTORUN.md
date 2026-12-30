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

A new island starts in Cinema Tango. Press N (Y on a controller) to take the wheel,
and again to go back to watching.

The island is saved every minute, on pausing and on leaving, and opens where you left it.
It is in `Isle of Tango 2/island-SEED.tango` under `~/.local/share` (or `XDG_DATA_HOME`) on
Linux, `~/Library/Application Support` on a Mac and `%APPDATA%` on Windows. Each seed is an
island of its own.

```sh
cargo run --locked -p tango_game -- --new            # begin again; the old island is set aside
cargo run --locked -p tango_game -- --island FILE    # open or begin one in this file
```

With `--minute` or `--at` nothing is loaded or saved unless `--island` is there too.

| | Keyboard and mouse | Controller |
|---|---|---|
| Drive | W A S D or arrows | RT and LT, left stick |
| Handbrake | Space | A |
| Look round, zoom | Mouse, wheel | Right stick |
| Chompy fetches, sets down or fits a part | Left click | X or RB |
| Headlamps | F | Up |
| Chase or driver's view | C | Right stick click |
| Free camera, and back | V | Left |
| Tow home when stuck | Hold R | Hold Down |
| Open or close the map | M | View (Back) |
| Folded map in the corner | Tab | Right |
| Pause or resume | Escape | Menu |

The map opens at any time, over driving or Cinema Tango. The rover stands still for it.

| On the map | Keyboard and mouse | Controller |
|---|---|---|
| Move about | Drag, or W A S D | Left stick |
| Zoom | Wheel, or E and Q | RT and LT |
| Turn and tip; north up again | Right drag; N | Right stick; click it |
| Put in a flag, or take it out | Left click, or Space | A |
| Take back the last flag | X | X |
| Find the rover, or not | G | Up |
| Close | M or Escape | B, View or Menu |

In Cinema Tango, A and D (LB and RB) change subject and W (A) leaves the choice to
the director. The free camera flies with W A S D, E up, Q down and Shift to hurry
(left stick, RT, LT and LB).

Orange pennants mark parts for the rover. Bring one back to the depot yard: when Chompy
bobs with it, click to fit it. What comes off is in Chompy's mouth, to keep or put back.
Hats go on anywhere.

## Test

```sh
cargo test -p tango_core              # simulation and physics, no GPU
cargo test -p tango_core tides::      # only tests/tides.rs
cargo test -p tango_game              # game session, controls and harness
cargo test --workspace                # both crates
```

Plain `cargo test` runs only `tango_core`. Use the relevant package or test
while iterating. Check player-facing changes in play.

- [Captures, mailbox request format and playtest commands](docs/PLAYTEST.md)
- [Code layout and extension points](docs/DEVELOPMENT.md)

Update these guides when a run, control, test or automation interface changes,
or when architectural guidance changes how someone should work. Keep gameplay
descriptions and progress reports out of the run guide.
