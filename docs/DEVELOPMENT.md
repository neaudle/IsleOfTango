# Working on Tango 2

[Build and test](../HOWTORUN.md) · [Playtest tools](PLAYTEST.md)

## Simulation and presentation

[`tango_core`](../crates/tango_core/src) owns game state, simulation and saves.
It runs without Bevy or a GPU. [`tango_game`](../crates/tango_game/src) adds
the session, input, cameras, interface, rendering and playtest harness.
Test physical and world rules in the core. Check input paths and visible
results in the game.

The rover starts as `RoverSpec::starter()`: Chompy on the nose of an open ladder frame.
It is made from a `Frame` (length, wheelbase, track, tyres, motor and which pairs are driven) by
`RoverSpec::on(&frame)`, and `chassis_view.rs` draws whatever that comes to. A longer frame
or a second driven pair is another `Frame`, not another rover. Take sizes from `RoverSpec` (`hull`, `over_lid`,
`body_half`, `tyre_half()`), not from numbers of your own.

[`kit.rs`](../crates/tango_core/src/kit.rs) holds the parts. A part changes the `Frame` and
has no rule of its own anywhere: add a row to `PARTS`, and if the frame cannot say what it
does yet, teach `Frame` and `RoverSpec::on` first. The depot signs parts out against stores
credit and takes them back for the same, in either hall's bay (`Game::in_bay`), one to a
`Slot`. `Game::fit` and `take_off` are for play; `Game::rig` is for tools and tests. Every
combination has to drive and has to be drawn, and tests go through all of them:
`cargo test -p tango_core --test all -- kit::` and the `chassis_view` tests. Nothing in the
world may need a part: a part makes a road easier, or a short cut possible.
The rover can change at any moment, so read `rover.spec` each time and keep no copy.

The pedal asks for a speed, and the motor gives all it has until the rover is doing it.
There are no modes. Boost is `rover.drive.boost`, true only while its key is held. It heats
the drive, is never saved and is not in `Controls`.

As it starts, one motor turns the back pair through an open differential, so the wheel with least grip
limits both. The motor eases off before those wheels lose their sideways hold, except bogged
down, when they dig, and in boost, when the tail may swing. Do not assume the rover can
climb what four driven wheels can: every made road must suit it. Run the `roads` example
to see which tracks still turn it back.

[`power.rs`](../crates/tango_core/src/power.rs) says what the supplies can give. The motor
draws on the battery. The camera and lamps share the converter, and run short together when
it does. A new thing that draws current adds its watts to `power_w` or `converter_w` in
`Rover::step`, works only while `rover.powered()`, and scales what it does by `rover.fed()`
(on the converter) or `rover.vigour()` (on the battery).

`Rover::speed` is for physics and rules. The display shows `rover.counted_kmh()`, which is
what the wheels count, slip and all.

How far the rover is heard is in [`hearing.rs`](../crates/tango_core/src/hearing.rs), and
everything with ears asks there. The game has no sound yet, so a noise has to be seen: heads
turn, sheep move off.

Chompy ([`chompy.rs`](../crates/tango_core/src/chompy.rs)) is a hand on the same crane, not
another one: a `Task` aims the joints each step, so load, reach, strain and
collisions stay the crane's. `would_balk` says beforehand what would stop it, and `climb` how high
to go to clear an edge. Chompy's button, choice of
target and choice of landing are in `tango_game/src/chomp.rs`. Check with
`cargo test -p tango_core --test all chompy::`.

[`wagon.rs`](../crates/tango_core/src/wagon.rs) is the wagon and the hitch. A wagon
is an `ItemKind` with wheels and boards: `cargo.rs` asks it for both. `Game::aboard`
counts what is in a hitched one, `in_tow` tells it from the rack.
Check with `cargo test -p tango_core wagon::`.

