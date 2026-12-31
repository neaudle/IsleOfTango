# Playtesting and automation

[Build and controls](../HOWTORUN.md) · [Architecture](DEVELOPMENT.md) ·
[Captures](#captures) · [Mailbox](#mailbox) · [Typed commands](#typed-commands)

## Core examples

Run from the workspace root. These tools use the simulation without a renderer.

```sh
cargo run -p tango_core --example day -- Pell
cargo run -p tango_core --example airtime -- 3
cargo run -p tango_core --example whatfor -- 1
cargo run -p tango_core --example cost
cargo run --release -p tango_core --example lapse -- 8
cargo run -p tango_core --example reopen -- old-island.save
cargo run --release -p tango_core --example crowd -- 15.4 2
cargo run --release -p tango_core --example boatlog -- 620 12 go
cargo run --release -p tango_core --example crossing -- 3 6 weather
cargo run --release -p tango_core --example feel
cargo run --release -p tango_core --example gales -- 1 12
cargo run --release -p tango_core --example gust -- 9
cargo run --release -p tango_core --example supper -- 5
cargo run --release -p tango_core --example feel -- road "Saddle Road"
cargo run --release -p tango_core --example tow
cargo run --release -p tango_core --example tow -- straightens
cargo run --release -p tango_core --example stack
cargo run --release -p tango_core --example ledges
cargo run --release -p tango_core --example haul
cargo run --release -p tango_core --example leap
cargo run --release -p tango_core --example fling -- 20
cargo run --release -p tango_core --example windup
cargo run --release -p tango_core --example jets
cargo run --release -p tango_core --example trace -- 2662 2512 2645 2512
cargo run --release -p tango_core --example paddle
cargo run --release -p tango_core --example view
cargo run --release -p tango_core --example view -- trace
```

[Examples](../crates/tango_core/examples) include a road drive,
a resident's day, and what Cinema Tango chooses to
show every other hour over the requested number of minutes. `whatfor DAYS` compares outdoor activity with camera time by sampling five independent four-hour stretches per day, starting at 05:00. Each stretch is a new island, so whatever people do only once, or the first time, counts for too much. `cost`
times making the island, asking about the ground and a minute of play in
several places, for before-and-after comparisons.
`lapse HOURS` runs the island on with the rover parked, and prints how long the island hours
take and a fingerprint of how it all ended. Comparing fingerprints across runs reveals changes in simulation outcomes.
`reopen FILE...` opens saved islands, from any build, and prints what is left of each: the hour, the rover and its parts,
the repairs and what people know. It can compare older saves with the current build.
`crowd FROM HOURS` prints how long people were inside one another and doing what, and how many were knocked off balance or
down by it. A second or so in two hours is usual, with ten or fifteen stumbles and a few falls at most.
`boatlog SECONDS HOUR` prints what goes on round Eskil's boat, a line whenever it changes. With `go` after that the boat is
mended to begin with, and a whole trip takes about nine minutes of play.
`crossing DAYS HOUR` has the engine on it already, and prints each time somebody goes over the sound, stays or comes home, and at the end
who knows of something on the other island. The weather is fair unless `weather` comes after that.
`gales [N] [HOURS] [SEED]` parks the rover through the Nth gale and prints who is out at the height of it (nobody should be, or not for long),
what comes off the houses, and which floats come ashore and are hung up in the hours after.
`supper [KG]` takes that much fish in at every house, each on an island of its own, and prints who comes round and when they are home.
`sitting [HOUR] [HOURS] [PIECES]` prints who sits down where from that hour, how tired they were and when they get up: at the bath, on the
benches, and at the long table with so many pieces on already (5 finishes it). At the end it has how long each had somebody there, and company.
`feel` times getting away, stopping, turning, sliding and gathering it up on each
surface, and finds the steepest slope it climbs there. `feel bends` is how soon the nose comes round, how wide it runs, how fast it swaps
locks and what letting the pedal up does. `feel road NAME [CRUISE]` drives one road both ways and says how fast it
went, how often it went over and where it stuck. `feel road all` drives every road.
`feel way X,Z X,Z` plans a way across country for each lot of parts and drives it, to see
which arrive. `feel line X,Z X,Z ...` drives through the points as given instead, in one go.
`feel pedal X,Z HEADING` holds the pedal down there with nobody steering.
Put `with BushWheel,RallyMotor` first to do the others on those parts.
`view` measures how much the outside driving view swings, jerks, bobs and tilts over real roads, among the
houses and through slides and spins, and explains its columns at the top of the file. `view "Saddle Road" 11` is one road, and `view trace`
prints the nose, the way it is going and the view through each stunt.
`stack` prints how far piles of boxes, boards and timbers move while parked on slopes and while weaving about.
`ledges` lists every place by a road where the ground drops with no width at all.
`leap` drives flat out off the heap by the Jetty from further and further back and prints how far it flies: about 3.5 m from
8 m back and 8 m from 50.
`windup` is the wind-up motor next to the others: how far it is backed up to wind it, how it gets away, what it climbs and
how far it flies off that heap from a run up of 10 to 35 m. Now and then one lands on its roof, with the stock motor
as with this one.
`jets` is the same for the pulsejets: getting away, climbing, cooling down, and leaps with them lit all the way or only at the edge.
`trace X0 Z0 X1 Z1` prints height, speed and wheels down along any stretch driven flat out, and `hands-off` lets go of the wheel.
`paddle [X,Z X,Z ...]` goes over the sound on floats and prints where it is every ten seconds. From the Nab to the
landing is a little under three minutes. `feel way` does not swim, and says there is no way.
`lie X0 Z0 X1 Z1 STEP` prints the height of the finished land on a grid. Run it while shaping
hills: a road more than 4 m off the land pulls the ground near it up or down, and can drain a lake.
`lie road NAME` goes along a finished road and prints its height, its slope and the land to each side.
`relief X0 Z0 X1 Z1 STEP OUT.ppm` draws the same as a survey sheet: contours, how steep it is by color, water, roads
and places. Look at one before choosing where something new goes.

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
  in all and 12 s for any one hold: `keys W 2 W D 1.5 SPACE 1`. Keys go by their names
  on the menu (`NAMES` in `binds.rs`), and `ESC`. A number is always seconds. `CLICK` is the left button, `LOOK300x-40` the mouse moving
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
  name, `rover`, or `otters`. Closer than 2.5 m it frames a resident's face; it stays put, so
  follow somebody on the move with `strip`. Some shots choose their own angle. `watch off` clears the shot.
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
  `fit TAG` puts a part straight on, wherever it is: `bush-wheel-a` to `-d`, `rally-motor`,
  `hard-hat`, `sombrero`, `sou-wester`, `road-wheel-a` to `-d`,
  `stock-motor`, `flatbed`, `duck`, `captains-cap`. `unfit TAG` takes it off and lays it alongside. `outfit BushWheel RallyMotor`
  makes a new rover's parts over with those, a wheel like that on every hub, and lays the rest alongside. `outfit` alone is a new one.
  `wind-up-motor` is another: `keys S 3` winds it, and the `wound` report is how tight it is, 0 to 1.
  `ladder-frame` links on behind, on bare hubs until `frame-wheel-a` and `-b` are on them. After `at 2757.8 2062.3 60`, `cam chase` and `bring ladder-frame`,
  `strip rover 18 2.6 250 keys CLICK 0.2` twice over is Chompy picking it up and linking it on.
  `float-a`, `float-b`, `jet-a` and `jet-b` bolt on: `fit jet-a tail` says where (`left`, `right` or `tail`), and
  without a place each goes in the next free one. For the jets, `cam chase`, then `keys W SHIFT 3`. The `jets` report has `heat` and `fire`, 0 to 1, and `choked`.
  The `parts` report lists what is on it and where, `would_fit` under `chompy` is the place a click would use, and `lamps_burning` is how many street lamps are lit.
- `trailer` hitches the trailer on behind the rover with what is on it, and `trailer X Z [HEADING]`
  stands it somewhere by itself. `keys H 0.1` lets it go. The `trailer` report has what is on it,
  how far the pair is folded and how far out the bar is. `trailer empty` leaves its load behind, which
  makes room for a passenger.
- `stroll NAME [METRES]` puts somebody on foot beside the rover, on their way home. After
  `at 2937 2263 308`, `trailer empty` and `stroll Maro 1`, wait five seconds and Maro is sat on the trailer.
  Each person's `lift` report has where they are going, how far it is, whether they are pointing and
  their `strain`: at 1 they come off. `watch Maro 4 70` shows the seat from the side.
- `at 3303 2295 337`, `cam chase` and `strip rover 12 2.2 75 keys W CLICK 3` is Chompy hauling the rover up a bank it
  cannot climb. `keys S CLICK 3` shoves it off again.
- `yawn NAME` has somebody yawn, and whoever is within 9 m and facing them may catch it, Chompy as well. `strip NAME 24 3 30`
  straight after it is the whole of one. Each person's `yawning` report is how many seconds in they are.
- `goal NAME` rolls the ball in for the side NAME is on, in the middle of a game. `strip NAME 20 4 90` straight after it is the
  whole of their celebration, or their misery. Hares, canines, fish, bears and dragons each have their own.
- `supper NAME KG` has that much fish in where NAME lives and the rover outside, on a dry evening just before anybody sets off to it.
  `cam chase` and ten seconds has them coming down the road, `look Red Steps` (the house) says who, and `supper late` is a few minutes
  before they go home. The `supper` report has every pot and its guests.
- For supper outdoors, send `making`, `supper Marit 6`, `at 2549 2506 320` and `cam chase` in order.
  Observe at MAX until `outside` in the `supper` report shows Marit eating. It lists the diners and remaining servings.
  Try `watch Marit 2.7 -40` to see the bowl and spoon. Then `watch off`, `bring cookpot` and `keys CLICK 0.2 SPACE 3`
  put the pot within reach and have Chompy lift it. Use `glance 0 600` and `keys CLICK 0.15 SPACE 2` to set it on the flatbed.
- `fish here KG` lays a fish of that size by the rover's nose. By a door, whoever lives there comes out for it.
  `fish Eskil` has something take his bait, once he is out in the boat with the float in the water (`boat go`).
  The `supper` report has how well they are biting and how he is getting on with the rod.
- `load paint-pink` puts a tin of paint on the rack (`-blue`, `-yellow`, `-orange` and `-white` are the others). `at 2611 2404 270`, `cam chase`,
  `load paint-yellow`, `keys W 2.5` and `strip rover 40 1.6 80 keys W A 1.2 W 1` is one over the front of the rover and up a house.
  `splash NAME [HUE]` has half a tin come down on somebody who is out. The `paint` report has every puddle and tin, how much each
  wheel has left on it, and who is wearing it.
- `swing NAME...` stands everybody named beside the Long Swing. With nobody named, `at 2549 2410.5 180`, `cam chase`
  has whoever is near come of their own accord. `strip Yrsa 16 5 90` is one from the side, there and back.
  To push, `at 2549 2415.1 180` and `keys CLICK 0.2` as it turns to go away. The `swing` report has how far out it is, who is on it,
  behind it or waiting, who has been and who has heard of it.
- `fling TAG` puts a loose thing on the platform of the Fling and the rover at the lever; `fling` alone leaves the platform as it is, and
  `fling on` parks the rover on it. With `cam chase`, `keys CLICK 3` winds and lets go, and `observe` for a few seconds
  goes after it. `glance 80 0` first turns it to the right. The `fling` report has the notches, which way it faces and where the load has got to.
- `soak NAME` puts somebody beside the bath at the Simmer, on their way in. `at 2714 2303.5 60`, `soak Sanna`, `watch Sanna` shows
  somebody getting in. Two `keys T 5` in a row get to the evening; one long hold can run past the time a tool allows.
  The `sitting` report has the bath, the table and any bench in use: who is there or on the way, how tired they are, who has been and who knows of it.
- `bench NAME...` has the first of them sit down on the bench nearest the rover, and the next come to join them. `bench` alone says where
  it is. `at 2570 2407 260`, `bench Greta Odde`, `strip Greta 16 4 200` is sitting down, and `strip Odde 40 5 160` a little later is
  company arriving, with Greta already moved along.
- `making [PIECES] [NAME...]` puts that many timbers on the long table by the Quay, all five unless told, and sits everybody named at
  it once it is whole. `making Odde Greta Toma`, `strip Odde 30 3.6 60` is company; anybody with something else on is refused. To see it built, by day: `at 2550 2505 330`, `trailer empty`, `cam chase`,
  `bring timber-b`, `strip rover 40 3.4 60 keys CLICK 0.2` is Chompy taking a timber, and Marit walks over for the one lying there.
  The `makings` report has which pieces are on, and the `sitting` report who is at it.
- `boat [BOARDS [PAINT]]` puts that many boards (0 to 3) and that much paint (0 to 1) on Eskil's boat. `boat go` mends it and
  sends Eskil out in it. After `weather fair` and `boat go`, observe for about 13 s at `MAX` and then `strip Eskil 18 4 50` is the rowing.
  `boat sound` has it mended and out once already, and wanting its engine. After that `outside Eskil` has
  him ask within a few seconds; let him finish (about 9 s), then `at 2655 2522 0` and `load eskils-engine` brings him down to hang it on,
  in under a minute at `1x`. Load it last: `at` leaves whatever is on the rack behind. `boat over [NAME]` has the engine on and sets off for the other island,
  with NAME along: `cinema Eskil` goes with them, and at `MAX` they are ashore in about 65 s.
  The `boats` report has where it is, what is on it, who has it and how far they have got. The boards are taken
  from anywhere on the island, so do not trust board counts elsewhere afterwards.
- `outside NAME` parks the rover in front of the house somebody lives in. `fish here 2` after it is a delivery.
- `short NAME` takes a board off the house somebody lives in and parks outside. After
  `weather fair`, by day, somebody comes out and asks for one: `short Greta`, `cam chase`, `strip Greta 30 3.2 20`. The
  `asking` report has who, what they want, where it goes, where they saw one and what they are showing.
- Showing somebody a thing: `weather fair`, `outside Orla`, `cam chase`, `bring saltgrass-ball`, then `keys CLICK 0.2 F 11.8` has Chompy
  pick it up and Orla out in front and pointing by the end of it. `bring sombrero` gets a laugh, and parts for the rover get nothing. `makes_of_it` in the `asking` report is what
  they think. Greta wants a board of her own on a new island and asks for that first. `keys` takes 12 s at most.
- `outing NAME` parks outside with the empty trailer on, and they come out to be taken to a view. `outing NAME there` starts at
  the far end, with both already by the bench: after `weather fair`, observe for 10 s, then `watch NAME 3.5 40` is the sitting. They put
  their stone down about 15 s after that (`strip NAME 40 5 60`). `outing stones N` puts N people's stones by the nearest bench.
  The `outings` report has who is off where, how far that has got and whose stones are at which bench.
- `load TAG` puts a loose thing on the rack.
- `board NAME` takes a board off the house somebody lives in and parks facing the hole. `board NAME 9` drives at the wall
  at 9 m/s instead. It stays off until
  Chompy takes a board up and it is let go of within 6 m of the hole. Then, in the dry by day, somebody comes out to it.
- `leap [METRES]` lines the rover up that far (9 to 55) back from the lip of the heap by the Jetty. `leap 13`,
  `stroll Eskil -9` and then `keys W 3.5` is one that somebody sees and measures. Further back needs steering to stay on it. The
  `leaps` report has the last one, the stakes, who is measuring and who has come to watch.
- `weather rain`, `weather fair` and `weather auto` hold the sky or let it go again.
  The river is up at once in held rain. `weather gale` goes on to the height of the next gale, and `weather wrack` to the first light after it.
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
