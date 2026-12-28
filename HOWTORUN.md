# How to run Isle of Tango

Tango 2 is written in Rust. The game is the `sim_preview` binary; everything
the rover and the island *do* lives in `tango_core`, which has no window,
renderer or engine in it.

```
cargo run -p sim_preview              # play (continues your save)
cargo run -p sim_preview -- --new     # start afresh
cargo run -p sim_preview -- --help    # keys and flags
cargo test -p tango_core              # physics and island checks, a few seconds, no GPU
```

Add `--offline` on machines that build from vendored crates.

## Keys

| | |
|---|---|
| W / S, Up / Down | throttle, brake and reverse |
| A / D, Left / Right | steer |
| Space | handbrake |
| Q | switch between manual crane and pointer assist |
| Mouse | swing and lift the arm, or point in assist |
| R / F | run the boom out / in |
| Left click / right click | close the claw on what it touches / let go |
| T (hold) | lever the rover back onto its wheels |
| Backspace (hold) | call for recovery to the last safe ground (costs half an island hour) |
| V | chase camera / mounted camera |
| C | free camera |
| Alt (hold) + mouse, wheel | look around the rover, zoom |
| M | map; click to drop or lift a pin |
| L | logbook of places found |
| P, Escape | pause; close a panel or open the menu |
| F6 / F9 | save / load |

Press Q for a close view. Move the pointer over an item and wait for the
green grab prompt. Left-click to take it, move over the rack, ground or
jetty cradle, then right-click to let go. Clicking acts immediately, even
mid-swing. Hold Alt and move the mouse to see around the rover. Press Q
again for manual control, including R and F.

Loose things are real objects. The 7 kg battery in the depot yard powers the
Saltgrass Jetty charger for as long as it sits in the cradle beside the post:
park right beside it (the arm is short), pick it up, set it on the lid rack,
drive it down, and set it in the cradle. The arm holds less the further out it
reaches, and whatever rides on the rack can slide off.

The save is one JSON file at `~/.isle-of-tango/tango2/save.json`
(or under `$TANGO_SAVE_DIR`). It is written when you leave and on F6.

## Why Rust and Bevy

- **Rover physics.** The rover is a rigid body on four sprung, driven wheels
  with a brush tyre model, written by hand in `tango_core::rover` and stepped
  at a fixed 240 Hz. It is deterministic, so a drive that tips the rover in a
  test tips it the same way in the game, and every number that matters
  (spring, motor curve, grip per surface) is one field in a plain struct that
  later upgrades can change.
- **Fast builds and playtesting.** The core crate compiles in seconds and its
  whole test suite, including a 1.2 km drive up the mountain, runs in about
  five. Only the thin `sim_preview` shell depends on Bevy.
- **Scalable simulation.** The world is a pure function of a seed and an
  authored layout, sampled on demand; the simulation is ordinary data stepped
  by ordinary functions. Hundreds of residents can be stepped without a frame
  being drawn, and Bevy's ECS is there for the parts that are drawn.
- **Cross-platform.** Rust and Bevy build the same source for macOS, Linux and
  Windows.
- **Headless testing.** `tango_core` needs no GPU. The real game also renders
  without a window for captures and scripted play, below.

## Tools without a window

```
cargo run -p tango_core --example map -- island.png            # the whole chart
cargo run -p tango_core --example map -- depot.png 2400 2200 400
cargo run -p tango_core --example journey -- "Windy Saddle"    # a stand-in drives there by road
```

Captures render the real game to PNGs under `target/` and print a one-line
JSON report (`Windowless capture: {...}`):

```
sim_preview 42 --minute 660 --capture-harbor --windowless-capture LABEL
sim_preview 42 --capture-town 2600 2400 160 --windowless-capture LABEL
sim_preview 42 --capture-views '[null,[2600,2400,160]]' --windowless-capture LABEL
```

Scripted play uses a mailbox folder:

```
sim_preview 42 --isolated-playtester-v1 MAILBOX LABEL --windowless
```

The game writes `response-0.json` and a frame when it has opened. Drop
`request-N.json` (N = 1, 2, ...) into the folder and it answers with
`response-N.json` and `frame-N-1.png`. Island time only passes while a request
is being answered. A request is `{"action": ...}` with one of:

| action | does |
|---|---|
| `forward`, `back` | hold the throttle forward or in reverse |
| `still` | let go of everything |
| `observe` with `seconds` (1-10) and `speed` (`1x` or `MAX`) | let the island run |
| `map`, `chronicle` with `open` | open the map; open or close the logbook |
| `visit-town` with `town` | a typed command, below |
| `close` | quit |

Typed commands: a place name sets the rover down there; `drive PLACE` or
`drive X Z` hands the wheel to a stand-in driver that keeps to roads;
`at X Z [HEADING]`; `throttle V`, `steer V`, `brake`, `stop`, `right`,
`recover`; `creep X Z` (a slow straight line that stops within 0.1 m, for
parking beside something); `arm SWING LIFT`, `boom V`, `grip`, `release`, and
`reach rack|cradle|battery|parcel|tote` or `reach X Y Z`, which works the arm
towards that spot; `assist` toggles the close view and `point X Y` moves
its pointer in screen heights from centre (right and down are positive,
`point 0 0.13` aims at the rack in the default view); `cam chase|mount|free`; `pause`, `resume`, `save`.

## What is not here yet

Sound (no audio library is available to this build yet), anyone to deliver the parcels to, residents, Tango TV, and anything on
the eastern island beyond its ground.
