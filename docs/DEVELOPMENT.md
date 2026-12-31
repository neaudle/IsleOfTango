# Working on Tango 2

[Build and test](../HOWTORUN.md) · [Playtest tools](PLAYTEST.md)

## Simulation and presentation

[`tango_core`](../crates/tango_core/src) owns game state and simulation.
It runs without Bevy or a GPU. [`tango_game`](../crates/tango_game/src) adds
the session, input, cameras, rendering and playtest harness.
Test physical and world rules in the core. Check input paths and visible
results in the game.

How far the rover is heard is in [`hearing.rs`](../crates/tango_core/src/hearing.rs), and
everything with ears asks there. The game has no sound yet, so a noise has to be seen: heads
turn.

The rover's arm ([`arm.rs`](../crates/tango_core/src/arm.rs)) is Chompy's alone
([`chompy.rs`](../crates/tango_core/src/chompy.rs)): a `Task` aims the joints each step, and load,
reach, strain and collisions are the arm's. There is no working it by hand.
A hold on the island itself is in [`hold.rs`](../crates/tango_core/src/hold.rs): the claw stays put
and the arm moves the rover. `Task::Brace` pushes it up off its side or back, and is the only thing
that does but a neighbour or a tow. Check with `cargo test -p tango_core --test all hold::`.
`would_balk` says beforehand what would stop it, and `climb` how high
to go to clear an edge. Chompy's button, choice of
target and choice of landing are in `tango_game/src/chomp.rs`. Check with
`cargo test -p tango_core --test all chompy::`.

The rover ([`rover/`](../crates/tango_core/src/rover)) is one small model. `RoverSpec` in
`mod.rs` is every number about it, in one flat list: an upgrade is a changed copy of that
list and nothing else, and `RoverSpec::runabout()` is where it starts. `drive.rs` is the feel: steering, motor,
brakes and tyres, where each wheel has one budget of grip for all of them. The lever holds the
back wheels only. Nothing steers into a slide, turns the body or keeps the nose down on the driver's
behalf. Those aids were taken out, and it ploughed wide on every bend until the differential
(`shift`, and `vectors` in the spec) took over from them: it moves pull from one back wheel to the
other to bring the nose round, out of the hold those tyres have, and locks when they dig. While the
lever is up the front pair does it. Tune eagerness there, and never with a hidden force. After any
change compare `feel bends`: turn-in is what the player notices first. Still there, and next to look at: the
trailer's own stops against folding and leaning (`STRAY`, `STOPS`, `HOLDS_UP`), and brakes that never
lock (`BRAKES`). `body.rs` is
springs and what the hull knocks against. The player's hands reach it only as `Controls`.
In the game, `binds.rs` says which key does what, `parts/input.rs` turns that into those, and `parts/rover_view/body.rs`
draws the truck from the same spec. Nothing about it runs flat, wears or breaks.
Check with `cargo test -p tango_core driving::` and the `feel` example.

The outside driving view is [`chase.rs`](../crates/tango_core/src/chase.rs), in the core so that it can
be measured without a window. Its first duty is not to make anybody sick. It looks along the way the
rover is *going*, so a slide or a spin turns the rover in the picture and not the picture, and it does not
go round with a tight circle (`SPINS`). There is one rule for turning: it closes on that way, and comes round as fast
as the rover does once the rover keeps turning (`bend`). Bumps stay in the rover's springs (`climb`). By a wall it
slides in along its own line, begins before the wall is there (`SOON`), and looks the same way however near it
stands. Only with hardly any room left does it go up and look down (`PERCH`), or the rover is out of the picture. It used
to trail along the ground, stand back with speed, tip with the hill, look past a passenger's shoulder and have
separate rules for small corrections, long bends and jolts. All of that moved the picture or hid what did, and was
taken out. Change the one rule before adding a case beside it. Ease everything new in it, and never let anything move the horizon at once. After any
change run the `view` example: `turn`, `jerk`, `bob` and `tilt` should not go up. Check with
`cargo test -p tango_core chase::`.
Still to do: the driver's view (`mount.rs`) has not been measured, there is no setting for how closely
the view follows, and squeezing between two houses still tips and lifts it more than anything else does
(`houses from 2696, 2413` and `2542, 2406`). Small steering corrections come through more than
they did under the old separate rules (`jerk` 34, was 19), and it is slower to look along a slide that is caught (`late` 22, was 7).

A rover left standing comes to rest (`rover/rest.rs`) and skips its physics until the pedals, a
push, or the ground or water under it changes. Anything else that alters it, such as a new spec,
calls `stir`.

A part for it is an item like any other (`cargo/kinds/`), found, carried and dropped as one.
`rover/parts.rs` says which `Slot` a kind goes in and what it changes in the spec;
`game/fitting.rs` says where it may go on and swaps it. What is on the rover stays in
`Game::items` with `fitted` set, so the spec follows from the items.
A new part is a kind, an arm in each match in `rover/parts.rs`, a shape in
`parts/rover_view/fittings.rs`, and somewhere to find it: `FINDS` in `island.rs`.
Floats (`Slot::Sides`) are the part for water: `buoyant`, `paddles` and `outrigger` in the spec.
Give up something for each gain, and put it where the parts before it can reach
(`feel way`). Check with `cargo test -p tango_core --test all parts::`.

