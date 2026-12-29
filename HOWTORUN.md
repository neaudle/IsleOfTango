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
are also printed by `--help`. Drive with WASD. The arrow keys, or a
controller's D-pad, open the rover's own menu while you drive. Escape closes
a panel or opens the game menu. On a controller, Menu does the same, and its
Controls page lists the buttons.

To move a control, open the menu's Controls page with the keyboard or mouse,
click its key and press another. Whatever was there changes places with it, and
hints follow. Shift, Ctrl, Alt and Escape stay put. Keys are named
as on a US keyboard, by where they sit. To give a tool a button or key of its
own, choose it in the rover's menu and press Y, or / on the keyboard.

For controllers, Windows uses XInput and Linux needs read access to `/dev/input/js*`.

A new game begins in the depot workshop with a bare frame on blocks. Bolt on
both axles, the drive and the battery, press U to put the spanners away, and
drive out.

## Workshop playtest

Run `cargo run --locked -p tango_game -- --workshop` to start at Tern Holm
with the spanners out. All loose fittings are laid out beside the rover.
Go from part to part with W/S and fit or remove with D/A, or click a part.
V changes the view; the low one has the settings. Press U to drive out between
the rows. On a controller use the D-pad, Y for the view and B.
Relaunch for a fresh supply. Saves and settings for this mode live under
`workshop/` in the save folder. Use Load there to revisit a build.

## Playtest page

Turn on **Playtest Page** in Settings and the menu, there and on the title
screen, gains a **Playtest** page. It goes straight to the test yard at Tern
Holm with every part, to any place, below a steep climb, or into a staged
situation, whatever the journey has reached. The hour, weather and rover
buttons change the scene you are in and leave the page open.

Your journey is put aside first and nothing done in a playtest is saved.
**Start Over** in the menu (or F9) replays the scene, keeping the build you
arrived with. **Back To My Journey** returns to where you left it.

## Saves

The game opens on a title screen. **Continue** goes on with the last game
saved or opened. **Load**, there and in the pause menu, lists every saved game
to open or delete. `cargo run -p tango_game -- --new` goes straight into a new
game. A new game is kept only once it is saved. Once you’ve saved,
**Save As New** in the pause menu keeps the previous save intact and
continues in a new slot. Subsequent saves, including autosaves, go there.
Leaving a game with unsaved
progress asks first, unless Autosave is on in **Settings**. For an isolated session, set `TANGO_SAVE_DIR` to a separate directory before
launching. The default is `.isle-of-tango/tango2` under your home directory.
The first slot uses `save.json`, later slots use folders such as `game-2/`,
`current-game` records the selection, and `settings` holds the player's
settings.

F6 saves and F9 reloads. If loading fails, the game protects the existing
file. Check the seed or restore a backup before retrying. If saving fails on
the way out, the game stays open so you can try again.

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
- [Code layout, save compatibility and extension points](docs/DEVELOPMENT.md)

Update these guides when a run, control, test or automation interface changes,
or when architectural guidance changes how someone should work. Keep gameplay
descriptions and progress reports out of the run guide.