The rover advances in fixed 240 Hz steps. Use the [presentation helpers](../crates/tango_core/src/game/motion.rs)
`Game::shown`, `shown_pose`, `shown_rover` and `shown_person` to draw at the time
of the frame. [Resident updates](../crates/tango_core/src/people/pace.rs)
can be less frequent than physics. Use the supplied `dt` for rates in
`people`. Use `settle` in `tango_game/src/rest.rs` to avoid moving stationary
objects every frame.

While the player waits, [`Game::wait_turn`](../crates/tango_core/src/game/waiting.rs) moves
the island on a thirtieth of a second at once, as long as the rover is truly at rest.
Anything stepped from `Game::turn` must go by `self.beat`, not `STEP`, and stay stable
at eight times the step or take short steps of its own as `balance` does. What a wait costs:
`cargo run --release -p tango_core --example wait [HOURS [PEOPLE]]`.
[`waiting.rs`](../crates/tango_game/src/waiting.rs) in the game has the controls, how fast
it goes and what stops it. For something else worth waiting for, add it to `moments`.

The files in `tango_core/tests/` are one program that runs them side by side.
List a new one in [all.rs](../crates/tango_core/tests/all.rs). Start from its
`new_game()` or `shared_island()`, never `World::new`. Every `Game` gets its
own tide, tracks, burns and ferry (`World::apart`), so give anything new that
moves on `World` a fresh copy there.

Most of the simulation's time goes on asking about the ground. Ask for the
least that will do: `footing` for a wheel, `height` for a foot, `ground` for
everything.

## Content and stable identity

Paths in this section start in [crates/tango_core/src](../crates/tango_core/src)
unless otherwise indicated. Check the [core build script](../crates/tango_core/build.rs)
before editing generated registrations.

- `island/residents/` and `island/errands/` define residents and errands.
  Use generated identifiers such as `island::MARO` and `PAINT_ERRAND`.
  Adding a file can change list order. Never store a position as permanent
  identity or choose an item just because it comes first.
- `island/households/` describes household schedules. Check yard chores,
  doorstep visits (`home.call`), gathering positions (`knot`) and fire seats
  (0–6, one occupant per seat). `cargo test -p tango_core neighbours::`
  checks a day of movement.
- `people.rs` holds who residents are and `step`, which only decides what
  gets a turn with somebody. Each thing they can be doing has a file in
  `people/`: `carry.rs` errands and chores, `help.rs` hands on the rover,
  `answers.rs` gestures, `notice.rs` what they know about and get
  out of the way of, `balance.rs` staying upright, `feet.rs`
  and `way.rs` walking. For a new activity add `Doing` variants, a file with a `step`
  and one arm in `step`. Ask `noticed()` before anybody reacts to the rover.
- `people/taproom.rs` is the pub. Give a resident an evening there with
  `evening(world, from, to)` in their schedule. It has 14 places, filled in
  the order of `PLACES`. `gossip/tale.rs` holds the stories told in it: news
  somebody has heard, or one of the `YARNS`, whose place goes on the player's
  map. Check with `cargo test -p tango_core slack_tide::`.
- `cinema.rs` picks what Cinema Tango shows by each story's `pull`. Homes are
  private: it goes into one for a dance, for somebody the rover has woken, or behind a
  resident the viewer follows, and never to the window. Give a new activity its pull in
  `person`, then see what the day looks like with the `airtime` example.
- `people/kickabout.rs` is football on the greens. `island::pitches` marks
  them out and `island/stock/balls.rs` puts a ball on each. Put
  `football(world, town, place)` in a schedule and whoever turns up picks sides.
  Two are enough for a game. `cargo/round.rs` moves the ball. Any
  `ItemKind` with a `round()` radius rolls and bounces instead of sliding.
  Check with `cargo test -p tango_core football::`.
- `people/shopping.rs` is dinner fetched on foot. Each name in `SHOPPERS` has a
  cabbage on their village's stall, `stall(world, name, at)` in their schedule
  and a table to put it on. A steep step or a knock can send it rolling, and
  they run after it. Stalls fill up again after 05:00.
  Check with `cargo test -p tango_core shopping::`.