The rover advances in fixed 240 Hz steps. Use the [presentation helpers](../crates/tango_core/src/game/motion.rs)
`Game::shown`, `shown_pose`, `shown_rover` and `shown_person` to draw at the time
of the frame. [Resident updates](../crates/tango_core/src/people/pace.rs)
can be less frequent than physics. Use the supplied `dt` for rates in
`people`. Use `settle` in `tango_game/src/rest.rs` to avoid moving stationary
objects every frame.

Letting time go by (hold T, `tango_game/src/hurry.rs`) has no rules of its own. It takes the
ordinary steps, up to 120 times as many, so everything that happens really happened. Never skip
or approximate anything because time is going fast. It gets as far as the computer can in 20 ms
a frame, so a slow simulation makes a slow night: check with the `lapse` example in release.
[`game/wait.rs`](../crates/tango_core/src/game/wait.rs) has what it asks the island. `Game::ahead`
is what an hour will bring, drawn by `parts/almanac.rs`. `Game::call` is what wakes the driver: add
a `Call` for anything at the rover nobody would want to sleep through. Anything drawn from the island
clock has to look right at that speed too. Check with `cargo test -p tango_core --test all waiting::`.

The files in `tango_core/tests/` are one program that runs them side by side.
List a new one in [all.rs](../crates/tango_core/tests/all.rs). Start from its
`new_game()` or `shared_island()`, never `World::new`. Every `Game` gets its
own tide and tracks (`World::apart`), so give anything new that
moves on `World` a fresh copy there.

Most of the simulation's time goes on asking about the ground. Ask for the
least that will do: `footing` for a wheel, `height` for a foot, `ground` for
everything.

## Saving a running island

[Simulation snapshots](../crates/tango_core/src/game/save.rs) include the fixed-step
remainder and ongoing actions. The [session](../crates/tango_game/src/save.rs)
captures a frame on pause and every minute of active simulation. Disk writes
run in the background. Normal exit waits for any pending write before saving
the final frame. Check recovery without an exit with
`cargo test -p tango_game recover_a_drive_without_closing`.
Use `cargo test --test all save::` to check that a resumed drive stays in step
and `cargo test -p tango_game close_and_resume_a_drive` for controls through exit.
The versioned view header stores the camera rig, lens and director separately
from the island. After changing these, run
`cargo test -p tango_game resume_the_picture` to compare each paused view
and the next few frames against uninterrupted play.

Include new mutable state in the snapshot. Rebuild derived caches and bind
static names from island content on load. Loose cargo can be added or
reordered without bumping the save header. Keep each existing tag unique
and attached to the same kind. Saved items retain their indices, so a
resident holding a board keeps that exact board. New loose items follow
them in stock order at their authored positions. Choose locations that
are unlikely to be occupied on an existing island.

New people, greens and drays also go at the end of their lists. An older island is given the
ones it lacks when it opens (`BEFORE` in `game/save.rs`).

Removing or renaming stock, adding items that start carried or fitted,
and changing other indexed rosters still need explicit migration or a
header bump. Every bump strands older islands as `OTHER VERSION`.

[`shelf.rs`](../crates/tango_game/src/shelf.rs) is that folder, and `slots.rs` a file named on the
command line. The menu is [`parts/menu/`](../crates/tango_game/src/parts/menu): `mod.rs` has its pages
as lists of rows, each with what it `Do`es, and `glass.rs` draws whatever rows there are. A new page
is a `Page` and an arm in `rows`, `up` and `heading`. `Play::menu_up` says the hands are off the island.
Scenery is built once from its `World`, so going to another island is another run of the program
(`shelf::go`, after the window has closed and the island is saved). The island is first saved after
somebody begins to play (`Menu::untouched`). Check with `cargo test -p tango_game menu::` and `shelf::`.
The menu, inspection cards and center ring share the camera in `parts/overlay.rs`.
It selects visible layers after inspection checks the camera view. The ring preference belongs
to the shelf and can change even while the title is up.
Still to do: naming an island, and swapping islands without closing the window.

[`binds.rs`](../crates/tango_game/src/binds.rs) is every control, in one table. For a new one add an `Act` with what it
is called, where it can be done (`places`) and what it comes on (`standard`), then ask `Held` for it. It is then on the
menu, in `--help` and the player's to change. In play, never ask for a key anywhere else or print the name of one: use
`Binds::first`. One press may do different things in different places, and never two in one. The kept file
(`.tango-controls`) goes by the name of the `Act`, so renaming one forgets what players put it on.
Check with `cargo test -p tango_game binds::` and `input::`.
Still to do: the sticks cannot be swapped or turned over, the mouse cannot be made faster or slower, and keys are
named as on an American keyboard.

## Content and stable identity

Paths in this section start in [crates/tango_core/src](../crates/tango_core/src)
unless otherwise indicated. Check the [core build script](../crates/tango_core/build.rs)
before editing generated registrations.

- `island/residents/` defines residents.
  Use generated identifiers such as `island::MARO`.
  Adding a file can change list order. Never store a position as permanent
  identity or choose an item just because it comes first.
- `island/saltgrass.rs` is the harbour village: its hill (`Hillside`, heights
  up a slope that streets and houses then sit on), its streets, and every
  house by name, street, side and distance along. Look a house up with
  `Home::named(world, "Rope House")`, never by coordinates, so it can move.
  Many houses are empty and ready for somebody. Walking 100 m takes half an
  island hour, so house people near what they go out for. After moving a street run
  `cargo test -p tango_core --test all -- island:: land:: plots::`.
