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

A new island starts in Cinema Tango. Press N (Y on a controller) to take the
wheel, and again to go back to watching.

To keep an island, run the same command each time, for example
`cargo run --locked -p tango_game -- --save my-island.save`. The game saves
every minute of play, when you pause after playing, and on normal exit.
Only one running game can write each island. Leave its empty `.lock` file
beside it. The system releases the lock when the game exits or crashes.
Without `--save`, play is temporary.
Use a different filename for another island. The seed, `--at` and `--minute`
are for new islands only.

Saves are for the same game build. An existing island opens paused.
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
| Surge, with a power cell on the rover | Hold Shift | Hold LB |
| Look round, zoom | Mouse, wheel | Right stick |
| Chompy fetches, sets down or fits a part | Left click | X or RB |
| Chompy hauls the rover the way you look | Hold left click, nothing loose near | Hold X or RB |
| Back on its wheels | Left click or any drive key | X, RB or drive |
| Headlamps | F | Up |
| Let go of the trailer, or hitch it | H | B |
| Chase or driver's view | C | Right stick click |
| Free camera, and back | V | Left |
| Open or close the map | M | Right |
| Keep the map in the corner, or not | Tab | Hold Right |
| Tow home when stuck | Hold R | Hold Down |
| Let time go by | Hold T | Hold View |
| The time, and the sun, tide and rain to come | Tap T | Tap View |
| Pause or resume | Escape | Menu |

In Cinema Tango, A and D (LB and RB) change subject and W (A) leaves the choice to
the director. The free camera flies with W A S D, E up, Q down and Shift to hurry
(left stick, RT, LT and LB).

The island waits while the map is open. Drag or W A S D (left stick) moves it, the wheel or
E and Q (RT, LT) zooms, a right drag (right stick) turns it and N (right stick click) puts
north back at the top. Click or Space (A) marks a stop, and X (X) rubs out the last. A
stop also goes once you reach it. The way there is yours to find from the hills, the water
and the roads. Names come from signposts and from going there.

Orange pennants stand by some of the parts for the rover. Bring one back to the depot yard: when Chompy
bobs with it, click to fit it. What comes off is in Chompy's mouth, to keep or put back.
Hats go on anywhere.

Old wrecked carriers lie about the hills, the first under a pennant, each with a heavy power cell or two beside it. A cell goes on the
rover anywhere, two at most, for a surge up a bank or along a road. The windows on its lid show
what is left. Standing still fills it slowly, braking and rolling faster. Or it goes in a street
lamp that has none: stop by the pole and click with the cell in his mouth. With nothing in his
mouth there, a click takes one off the rover first.

A trailer with some firewood on it stands in the depot yard. Back up to its bar and it is on, and
H (B) lets it go or takes hold of it again. Its four wheels are driven off the rover's pedal and
braked by its handbrake, so with it on you get away quicker and climb what you could not alone.
Backing up, steer as you would without it. Loaded, it is slower away and swings wide
if you take a bend flat out. Let the wheel go and it pulls straight. Stand still in line and it draws up close enough for Chompy to
load. If one of the two goes over, the other heaves it up again. Leave it by a house and they
will help themselves to the wood.

With a board in his mouth by a broken bridge, click and he lays it in the gap.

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