- `people/brolly.rs` is umbrellas. Each name in `OWNERS` keeps one by the front
  door, takes it out in the rain and stays out in showers that send others in.
  `Weather::gust` turns them inside out or carries them off, and `shopping` has
  the running after. One is up over whatever is under it: a neighbour being
  talked to, or a parked rover's lens (`Umbrellas::over_lens`).
  Check with `cargo test -p tango_core umbrellas::`.
- `island/towns.rs` is what makes a settlement: `Town` holds the streets, board
  and evening fire of each. Anything there is one of per settlement takes a
  `Town`, never a side of the water, which is only the ferry's business. To add
  a settlement, add a `Town`, lay its streets in `island::roads`, stand its
  work in `island::furnish`, give its houses a style in `homes.rs` and people
  in `households/`. `island/stavewick.rs` shows how, with its own yard
  coordinates. Ground that houses must keep off goes in `Layout::kept`.
  Check with `cargo test -p tango_core towns::`.
- Stavewick's long saw takes two people. Each stands at `stavewick::sawing(0)` or
  `sawing(1)` with `Act::Saw`, and it stops when either has something else on.
  `tango_game/src/parts/mill_view.rs` moves the blade, and their hands follow it.
- `island/lots.rs` chooses where houses stand. [World plots](../crates/tango_core/src/world/plots.rs)
  set each floor height, dig the hill out round it and lay the landing, steps
  and worn path. `homes.rs` picks a roof, walls and footing for each village.
  `tango_game/src/parts/village/houses.rs` builds what those describe. A new
  roof needs a `Roof` variant, its height in `Home::over` and a shape in `Loft`.
  On foot, a porch blocks only at its rails (`Plots::aside`, `rail_between`).
  Skip `Look::Porch` boxes in walking code. Check with
  `cargo test -p tango_core plots::`.
- `World::core` shapes the land by rules: road banks, houses' ground, halls, burns.
  Each must fade to nothing where it ends, or meet its neighbour at the same
  height. One that stops short leaves a drop with no width, which nobody can see
  and a rover rolls off. `World::other_legs` does it for the inside of bends. Check with
  `cargo test -p tango_core land::` and the `ledges` example, which names the places.
- `world/halls.rs` is a building to drive into: a `Hall` is a level slab with
  walls and a roof round it and a doorway the rover fits through. There are
  two: the depot and Ramsfold Works. To add another, list it in `island::halls`, furnish it in
  `island::furnish` from `Hall::boxes`, and draw it in
  `tango_game/src/parts/village/hall.rs`. Walls are `Look::Wall`; the roof is
  `Look::Vault`, which has an underside. Indoors no rain falls and the charging
  lead reaches.
  Ask `World::solids_near` for anything that can touch a roof (rover, cargo,
  arm, cameras) and `obstacles_near` for what stands on the ground.
  Check with `cargo test -p tango_core halls::`.
- People fetching something walk by `way::path`, so there may be a wall
  between them and it. Don't walk anybody straight at a thing they noticed.
- Use `slip` for a ferry stop. [Passage planning](../crates/tango_core/src/people/passage.rs)
  routes residents to places on the other island. Allow time to walk to the
  slip and catch the return boat or they may stay home. Check both crossings
  with `cargo test -p tango_core passage::`.
- `truck.rs` is the island truck: its hours, line, driver's judgement and tow
  rope. `people/lift.rs` is everybody's side of it. Nobody is told to ride.
  Give a resident a place near the other stop (`day_out` in
  `island/households.rs`) and they go by whichever is sooner, truck or feet.
  `LEAVES` has to suit the boats: it is some 40 island minutes on foot from
  the truck to the deck. Check with `cargo test -p tango_core truck::`, which
  drives a whole day of it.
