# Playtesting and automation

[Build and controls](../HOWTORUN.md) · [Architecture](DEVELOPMENT.md) ·
[Captures](#captures) · [Mailbox](#mailbox) · [Typed commands](#typed-commands)

## Core examples

Run from the workspace root. These tools use the simulation without a renderer.

```sh
cargo run -p tango_core --example map -- island.png
cargo run -p tango_core --example map -- depot.png 2400 2200 400
cargo run -p tango_core --example map -- probe 2400 2200
cargo run -p tango_core --example journey -- "Windy Saddle"
cargo run -p tango_core --example round -- 8
cargo run -p tango_core --example houses
cargo run -p tango_core --example day -- Pell
cargo run -p tango_core --example crowd -- 18 300
cargo run -p tango_core --example airtime -- 3
cargo run -p tango_core --example forecast -- 3
cargo run -p tango_core --example tides -- 3
cargo run -p tango_core --example burns
cargo run -p tango_core --example lead -- 0
cargo run -p tango_core --example story
cargo run -p tango_core --example same -- 120 > before.txt
cargo run -p tango_core --example cost
cargo run -p tango_core --example power
cargo run -p tango_core --example grades
cargo run --release -p tango_core --example roads -- "Saddle Road"
cargo run --release -p tango_core --example handling -- rash
cargo run --release -p tango_core --example ledges
```

[Examples](../crates/tango_core/examples) include a whole or cropped map
(output, X, Z, span), a road drive, households,
a resident's day, crowd timing at an island hour for as many people as you
say (today's number, 100 and 300 if you do not), what Cinema Tango chooses to
show at each hour, watched for so many minutes, a forecast in days,
high and low water with the hours Holm Strand lies bare, streams and fords, a guided walk by sight index, a save printed to stdout, and
a fingerprint of what residents do in staged scenes. Run `same` before and after
moving their code: equal output means those scenes played out the same. It
counts the activities that came up, so check that yours is among them. `cost`
times making the island, asking about the ground and a minute of play in
several places. Run it before and after adding anything to the simulation.
`power` tables the rover's draw, voltage and speed by charge, with and without
the second pack. `grades` tables the steepest bank each drive climbs. `roads`
tries front drive, back drive and the second drive on one road or on all of
them. Run both after changing traction, tyres or a road's line.
`handling` leans the rover flat out on every surface and slope, `corner` clips
the depot's door, and `rash` makes 320 careless departures and lists the ones
that went over, with what was near. `rash 27` tells one of them step by step.
`ledges` lists every place by a road where the ground drops with no width at all.
Run it after changing any rule that digs or banks the land.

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

- `--capture-harbor` gives the starting rover view in `harbor.png`.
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

The typed command `opening` does what New Game does: a bare frame on blocks in the
depot workshop. `bench front on`, `bench back on`, `bench drive front` (or `back`)
and `bench battery on` make it run, then `setup` puts the spanners away to drive.

The typed command `workshop` starts a fresh game at Tern Holm with every fitting in reach
and the spanners out. Both replace the current unsaved mailbox session.
Try `bench axle steer`, then `setup` to drive. Pass `--workshop` at
launch for the same start. `yard` goes to the same place within the current
game, giving it every part and keeping the clock and everything else.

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
{"action":"forward"}
```
```json
{"action":"observe","seconds":2,"speed":"1x"}
```
```json
{"action":"command","text":"stop"}
```

| Action | Effect or additional fields |
|---|---|
| `forward`, `back` | Hold throttle and release the handbrake. |
| `still` | Take a look with controls still held. |
| `observe` | Integer `seconds` from 1 to 12. Use `speed` of `1x` or `MAX` (4×). |
| `map` | Open the planning map. |
| `watch-now` | Enter Cinema Tango. |
| `command`, `visit-town` | Put a typed command in `text` or `town`, respectively. |

Time waits between requests. Check `status` (`observed` or `unavailable`) and
`summary`. On success, inspect `images` and `frame-N-1.png` alongside
`presentation` and [the rover report](../crates/tango_game/src/parts/harness/report.rs).
Residents, cargo and sheep more than 60 m from the rover get a short entry or
none, so go to them for the full details.
To end a raw session, rename the mailbox directory after the last response.
The game exits when the original directory disappears. The typed command
`close` dismisses a panel.

**When using the play tool** instead of writing files, build the current
checkout first. Use `start`, send commands as
`{"action":"visit-town","town":"drive Windy Saddle"}`, then use `close` to end
the session. The tool accepts observations of 1–10 seconds and command strings
up to 64 characters. Rebuild and start a new session after edits.

## Typed commands

Send one line per request. Brackets mark optional arguments. Separate
commands below are shown in individual code spans. Names and coordinates
can set up a situation instantly. Use driving and control inputs when
testing whether a player can actually reach or perform it.

### Drive and operate

- `PLACE`, `NAME`, `at X Z [HEADING]` place the rover directly. A resident's
  name puts it nearby or outside a front window when they are home.
  `drive PLACE`, `drive NAME`, `drive X Z` use the road driver;
  `pace KMH` slows it down or hurries it. `creep X Z` approaches slowly in a straight line.
  `climb ROAD` (e.g. `climb Spring Track`) sets the rover just below that
  road's steepest stretch, nose uphill.
- `throttle V`, `steer V` hold values from −1 to 1. `brake` applies the
  handbrake. `stop` releases controls and cancels the driver.
  `recover` requests recovery.
- `lights`, `gear`, `tyres` switch equipment. Fit the pump with
  `bench pump on` for `tyres`, and `bench gauge on` for live kPa.
  `nod`, `wiggle`, `flash` perform gestures. Check `face.gesture` in the rover report.
- `arm SWING LIFT` uses degrees. `boom V` and `wrist V` use −1 to 1.
  These take the arm in hand, away from
  Chompy; `crane` gives it back, or takes it. `grip` closes the claw and `release` opens it.
- `chomp KIND` (e.g. `chomp cabbage`) puts one in front of the rover for Chompy.
  Work it with the player's button: `pad tap a` fetches and sets down, `pad hold a`
  then `pad let a` swings and throws. `arm.chompy` reports the task, what it
  would go for and what stops it, where the load would go and the bend.
- `wash` fits the pressure washer full, parks at the nearest filthy wall and takes the wand out.
  `wash bunker` does it at the old bunker with the sign, `wash wand` takes the wand out or puts it away,
  `wash water PERCENT` sets the tank. Spray with `pad hold a` and aim with `pad rs X Y`.
  Inspect `washer` for the tank, what the water is hitting and how much dirt each started wall has left.
- `bin` fits the tool bin and lays a bottle ahead of the rover to put in it. `hammer wall` stops at a hole in a
  lean-to with boards at its foot, and `hammer wheel` bends a front wheel; both have Chompy take the hammer out.
  Hammer with `pad hold a`, aim with `pad rs X Y`. TOOL BIN in the rover's panel puts away and takes out.
  Inspect `bin` for what is in it, what the hammer is over, what the job wants and how far on it is.
- `winch` fits the device; `winch front`, `winch rear` and `winch lid` say
  where. `winch throw [BEARING]` casts the hook (degrees
  clockwise from north). Use `winch in`, `winch out` or `winch hold`.
- `pad` accepts a sequence of `ls X Y`, `rs X Y`, `lt V`, `rt V`,
  `hold BUTTON`, `let BUTTON`, one `tap BUTTON`, `sony`, `idle` or `off`.
  Right and down are positive. Try `pad rt 0.7 ls 0.3 0`. Inputs persist
  until changed. Use `pad idle` to release or `pad off` to disconnect.
  While a pad is connected it has the throttle: `forward` and `throttle` do
  nothing, so drive with `pad rt 1`.
  Buttons are `a b x y lb rb view menu l3 r3 up down left right`.
  At the wheel, `pad tap down` opens the rover's panel. Move in four directions
  to choose a fitted control. Use `a` to operate it, `x` for details, `y` to rebind
  and `b` to back out. In details use up and down to select a row, then
  left and right to adjust it. Inspect
  `osd` for the page, the tool chosen and each tool's state and button.

### Equipment and test conditions

- Mailbox play starts fitted. Use `kit bare` to leave only the crane and what it
  runs on, with the rest in the depot workshop, `kit full` to refit, `kit blower` for the blower, `kit axle`
  for six wheels, `kit pack` for the second battery, `kit generator`, `kit rear` and `kit motors`
  for the parts that cost credit, `kit manual` or `kit auto` for a gearbox, `kit field` or `kit race` for a motor controller, `kit locks` for the diff locks, `kit tracks` for the rubber tracks (loose at `at 1080 1985.6 290`) and `load KIND` for loose cargo on the rack. Check `wear.fitted`, and `gears` for the gear (from 0), the motor's speed and the change under way. With a
  manual box, `pad tap lb` and `pad tap rb` shift, and `crane` leaves the box to itself until the crane is let go of.
- `credit N` sets what is in the stores book. Inspect `stores` for what has been
  bought and what is for sale. To see a job paid, bring one with `run`.
- At a charging post, in the depot workshop (`at 2590.5 2365.7 276` faces its
  door, `at 2582 2365 276` parks inside) or in Ramsfold Works (`at 5280.9 2435.5 155` parks inside, facing out), `setup` toggles the spanners. `setup SETTING N` moves
  `ride`, `springs`, `wheelbase`, `gearing`, `width` or `diameter` by N holes (negative for back).
  In a workshop `setup frame LONG WIDE` cuts the frame to that many notches from stock (-1 to 5,
  paid from the stores book: try `credit 60` first) and `setup mark LONG WIDE` only marks it out.
  The depot takes up to 3 notches, the works any size.
  Inspect `setup.frame_cm`, `mass_kg` and `at_welder`.
  `bench` opens setup. `bench PART POSITION` takes `front`, `back`, `drive`, `battery`, `tracks`, `axle`, `crane`, `rack`,
  `winch`, `blower`, `pack`, `generator`, `rear` (the second drive), `locks`, `motors`, `survey` or `lamps`. Use `ground` to remove and `on` to fit.
  In a workshop a removed part goes into the stores: inspect `stores.stored`. `bench pick PART` selects a part and looks at it.
  The drive takes `front` or `back` for the axle it turns.
  The crane, winch, blower, pack and generator instead take `nose`, `tail` or
  `at X Z [ahead|right|astern|left]`, in 2 cm holes right and back from the
  middle of the lid (`bench winch at 4 3 right`), and the winch `bumper front` or
  `bumper rear`. `bench point X Y`
  and `bench click` use screen heights from the center, right and down positive. Inspect `setup` for
  layout, rack bounds and reachable parts. `bench view` cycles through the
  lid, wheels, wiring and overview. In the wiring `bench point` and `bench click` work the diagram.
- `feed PART SUPPLY` wires a part to its supply anywhere, without spanners: `camera`, `lamps`,
  `blower`, `pump`, `winch`, `generator`, `converter` or `pack` to `battery`, `converter`, `pack` or
  `off`. `feed depot` puts the wiring back. Inspect `loom` for how well each part is
  fed, the breaker and any trouble. For a breaker that drops, try `clock 22.6`,
  `climb Goat Track`, `winch front`, `feed winch converter`, `winch throw`, `winch in`.
  For noise in the picture, `feed camera battery`, `cam mount` and `throttle 1`.
- `sense INPUT SENSOR` puts a reader on a sensor anywhere, without spanners: `show-speed`,
  `show-charge`, `show-volts`, `show-heat`, `show-spare`, `survey-a`, `survey-b`, `cruise` or `thermostat` to `front`, `rear`, `charge`,
  `volts`, `heat`, `load`, `tyres`, `pack`, `fuel`, `pitch`, `auto` or `off`.
  Try `workshop`, `bench survey on`, `setup`, `sense survey-b pitch` for power draw and nose angle. Inspect `loom.reads` for what each is on and
  makes of it, and `loom.trouble`. To see one lie, try `sense show-speed front`, `climb Goat Track`, `throttle 1`.
- `engine off|low|full` sets the generator's lever anywhere and `fuel PERCENT` its tank.
  Inspect `engine` for its watts, any fault, how far off it is heard and `kept_up`, whom
  it has got out of bed. To wake somebody: `clock 2`, `kit generator`,
  `at 5425.8 2426.6 262`, `engine full`, then observe 8 s at MAX. `at` stops the engine.
- Inspect `panel` for what the blower, diff locks and dusk relay have been told in the
  rover's menu. Null is left to itself.
- `motors N` makes the motors N times as strong (0.25 to 4) until `motors 1` or
  the next load. It is never saved.
- `battery PERCENT`, `heat C`, `tip`, `mud V` (0–1) and `keepsakes`
  set conditions directly. For water recovery, place the rover in water
  with `at X Z` and inspect `flooded` and `drive_damp`. `bogged` tracks wheel spin.
  To see the voltage sag, try `battery 12`, Boost and `clock 23`, then drive:
  compare `volts`, `rail` (the share the lamps and camera get) and `budget_w`
  (the draw at which the motors weaken).
- `clock HOUR [MINUTE]` jumps forward and settles residents at that time.
  `wait HOURS` lets time go by while parked, `wait` alone until what the dial comes up at,
  and `wait MOMENT` until one of `wait.moments`, such as `wait first light` or, after `ferry`,
  `wait ferry lands`. `wait dial` opens the WAIT tool: `pad tap a` then starts it, and a look
  soon after is in the middle of it. Somebody coming over with something stops it; the same
  again waits on regardless. `wait.last` has the real seconds it took. `weather SKY` accepts
  `fair`, `overcast`, `drizzle`, `rain`, `wet`, `fog` or `auto`.

### Cameras, inspection and panels

- `cam chase`, `cam mount`, `cam free` select a camera. `clawcam` toggles
  the close view in chase. In chase or mounted view,
  `glance DX DY [WHEEL]` simulates an Alt drag in pixels with optional
  scroll steps. `glance off` releases Alt. Use `wipe` and `damping` when mounted.
- `cinema` enters Cinema Tango. `cinema NAME`,
  `cinema flock`, `cinema otters`, `cinema ferry`, `cinema truck` and
  `cinema rover` follow a subject. Use `cinema next`, `cinema prev`, `cinema auto` or `cinema off`.
  The `cinema` report identifies the subject, framing and alternatives.
- `watch SUBJECT [DISTANCE] [DEGREES]` sets a test camera. Use a resident's
  name, `rover`, `ferry`, `truck`, `flock`, `ewe`, `otters`, `smoke`
  or `hole`. Some shots choose their own angle. `watch off` clears the shot.
  `lineup NAME [NAME ...] [DEGREES] [whole] [MOOD]` stages a portrait.
  See [mood names](../crates/tango_game/src/parts/faces/mood.rs).
- `look` inspects the current target. `look off` clears the card.
  `look TARGET` accepts a resident, cargo kind, `rover`, `ferry`,
  `truck`, `ewe`, `house`, `depot`, `bunker`, `charger`, `jetty charger`, `skiff`,
  `relay`, `signpost`, `timetable`, `shelter`, `board`, `store`, `pub`, `engine`, `hut`, `mast`,
  `dish`, `telly`, `light`, `tide clock` or `lean-to` (also `leanto`). The `look` report contains the card text.
- `map X Z METRES` opens the map on a point, that many metres across (150 to
  8192). The `map` report gives where it is and `owed`, the sheets of ground
  still being drawn: look again with `still` until it is 0.
  A rover on the move stops, clock and all, while the map is open; parked,
  time goes on.
- `minimap` toggles the small chart. With the map open, `gps` toggles tracking
  and `pin X Z` clicks at world coordinates. Compare `signposted` and `logged`.
  Use `close` for panels, `pause` and `resume` for time. `save` saves and
  immediately reloads in `MAILBOX/session/`, separate from player saves.
- `title` opens the title screen, dropping unsaved progress. `menu` opens the
  menu, and `menu load`, `menu settings`, `menu playtest` or `menu controls` one of its pages.
  Scenes picked on the playtest page put the session aside, and the menu's
  Back To My Journey returns to it.
  Work the buttons with `pad tap up|down|left|right|a|b`.
  `menu controls Q F1` moves the control that starts on Q to F1, and
  `menu controls Q` leaves the page waiting to be shown a key.

### People, cargo and travel

- `listen` parks near a conversation. `listen NAME` visits that person.
  `provoke NAME [TIMES]` exhausts an outdoor resident's patience, and
  `provoke anybody` that of the nearest adult who is out. `TIMES`
  (0–4) is how often they have already had to get rid of the rover today:
  from 1 up they throw it, further each time. The report gives
  each resident's `temper`, `livid` (seconds), `strikes`, `grudge` and how much a sorry has already
  `excused`, and the rover's `bent` wheels; `wiggle` near them afterwards should not get a wave.
  `charge NAME KMH [DEGREES] [METRES]` sets up a moving impact. From 2 m or
  more they should step out of the way. Use `watch NAME` first to see it, or
  afterwards to check recovery. Inspect speech, gestures and reactions.
  `charge NAME 28` runs them down: they should get up, run after the rover,
  take hold of it and throw it, with no more from you. To see the run, follow
  it with `at X Z` some 8 m off and `watch rover 5`.
- `pub` parks at a window of the Slack Tide. It is busiest from about 20:40
  to 22:00 (`clock 21`), with a story to the whole room every half hour or so.
- `favour NAME` settles the qualifying errand and moves near the guide.
  Once they set off, `follow` hands driving to the stand-in.
- `wagon` sets the rover down a metre ahead of the nearest wagon: `back` hitches it.
  `wagon here` brings it up behind the rover, load and all, already hitched, and
  `wagon KIND` (e.g. `wagon battery`) puts the nearest loose one in its bed. `hitch`
  works the pin. Inspect `wagon` for its bend, load, springs and the pull on the bar.
- `ferry` places the player on deck. `ferry slip [METRES]` lines up on the
  slip. Inspect `ferry` for berth, ramps, departures and whether you're aboard.
  `skiff` supplies the paint and paddle.
- `truck` sets the rover down behind the island truck, wherever it is, and
  `truck ahead [METRES]` at the roadside in front of it. It is on the road from
  07:42, 11:42, 15:42 and 19:50 (`clock 12.2` finds it with people in the bed).
  `wiggle` or `flash` in its sight and it stops for you; on the rope, hold the
  brake to let go. `watch truck [METRES] [DEGREES]` looks at it. Inspect
  `truck` for its seats, rope and what the driver is about.
- `flock [METRES]`, `ewe [METRES]` and `otters [METRES]` set up wildlife
  views. Check `flock` and `otters` for individual activity.
- `telly dish` sets the rover by the Tango TV dish with Renn's part aboard: the
  handover and repair take about 27 seconds. `telly` parks in front of the
  village's set and `telly on` does so with the picture just back. Neighbours
  gather within a minute, in fair weather. `look dish` and `look telly` read the cards.
- `whale` finishes the driftwood whale on Wrack Sands and sets the rover in
  front of it. `whale N` leaves the last N pieces out at sea. `whale tide` has
  the next piece about 20 seconds from landing, with the rover on that shore.
  `look whale`, `look driftwood`, `look buoy` and `look bottle` read the cards.
  For a ram, use `at 2910.2 2551.5 180` and `throttle 1`: a rib should come
  out, and Edda should put it back. The `drift` report lists where each piece is.
- `spring` sets the rover below the slab that chokes Kettle Spring's runnel:
  `throttle 1` should shove it out. `spring free` has it out already and the
  pool still cold. `spring warm` has the pool hot, with whoever would be in it
  at that hour, so set the time first: `clock 18.6` has the most company, and
  Sanna is in it by herself around `clock 20.6`.
- `football` and `football east` set the rover at the end of a pitch.
  Children play at Saltgrass from 11:30 to 13:20 and 14:50 to 17:00, at
  Ramsfold from 13:10 to 15:30. `football ball` puts the ball off the nose
  and `football kick 0.16` holds a kick and a cheer still that many seconds
  in, until `resume` and `watch off`.
- `cabbage NAME` puts a shopper on the road home with their cabbage and the
  rover close by. `cabbage NAME drop` sends it rolling, and `cabbage NAME block`
  also parks the rover below to stop it. The shoppers are Gorm, Marit, Runa and
  Torvi in the west, and Elke, Hedda and Sten in the east. They set out by
  themselves between 10:10 and 16:20. `look stall` faces the nearest stall.
- `umbrella NAME` makes it wet and windy and sets the rover in front of somebody
  out with their umbrella up. `umbrella NAME flip` turns it inside out,
  `umbrella NAME gone` has the wind take it, and `umbrella NAME block` also
  parks the rover in its way. `umbrella NAME hold` leaves them owing the rover:
  stay parked and they hold it over the lens. Greta, Mirren and Haru are near the
  depot. `weather auto` hands the sky back.
- `board`, `board east` and `board stavewick` visit job boards. `look card N`
  reads a single card on the nearest one, counted from 1 along the rows. For
  `fish`, `fuel`, `feed`, `wool`, `oil`, `planks` or `flour`, use `run fish aboard` to load, `run fish there` to visit the
  destination or `run fish 0.4` to set stock remaining (0–1). Inspect `runs`.
- `wood NAME` parks beside somebody's woodpile, `wood NAME 0` empties it first
  and `wood aboard` puts a bundle of firewood on the rack. `clock 6.5` has a
  fire in at most houses.
- `bridge` parks at the end of the road to the bridge at Kelp Ford. `bridge 2`
  has two of its three loads come, `bridge 2 0.4` has that much of the floor laid
  too, and `bridge 3 1` finishes it. `bridge load 1` puts the first load on the
  rack; park beside the board and Brynja takes it off. They work 5:30 to 21:15.
- `at 3100 2960 174` stands at the shore end of Holm Strand. The first low
  water is at 15:20 on day 3, so `clock 14` finds the road bare and `clock 21`
  finds it gone. `run oil 1` fills the light. See it from the jetty after dark.
- `ram NAME` lines up with a wall for a forward drive. `hole NAME` creates
  a breach directly. Use `load boards`, `watch hole` and `look lean-to` to
  investigate repairs. The `holes` report includes witnesses and repair state.

## Interpreting results

The [dispatcher](../crates/tango_game/src/parts/harness/commands.rs) tries
[handlers](../crates/tango_game/src/parts/harness/commands) in order, with
names and places last. A successful setup command confirms the fixture.
To check the player's experience, exercise the action and inspect the
resulting frame and state.

`presentation.pacing` reports frame counts, mean and worst frame times,
slow frames and times for input, simulation, presentation, camera,
surroundings, handover, interface and end-of-frame work. `moved` counts
repositioned objects per frame on average. Compare the same drive with
`rest off` (reposition every frame) and `rest on` (skip unchanged positions).
`crowd 300` makes up the number of people to 300 with copies of those who
live here, to see and time a fuller island. They share homes, seats and
rounds, so expect odd groups. Do not keep a journey you have done it in.
The windowless loop targets 60 Hz. Check worst frames for hitches and
confirm display smoothness in a real window.