- `island/nab.rs` is the headland past the end of the Bay Road: the hills, the old trestle over
  the Gut, the lookout, and the Button out in the bay. The land is shaped first, and the bridge
  goes from the end of one road to the end of the other. A plank of it is a `Look::Span`. One with
  a `tint` is missing until a board is laid there (`World::laid`), and then the wheels go over it.
  Three boards carry a rover across flat out, six at a brisk pace, and eight at any. Check with `nab::`.
- `island/households/` says who lives in each house. Nobody has a timetable. Everybody is at
  home until something draws them out: `Resident::drawn` is a `Spot` they would sooner be at, and
  it is the only reason to be outside besides a chore. The ball on the green, wood on the shore
  and a neighbour with a fire in each set it, and clear it when the reason has gone. The first lines of
  each file say what that person cares about. Still to do, and most of the island is waiting for
  it: wants for grown-ups. Walks along the tideline, the bench at the
  Lamp and evenings in the pub all used to happen because of the hour and were taken out. Bring
  each back as something in the world that is different afterwards, never a pose at an hour.
  `Game::gather` puts everybody where the hour would have drawn them, after moving the clock.
  An `Act` needs its pull in `cinema.rs`, and its props, hands and grip in
  `tango_game/src/parts/people_view/mod.rs`. `cargo test -p tango_core neighbours::` follows an evening.
- `people.rs` holds who residents are and `step`, which only decides what
  gets a turn with somebody. Each thing they can be doing has a file in
  `people/`: `carry.rs` chores, `help.rs` hands on the rover,
  `answers.rs` gestures, `notice.rs` what they know about and get
  out of the way of, `balance.rs` staying upright, `feet.rs`
  and `way.rs` walking. For a new activity add `Doing` variants, a file with a `step`
  and one arm in `step`. Ask `noticed()` before anybody reacts to the rover.
  Never write an encounter: no timer, dice or pose that plays out one scene with the rover.
  Children pulling faces at its lens or racing it, and umbrellas held over it, were that and
  were taken out. Something like them should come of a rule that holds between anybody and anything.
- `people/room.rs` is the one rule for people taking up room, whatever they are doing. Two who would meet each lean
  to their right, whoever is stood still is gone round, and two who run into one another are handed to `balance.rs`.
  Do not push people apart anywhere else: a new activity on foot only goes in `on_the_move`. Being held up wears the room
  down to nothing in a few seconds, so nobody is shut out of their own door.
  Check with `cargo test -p tango_core room::` and the `crowd` example.
  Still to do: room is measured at the shoulders, so a long muzzle or a tail can still reach into a neighbour.
- `people/news.rs` is what people know. A `Deed` is something worth a mention, read off what somebody
  is `Doing` by `of`. Whoever sees it knows, and everybody else has to be told by somebody who does. `company.rs` is the
  telling: with nothing the other has not heard there is a nod or silence, never small talk by dice.
  The last they heard of the rover decides whether it gets a wave or a wide berth
  (`Known::rover`). A new activity needs a `Deed` and an arm in `of` to be talked about.
  Still to do: people act on little of what they hear.
  Check with `cargo test -p tango_core news::`, and see who talks to whom with the `day` example.
- `pasts.rs` is what has happened to each person and at each house, for the player to find out by looking closer.
  Only people and houses have a past. Nothing follows a thing about, and nothing should. Their own news, lifts and visits
  get in by themselves (`step_pasts`). Anything else at a house wants an `Event` and a call to `Game::at_house`
  where it happens. Nobody on the island reads any of it: what they go by is `news`. Never make up what came before.
  Still to do: places other than houses have no past. Check with `cargo test -p tango_core pasts::`.
- `people/finds.rs` is where people know there is something useful lying: what they saw, or
  were told, and when. It can be out of date. `Finds::want` is how badly they could do with some, and
  somebody who knows of some points it out to a neighbour who does not (`Deed::Spotted`). So far only driftwood is
  noticed (`Game::lies_free`). `gleaning.rs` is going to look for it: a `Search` goes to what that person
  knows of, or along beaches nobody at home has looked at since high water, and turns into an `Errand` when they set eyes on
  a length. Never hand out an errand for something far off that the person could not know about.
  Still to do: boards and lost umbrellas are still known by magic, nobody can be told a
  beach was bare, and the rover cannot tell anybody anything. Check with `cargo test -p tango_core finds::` and the `wood` example.
- `cinema.rs` picks what Cinema Tango shows by each story's `pull`. Homes are
  private: when a resident the viewer follows goes in, it waits outside, and `channels` has only who is out. Dances, stirring an empty pan and pub stories came round on a timer and were taken out.
  Bring one back when something in the world gives somebody a reason for it. Give a new activity its pull in
  `person`, then see what the day looks like with the `airtime` example.
- `people/kickabout.rs` is football on the greens. `island::pitches` marks
  them out and `island/stock/balls.rs` puts a ball on each. `call`
  brings children out to it while it is light, and sends them in when it is lost, they are tired or it is dark.
  Two are enough for a game. A child can fetch a loose ball within `OVERLOOKED` of the green
  (`fetch_ball`). One further off stays there until somebody brings it. `cargo/round.rs` moves the ball. Any
  `Item` with a `round()` radius rolls and bounces instead of sliding.
  Check with `cargo test -p tango_core football::`.