- `island/sights/` pairs places with guides, prerequisites and destinations.
  Shared walking behavior lives in `people/lead.rs`. Recurring loads belong in
  `island/runs/` with stable tags, generated identifiers such as `FISH_RUN`,
  and presentation in `tango_game/src/parts/runs_view.rs`.
- `board.rs` decides what is pinned on the job boards. A run always has a
  card, unless its `needs` names an errand that has to be done first. An errand gets one from its `sign` (from, to), and a thank-you once it
  is done. `Town::columns` is how wide each board is, with two cards to a column.
  `tango_game/src/notice_view.rs` paints them, 9 letters to a destination.
- `drops.rs` says where every posted load goes, who it is for and how things
  stand (`Out`, `Coming`, `There`). The flags and mats (`parts/drops_view.rs`),
  the map and Chompy's labels all ask it, so ask it too: `Game::wanted_at`. A new
  run or errand gets its mat and flag without being told. A load left on its
  mat is delivered even if nobody is in. Check with
  `cargo test -p tango_core --test all -- drops::`.
- `game/stores.rs` is the stores book. `pay` works out what a posted job is
  worth from how far, how high and how awkward it is, and the card shows the
  same figure. It is spent on parts (`kit.rs`).
  Check with `cargo test -p tango_core stores::`.
- The sea rises and falls (`tide.rs`). `World::water_level` is where it stands
  now. Anything built, planted or walked to must use `high_water` or `dry`,
  which never change. High water is 0. Boats and other floating things follow
  `world.tide`. Check with `cargo test -p tango_core tides::`.
- `drift.rs` is what the sea leaves behind. `island/stock/wrack.rs` lists the
  pieces, which come in on high water and move on if nobody fetches them. Edda
  builds hers into the whale, each in its own place. A built piece is a
  `planted` item: it doesn't move, and `strain` holds the force on it, so a hard
  enough hit can take it out. Check with `cargo test -p tango_core drift::`.
- `spring.rs` is Kettle Spring: whether the slab is out of the runnel, and how
  full and hot the pool is. `world/spring.rs` digs the bed and answers for the
  water. `people/soak.rs` is the bathing. A `bath` stretch in a schedule sends
  somebody up only while the pool is warm; otherwise they do as they usually
  would. Check with `cargo test -p tango_core spring::`.
- `telly.rs` is Tango TV: snow on the village's set until Renn's relay part
  reaches the dish, then a round of bulletins. Each must be true, and its lines
  fit in `LETTERS`; add a `Showing` and its arm in `bulletin`. The audience stands
  in `PLACES`, which leave a way to the screen. `tango_game/src/parts/telly_view.rs`
  draws set and dish. Check with `cargo test -p tango_core telly::`.
- In `island::roads`, order matters: a yard listed before a road is laid at the
  height of the hill, and the road meets it there. Listed after, it takes the
  road's height. Moving a road also moves where loose stones come down
  (`scree.rs`), so check that first journeys stay clear of them.
- `hearth.rs` is firewood. Every `Look::Woodpile` belongs to the nearest house
  and is measured in evenings. A fire burns it while somebody is home in the
  morning, the evening or the rain; somebody from the house splits the rounds
  that arrive; an empty pile means no smoke and an evening at the village fire.
  `Hearths::lit` is which houses have a fire in. To put bundles somewhere else,
  add a tag to `BUNDLES` and a place in `island/stock/firewood.rs`.
  `hearth_view.rs` draws it all. Watch the balance over some days with
  `cargo run -p tango_core --example hearths 2`. Check with
  `cargo test -p tango_core hearths::`.
- `works.rs` is public works: timber brought to the end of a road, by the rover
  or in time by a neighbour, that Brynja builds into a bridge. `world/spans.rs`
  is the bridge as ground: only the boards laid so far are there. An open one is
  a way for `net.rs`, so everybody's routes change. For another, add its ends to
  `Layout::spans` (each the end of a road as wide as the floor), its board beside
  Kelp Bridge's in `island.rs` and a `SITES` entry; the builder's day and house
  are still only for Kelp Ford. `works_view.rs` draws it.
  Check with `cargo test -p tango_core works::`.
