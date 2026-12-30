# Playtesting and automation

[Build and controls](../HOWTORUN.md) · [Architecture](DEVELOPMENT.md) ·
[Captures](#captures) · [Mailbox](#mailbox) · [Typed commands](#typed-commands)

## Core examples

Run from the workspace root. These tools use the simulation without a renderer.

```sh
cargo run -p tango_core --example round -- 8
cargo run -p tango_core --example houses
cargo run -p tango_core --example day -- Pell
cargo run -p tango_core --example crowd -- 18 300
cargo run -p tango_core --example airtime -- 3
cargo run -p tango_core --example forecast -- 3
cargo run -p tango_core --example cost
cargo run --release -p tango_core --example lapse -- 8
cargo run -p tango_core --example fireside -- 16 8
cargo run -p tango_core --example patch -- 8 10 6
cargo run -p tango_core --example strand -- 2560 2960 2500 2600
cargo run --release -p tango_core --example feel
cargo run --release -p tango_core --example feel -- road "Saddle Road"
cargo run --release -p tango_core --example ledges
cargo run --release -p tango_core --example relief -- 100
cargo run --release -p tango_core --example grid -- 2700 2260 2960 2500 20
```

[Examples](../crates/tango_core/examples) include a road drive, households,
a resident's day, crowd timing at an island hour for as many people as you
say (today's number, 100 and 300 if you do not), what Cinema Tango chooses to
show at each hour, watched for so many minutes, and a forecast in days. `cost`
times making the island, asking about the ground and a minute of play in
several places. Run it before and after adding anything to the simulation.
`lapse HOURS` runs the island on with the rover parked, and prints how long the island hours
take and a fingerprint of how it all ended. A change meant only to make things faster must
leave the fingerprint as it was.
`feel` times getting away, stopping, turning, sliding and gathering it up on each
surface, and finds the steepest slope it climbs there. Run it before and after touching
the rover. `feel road NAME [CRUISE]` drives one road both ways and says how fast it
went, how often it went over and where it stuck. `feel road all` drives every road:
run it after changing the rover or a road's line.
`feel way X,Z X,Z` plans a way across country for each lot of parts and drives it, to see
which arrive. `feel line X,Z X,Z ...` drives through the points as given instead, in one go.
`feel pedal X,Z HEADING` holds the pedal down there with nobody steering.
Put `with BushTyres,RallyMotor` first to do the others on those parts.
`spots X,Z` lists level, clear places by a road near there, to leave a thing.
`ledges` lists every place by a road where the ground drops with no width at all.
Run it after changing any rule that digs or banks the land.
`relief 100` prints how each road goes up and down, every 100 m of it.
`fireside HOUR HOURS [LENGTHS]` prints how much wood the evening fire has and who is
round it (`*` for those it drew out or kept), with that many more lengths delivered first.
`patch HOUR HOURS [HANKS]` follows the cabbages from the beds to the tables, with that many
hanks of kelp laid on the beds first. In the ground `+` means fed and `gone` means picked.
`strand` lists places along the shore, X from and to, then Z, where a thing could wash up.
`grid` prints how high the bare land is (from X Z to X Z, step), to lay a road by.

## Captures

Build `cargo build --locked -p tango_game` first. Below, replace `tango_game`
with the path to that executable (usually `./target/debug/tango_game` or
`target\debug\tango_game.exe`) or use `cargo run -p tango_game --` in its
place. Windowless rendering still needs a working graphics backend.

```sh
tango_game 42 --minute 660 --capture-harbor --windowless-capture LABEL
tango_game 42 --capture-town 2600 2400 160 --windowless-capture LABEL
tango_game 42 --capture-pose 2600 250 2400 at 2600 0 2410 60 --windowless-capture LABEL
tango_game 42 --capture-views '[null,[2600,2400,160]]' --windowless-capture LABEL
```

Use the build SHA as `LABEL` to identify the run. The game echoes it in
`Windowless capture: {...}`, along with the camera, the rover's position and
the weather. For people, cargo and the rest of the state, use the mailbox.
Keep `--windowless-capture LABEL` last.
Files under the working directory's `target/` use fixed names and can be overwritten.

- `--capture-harbor` gives the chase view in `harbor.png`.
- `--capture-town X Z SPAN` gives an overview in `town.png`, span in metres.
- `--capture-pose EX EY EZ at TX TY TZ FOV` looks from eye to target in
  `pose.png`. Field of view is in degrees, clamped to 10–120.
- `--capture-views JSON` takes a nonempty array of harbor (`null`) and town
  (`[X,Z,SPAN]`) views at one paused moment. Output starts at `view-0.png`.

The optional unsigned seed comes first and defaults to 42. Set island time
with `--minute M`, position with `--at X Z [HEADING]` (degrees), and size
with `--window-size W H` (640–4096 by 480–4096, default 1440 by 900).
See [startup](../crates/tango_game/src/main.rs) and the [capture and mailbox parser](../crates/tango_game/src/parts/harness/mod.rs).

## Mailbox

Create an empty directory and pass its **absolute path** as `MAILBOX`.
Use a fresh folder for each session. Omit the final flag for a visible window.

```sh
tango_game 42 --isolated-playtester-v1 MAILBOX LABEL --windowless
```

Wait for `response-0.json` and its opening frame. Write each request to a
temporary file in the mailbox, then rename it to `request-N.json` starting at 1.
Wait for `response-N.json` before incrementing N. Each file contains one JSON
object. For example, send these as three separate requests.

```json
{"action":"watch-now"}
```
```json
{"action":"observe","seconds":2,"speed":"1x"}
```
```json
{"action":"command","text":"cinema next"}
```

| Action | Effect or additional fields |
|---|---|
| `still` | Take a look. |
| `observe` | Integer `seconds` from 1 to 12. Use `speed` of `1x` or `MAX` (4×). |
| `watch-now` | Enter Cinema Tango. |
| `forward`, `back` | Hold W or S for 2 s, in the chase view. |
| `command`, `visit-town` | Put a typed command in `text` or `town`, respectively. |

Time waits between requests. Check `status` (`observed` or `unavailable`) and
`summary`. On success, inspect `images` and `frame-N-1.png` alongside
`presentation` and [the rover report](../crates/tango_game/src/parts/harness/report.rs).
Residents and cargo more than 60 m from the rover get a short entry or
none.
To end a raw session, rename the mailbox directory after the last response.
The game exits when the original directory disappears.

**When using the play tool** instead of writing files, build the current
checkout first. Use `start`, send commands as
`{"action":"visit-town","town":"cinema next"}`, then use `close` to end
the session. The tool accepts observations of 1–10 seconds and command strings
up to 64 characters. Rebuild and start a new session after edits.

## Typed commands

Send one line per request. Brackets mark optional arguments. Separate
commands below are shown in individual code spans.


- `cam chase`, `cam mount`, `cam free` select a camera. In chase or mounted view,
  `glance DX DY [WHEEL]` adjusts the view in pixels with optional
  scroll steps. `glance off` releases the view.
- `keys` presses the player's own keys, which tests the controls themselves. Name
  what is held, then for how many seconds, as often as you like up to 20 s:
  `keys W 2 W D 1.5 SPACE 1`. Letters, `UP`, `DOWN`, `LEFT`, `RIGHT`, `SPACE`, `SHIFT`,
  and `ESC` are keys. `CLICK` is the left button, `LOOK300x-40` the mouse moving
  that many pixels a second. A `watch` shot stays up while driving.
  `keys T 8` lets nearly seven island hours go by, unless something wakes the driver first.
- `cinema` enters Cinema Tango. `cinema NAME`,
  `cinema otters` and
  `cinema rover` follow a subject. Use `cinema next`, `cinema prev`, `cinema auto` or `cinema off`.
  The `cinema` report identifies the subject, framing and alternatives.
- `watch SUBJECT [DISTANCE] [DEGREES]` sets a test camera. Use a resident's
  name, `rover`, or `otters`. Some shots choose their own angle. `watch off` clears the shot.
- `at X Z [HEADING]` puts the rover there. `bring TAG` lays a tagged item by its nose and
  `fit TAG` puts a part straight on, wherever it is: `bush-tyres`, `rally-motor`,
  `long-springs`, `hard-hat`, `sombrero`, `sou-wester`, `road-tyres`,
  `stock-motor`, `stock-springs`, `duck`, `captains-cap`, `floats`, `step-boards`.
  The `parts` report lists what is on it.
- `weather rain`, `weather fair` and `weather auto` hold the sky or let it go again.
  The river is up at once in held rain.
- `topple [DEGREES]` rolls the rover to its right, onto its side unless told how far. Then
  `keys CLICK` or any drive key has Chompy push it up.
- Use `pause` and `resume` to stop and restart time.

## Interpreting results

To check the player's experience, exercise the action and inspect the
resulting frame and state.

`presentation.pacing` reports frame counts, mean and worst frame times,
slow frames and times for input, simulation, presentation, camera,
surroundings and reporting. `moved` counts
repositioned objects per frame on average. Compare the same scene with
`rest off` (reposition every frame) and `rest on` (skip unchanged positions).
The windowless loop targets 60 Hz. Check worst frames for hitches and
confirm display smoothness in a real window.
