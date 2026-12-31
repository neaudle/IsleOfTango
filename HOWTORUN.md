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

The game opens on its main menu, over the last island you played or a new one.
Take the wheel or watch. N (Y on a controller) changes between the two at any time.
Escape (Menu) brings the menu back. Choose with the mouse, the arrows and Enter, or the
D-pad and A. From there you can start another island, go to or delete one you have kept,
and look up the controls. Going to another island closes the window and opens it again.

An island is kept from the moment you begin to play on it. The game saves
every minute of play, when you pause after playing, and on normal exit.
Islands are in `~/.local/share/isle-of-tango/islands` (or under `XDG_DATA_HOME`),
`~/Library/Application Support/Isle of Tango/islands` on a Mac and
`%APPDATA%\Isle of Tango\islands` on Windows. `--islands FOLDER` keeps them somewhere else,
`--open NAME` goes straight to one and `--new` starts one.

`--save my-island.save` uses that file instead, whether or not it exists yet.
Starting with a seed, `--at` or `--minute` and no `--save` gives a passing visit that is not kept.
Those three are for new islands only.
Menu islands keep the last distinct checkpoint beside the current one as
`NAME.save.previous`. If the current save is empty or fails a checksum,
the game tries that checkpoint and tells you when it opens an earlier save.
Progress since that checkpoint is lost. Deleting an island removes both files.
Explicit `--save` paths still keep just one checkpoint.

Only one running game can write each island. Leave its empty `.lock` file
beside it. The system releases the lock when the game exits or crashes.

Saves are for the same game build. The menu lists one it cannot open as `OTHER VERSION`
and leaves it alone. An existing island opens paused.
Press Escape or Menu to continue. A moving rover keeps its momentum,
so you can hold the brake as you resume.
All four views resume where you left them, including the angle of the
driver’s lens, the free camera’s position and Cinema Tango’s current shot.
The game also remembers a pinned subject and the corner map setting.

To try another route from your last checkpoint, even while the original
game is running, open a copy. The copy starts paused. Press Escape or Menu to resume.

```sh
cargo run --locked -p tango_game -- --from my-island.save
cargo run --locked -p tango_game -- --from my-island.save --save detour.save
```

The first command leaves no progress behind. The second saves the detour
on the usual schedule and requires a new filename. Continue it later with
`--save detour.save` alone. Neither command writes to `my-island.save`.

| | Keyboard and mouse | Controller |
|---|---|---|
| Drive | W A S D or arrows | RT and LT, left stick |
| Handbrake | Space | A |
| Look round, zoom | Mouse, wheel | Right stick |
| Look closer at somebody, something or a house | Hold right click or I | Hold LB |
| Chompy fetches, sets down or fits a part | Left click | X or RB |
| Chompy's grapnel: he spits it out on a rope | Left click at something further off, hold to be pulled | X or RB |
| Back on its wheels | Left click | X or RB |
| Headlamps | F | Up |
| Let go of the trailer, or hitch it | H | B |
| Chase or driver's view | C | Right stick click |
| Free camera, and back | V | Left |
| Open or close the map | M | Right |
| Keep the map in the corner, or not | Tab | Hold Right |
| Tow home when stuck | Hold R | Hold Down |
| Let time go by | Hold T | Hold View |
| The time, and the sun, tide and rain to come | Tap T | Tap View |
| Pause and the main menu, or resume | Escape | Menu |

In Cinema Tango, A and D (LB and RB) change subject and W (A) leaves the choice to
the director. Holding right click, I or B looks closer at whoever the picture is of.
The free camera flies with W A S D, E up, Q down and Shift to hurry (left stick, RT,
LT and RB).

The island waits while the map is open. Drag or W A S D (left stick) moves it, the wheel or
E and Q (RT, LT) zooms, a right drag (right stick) turns it and N (right stick click) puts
north back at the top. Click or Space (A) marks a stop, and X (X) rubs out the last. A
stop also goes once you reach it. The way there is yours to find from the hills, the water
and the roads. Names come from signposts and from going there.

Click at something out of reach and Chompy spits a grapnel at it, up to 15 m, and hauls on the rope
with his teeth. A small orange spot shows what it would catch in. Loose things come to you by themselves. Hold on to a tree, a post,
a rock or a house and he winds the rover in to it, up banks the wheels only slide on. Back off while
you hold and he lets you down again. Let go of the button and he lets go. Grass and earth give him
something to pull on too, but not much, and paving gives him nothing. A trailer you have left comes
rolling back to you while you hold.

Orange pennants stand by some of the parts for the rover. Bring one back to the depot yard: when Chompy
bobs with it, click to fit it. What comes off is in Chompy's mouth, to keep or put back.
Hats go on anywhere.

A trailer with some firewood on it stands in the depot yard. Back up to its bar and it is on, and
H (B) lets it go or takes hold of it again. Its four wheels are driven off the rover's pedal and
braked by its handbrake, so with it on you get away quicker and climb what you could not alone.
Backing up, steer as you would without it. Loaded, it is slower away and swings wide
if you take a bend flat out. Let the wheel go and it pulls straight. Stand still in line and it draws up close enough for Chompy to
load. If one of the two goes over, the other heaves it up again. Leave it by a house and they
will help themselves to the wood.

Somebody with a long walk will wave at an empty trailer. Stop beside them and they climb on: one
grown-up, or two children. They point the way they want to go. Stop near there and they get
down. They are heavy, and they have only their hands to hold on with, so go easy round the bends.

The flat trucks by the road belong to everybody but you. People drive them when they have a long way
to go, pick each other up, and leave them wherever they got to. They stop for you, or go round.

With a board in his mouth by a broken bridge, click and he lays it in the gap.

Chompy can pick up a fish somebody has landed. Left by any door, it is that household's supper. Drive about
near a float and nothing will bite there.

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