- `cargo/kinds/tote.rs` defines `ItemKind::Tote`. The matching file in
  `tango_game/src/parts/things/kinds/` draws it. A missing view falls back
  to a box of the specified size. Place individual items through their
  errand's `thing` or through `island/stock/`. Give each a unique tag and
  look it up with `island::tagged`.

## Saves, events and history

[The roster](../crates/tango_core/src/roster.rs) matches residents and places
by name and items by tag. Buildings use location. Preserve these identities,
kind names and retired names when changing content. Test reordering as well
as adding or removing entries.

Save code lives in `crates/tango_core/src/game/save/`. The island restores
the rover, places, cargo, residents and walls in dependency order. For an independent
feature, add a file to `save/sections/` beside `flock.rs` and `ledger.rs`.
The build uses its name for both a public field on `Game` and a permanent
top-level JSON key. Choose a name unused by other fields or earlier saves.

- `State` is the live field type. `new(world, clock)` builds it for a fresh
  game. The clock is in island seconds. Empty proving grounds have no places.
- `Saved` is the on-disk type. `save(&state)` returns it.
- `load(world, clock, saved, remap)` returns a fresh State at the restored
  time. Missing sections get `Saved::default()`. Account for older saves
  here even when starting a new game would use different defaults.

Sections load after the island has matched up its lists. Each receives
only its own data and the shared world, time and index mapping.

Things that happen work the same way. A file in `game/events/` is one
feature's events: `wall.rs` holds `WallEvent`, the game raises it as
`Event::Wall(..)`, and its `history` says what the ledger keeps. Nothing is
announced on screen: show it in the world. `Play::say` only answers what
the player just asked for.

For permanent history add a file in `tango_core/src/ledger/` like
`cargo.deeds`. Each declaration gives a saved variant, a test for whose
inspection card it belongs on and the line to read there. Mark roster
indices with their table (`i: usize => items`) so they follow the same
object across builds. Buildings also remember nearby events and lines
normally end with the location. Use an explicit `return` to override
either default, as in `wall.deeds` and `ferry.deeds`. Keep variant names
and tuple layouts stable. Loading skips unknown variants, so saving
again drops those lines. Never recycle a retired name.

Keep new fields inside their section and give them serde defaults. This
build preserves unknown top-level sections when saving again. It cannot
update references inside them, so use stable names for anything they
refer to. Unknown fields inside a known section can still be dropped.

`cargo test -p tango_core saves::` checks the version 5 Saltgrass Jetty
save in `tango_core/tests/saves/`. Other format versions are incompatible.

## Window, controls and rendering

The [game build script](../crates/tango_game/build.rs) discovers files and
folders with a `mod.rs` in [parts/](../crates/tango_game/src/parts).
A part's `plugin` registers its systems in the [frame order](../crates/tango_game/src/main.rs)
`Input → Simulate → Show → Camera → Surroundings → Report`.

- `input/mod.rs` gives each frame of keys, mouse and controller to whatever is
  up, and `input/driving.rs` works the rover. Code names a control by the key
  it starts on (`KeyCode::KeyQ`). Hints write it as `<Q>`.
  `input/keys.rs` finds where the player has put it. List a new control in
  `CONTROLS` there and in `KEYS` in `hud/menu.rs`.
- Share actions on `Play` between `input/` and the harness. Controller
  buttons use `press` in `pad/mod.rs`, hints use `play.pad.say`, and panel
  buttons use `mark` in `hud/hand.rs`.
  Keep [printed help](../crates/tango_game/src/help.rs) current.
- `hud/mod.rs` selects visible panels. `hud/osd.rs` letters the few
  readings that are always there. There are no other gauges or switches on
  the screen. The map is
  in `hud/map/`: `sheet.rs` draws the ground from `World::survey` on threads of
  its own, at five scales, and `view.rs` rules and letters over it. New roads,
  burns and houses appear by themselves. A new kind of building needs a colour
  in `paint` there.