- [`leaps.rs`](../crates/tango_core/src/leaps.rs) is the rover leaving the ground, off anything. `Leaps::follow`
  says how far and whether it ended on its wheels. Whoever could see cheers what they have not seen bettered, waves at
  the rest and laughs at a flop (`people/applause.rs`), and it becomes news. The nearest who is free paces out a long one
  and leaves a `Stake` there, which only moves for a longer one from the same place. People who have heard come and
  watch while the rover is back there, stood to one side (`ringside`). `leap_view.rs` draws the stake.
  `world/heap.rs` is a heap of earth to go off, and `Layout::heaps` is where they are. The one by the Jetty is far enough
  from the road that the road's bank does not level it. Check with `cargo test -p tango_core leaps::` and the `leap` example.
  Still to do: only the rover flies, never the ball or a trailer by itself; the stakes stay for good if nobody beats
  them; nobody boasts of having been aboard.
- [`supper.rs`](../crates/tango_core/src/supper.rs) is what there is to eat. A `Kitchen` is a house somebody
  lives in, `Supper::larders` is the kg in it, and everybody at home eats out of it by day. When one runs low an
  adult takes a rod to a `Mark` by the water (`send_fishing`), sooner near somebody already fishing, and
  stays until there is enough, they are bored or it is late. What they land lies on the bank (`Catch`), and
  somebody from that house fetches it as an ordinary `Errand`. A fish within 8 m of a door is taken in there whoever
  brought it, so a rover with one is a help and not the supply line. A household with nothing left goes to
  neighbours who have some, by the same visit as for a fire (`woodpiles::sit_with_neighbours`).
  [`fishing.rs`](../crates/tango_core/src/fishing.rs) is the rod: one `Rod` on a `Resident`, its `Stage`, and where the
  fish at the end of it is. Its bend and the line are worked out from the pull, and `holds_rod` is where the hands go.
  They bite best at dawn, at dusk and on a rising tide (`biting`), and not with a rover driving about
  within hearing of the float. A fish in the sea is an `Item` that is `carried` at `ADRIFT` (`Game::uncaught`).
  There are 24 to go round, they are all sizes (use `half` and `mass`, not the kind's), and an eaten one goes back.
  Check with `cargo test -p tango_core supper::` and the `angling` example.
  Still to do: nobody cooks, eats where they can be seen or minds what it is, and a kilo of berries counts for as
  much as a kilo of fish; children do not
  fish, and somebody's first ought to be news; nobody notices a fish lying about that is not theirs; the rover has no line of
  its own. A cabbage patch with a daily quota and a list of who was sent was taken out before this: do not bring back a ration.
- [`berries.rs`](../crates/tango_core/src/berries.rs) is salmonberries. `island/brambles.rs` plants the thickets, `Berries::ripe`
  is the kg on each, and a bare one takes three days to come again. A household with a basket and
  little in the larder makes a `Trip` by day, with a child who is in. They only find out that a thicket is bare by standing in
  front of it, and then remember. A basket is an open `Item`: what it weighs over `EMPTY` is what is in it, and
  `jolt_baskets` pours some out when the pull it feels itself is too far off square, whoever or whatever
  is carrying it. So never move berries by a rule about the rover's speed. Pickers put a full one on an empty rack stood close by if home is
  far, and point the way. Any basket within 8 m of a door is taken in there, and stays with that house.
  `parts/berry_view.rs` draws the fruit, what is falling and what lies about.
  Check with `cargo test -p tango_core berries::` and the `berries` example.
  Still to do: nobody waves a rover over to a full basket, or tells a neighbour where they are ripe; nobody asks for a lift to a
  far thicket; gulls do not come down to what is spilt, it only goes; Chompy cannot pick.
- `people/lift.rs` is getting a lift. Anybody walking `WORTH` metres or more, for whatever reason,
  looks out for a hitched trailer with nothing on it, waves to it, and climbs on if it stops near
  them: one grown-up, or two children. They point the way now and then, and get down where it stops
  if that is near enough or if it has stood a while. There is no job, marker or reward: they
  thank a driver who brought them nearer. A rider is a `Body` (`balance.rs`) held in a sitting pose,
  so being thrown off is only letting go of it, and it counts as being knocked over. `feel` turns what
  the seat does into a pull on their hands, and never asks how fast it is going. `weigh`
  writes their mass into the trailer's own spec, and takes it out again.
  The chase camera stands further back for them (`TOWING` in `chase.rs`), and the road shows to either side.
  Check with `cargo test -p tango_core lifts::`. After changing their grip or the trailer, read the `lifts`
  example: 10 m/s home down the bay road should be all right, and 13 should not.
  Still to do: Chompy can put cargo down where somebody is sitting, whoever is thrown off falls
  through the trailer, nobody rides on the rover itself, and nobody asks to be taken anywhere:
  they only take a lift to where they were walking already.
- [`dray.rs`](../crates/tango_core/src/dray.rs) is the islanders' own transport: flat trucks that belong
  to nobody. A dray is a `Rover` with a spec of its own on the same tyres and springs, moved by a pedal
  and a wheel and nothing else. `Trip` is one journey and is what a driver does: it keeps to
  `World::drive`, slows for bends, stops for or goes round whatever is in the road, leaves room for
  what is coming to stop in too, and turns round by shunting, going on to a wide place first if it has
  to (`Trip::set_off`). It must never move a dray except through `Controls`.
  `World::drive` is `World::route` without the footpaths (`Road::takes_wheels`). A footpath starts at
  the edge of a road and is not cut into it (`World::core`).
  `people/drays.rs` is who gets in, and there is no schedule and no job. Any grown-up `WORTH` metres or more from where
  they are going takes one standing idle if it saves them a good deal of time (`SOONER`), and leaves it where the road
  comes nearest. Anybody `SHORT` metres or more from theirs waves to one that is passing, and gets
  on if it is going their way (`Trip::helps`). To give people more reason to drive, give them a reason
  to go further: berries, beaches and evenings with neighbours reach out to `DRIVEN` when there is
  one near the door (`Game::dray_to_hand`). `game/drays.rs` is what can be seen from the seat, and
  takes home what is left lying about unseen. Where they live is `island::STANDS`. `rover_view/dray.rs` draws them.
  Check with `cargo test -p tango_core drays::`, and after changing the driving run the `drays` example
  and look for anybody `Sprawled`, or who leant more than 0.1 or left it a long way from the door.
  A third number has it tell how each is going every so many seconds.
  Still to do: nobody puts one that is lying over back on its wheels, it is only taken home when nobody is by; Chompy cannot load
  one, and a driver brings home no more than an armful; there is no motor to be heard; anybody fishing keeps to the marks in
  walking distance. A bus, a ferry or somebody's own car would be another spec and another reason to go.
- `people/brolly.rs` is umbrellas. There are fewer than there are houses (`TAGS`). One stands by a
  door, whoever comes out of there into the rain takes it, and it stays at whichever house they go
  into. `Weather::gust` turns them inside out or carries them off, and `chase` has
  the running after. A neighbour being talked to gets half of one. After a minute anyone free
  nearby can pick up a stray. Check with `cargo test -p tango_core umbrellas::`.
- Never list who does a thing by name. Say what they need to have, be near or be free of, and let
  whoever fits do it. Nobody is called out of a house or across the village because a job exists:
  that made everybody spare hands for the nearest chore, and was taken out. Somebody comes for what they want
  themselves, or helps with what is in front of them.
- `people/thanks.rs` is thanking the rover. `Item::favour` remembers that it carried or stopped a
  thing, and whoever gets their hands on it next waves. Call `Game::good_turn` where a thing is used
  up without being picked up. A new use for things needs no wave of its own.
- `island/lots.rs` chooses where houses stand. [World plots](../crates/tango_core/src/world/plots.rs)
  set each floor height, dig the hill out round it and lay the landing, steps
  and worn path. `Plots::wear` wears any other line, for a wheel and to look at. `homes.rs` picks a roof, walls and footing for each house.
  `tango_game/src/parts/village/houses.rs` builds what those describe. Nothing is
  simulated or drawn indoors: a resident who is `Doing::Indoors` is out of sight. The windows
  light up in the dark while somebody is in (`village::windows`, `homes::LAMPS`), and
  whoever comes in shares what they know with the rest (`news::at_home`). The made-up meals, reading
  and play went because they followed the clock and used nothing. Bring a room back only to show real
  things being used. Still to do: most people are indoors by day with no reason to come out. A new
  roof needs a `Roof` variant, its height in `Home::over` and a shape in `Loft`.
  On foot, a porch blocks only at its rails (`Plots::aside`, `rail_between`).
  Skip `Look::Porch` boxes in walking code. Check with
  `cargo test -p tango_core plots::`.
- `World::core` shapes the land by rules: road banks, houses' ground, halls.
  Each must fade to nothing where it ends, or meet its neighbour at the same
  height. One that stops short leaves a drop with no width, which nobody can see
  and a rover rolls off. `World::other_legs` does it for the inside of bends. Check with
  `cargo test -p tango_core land::` and the `ledges` example, which names the places.
- `world/halls.rs` is a building to drive into: a `Hall` is a level slab with
  walls and a roof round it and a doorway the rover fits through. The
  depot is the only one. To add another, list it in `island::halls`, furnish it in
  `island::furnish` from `Hall::boxes`, and draw it in
  `tango_game/src/parts/village/hall.rs`. Walls are `Look::Wall`; the roof is
  `Look::Vault`, which has an underside. Indoors no rain falls.
  Ask `World::solids_near` for anything that can touch a roof (rover, cargo,
  arm, cameras) and `obstacles_near` for what stands on the ground.
  Check with `cargo test -p tango_core halls::`.
- Use `Obstacle` for fixed structures and vegetation. Register loose cargo in
  `island/stock/` so Chompy can pick it up. For equipment people use, see
  `works.rs`.
- People fetching something walk by `way::path`, so there may be a wall
  between them and it. Don't walk anybody straight at a thing they noticed.
- The sea rises and falls (`tide.rs`). `World::tide` is where it stands
  now. Anything built, planted or walked to must stay above 0, which is high
  water, or ask `dry`, which never changes. Anything that floats follows
  `world.tide`. Check with `cargo test -p tango_core tides::`.
- A `Surface::Sand` road is the exception: `lay_road` lays it below high water
  (`world::STRAND`), so the tide covers and clears it. The Strand out to the Lamp
  is one (`island/lamp.rs`).
- In `island::roads`, order matters: a yard listed before a road is laid at the
  height of the hill, and the road meets it there. Listed after, it takes the
  road's height.
- `fires.rs` says which houses have a fire in (`Game::lit`): somebody home, in the
  morning, the evening or the rain, and something to burn. `hearth_view.rs` draws the wood and the smoke.
- [`woodpiles.rs`](../crates/tango_core/src/woodpiles.rs) is that wood. Every lived-in house with a
  `Look::Woodpile` burns `Pile::wood` and sends an adult to the shore when it is low, some
  households later than others (`Yard::low`). A length left by the pile or the front door, held up on a
  parked rover or let go of on top of the pile goes on it. With none there is no smoke, and in
  the evening the household goes to a neighbour who has some: `Act::Visit` is a `Spot` on a
  doorstep, and `Resident::guest` is the house they are in while they are there. Use
  `Resident::under`, not `house`, for where somebody is indoors. A visit can be for anything:
  set `drawn`, and clear it when the reason has gone. Check with
  `cargo test -p tango_core woodpiles::` and the `wood` example.
  Still to do: something for a guest to bring, and houses with no woodpile, whose fires cost nothing yet.
  The `shore` example lists beaches near a road where wood could wash in.
- Nothing is sent from one house to another. A scheduler used to know every bare larder, load the rover
  of whoever parked outside and mark its map, and keep count of who owed whom. It was taken out. What is
  left at a door is still taken in there, whoever brought it (`supper.rs`, `woodpiles.rs`, `berries.rs`), and that is
  how the rover helps. Still to do: somebody who is short, or has too much, telling the people they meet and a rover
  they trust, face to face, as `news`. The driver can take it up or drive on, and puts in their own stops.
- [`slates.rs`](../crates/tango_core/src/slates.rs) is the slate by every lived-in front door. A household that is
  short comes out and chalks up what of (`Game::needs`), with a yellow cloth over it, and wipes it when there is
  enough in. It only says so: nobody is sent, nothing is counted, and the household still sees to it itself. When what
  was asked for comes off the rover (`Item::brought`, `Game::answered`), somebody sticks that house's own sticker on it,
  one to a house, for good. To ask for something else add a `Want` and its drawing in `slate_view.rs`. A sticker is
  `assets/stickers/<house name>.png`, 128 px square with a clear edge; put another in its place to change it. Check with
  `cargo test -p tango_core slates::`, and `short NAME wood` with `load TAG` or `berries here KG` in the harness.
  Still to do: neighbours reading them and bringing what they have, and more to ask for.
- People walk round a rover or trailer that is standing in their way (`Resident::skirt` in `people/feet.rs`).
  `notice::parked` is what counts as standing. Whoever is unloading, pushing or boarding it is let through.
- [`trailer.rs`](../crates/tango_core/src/trailer.rs) is a second chassis for the rover to put on
  behind. `Trailer::body` is a `Rover` with a spec of its own (`trailer::spec`), so tyres, motor,
  brakes, bed, tracks and rest are the rover's code and not a copy. Only the coupling and what
  comes down the cable are written there. A step is `Rover::gather` (forces into speed) for each,
  then `couple`, then `Rover::drift` (speed into place) for each; anything else that joins two
  bodies belongs between those two. The bar is out on the road and draws in when the pair stand
  still in line, which puts the bed in Chompy's reach. Backing up, `steers` turns the driver's
  wheel into how far to fold.
  `cargo::forces` takes every chassis there is; rail height and where the bed starts are in the
  spec. `people/trailer.rs` is people meeting it, `rover_view/trailer.rs` draws it.
  `Game::aboard` is what goes where the rover goes, `on_rover` and `on_trailer` are one or the
  other, and `put_by` is what nobody may take yet because the trailer has never been out.
  Check with `cargo test -p tango_core trailer::`, and after any change to its weight, wheels or
  coupling read the table from the `tow` example. It should be worth having on when empty.
  Still to do: parts and other trailers (another `RoverSpec` is most of one), a load lying on
  another load creeps downhill (`cargo::forces` has no grip between two items), only the
  rover pulls it and never a dray, and the map does not show where it was left.
- [`lamps.rs`](../crates/tango_core/src/lamps.rs) says which street lamps burn: all of them,
  whenever it is dark. `NightLight` in `village/mod.rs` draws them. Ask `lamps::near` where light
  should matter to people. Football does. Check with `cargo test -p tango_core lamps::`.
  There were power cells here, to be found by wrecks and put in lamps or spent on a surge. They went
  because the village sat dark until a visitor lit it, and because the surge filled itself for nothing.
  Still to do: people out by lamplight, as after dark there are only the children at football and a few with rods. A lamp that fails should
  be rare, with a cause somebody can find and an islander who mends it. If the rover is to run on
  something, it should cost something and be filled up at a real place. A burst from a good battery could
  come back on those terms.
- [`errand.rs`](../crates/tango_core/src/errand.rs) is one person seeing to one thing, for anywhere
  that wants things brought to it (`woodpiles`, `supper`): when they give up, and
  what is not worth trying again. A new place like that keeps an `Errands` and picks who goes for what.
- `cargo/kinds/plank.rs` defines `ItemKind::Plank`. The matching file in
  `tango_game/src/parts/things/kinds/` draws it. A missing view falls back
  to a box of the specified size. Place individual items through
  `island/stock/`. Give each a unique tag and
  look it up with `island::tagged`.
- [`works.rs`](../crates/tango_core/src/works.rs) is what can be put right with something brought to it: a
  list of places and the kind of thing that goes in them. What is up is the item that was brought
  (`carried`, at its place), so there is no other state to keep. The bridge at the Gut is the only one: a board
  let go of on the deck slides along into the nearest gap (`SLIDES_IN`), and `tango_game/src/chomp.rs` has
  Chompy put it down as near to one as he can reach.  Another work goes in `works::all`. Loose boards are in `island/stock/planks.rs`.
- [`siding.rs`](../crates/tango_core/src/siding.rs) has the boards on the houses. `Siding::bays` is worked out from
  the houses: every place a board can come off, clear of the door, the landing and the windows. Stone and sheet walls have none.
  A rover, trailer or dray that hits one hard enough (`HOLDS`), or a wind over `BLOWS`, has a board off with
  `Game::board_off`, and it is an ordinary item in that house's paint. `Siding::gaps` is the only state kept: a hole, or
  what it was mended with. The household puts up the nearest loose board by daylight in the dry, whatever its colour. One on a
  rover's rack is only taken when it is parked within `HANDED` of the hole. A new island starts with three off.
  The boards wait out of the world as `clap-0` and up (`is_spare`), so anything that goes through the items by kind
  should skip those. `siding_view.rs` draws the hole and `things/kinds/plank.rs` the paint.
  Check with `cargo test -p tango_core siding::` and the `boards` example.
  Still to do: somebody to hold the other end, looking further than `HERE` for a board, asking the driver for one,
  and Chompy putting one straight up to a hole.
- Saves before version 32 can contain garden boards tagged `rail-0` and up. Keep their item indices
  stable. `clear_the_fences` in `game/save.rs` retires boards still nailed up and preserves loose boards,
  boards in hand and boards used to repair the bridge. Check with `cargo test save::`.
- There was an evening fire by the depot: a timer filled its seven seats with whoever lived nearest from
  half past four until bedtime, two more were sent for its wood, and a roof could be built over them. It was taken out.
  Still to do: a few grown-ups are out with rods until about eleven (`supper.rs`), but they seldom stand
  near enough to talk, and nobody else is out, so little news gets about. Do not bring back seats to fill. What gets somebody out of an evening
  should be something they want, from somebody or something that is there, and different for each of them.
  Nobody sits on the benches at the viewpoints either; the pose went with the fire.
- [`flotsam.rs`](../crates/tango_core/src/flotsam.rs) replenishes burnt wood at high water.
  Cargo and trailers stay in the water.
- A load that is `Item::spans_rack` (a board) lies across the side rails, clear of the crane,
  and stacks. Chompy clears the bumper with it, levels it and swings it slowly; `sight.rs`
  says where it goes. `cargo::rides` holds it on until a knock or a steep hill. Check with
  the `works::` tests and `a_tap_stacks_boards_on_the_rack` in `chomp.rs`.

Find residents by name and items by tag (`island::tagged`), never by position in
their lists, which changes as content comes and goes.

## Window, controls and rendering

[Import and preview Blender models](MODELS.md) alongside procedural geometry.

The [game build script](../crates/tango_game/build.rs) discovers files and
folders with a `mod.rs` in [parts/](../crates/tango_game/src/parts).
A part's `plugin` registers its systems in the [frame order](../crates/tango_game/src/main.rs)
`Input → Simulate → Show → Camera → Surroundings → Report`.

- `parts/look` is looking closer: `mod.rs` works out who or what is meant and draws the glass beside them, and `words.rs`
  says it. People and houses get how they are and their past, things only their use and the state they are in. A new `Doing`
  or `Act` wants an arm in `about`, or it reads as being out and about, and a new kind of thing a line in `use_of`.
- The shape of the land is `layout` in `tango_core/src/island.rs`: bumps for
  everything, and one `Hillside` for the village to stand on. `world/landform.rs`
  puts them together and then rains on them, which cuts the gullies. Every headland needs a road or somewhere to go: three that had
  neither were taken off. A road pulls the hillside toward itself (`meet`), so give its
  line in `roads` a height near the land's and expect the ground beside it to
  move a little. After a change run `cargo test -p tango_core island::` and
  drive the road with `feel road NAME`. Anything much over 45% on dirt or grass
  only spins the wheels.
- `world/lava.rs` lays what came out of the volcano last over the finished hills:
  a `Flow` is a line with a width and a top at each point, a `Cinders` a cone with a gap where the
  lava left. `World::crust` says how much of either is here (over 0 lava, under 0 cinders), and
  surface, bog, stones, color and the map all go by it. `island/lee.rs` uses them for the back of
  the volcano. The Slip there has cut the road, and only bush tyres cross it, or anybody over the
  sand at low water. Check with `cargo test -p tango_core lee::`.
- `island/latch.rs` is the mountain between there and the Spill. Its `Cleft` is a crack with a level floor
  and walls. The bank of a road through one would lay its walls back, so there is none. The way through it, and the
  climb to the top that asks for bush tyres, are lines (`CRACK`, `CURL`) that nothing grows on (`threads`).
  A road in a deep cutting lets the hill down a hundred metres off: if a spur comes out lower than it was
  planned, build the island without the nearest track and compare. Check with `cargo test -p tango_core latch::`.
- `island/sound.rs` is the other island, south over the sound: its coast, glens, roads, places and the
  skerries on the way. `world/slab.rs` is the shape of it, a tilted pile of lava flows: a `Slab` has a
  coast, a way it rises (`up`) and `glens` cut into it, and `stair` makes the shelves. Much thinner layers
  than `LAYER` come out as streaks, because the land is a grid of 8 m. Nothing but floats gets there. No
  road joins the two, so `World::route` between them is only the far end: check for that before sending
  anybody (`moor::same_shore`). Check with `cargo test -p tango_core sound::` and the `paddle` example.
  Still to do: the shore by the landing has room for a boat.
- `island/moor.rs` is Hagg End, the hamlet along the Lagoon Road there: its lots, lane, green, peat bank, people and what
  they own. Houses there are `Walls::Stone` under a `Roof::Turf`. Children keep to the green on their own
  shore, and visits and errands stop at the water. Check with `cargo test -p tango_core moor::`.
- [`peat.rs`](../crates/tango_core/src/peat.rs) is what they burn. Whoever runs low cuts a load at the bank, stands
  it out to dry and takes the driest one home. The water in a load is its mass (`wet`, `weighs`) and nothing
  else, so a sodden one is too heavy for Chompy at arm's length and will not burn. `woodpiles.rs` takes peat and
  driftwood alike, on either island. `parts/peat_view.rs` draws the bank, the spades and the digging, and
  `hearth_view.rs` the stacks. Check with `cargo test -p tango_core peat`.
  Still to do: nobody minds a wet week until the pile is gone, and nobody cuts for a neighbour.
- `world/river.rs` is the one river, the Spill, and `island/spill.rs` is where
  it runs, with its tracks, boulders and pools. Each `Bend` has a level, a
  half width and a depth. Speed comes from the fall, and `World::current`
  pushes rovers, cargo and balls alike. `River::settle` brings the hills to
  it, once before the roads are laid and once after. Rain on the mountain
  raises it (`spate`), so ask `World::water_level` for the depth at a ford
  and never the bend. The lower ford stops a low rover after rain. The upper
  one, over the falls, takes bush tyres and long springs together. Anywhere
  it can carry a rover needs a way out: `cargo test -p tango_core river::`
  drives them all. `parts/river.rs` and `river.wgsl` draw it.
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
- Anything drawn on the ground that is narrower than a pixel somewhere, such as a crack, a painted line or
  the edge of a patch, flickers when driven over unless it fades to its share of the pixel. In `soil.wgsl`, give
  lines to `band` with their `reach`, and pictures to `textureSampleGrad` with `dragged`. Both allow for
  `slide`, how far the ground goes by while a frame is taken (`Going` in `scene.rs`). Check it with
  `shimmer 0.005` and `shimmer 0.17`, and look at it standing still and driving, from both views.
- `sea.rs` and `sea.wgsl` draw the sea. The mesh is flat: the
  waves and surf are all shading, worked out from the wind and a chart of the
  depths. `sea.wgsl` and `soil.wgsl` repeat the size of the map: change it there too.
- The map is [`parts/chart/`](../crates/tango_game/src/parts/chart), a second scene seen by a camera
  of its own on another render layer. `sheet.rs` prints what never changes (relief, roads, houses, trees)
  from the `World`, so new land and roads are on it without being added. `margin.rs` has what does
  change. Each layer there gives a string saying what it was drawn for, and is only drawn again when
  that differs. `view.rs` is where the map is looked at from and what hands do to it.
  What the driver knows is `Game::atlas` (`tango_core/src/atlas.rs`): names from signposts and visits.
  Finding the way is part of the game, so never print a place nobody has learned or a thing to be
  found there, and never draw the way to a stop or say what is in it. `net.rs` is for residents and signposts.
  Check with `cargo test -p tango_core atlas::` and `cargo test -p tango_game chart`.
- Animals are carved, not put together from balls: see `carve`, `join` and
  `tuft` in `faces/sculpt.rs`.
- Everybody has a rough figure from the start and is given a fine one only
  near the lens (`people_view/figures.rs`). Both are the same sculpture on
  the same bones: `grain` is how much bigger the strokes are. Multiply every
  new `carve` cell on a body or a head by it, and look at the result at both
  distances. People added to the game later get figures by themselves.
- Everybody walks their own way, worked out from their body and face in
  `people_view/gait.rs`. Hip height and stride share one leg's reach: raise
  one and the other has to shorten, or the back foot leaves the ground early.
- Hair, scarf ends and long hems are not posed. They hang from the finished
  pose and the air goes past them, from the game's own wind and from the
  wearer moving (`people_view/loose.rs`). For another loose thing, give it
  bones in `loose::bones`, weights where it is sculpted and a spring in
  `Loose::hang`. `strip NAME FRAMES DISTANCE DEGREES` shows it in motion:
  look at a coat, an apron, a runner and somebody broad.
- The fur round a neck is sculpted in `bodies/ruff.rs` and moved in
  `people_view/fur.rs`. A new expression that should put fur on end goes in
  `faces::bristling`. Check it with `charge NAME SPEED` and then `strip`:
  the eyes and nose must stay clear of it however the head is turned.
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
  Add observations to
  [report.rs](../crates/tango_game/src/parts/harness/report.rs) and
  document the public interface in [the playtest reference](PLAYTEST.md).
