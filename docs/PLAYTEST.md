# Playtesting and automation

[Build and controls](../HOWTORUN.md) · [Architecture](DEVELOPMENT.md) ·
[Captures](#captures) · [Mailbox](#mailbox) · [Typed commands](#typed-commands)

## Core examples

Run from the workspace root. These tools use the simulation without a renderer.

```sh
cargo run -p tango_core --example day -- Pell
cargo run -p tango_core --example airtime -- 3
cargo run -p tango_core --example cost
cargo run --release -p tango_core --example lapse -- 8
cargo run --release -p tango_core --example drays -- 5 8
cargo run --release -p tango_core --example wood -- 3
cargo run --release -p tango_core --example fences -- 2
cargo run --release -p tango_core --example angling -- 7 18
cargo run --release -p tango_core --example feel
cargo run --release -p tango_core --example feel -- road "Saddle Road"
cargo run --release -p tango_core --example tow
cargo run --release -p tango_core --example tow -- straightens
cargo run --release -p tango_core --example ledges
cargo run --release -p tango_core --example leap
cargo run --release -p tango_core --example trace -- 2662 2512 2645 2512
cargo run --release -p tango_core --example paddle
cargo run --release -p tango_core --example view
cargo run --release -p tango_core --example view -- trace
```

[Examples](../crates/tango_core/examples) include a road drive,
a resident's day, and what Cinema Tango chooses to
show every other hour over the requested number of minutes. `cost`
times making the island, asking about the ground and a minute of play in
several places. Run it before and after adding anything to the simulation.
`lapse HOURS` runs the island on with the rover parked, and prints how long the island hours
take and a fingerprint of how it all ended. A change meant only to make things faster must
leave the fingerprint as it was.
`wood DAYS` runs the island on with the rover parked and prints how much firewood is by the
houses, on the shore and at sea. A few houses run out of an evening and nearly all are stocked
again by the next afternoon. It also says who told whom where there was some, who came home
without and why. Run it after changing how much is burnt or washed in, or what people know.
`fences DAYS` lists the gardens with a fence and who lives there, then the boards that are off and
the wind every three island hours. One or two off at a time is usual, and a night is as long as one stays off.
`angling HOURS FROM` prints who goes fishing, what they land or lose and when they are home, with the tide, the bites and
the larders every hour. Evenings should bring in about three times what mornings do, a handful of the 51 larders
be bare at once, and everybody be home soon after midnight. Run it after changing what is eaten or how they bite.
`berries HOURS FROM` prints who goes picking where and what they bring home. In dry weather up to four households are out
at once, for two to four hours. In rain they shelter and may come home with nothing. `berries drive` takes a full basket down four roads
at different speeds: at a crawl nearly all of it should get there, and flat out a good part should not.
`gifts DAYS` prints what each household sends another, how, and when it gets there. Five to ten a day is usual, and the few
left by a gate go nowhere without a rover. Many more, or no bare larders at all, and nobody needs anything.
`feel` times getting away, stopping, turning, sliding and gathering it up on each
surface, and finds the steepest slope it climbs there. Run it before and after touching
the rover. `feel bends` is how soon the nose comes round, how wide it runs, how fast it swaps
locks and what letting the pedal up does. `feel road NAME [CRUISE]` drives one road both ways and says how fast it
went, how often it went over and where it stuck. `feel road all` drives every road:
run it after changing the rover or a road's line.
`feel way X,Z X,Z` plans a way across country for each lot of parts and drives it, to see
which arrive. `feel line X,Z X,Z ...` drives through the points as given instead, in one go.
`feel pedal X,Z HEADING` holds the pedal down there with nobody steering.
Put `with BushTyres,RallyMotor` first to do the others on those parts.
`view` measures how much the outside driving view swings, jerks, bobs and tilts over real roads, among the
houses and through slides and spins, and explains its columns at the top of the file. Run it before and
after touching the view, the springs or the steering. `view "Saddle Road" 11` is one road, and `view trace`
prints the nose, the way it is going and the view through each stunt.
`ledges` lists every place by a road where the ground drops with no width at all.
Run it after changing any rule that digs or banks the land.
`leap` drives flat out off the heap by the Jetty from further and further back and prints how far it flies: about 3.5 m from
8 m back and 8 m from 50. Run it after changing the heap, the springs or the motor.
`trace X0 Z0 X1 Z1` prints height, speed and wheels down along any stretch driven flat out, and `hands-off` lets go of the wheel.
`paddle [X,Z X,Z ...]` goes over the sound on floats and prints where it is every ten seconds. From the Nab to the
landing is a little under three minutes. `feel way` does not swim, and says there is no way.
`lie X0 Z0 X1 Z1 STEP` prints the height of the finished land on a grid. Run it while shaping
hills: a road more than 4 m off the land pulls the ground near it up or down, and can drain a lake.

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
| `map` | Open the map. `forward`, `back`, `watch-now` or `map off` puts it away. |
| `command`, `visit-town` | Put a typed command in `text` or `town`, respectively. |

Time waits between requests. Check `status` (`observed` or `unavailable`) and
`summary`. On success, inspect `images` and `frame-N-1.png` alongside
`presentation` and [the rover report](../crates/tango_game/src/parts/harness/report.rs).
Cargo more than 60 m from the rover is left out, as are residents that far
away who are indoors. Other distant or indoor residents get a short entry.
To end a raw session, rename the mailbox directory after the last response.
The game exits when the original directory disappears.
Unless told otherwise a session starts on a new island with no title up, and keeps its islands in
`MAILBOX/islands`. `keys ESC 0.1` brings up the main menu. If it is sent to another island,
the program starts again and answers that same request from there. Give a key time to come up between
taps by holding something harmless: `keys DOWN 0.1 F 0.1 DOWN 0.1 F 0.1 ENTER 1`.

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
  what is held, then for how many seconds, as often as you like up to 20 s
  in all and 12 s for any one hold: `keys W 2 W D 1.5 SPACE 1`. Letters, `UP`, `DOWN`, `LEFT`, `RIGHT`, `SPACE`, `SHIFT`,
  `ENTER` and `ESC` are keys. `CLICK` is the left button, `LOOK300x-40` the mouse moving
  that many pixels a second. A `watch` shot stays up while driving.
  `keys T 8` lets nearly seven island hours go by, unless something wakes the driver first.
- `look NAME` holds the look closer button on a resident, a house by its name, a tagged item, `rover` or `trailer`,
  wherever the view points, so point it there first (`watch NAME`). `look off` lets go. `keys I 1` is the button itself, and
  picks what is in the middle of the view. The `look` report has the words on the glass.
- `cinema` enters Cinema Tango. `cinema NAME`,
  `cinema otters` and
  `cinema rover` follow a subject. Use `cinema next`, `cinema prev`, `cinema auto` or `cinema off`.
  The `cinema` report identifies the subject, framing and alternatives.
- `watch SUBJECT [DISTANCE] [DEGREES]` sets a test camera. Use a resident's
  name, `rover`, or `otters`. Some shots choose their own angle. `watch off` clears the shot.
- `charge NAME [SPEED]` drives the rover into somebody’s back at 6 m/s by default to test their reaction.
- `strip NAME [FRAMES] [DISTANCE] [DEGREES]` shows how somebody moves: eight pictures on
  one page, that many frames apart (5 unless told), from a camera that goes along with them.
  `strip rover` does the same for Chompy, and `keys` on the end are held meanwhile: after `cam chase`,
  `strip rover 2 1.3 75 keys CLICK 0.2`. With a test camera up he aims straight ahead of the rover.
- `shimmer [METRES]` shows what flickers as the view glides forward, that far each frame (0.02 unless told;
  0.17 is 36 km/h). The island is held still. The brighter a pixel of the picture it returns, the more it jumps
  back and forth. The summary has the same for the middle third of the view, in 18 bands from the top down.
  Compare two builds from the same `at`, camera, hour and distance. Leaves, the rover and things passing close by
  are always bright, so look at the ground.
- `at X Z [HEADING]` puts the rover there. `bring TAG` lays a tagged item by its nose and
  `fit TAG` puts a part straight on, wherever it is: `bush-tyres`, `rally-motor`,
  `long-springs`, `hard-hat`, `sombrero`, `sou-wester`, `road-tyres`,
  `stock-motor`, `stock-springs`, `duck`, `captains-cap`, `floats`, `step-boards`.
  The `parts` report lists what is on it, and `lamps_burning` is how many street lamps are lit.
- `trailer` hitches the trailer on behind the rover with what is on it, and `trailer X Z [HEADING]`
  stands it somewhere by itself. `keys H 0.1` lets it go. The `trailer` report has what is on it,
  how far the pair is folded and how far out the bar is. `trailer empty` leaves its load behind, which
  makes room for a passenger.
- `stroll NAME [METRES]` puts somebody on foot beside the rover, on their way home. After
  `at 2937 2263 308`, `trailer empty` and `stroll Maro 1`, wait five seconds and Maro is sat on the trailer.
  Each person's `lift` report has where they are going, how far it is, whether they are pointing and
  their `strain`: at 1 they come off. `watch Maro 4 70` shows the seat from the side.
- The `drays` report has where each of the islanders' trucks is, who is on it and who drives, and for a
  journey where it is going, how much road there is and what is holding it up. Whoever is on one has it
  under `doing` as `Riding`. Left alone, somebody takes one within a few island hours of most mornings.
  To see it at once: `at 2142 3226 0`, `stroll Maro 2`, wait ten seconds and then `cinema Maro`.
- `wood NAME LENGTHS` puts that many lengths (0 to 6) on the woodpile of the house somebody lives in,
  and says where it and the door are. The `cold` report lists who has none, and whose fire they
  are sat at instead. `wood none` has the sea take all there is on the shore until the next high water.
  The `gleaning` report lists who is out looking for some, where, and whether they know of any there.
  Over the sound it is peat: `wood Haldis 0` has her out cutting by day, and the `peats` report lists every load, how wet
  it is and who is at the bank. `bring peat-a` is a dry one for Chompy and `bring peat-i` a wet one.
- `fish NAME` empties somebody's larder and stands them at the nearest water with a rod. Once the float is out,
  `fish NAME bite` has something take it. `watch NAME 7 150` first shows the fight from behind.
  `fish here KG` lays a fish of that size by the rover's nose. By a door, whoever lives there comes out for it.
  The `supper` report lists the bare larders, how well they are biting and everybody with a rod.
- `berries NAME [KG]` has somebody, and a child of theirs who is in, at the thicket nearest their door with a basket that has
  that much in it (3.6 is heaped). It refuses anybody who has something else on. Park within 12 m before it is full and they put it on the rack.
  `berries here KG` puts a basket on the rack. After that, `keys W 1.8 W D 0.7` leaves a trail of them, and `at` somebody's gate has it taken in
  if the basket is put on again there. The `berries` report lists the trips, the baskets, the nearest thicket and how much has been spilt.
- `gift NAME` parks the rover outside somebody's house, with any gift it was given still on the rack. `gift NAME NAME [wood]` then
  has the first household send the second a fish, or wood. So `cam chase`, `gift Toma`, `gift Toma Sorrel`, a few
  seconds, and `gift Sorrel` is a whole delivery. From Hagg End `wood` is peat: `fit floats`, `gift Tormod`,
  `gift Tormod Orla wood`, `gift Orla`. The `gifts` report lists what is on its way and who owes whom.
- `leap [METRES]` lines the rover up that far (9 to 55) back from the lip of the heap by the Jetty. `leap 13`,
  `stroll Eskil -9` and then `keys W 3.5` is one that somebody sees and measures. Further back needs steering to stay on it. The
  `leaps` report has the last one, the stakes, who is measuring and who has come to watch.
- `fence NAME [METRES]` puts the rover square on to the garden fence of the house somebody lives in.
  Then `cinema off` and `keys W 1.5` goes through it. Drive off again, or they cannot get at the
  board. The `fences` report counts the boards and lists each gap and whose it is. Boards that are up
  are left out of `cargo`. Their tags are `rail-0` and on.
- `weather rain`, `weather fair` and `weather auto` hold the sky or let it go again.
  The river is up at once in held rain.
- `topple [DEGREES]` rolls the rover to its right, onto its side unless told how far. Then
  `keys CLICK` has Chompy push it up. The drive keys do not.
- `map` opens the map and `map off` puts it away. `map at X Z SPAN` looks at a place, SPAN metres
  from top to bottom. `map to PLACE` marks a stop there and `map clear` rubs them all out.
  `keys TAB 0.1` keeps it in the corner, which only shows while driving. The `map` report has the
  names learned and the stops.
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