- The shape of the land is `layout` in `tango_core/src/island.rs`: bumps for
  broad hills, spines for ridges and sand bars, troughs for valleys and sounds,
  cliffs for steep coast. `world/landform.rs` puts them together in that order
  and then rains on them, which cuts the gullies. Prefer spines and troughs to
  more bumps. Every headland needs a road or somewhere to go: three that had
  neither were taken off. Where land goes, `leave_lost_land` in
  `game/save/machine.rs` puts old saves on a road. A road pulls the hillside toward itself (`meet`), so give its
  line in `roads` a height near the land's and expect the ground beside it to
  move a little. After a change run `cargo test -p tango_core island::` and
  drive the road with the `roads` example. The steep tracks are where
  the front shafts earn their keep.
- What grows where comes from `World::habitat` in `world/cover.rs`: water
  running downhill, shelter from the west wind, height and slope. Read it
  for anything that depends on bog, meadow, heath, fell or wood; do not
  add another noise. `island/growth.rs` sets out stones, trees and low
  plants from it, and `world/tint.rs` colors the ground.
- `groves.rs` draws the trees and thickets and `tufts.rs` the low growth, each
  as a coarse shape seen from anywhere and fine leaf laid over it near the
  camera. Keep both when changing a plant, or it will pop. See `grain.rs` for
  textures and shared air conditions, `soil.wgsl` for ground shading,
  `turf.rs` and `turf.wgsl` for everything that stands in the wind,
  `wild.rs` for rocks and the `Batch` that plants are built in,
  and `sky.wgsl` and `air.wgsl` for sky and cloud shadows.
- `sea.rs` and `sea.wgsl` draw the sea and the tarns. The mesh is flat: the
  waves, surf and the ferry's wake are all shading, worked out from the
  wind, a chart of the depths and where the ferry is.
- Animals are carved, not put together from balls: see `carve`, `join` and
  `tuft` in `faces/sculpt.rs`, and `flock_view.rs` for a small example.
- Everybody has a rough figure from the start and is given a fine one only
  near the lens (`people_view/figures.rs`). Both are the same sculpture on
  the same bones: `grain` is how much bigger the strokes are. Multiply every
  new `carve` cell on a body or a head by it, and look at the result at both
  distances. People added to the game later get figures by themselves.
- Scenery made round the camera follows `Focus` in
  [focus.rs](../crates/tango_game/src/focus.rs). The camera asks
  `Focus::show` before it moves. A jump of over 20 m is a cut, and holds
  the old picture for up to 1.5 s while the next place is made ready.
  So make things for `coming()`, off the main thread, and call `owe()`
  every frame that something near is missing. Growth that comes in squares gets
  all this from `Squares::tend`. For another sort of plant, add a row to
  `SORTS` in `turf.rs`.
- The ground is rings of squares, each four times as coarse as the last
  (`terrain.rs`). `rings.wgsl` turns the edge of each into the next, so
  no seam or step shows. What lies on the ground must bend with it: see
  `Draped`, which the wheel tracks use.
- Add typed commands to the relevant module in `harness/commands/`.
  Register new modules in [HANDLERS](../crates/tango_game/src/parts/harness/commands.rs)
  before the name and place fallback. Add observations to
  [report.rs](../crates/tango_game/src/parts/harness/report.rs) and
  document the public interface in [the playtest reference](PLAYTEST.md).
- [`trial.rs`](../crates/tango_game/src/trial.rs) is the menu's Playtest page.
  Its buttons are those typed commands, so a new feature gets one by adding a
  line to `SHELVES`; a test there tries them all. A place appears by itself.
  The journey is put aside as save text rather than as a `Game`, because
  games of one session share a `World` and its tide, marks and spring. A trial
  has no `slot`, which is what keeps it from being saved. State a save leaves out
  (the pin, a forced sky) must be carried over there by hand.
