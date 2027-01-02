# Working on Tango 2

[Build and test](../HOWTORUN.md) · [Playtest tools](PLAYTEST.md)

This document describes the current implementation and how to test it. It has no authority over future gameplay or implementation. Remove any guidance here that prescribes or restricts either.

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
that does but a neighbour or a tow. `Task::Haul` drags it along, a bite at a time. `bite` tries what is in reach
and takes the one that would get the rover furthest, pulling or shoving. `earth` and `thing` say what a bite bears, and one
asked for more tears loose slowly. There is no rope and nothing leaves his neck: he had a cable and then a grapnel, and both
were taken out. Check with `cargo test -p tango_core --test all hold::`.
`would_balk` says beforehand what would stop it, and `climb` how high
to go to clear an edge. Chompy's button, choice of
target and choice of landing are in `tango_game/src/chomp.rs`. Check with
`cargo test -p tango_core --test all chompy::`.

The [rover](../crates/tango_core/src/rover) uses a single `RoverSpec` for driving and drawing.
`RoverSpec::runabout()` assembles the starter using the same mounts as a refit.
`drive.rs` handles steering, motor,
brakes and tyres, where each wheel has one budget of grip for all of them. The lever holds the
back wheels only. Nothing steers into a slide, turns the body or keeps the nose down on the driver's
behalf. Those aids were taken out, and it ploughed wide on every bend until the differential
(`shift`, and `vectors` in the spec) took over from them: it moves pull from one back wheel to the
other to bring the nose round, out of the hold those tyres have, and locks when they dig. While the
lever is up the front pair does it. Compare `feel bends`. The brakes never lock (`BRAKES`). The trailer's stops against folding and leaning (`STRAY`, `STOPS`, `HOLDS_UP`)
are holding it up: with them deleted the pair locked folded at up to 48 degrees with the wheel let go, and fixed
axles or a motor led by the bar did not cure it. `body.rs` is
springs and what the hull knocks against. The player's hands reach it only as `Controls`.
In the game, `binds.rs` says which key does what, `parts/input/` turns that into those, and `parts/rover_view/body.rs`
draws the truck from the same spec. Nothing about it runs flat, wears or breaks.
Check with `cargo test -p tango_core driving::` and the `feel` example.

The outside driving view is [`chase.rs`](../crates/tango_core/src/chase.rs), in the core so that it can
be measured without a window. It looks along the way the
rover is *going*, so a slide or a spin turns the rover in the picture and not the picture, and it does not
go round with a tight circle (`SPINS`). There is one rule for turning: it closes on that way, and comes round as fast
as the rover does once the rover keeps turning (`bend`). Bumps stay in the rover's springs (`climb`). By a wall it
slides in along its own line, begins before the wall is there (`SOON`), and looks the same way however near it
stands. Only with hardly any room left does it go up and look down (`PERCH`), or the rover is out of the picture. It used
to trail along the ground, stand back with speed, tip with the hill, look past a passenger's shoulder and have
separate rules for small corrections, long bends and jolts. All of that moved the picture or hid what did, and was
taken out. Run the `view` example for `turn`, `jerk`, `bob` and `tilt`. Check with
`cargo test -p tango_core chase::`.
The driver's view (`mount.rs`) has not been measured, there is no setting for how closely
the view follows, and squeezing between two houses still tips and lifts it more than anything else does
(`houses from 2696, 2413` and `2542, 2406`). Small steering corrections come through more than
they did under the old separate rules (`jerk` 34, was 19), and it is slower to look along a slide that is caught (`late` 22, was 7).

A rover left standing comes to rest (`rover/rest.rs`) and skips its physics until the pedals, a
push, or the ground or water under it changes. Anything else that alters it, such as a new spec,
calls `stir`.

A part for it is an item like any other (`cargo/kinds/`), found, carried and dropped as one.
`ItemKind::slots` in `rover/parts.rs` lists compatible slots in preference order, including optional frames.
`MountLayout` in `rover/layout.rs` describes the installed axles, mount geometry and slot relationships.
`Build::mounts` offers supported workshop targets. Chompy also needs clearance to exchange one piece at a time.
`rover/assembly.rs` builds the drive and weighs each part at its mount on the finished frame.
`game/fitting.rs` swaps it, wherever the rover stands still. What is on the rover stays in
`Game::items` with `fitted` set, so the spec follows from the items.
Part registration is in `rover/parts.rs`, their shapes in `parts/rover_view/fittings.rs`, and their locations in `FINDS` in `island.rs`.
The wind-up motor's spring is in `rover/clockwork.rs`: `winds` in the spec is what it holds and `Rover::wound` what is in it.
Wheels going backwards wind it and the pedal lets it go, through a clutch that slips when they spin. Bolted straight to them, all of
it went into wheelspin and it was slower than the stock motor. The key (`fittings::turned`) is the only gauge. Going backwards
in the air or in water winds nothing, it always comes off slack, and nobody has anything to say about it.
Check with `cargo test -p tango_core clockwork::`.
A saved setup is one `rover::build::Build`, in the list `Game::builds`. Whatever else a setup should remember (key bindings, say) is a field there with
`#[serde(default)]`. `nickname` is what its card calls it. Check with `cargo test -p tango_core builds::`.
The workshop (`parts/workshop/`) is one scene and one hand. Dragging a part, moving Chompy and choosing a saved setup each make a `Build`
(`put`, `take` and `shift` keep it one that holds together), `Game::fit_build` fits or refuses it, and the `Exchange` it returns is the undo. A new part
uses the same core poses through `RoverSpec::preview_place`. `lens.rs` does all the sums between picture and rover, so the tests press real places on
the glass without a window. Check with `cargo test -p tango_game workshop::`. Make a folder `target/sketch` first and they leave pictures in it, drawn by the processor:
right about places, sizes and words, not about light.
A part has no turning of its own. The mount decides how it sits.
All that is always there is one ladder frame with its hubs, the nose and Chompy. Each wheel (`Slot::Wheel`, by hub, `MountLayout::hubs`), the motor and the bed is
an item in a slot, `STOCK` is what a new rover has, and any of them may be missing: a bare hub stands on `HUB`, no motor has no pull and no bed no rails.
Tyres differ from wheel to wheel, so ask `Rover::tread(i)` and `foot(i)` and not the spec for one tyre. A wheel put on a bare hub starts tucked up and
lets the corner up gently (`TUCKS`). `Game::recover` puts back whatever is missing (`make_whole`): the yard is paved, and Chompy cannot drag it off that.
These are nearly always in the picture, so they have to be looked at more closely to be asked for (`PIECE` in `chomp.rs`). Check with
`cargo test -p tango_core --test all parts::`.
Other parts are single pieces that bolt on at the
left, the right or the tail (`BOLTS`), and what a piece does comes from where it is, not from a number for having it.
`place` in `rover/layout.rs` says where that is, for the physics, the drawing and the ghost of the piece alike.
Its weight moves the balance point and it knocks against hard ground. To add one, write its kind, let `slots` accept it and give it
a shape in `fittings.rs` (all of them touch as one size, `ENDS` and `BOLTED` in `rover/body.rs`), then have it push, lift or drag from its `place`.
The tail holds a piece or the trailer's bar, never both (`slots_for`, `hitch`).
The rover is a line of ladder frames, and `RoverSpec::wheels` a list, two for each axle: never count on four. A LADDER FRAME links on
behind (`Slot::Frame`, `RoverSpec::links`) with a deck mount and two bare hubs, `LINK` long. The rover's origin, front wheels and Chompy's foot stay
where they were, so the body reaches further back than forward: the back end is `spec.tail()`, not `body_half.z`, and `spec.decks()` gives each continuous loading surface.
Whatever changes the spec goes through `Rover::rebuild`, which makes the wheels to match. The motor and brakes are shared out among
the axles, so a longer rover has more grip and no more power. It turns in 1.5 m where the short one takes 0.9. Chompy handles a whole frame
over the bed (`Task::Fit(Slot::Frame)` and `Task::Strip`), near the limit of what he can hold at full reach: at 5 kg instead of 4 it slid
out of his mouth with the nose uphill. There is one frame and one place for it so far. `links`, `tail_of` and the drawing go by number, but
a third would want `place` and `Slot` to say which, and more reach than he has. The extension supports its wheels, raised jets and optional `Slot::RearBed`. Chompy stays on the first frame. Check with `cargo test -p tango_core --test all frames::`.
A float lifts and drags where it sits (`bob` in `rover/body.rs`), so one alone lists the rover, and each clears the wheels to paddle
a little better (`CLEARS` in `rover/drive.rs`). Check with `cargo test -p tango_core --test all parts::`.
A pulsejet (`rover/jets.rs`) pushes from its own mount, level with the balance point so that it does not pitch the rover over in the air. One on a side
spins it, a pair goes straight, and the one on the tail swings with the wheel. They share one `Rover::heat`, which is their only
state worth knowing, and the colour of the pipes is the only gauge. `Game::blow_about` is what comes out of the back: it throws loose things,
and takes people off their feet through `balance::blown`. The heap by the Jetty hit off its middle with them lit turns the rover over.
Check with `cargo test -p tango_core --test all jets::`.
A spring leg (`rover/legs.rs`) works off the same button, `Controls::jets`. It shoves the ground where it is bolted, along the rover's own up. A pair is clamped
at the balance point, which `rover/assembly.rs` works out from everything else first, and a planted sole resists tipping. Without both, a running leap
tumbles. Check with `cargo test -p tango_core --test all legs::`, which leaps with each motor, on bush wheels and with a second frame.
`nab::a_pair_of_spring_legs_goes_over_the_hole` is the leap over the broken bridge at the Gut.

The rover advances in fixed 240 Hz steps. The [presentation helpers](../crates/tango_core/src/game/motion.rs)
`Game::shown`, `shown_pose`, `shown_rover` and `shown_person` draw at the time
of the frame. [Resident updates](../crates/tango_core/src/people/pace.rs)
can be less frequent than physics. `settle` in `tango_game/src/rest.rs` avoids moving stationary
objects every frame.

Letting time go by (hold T, `tango_game/src/hurry.rs`) has no rules of its own. It takes the
ordinary steps, up to 120 times as many, so everything that happens really happened. It gets as far as the computer can in 20 ms
a frame, so a slow simulation makes a slow night: check with the `lapse` example in release.
[`game/wait.rs`](../crates/tango_core/src/game/wait.rs) has what it asks the island. `Game::ahead`
is what an hour will bring, drawn by `parts/almanac.rs`. `Game::call` is what wakes the driver. Check with `cargo test -p tango_core --test all waiting::`.

The files in `tango_core/tests/` are one program that runs them side by side.
The [test build script](../crates/test_modules/build.rs) picks up new `*.rs` files automatically.
Core and game tests use [test_island](../crates/test_island.rs)
to generate the starting terrain once per test binary. In core tests,
`crate::islands()` gives isolated worlds across three seeds, generated on demand. Use `new_game()` for the normal start or
`game_at(position, heading)` to start elsewhere. Both give each game its own tide,
tracks and construction. For terrain alone, `new_world()` gives an isolated world.

Most of the simulation's time goes on asking about the ground: `footing` for a wheel, `height` for a foot, `ground` for
everything.

## Saving a running island

[Simulation snapshots](../crates/tango_core/src/game/save.rs) include the fixed-step
remainder and ongoing actions. The [session](../crates/tango_game/src/save.rs)
captures a frame on pause and every minute of active simulation. Disk writes
run in the background. Normal exit waits for any pending write before saving
the final frame. A playable window with a save path handles the close
request before Bevy tears down the window. The menu can then offer recovery
if the write fails. Run `cargo test -p tango_game window_close` to exercise
that path with storage missing. Check recovery without an exit with
`cargo test -p tango_game recover_a_drive_without_closing`.
Use `cargo test --test all save::` to check that a resumed drive stays in step
and `cargo test -p tango_game close_and_resume_a_drive` for controls through exit.
The versioned view header stores the camera rig, lens and director separately
from the island. After changing these, run
`cargo test -p tango_game resume_the_picture` to compare each paused view
and the next few frames against uninterrupted play.

There is no version to raise and no migration to write.
[`reopen`](../crates/tango_core/src/game/save.rs) goes on from the very step if this build would write the island
down exactly as it stands. It matches authored cargo by unique tag and kind, keeps the
save's item order and appends new loose stock after checking the original snapshot.
That keeps live item references valid through additions and reorderings. Look up
items in the running game's list with `island::tagged`. Empty tags are reserved for
parts made during play. Removing a tag, changing its kind or adding factory fittings
requires migration.

When the live state cannot be resumed, [`since.rs`](../crates/tango_core/src/game/save/since.rs) puts what lasts of it on
a new island of the same seed: things by tag, people by name, houses by plot name (by doorstep for unnamed plots and older saves). Everybody is at
home, or wherever `Game::gather` has them at that hour. Each piece is read by itself, and one that cannot be read is new again.

- `#[serde(default)]` on a new field of something listed there keeps the rest of that piece. A list whose entries stand by
  themselves can be `legible`, and then only the entries nobody can read are lost.
- Renaming somebody or something makes a new one, and the old one is forgotten.

See what comes of an older island with the `reopen` example, and check with `cargo test -p tango_core save::`.
For a collection with its own changing roster, see `SavedMatches` in `people/kickabout.rs`. Each new team starts with a kick-off
and keeps the day's score.
A machine still needs moving if a house was built where it stood.

[`shelf.rs`](../crates/tango_game/src/shelf.rs) is that folder, and `slots.rs` a file named on the
command line. The menu is [`parts/menu/`](../crates/tango_game/src/parts/menu): `mod.rs` has its pages
as lists of rows, each with what it `Do`es, and `glass.rs` draws whatever rows there are. Pages are represented by `Page` and the matches in `rows`, `up` and `heading`. `Play::menu_up` says the hands are off the island.
Scenery is built once from its `World`, so going to another island is another run of the program
(`shelf::go`, after the window has closed and the island is saved). The island is first saved after
somebody begins to play (`Menu::untouched`). Check with `cargo test -p tango_game menu::` and `shelf::`.
The menu, inspection cards, center ring, speech and hints share the camera in `parts/overlay.rs`.
It selects visible layers after inspection checks the camera view. The ring and hint preferences belong
to the shelf and can change even while the title is up.
Islands cannot be named, and swapping islands requires closing the window.

[`binds.rs`](../crates/tango_game/src/binds.rs) is every control, in one table. An `Act` has a name, places (`places`) and default bindings (`standard`). `Held` reports input state; the menu and `--help` use the table. `Play::key` names a key for a hint and `Binds::word` does among small letters. The map and the workshop (`parts/workshop/hands.rs`) each have a `hands` of their own that the rest of the input is handed to. One press may do different things in different places, and never two in one. The kept file
(`.tango-controls`) goes by the name of the `Act`, so renaming one forgets what players put it on.
Check with `cargo test -p tango_game binds::` and `input::`.
The sticks cannot be swapped or turned over, the mouse cannot be made faster or slower, and keys are
named as on an American keyboard.

## Content and stable identity

Paths in this section start in [crates/tango_core/src](../crates/tango_core/src)
unless otherwise indicated. Check the [core build script](../crates/tango_core/build.rs)
before editing generated registrations.

- `island/residents/` defines residents.
  Generated indices such as `island::MARO` apply only to fresh games.
  Look up a neighbour by name in the current game's people when playing
  a saved island. Its list order can differ from a fresh game's.
- `island/saltgrass.rs` is the harbour village: its hill (`Hillside`, heights
  up a slope that streets and houses then sit on), its streets, and every
  house by name, street, side and distance along. `Home::named(world, "Line House")` looks a house up by name.
  Somebody lives in every house. 34 that nobody did were taken down, so every door has somebody
  behind it. The exception is the store (`saltgrass::STORE`, `homes::Kind::Store`) at the foot of the Quay Steps,
  which nobody keeps yet: it is fitted out and stocked for show, nothing can be bought, and its windows stay dark. The [building catalog](../crates/houses.rs) identifies the houses furnished for residents. The west end of the Quay and both sides of
  Loft Steps are open grass now, with nothing there yet to go for. Walking 100 m takes half an
  island hour. After moving a street run
  `cargo test -p tango_core --test all -- island:: land:: plots::`.
- `island/nab.rs` is the headland past the end of the Bay Road: the hills, the old trestle over
  the Gut, the lookout, and the Button out in the bay. The land is shaped first, and the bridge
  goes from the end of one road to the end of the other. A plank of it is a `Look::Span`. One with
  a `tint` is missing until a board is laid there (`World::laid`), and then the wheels go over it.
  Three boards carry a rover across flat out, six at a brisk pace, and eight at any. Check with `nab::`.
- `island/households/` says who lives in each house. There were 85 people here, most of them one of several with
  nothing to tell them apart but a face and a trade in a comment that the game knew nothing of, and 37 were taken out. Some places live off whoever is near: with nobody at the
  east end of Loft Row, nobody sees the Simmer steam. Nobody has a timetable. Everybody is at
  home until something draws them out: `Resident::drawn` is a `Spot` they would sooner be at, and
  it is the only reason to be outside besides a chore. The ball on the green
  and hot water at the Simmer each set it, and clear it when the reason has gone. The first lines of
  each file say what that person cares about. Walks along the tideline
  and evenings in the pub used to happen because of the hour and were taken out.
  `Game::gather` puts everybody where the hour would have drawn them, after moving the clock.
  The cinema pull for an `Act` is in `cinema.rs`; its poses, props and grip are in `tango_game/src/parts/people_view/mod.rs`. `cargo test -p tango_core neighbours::` follows an evening.
- `people.rs` holds who residents are and `step`, which only decides what
  gets a turn with somebody. Each thing they can be doing has a file in
  `people/`: `carry.rs` chores, `load.rs` how what they carry goes along
  (`Hold` describes how an item is carried, and `people_view/load.rs` finds the hands a grip on it), `help.rs` hands on the rover,
  `answers.rs` gestures, `notice.rs` what they know about and get
  out of the way of, `balance.rs` staying upright, `feet.rs`
  and `way.rs` walking. Activities are represented by `Doing` variants and dispatched in `step`.
  Children pulling faces at its lens or racing it, and umbrellas held over it, were taken out.
- `people/room.rs` is the one rule for people taking up room, whatever they are doing. Two who would meet each lean
  to their right, whoever is stood still is gone round, and two who run into one another are handed to `balance.rs`.
  Being held up wears the room
  down to nothing in a few seconds, so nobody is shut out of their own door.
  Check with `cargo test -p tango_core room::`.
  Room is measured at the shoulders, so a long muzzle or a tail can still reach into a neighbour.
- `people/news.rs` is what people know. A `Deed` is something worth a mention, read off what somebody
  is `Doing` by `of`. Whoever sees it knows, and everybody else has to be told by somebody who does. `company.rs` is the
  telling: with nothing the other has not heard there is a nod or silence, never small talk by dice.
  The last they heard of the rover decides whether it gets a wave or a wide berth
  (`Known::rover`). Activity news is represented by `Deed` and mapped in `of`.
  `had_word` keeps who has told whom something and when. The people somebody talks to most are their `closest`.
  Hearsay takes people to a leap, a view, the bath and the table, and to little else.
  Check with `cargo test -p tango_core news::`.
- Neighbours used to walk over and knock to pass on news, and that was taken out: of 45 visits in one island day 44 were about
  a go on the swing or a soak, half found nobody in, and nothing came of any of them. Nobody goes to see somebody who was hurt now.
- [`asking.rs`](../crates/tango_core/src/asking.rs) is people stopping the rover to ask for something. `lacks` is the only place
  that says what: a board for a wall or a boat that none has been brought for, or a football gone from its green. Whoever
  wants it and notices the rover comes out and waves. If it stops they show with their hands what they want, where it
  goes and where they last saw one (`people/ask.rs`), from a clear spot out in front of the driver (`in_view`), because
  beside the rover the whole of it happened out of the picture. If it has one with it they only show where it goes, and
  it stays the driver's to give: only somebody it was asked by with none aboard comes further than `HANDED` for it. Whatever
  wanted the thing deals with it when it turns up, as it would anyway. Until the driver has been told something, the first
  to ask notices the rover from `WELCOME` and crosses the yard to it, but only with somebody at the wheel (`Talk::attended`). Wants are represented in `lacks`; the related gestures are in `people_view`.
  They point only to what they or their household have seen (`Sight`), so it may have gone since. Nobody asks a rover
  that has done them harm, or further than `LOCAL` from where the thing goes. Check with `cargo test -p tango_core asking::`.
  Nobody asks another neighbour, and what they are told by others does not get into `Sight`.
- [`talk.rs`](../crates/tango_core/src/talk.rs) is the words for all of that, and the driver's notebook. It decides nothing about who
  wants what: `words_for` goes with the gesture somebody is making, `calls` with a wave, and `pays_its_thanks` with something having
  been nailed on that the rover brought. Whoever it was for then `passes_on` a part for the rover from `LEADS`, or a neighbour
  who is short of something, turn about. Something new to ask for needs a line in `words_for`, `wanted_for`, `short_of` and `notebook`.
  New invitations use `Game::open_to_invitation` so a wave, the walk over and the gaps between gestures belong to one speaker.
  At a stop, `Talk::rest` spaces out new requests. Showing an object and finishing a delivery can still get a response.
  Notes are crossed off in `keep_the_notebook`. Places are told by name and by what is near them, never marked, but a name
  somebody has told is on the map from then on (`Atlas::learn`). It is drawn by `parts/speech.rs`, whose lettering `parts/hints.rs`
  shares, and `parts/chart/margin.rs`. Check with `cargo test -p tango_core talk::`.
  Islanders use no words with each other, the driver cannot answer, and Cinema shows none of it.
- `parts/hints.rs` is which button does what just now. `wanted` is the only place that decides, and `chomp::would` says what a press of
  Chompy's button would do. Check with `cargo test -p tango_game hints::`.
- [`showing.rs`](../crates/tango_core/src/showing.rs) is the other way about: the rover stops by somebody, or by their door, with a thing
  in Chompy's mouth, and they come and look at it. `makes_of_it` is the only place that says what anybody thinks of a thing: they
  point to where it would be of use or whose door it belongs by, laugh (hats) or shrug. The walk over and the hands are those of `asking.rs`, so whoever
  wants something of their own goes first. There is one answer until the rover has gone `MOVED` or holds something else.
  They know every hole and gap by magic, not by `Sight`. Everybody would say the same of the same thing, apart from what is
  nearest to them; what is on the rack or the trailer is not looked at; nobody remembers having been shown it, or takes it.
  `people::ask::step` keeps them half turned to the rover as they point (`SIDE_ON`), so a place right behind them is pointed to
  rather wide of it, and it is the eyes that are exact. Check with `cargo test -p tango_core showing::`.
- [`outings.rs`](../crates/tango_core/src/outings.rs) is a grown-up being taken to see a view. Whoever notices an empty trailer go by
  comes out and waves. `people/lift.rs` does the riding. At the bench they sit, put a painted stone beside it and are glad of a lift
  home. `World::views` finds benches with a dry road to them.
  `would_see` picks where: what they have heard of (`Deed::Viewed`) first, then a favourite of their own. The stones (`Cairn`) are
  the only thing kept, and there is one each. They are not a score.
  They go on the side of the bench that looks out, or people walk through them on the way back to the road.
  Check with `cargo test -p tango_core outings::`.
  They go alone, never two friends; the benches in the village are not views (`sitting.rs` has those); a rover parked right on the
  place in front of the bench keeps them from sitting down, and they give up after `ASTRAY`.
- `pasts.rs` supplies inspection histories. `step_pasts` records residents' news, lifts and cargo journeys.
  `Game::at_house` records an event at a house. Residents act on `news` independently of these histories.
  `Pasts::of_item` includes the current trip. When a slot becomes a new object, `Pasts::origin` starts
  a fresh history, as in `fishing.rs` and `wrack.rs`. Check with `cargo test -p tango_core -- pasts:: wrack::`.
- Loose boards are known by magic. All the rover can tell anybody is what Chompy is holding (`showing.rs`).
- `cinema.rs` picks what Cinema Tango shows by each story's `pull`. Homes are
  private: when a resident the viewer follows goes in, it waits outside, and `channels` has only who is out. Dances, stirring an empty pan and pub stories came round on a timer and were taken out.
- `people/kickabout.rs` is football on the greens. `island::pitches` marks
  them out and `island/stock/balls.rs` puts a ball on each. `call`
  brings children out to it while it is light, and sends them in when it is lost, they are tired or it is dark.
  After three goals they take a three-hour break. A child can fetch a loose ball within `OVERLOOKED` of the green
  (`fetch_ball`). One further off stays there until somebody brings it. `cargo/round.rs` moves the ball. Any
  `Item` with a `round()` radius rolls and bounces instead of sliding.
  Check with `cargo test -p tango_core football::`.
- [`leaps.rs`](../crates/tango_core/src/leaps.rs) is the rover leaving the ground, off anything. `Leaps::follow`
  says how far and whether it ended on its wheels. Whoever could see cheers what they have not seen bettered, waves at
  the rest and laughs at a flop (`people/applause.rs`), and it becomes news. The nearest who is free paces out a long one
  and leaves a `Stake` there, which only moves for a longer one from the same place. People who have heard come and
  watch while the rover is back there, stood to one side (`ringside`). `leap_view.rs` draws the stake.
  `world/heap.rs` is a heap of earth to go off, and `Layout::heaps` is where they are. The one by the Jetty is far enough
  from the road that the road's bank does not level it.
  Only the rover flies, never the ball or a trailer by itself; the stakes stay for good if nobody beats
  them; nobody boasts of having been aboard.
- [`supper.rs`](../crates/tango_core/src/supper.rs) is fish going in at a door. One within 8 m of a door is taken in there whoever
  brought it, and the rover is thanked. A `Kitchen` is only where a house takes things in.
  It is that house's `Pot` for the evening. At dusk (17:00 to 19:30) neighbours within 200 m come round for it (`have_round`), friends before
  others, whole households at a time, as many as `Pot::seats` has room for and only in the dry. They go home at 21:30 (`clear_the_table`), and
  everybody who sat there has had one more word with the rest (`Known::words`), which is what makes friends. A guest is `Resident::guest` with
  their own house on the same island (`Game::round`), so news and dark windows at home follow from that.
  Without fish nobody goes round. Nothing shows of a meal
  indoors, nobody invites anybody in so many words, and fish is the only reason to go round so far.
  Nobody fishes from the shore. A rota used to send somebody from every house to the nearest bank once a day, for a fish that made no
  difference to anybody and went straight back in the sea. It was 41% of all the time anybody spent out of doors, and two thirds of that
  was the walk. It was taken out, and with it the places to stand (`Mark`), `Act::Fish` and `Doing::Hooked`. The larders that every house
  had to keep filled went before it. The only fish that come ashore now are Eskil's, once his boat is mended (`boats.rs`).
  Without a rover about (`outings.rs`) grown-ups have little to come out for by day.
  Check with `cargo test -p tango_core -- supper:: company::`.
- [`feast.rs`](../crates/tango_core/src/feast.rs) is supper out of doors. On a dry evening the house with fish in that is nearest a finished
  table, within `OUT` of it, takes the pot out there instead of having people in (`lay_the_table`). The pot (`ItemKind::Cookpot`) is an ordinary
  loose thing: it weighs what is in it, stands on the timbers by itself, and can be knocked off, driven away with or tipped out. Somebody
  fetches it back while there is any left. `Feast::stage` is how far it has got. A pot on the table is the best reason to go and sit there (`sitting.rs`).
  Whoever has a seat has up to `SECONDS` bowls, and [`people/sup.rs`](../crates/tango_core/src/people/sup.rs) has the one they are on: over to the pot,
  a spoon at a time, and the last of it drunk off. `people_view/bowl.rs` draws the bowl and the spoon, sized to the eater, and `things/kinds/cookpot.rs` the pot.
  Everybody who ate has had a word with the rest, as if they had been round. There is one pot, so one house at a time, and only as many
  eat as the table has seats. A bowl is never a loose thing: it goes when its owner is knocked over. None of it makes a sound.
  Check with `cargo test -p tango_core -- feast:: sup::`.
- [`fishing.rs`](../crates/tango_core/src/fishing.rs) is the rod, for whoever is out in a boat: one `Rod` on a `Resident`, its `Stage`, and
  where the fish at the end of it is. Its bend and the line are worked out from the pull, and `holds_rod` is where the hands go.
  They bite best at dawn, at dusk and on a rising tide (`biting`), and not with a rover paddling about
  within hearing of the float. A fish in the sea is an `Item` that is `carried` at `ADRIFT` (`Game::uncaught`).
  They are all sizes (`half` and `mass`), and an eaten one goes back.
  Check with `cargo test -p tango_core boats::`.
- [`paint.rs`](../crates/tango_core/src/paint.rs) is paint, and the five open tins of it that stand about (`POTS`). A tin is an
  open `Item`: what it weighs is what is in it. It pours when it leans, slops when it is jolted and bursts when it is hit. From there it is
  one rule: whatever is where it lands has it on, and wheels and feet that go through it wet print it further on.
  On the ground it is a second layer of `marks.rs`, which weather wears off in five days. `marks_view.rs` draws that finer than it is kept.
  On a machine it is `Blot`s in that machine's own frame, for `rover_view/coat.wgsl`. Deep water has them off again.
  On a wall it is a `Smear` (`paint_view.rs`). People wear it until they have been indoors, and whoever sees it happen laughs.
  An empty tin is stood back full where it came from once the rover is a long way from both places. Nobody asks for paint, counts it or minds it.
  Check with `cargo test -p tango_core paint::`.
  A football and a loose board take no paint and leave none; Chompy never has any on him, though the rest of the rover does; nobody
  paints a house or a boat out of a tin; it is not news; it makes no sound.
- [`boats.rs`](../crates/tango_core/src/boats.rs) is boats that belong to somebody. There is one, Eskil's, upside down over the
  beach by the Jetty with three boards gone. Somebody from that house paints it when it is dry and nails on any board
  a rover has brought within `HERE` of it. They never go and get one, so without the rover it stays ashore. Once it is sound they turn it over, shove
  it down to the tide, row out and fish, and what they catch goes in as supper (`Supper::ashore`). `Leg` is how far they have
  got, and everything about a trip is in `Game::sail`. It goes by its strokes and floats on `World::tide`.
  `people/row.rs` holds whoever is in one or has hold of it (`Doing::Boating`), and `boats_view.rs` draws it.
  Ashore it is a `Look::Hull` to walk into, which is not there while it is out (`World::set_afloat`).
  Boats use a `Berth` in `island/slip.rs` with a `RoadPlan`. A wider one counts as a yard, and its banks took half a metre off the leaping heap.
  Check with `cargo test -p tango_core boats::`.
  The boat cannot be inspected more closely, and the oars and engine have no sound.
- [`crossing.rs`](../crates/tango_core/src/crossing.rs) is that boat going over the sound, which is the only way anybody or
  anything they know gets from one island to the other. It takes an engine (`ItemKind::Engine`), which lies over the sand at the far
  end of the Strand until a rover brings it. Then every day or so, in light and weather that lets them, whoever has the boat goes over
  to somebody's house and comes back, or stays the night. `offer_seat` finds one more to go along: `longing` is why anybody would.
  Where it lands and the turns on the way are a `Landfall` in `island/slip.rs`.
  `sea.wgsl` draws the wake of any boat that is moving.
- [`weather.rs`](../crates/tango_core/src/weather.rs) has a gale in every day and a half (`gale_next`), a function of the seed and the
  clock like the rest of the sky, with the first on the first evening. `signal` is the storm lantern on the mast by the depot
  (`island::MAST`, `parts/storm_mast.rs`), five hours ahead, and the almanac has it too. The sky is swept clear for half a day after one.
  Nobody starts on a boat trip that a gale would catch them on (`threatens`).
  [`wrack.rs`](../crates/tango_core/src/wrack.rs) is what one does: `lean_on_it` pushes on the side of the rover and a hitched
  trailer, less in the lee of something, and `wash_up` leaves glass floats and boards along shores that lay open to it. The floats and
  boards there are, are a fixed number: what is not ashore is `ADRIFT`, and what nobody has moved goes out with the next one.
  A float left within 8 m of a door is hung on a hook beside it, one to a house, and lit after dark.
  Check with `cargo test -p tango_core wrack::`.
  A gale has no sound; it moves no loose cargo; nobody talks of one, or runs for home.
- [`people/guest.rs`](../crates/tango_core/src/people/guest.rs) is staying with somebody. A guest's `door` and `house` are their host's
  until they go back, so every rule about neighbours, shelter and nights holds for them as it stands. Ask
  `Resident::lives_at` for the house that is their own: whose boat it is, or who somebody's family are.
  Check with `cargo test -p tango_core crossing::`.
  Going round to supper (`supper.rs`) is the same thing for an evening.
  Over the sound, guests do nothing a neighbour would not, and hosts make nothing of them (a meal, a look round, the view); nobody takes
  anything over with them; children do not go; the rover cannot get a ride.
- `people/lift.rs` is getting a lift. Anybody walking `WORTH` metres or more, for whatever reason,
  looks out for a hitched trailer with nothing on it, waves to it, and climbs on if it stops near
  them: one grown-up, or two children. They point the way now and then, and get down where it stops
  if that is near enough or if it has stood a while. There is no job, marker or reward: they
  thank a driver who brought them nearer. A rider is a `Body` (`balance.rs`) held in a sitting pose,
  so being thrown off is only letting go of it, and it counts as being knocked over. `feel` turns what
  the seat does into a pull on their hands, and never asks how fast it is going. `weigh`
  writes their mass into the trailer's own spec, and takes it out again.
  The chase camera stands further back for them (`TOWING` in `chase.rs`), and the road shows to either side.
  Check with `cargo test -p tango_core lifts::`.
  Chompy can put cargo down where somebody is sitting, whoever is thrown off falls
  through the trailer, and nobody rides on the rover itself. The only ones who ask to be taken
  anywhere are after a view (`outings.rs`), and they sit out a stop of up to `PATIENT` on the way.
- Nobody but the player has anything to drive. The ownerless flat trucks the islanders used to share (drays)
  were deleted: of 15 journeys in one island day 4 got nowhere, the rest went at roughly walking pace by estimate, and no truck was
  anybody's or carried anything for anybody. People walk, or ride the player's trailer (`people/lift.rs`).
  The old autopilot is in git history before this change.
- `people/brolly.rs` keeps track of umbrellas at doors, in hands and loose in the wind.
  Try `weather rain` then `watch umbrella-a` (through `umbrella-l`). A sheltered neighbour
  may walk to a bench even in a shower. Run `cargo test -p tango_core umbrellas::`
  for wind, recovery and help from the rover.
- `canopy.rs` handles whichever umbrella Chompy picks up. Open in Chompy's mouth it pushes on the rover
  through `Rover::shove`, by the wind and by how the rover is going: a brake, a sail on floats, a softer fall.
  Too much turns it inside out. Close it and reopen it to set it right. Only the depot umbrella returns to the yard when lost at sea.
  Check with `cargo test -p tango_core canopy::`.
- Calling people out of a house or across the village for a job was taken out.
- `people/thanks.rs` is thanking the rover. `Item::favour` remembers that it carried or stopped a
  thing, and whoever gets their hands on it next waves. `Game::good_turn` records a thing used
  up without being picked up.
- `island/lots.rs` chooses where houses stand. A lot's `number` settles the size, paint and exact spot of its house.
  Keep the plot name unique and stable when moving a house. Saves use it for household history. Wall repairs still match individual board positions. [World plots](../crates/tango_core/src/world/plots.rs)
  set each floor height, dig the hill out round it and lay the landing, steps
  and worn path. `Plots::wear` wears any other line, for a wheel and to look at. `homes.rs` picks a roof, walls and footing for each house.
  `tango_game/src/parts/village/houses.rs` builds what those describe. Nothing is
  simulated or drawn indoors: a resident who is `Doing::Indoors` is out of sight. The windows
  light up in the dark while somebody is in (`village::windows`, `homes::LAMPS`), and
  whoever comes in shares what they know with the rest (`news::at_home`). The made-up meals, reading
  and play went because they followed the clock and used nothing. Most people are indoors by day with little reason to come out. Roofs use `Roof` variants, height in `Home::over` and shapes in `Loft`.
  On foot, a porch blocks only at its rails (`Plots::aside`, `rail_between`).
  Check with
  `cargo test -p tango_core plots::`.
- `World::core` shapes the land by rules: road banks, houses' ground, halls.
  One that stops short leaves a drop with no width, which nobody can see
  and a rover rolls off. `World::other_legs` does it for the inside of bends. Check with
  the `ledges` example, which names the places.
- `world/halls.rs` is a building to drive into: a `Hall` is a level slab with
  walls and a roof round it and a doorway the rover fits through. The
  depot is the only one. The hall list is in `island::halls`, its furnishings in `island::furnish` from `Hall::boxes` and its view in `tango_game/src/parts/village/hall.rs`. Walls are `Look::Wall`; the roof is
  `Look::Vault`, which has an underside. Indoors no rain falls.
  `World::solids_near` covers roofs and `obstacles_near` what stands on the ground.
  Check with `cargo test -p tango_core halls::`.
- `Obstacle` covers fixed structures and vegetation. Loose cargo is in `island/stock/`; see `works.rs` for equipment people use.
- People fetching something walk by `way::path`, so there may be a wall
  between them and it.
- The sea rises and falls (`tide.rs`). `World::tide` is where it stands
  now. 0 is high water; `dry` never changes. Anything that floats follows
  `world.tide`. Check with `cargo test -p tango_core tides::`.
- A `Surface::Sand` road is the exception: `lay_road` lays it below high water
  (`world::STRAND`), so the tide covers and clears it. The Strand out to the Lamp
  is one (`island/lamp.rs`).
- In `island::roads`, order matters: a yard listed before a road is laid at the
  height of the hill, and the road meets it there. Listed after, it takes the
  road's height.
- `fires.rs` says which houses have a fire in (`Game::lit`): somebody home, in the
  morning, the evening or the rain. `hearth_view.rs` draws the smoke, and the stacks of wood or peat by the walls
  (`Look::Woodpile`), which are scenery. Firewood used to be counted: every house burnt through a pile, the tide brought
  driftwood, people went along the shore for it or cut peat, and were short again the next day. It kept a sixth of everybody
  who was out at midday at a job that was never done and left nothing behind, and it was taken out. The time it took is free,
  the shore has nothing on it to find, and the trailer has nothing on it at the start.
- Nothing is sent from one house to another. A scheduler used to know what every house was short of, load the rover
  of whoever parked outside and mark its map, and keep count of who owed whom. It was taken out. What is
  left at a door is still taken in there, whoever brought it (`supper.rs`), and that is
  how the rover helps.
- People walk round a rover or trailer that is standing in their way (`Resident::skirt` in `people/feet.rs`).
  `notice::parked` is what counts as standing. Whoever is unloading, pushing or boarding it is let through.
- [`trailer.rs`](../crates/tango_core/src/trailer.rs) is a second chassis for the rover to put on
  behind. `Trailer::body` is a `Rover` with a spec of its own (`trailer::spec`), so tyres, motor,
  brakes, bed, tracks and rest are the rover's code and not a copy. Only the coupling and what
  comes down the cable are written there. A step is `Rover::gather` (forces into speed) for each,
  then `couple`, then `Rover::drift` (speed into place) for each. The bar is out on the road and draws in when the pair stand
  still in line, which puts the bed in Chompy's reach. Backing up, `steers` turns the driver's
  wheel into how far to fold.
  `cargo::forces` takes every chassis there is; rail height and where the bed starts are in the
  spec. `people/trailer.rs` is people meeting it, `rover_view/trailer.rs` draws it.
  `Game::aboard` is what goes where the rover goes, `on_rover` and `on_trailer` are one or the
  other, and `put_by` is what nobody may take yet because the trailer has never been out.
  Check with `cargo test -p tango_core trailer::`.
  Only the rover pulls it, and the map does not show where it was left.
- [`lamps.rs`](../crates/tango_core/src/lamps.rs) says which street lamps burn: all of them,
  whenever it is dark. `NightLight` in `village/mod.rs` draws them. `lamps::near` is used for football. Check with `cargo test -p tango_core lamps::`.
  There were power cells here, to be found by wrecks and put in lamps or spent on a surge. They went
  because the village sat dark until a visitor lit it, and because the surge filled itself for nothing.
  The street lamps let children play after dark.
- [`errand.rs`](../crates/tango_core/src/errand.rs) is one person seeing to one thing, for anywhere
  that wants things brought to it (`supper`, `siding`): when they give up, and
  what is not worth trying again. 
- [`cargo.rs`](../crates/tango_core/src/cargo.rs) is what loose things press on and rub against. Anything lying on
  a rover, a trailer or another thing has one `Grip` on it (`cargo/grip.rs`), which remembers where it took hold and gives
  way at what the two are pressed together with times `RUB`, `RUBS` or, for wood, `SAWN`. On the ground each corner has its own (`stick`).
  Piles stand on a 30% hill. Boxes slide and the top ones go when the rover is thrown about; boards mostly stay. Much more
  grip on boxes has a full trailer over on a bend, where shedding the top layer used to save it. After changing any of it run
  `cargo test -p tango_core cargo::`, `trailer::`, `bump::` and `works::`.
- `cargo/kinds/plank.rs` defines `ItemKind::Plank`. The matching file in
  `tango_game/src/parts/things/kinds/` draws it. A missing view falls back
  to a box of the specified size. Individual items are placed by `island/stock/`. Items can be looked up by tag with `island::tagged`.
- [`works.rs`](../crates/tango_core/src/works.rs) is what can be put right with something brought to it: a
  list of places and the kind of thing that goes in them. What is up is the item that was brought
  (`carried`, at its place). At the Gut, Chompy sets a board down within reach and it slides into the nearest gap in the bridge. Loose boards are in `island/stock/planks.rs`.
- [`swing.rs`](../crates/tango_core/src/swing.rs) is the Long Swing below the Bay Road. `island/swing.rs` places it.
  It is one weight on two ropes (`angle`, `rate`): leaning, a neighbour's hands, Chompy's snout and the rover all only push it,
  so a push does what its moment makes of it. Over `LOSES` nobody holds on. Up to two idle neighbours stop for one turn each.
  Grown-ups stay if a child of theirs is there. `take_turns` is whose go it is and who
  gets behind. `people/aswing.rs` poses them on the ropes, in the air and pushing. `swing_view.rs` draws it. Check with `cargo test -p tango_core swing::`.
  The swing has no creak, and does not knock over anybody walking through its way.
- [`fling.rs`](../crates/tango_core/src/fling.rs) is the Fling at the end of Loft Row, and `island/fling.rs` its place and measurements.
  The springs hold the same for every notch (`HOLDS`), so mass and air drag decide how far a thing goes. Everything over the platform is swept up
  with it, then let go at `LETS_GO` to fly, land, burst or be found by the rules it always had. Chompy works the lever with `Task::Tug`.
  `chomp.rs` has the button, and `after_it` in `camera.rs` follows a load. The rover goes with the ordinary view, which holds still while the platform
  turns under it (`chase.rs`). How a thrown rover lands is mostly luck. `fling_view.rs` draws it. Check with `cargo test -p tango_core fling::`. It is silent, people walk through the frame, and nobody comes to see it for its own sake.
- [`sitting.rs`](../crates/tango_core/src/sitting.rs) is everywhere people sit down together out of doors: the hot bath, a finished
  table and every bench. A `Place` is its seats and a `Kind`; each kind has a `Habit` (how far it is seen from and walked to, the hours,
  how long anybody stays), and hearing of it, taking a seat, staying and getting up are the same code for all of them. `would_sit` is
  where they differ: tired legs or never having been for the bath, company or something to tell for a table, and for a bench tired
  legs on the way past or a friend already on it. Whoever is alone on a bench has the middle and moves along (`move_along`) when
  somebody comes. `weary` is how tired everybody is. `people/soak.rs` sits them down, wherever it is.
  A new sort of place wants a `Kind`, a `Habit`, its seats in `survey` and a reason in `would_sit`.
  The viewpoint benches are hundreds of metres from any door, so hardly anybody passes one; the three in the village
  (`SEATS` in `island/saltgrass.rs`) stand where tired people were found to walk. Over three days benches are about a twentieth of the time out of doors.
  Check with `cargo test -p tango_core sitting::`.
  An outing (`outings.rs`) seats its own passenger.
  Children only sit down where somebody from their house is.
- `island/simmer.rs` is the hot water above Loft Row: a spring, a wooden flume and a stone foot bath.
  `simmer_view.rs` draws it, and its steam is with the rest in `river.rs`. It is something patched up by the road, not the
  proper bathhouse. There is no sound of running water.
- [`makings.rs`](../crates/tango_core/src/makings.rs) is something somebody is making out of doors because they would like there to be
  one, a piece at a time. `island/plans.rs` says whose it is, where, which kind of thing it takes, where each piece goes and where there are
  seats. There is one, Marit's long table by the Quay. `PLANS` contains the plans; what stands there before the pieces come is drawn in `makings_view.rs`. The household nails on what lies within `HERE`, or on a machine parked within `HANDED`, by daylight
  in the dry, and asks a rover for more (`asking.rs`). A piece that is on is the item itself, `carried` and at its place, and solid
  (`World::set_made`). Once it is finished, who comes to it is up to `sitting.rs`. Pieces lie in `island/stock/timbers.rs`.
  Check with `cargo test -p tango_core makings::`.
  The household only takes a timber out of Chompy's mouth once it is
  put down; supper is the only thing anybody brings to the table (`feast.rs`); the hammer has no sound.
- [`siding.rs`](../crates/tango_core/src/siding.rs) has the boards on the houses. `Siding::bays` is worked out from
  the houses: every place a board can come off, clear of the door, the landing and the windows. Stone and sheet walls have none.
  A rover or trailer that hits one hard enough (`HOLDS`), or a wind over `BLOWS`, has a board off with
  `Game::board_off`, and it is an ordinary item in that house's paint. `Siding::gaps` is the only state kept: a hole, or
  what it was mended with. A hole stays until a rover brings a board (`Game::brought`) within `HANDED` of it, on the rack or set
  down, or within `ASKED` if it had none when they asked it for one (`asking.rs`). Then the household puts it up by daylight in the dry,
  whatever its colour. What the rover itself knocked off does not count until Chompy has taken it up.
  Households used to fetch any loose board within 25 m by themselves, and Eskil looked further every day, so that whatever a gale or the
  rover broke was whole again in minutes with nobody driving. That was taken out. A new island starts with three off.
  The boards wait out of the world as `clap-0` and up (`is_spare`). `siding_view.rs` draws the hole and `things/kinds/plank.rs` the paint.
  Check with `cargo test -p tango_core siding::`.
  Nobody holds the other end, and Chompy cannot put one straight up to a hole.
- There was an evening fire by the depot: a timer filled its seven seats with whoever lived nearest from
  half past four until bedtime, two more were sent for its wood, and a roof could be built over them. It was taken out.
  In the evening, people gather at the Simmer and exchange news.
- Cargo and trailers that go in the sea stay in it, and the tide brings nothing in. Only a fish swims off (`lose_the_sunk` in `fishing.rs`).
- A load that is `Item::spans_rack` (a board) lies across the side rails, clear of the crane,
  and stacks. Chompy runs it out until its near end is clear of the bumper, lifts it as it lies, turns it across and only then
  swings it round, square to the rover all the way so that it clears a trailer (`clear_the_nose`, `square`). A heavy one gets longer.
  He cannot lift one the rover is standing over, and misses about one timber in six that lies aslant close in; `sight.rs`
  says where it goes. Check with
  the `works::` tests and `a_tap_stacks_boards_on_the_rack` in `chomp.rs`.

Resident and item list positions change as content comes and goes; `island::tagged` looks up items by tag.

## Window, controls and rendering

[Import and preview Blender models](MODELS.md) alongside procedural geometry.

The [game build script](../crates/tango_game/build.rs) discovers files and
folders with a `mod.rs` in [parts/](../crates/tango_game/src/parts).
A part's `plugin` registers its systems in the [frame order](../crates/tango_game/src/main.rs)
`Input → Simulate → Show → Camera → Surroundings → Report`.

- `parts/look` is looking closer: `mod.rs` works out who or what is meant and draws the glass beside them, and `words.rs`
  says it. People and houses get how they are and their past, things only their use and the state they are in. `about` provides activity descriptions, with an out-and-about fallback; `use_of` provides item descriptions.
- The shape of the land is `layout` in `tango_core/src/island.rs`: bumps for
  everything, and one `Hillside` for the village to stand on. `world/landform.rs`
  puts them together and then rains on them, which cuts the gullies. Three headlands with neither a road nor somewhere to go were taken off. A road pulls the hillside toward itself (`meet`). After a change run `cargo test -p tango_core island::` and
  drive the road with `feel road NAME`. Anything much over 45% on dirt or grass
  only spins the wheels.
- `world/lava.rs` lays what came out of the volcano last over the finished hills:
  a `Flow` is a line with a width and a top at each point, a `Cinders` a cone with a gap where the
  lava left. `World::crust` says how much of either is here (over 0 lava, under 0 cinders), and
  surface, bog, stones, color and the map all go by it. `island/lee.rs` uses them for the back of
  the volcano.
- `island/latch.rs` is the mountain between there and the Spill. Its `Cleft` is a crack with a level floor
  and walls. The bank of a road through one would lay its walls back, so there is none. The way through it, and the
  climb to the top that asks for bush tyres, are lines (`CRACK`, `CURL`) that nothing grows on (`threads`).
  A road in a deep cutting lets the hill down a hundred metres off: if a spur comes out lower than it was
  planned, build the island without the nearest track and compare.
- `island/pocket.rs` is the volcano's east side: a hollow with a tarn, three roads that meet up there, a spine
  (`SPINE`) that asks for bush tyres and a gully behind it (`GULLY`) that is the short way in. A road's bank reaches
  32 m and lays back whatever is there. It shows in `World::height` and not in `landform`, so if a ridge comes out
  too low or a road too steep, look for another road beside it: move that out, or have it join square on.
- `island/teacups.rs` is what the ice left between Saltgrass and the Hush: the Long Bank with the Hush Road on it (`BANK`),
  the ponds, a ridge between them, and a glen up the mountain (`GLEN`). `world/dunes.rs` makes
  the sand in front of it, gentle on the side the wind comes from and steep on the other, and `World::drift` says how much
  of the ground is blown sand. Surface, stones, marram and the map go by that.
- `island/sound.rs` is the other island, south over the sound: its coast, glens, roads, places and the
  skerries on the way. `world/slab.rs` is the shape of it, a tilted pile of lava flows: a `Slab` has a
  coast, a way it rises (`up`) and `glens` cut into it, and `stair` makes the shelves. Much thinner layers
  than `LAYER` come out as streaks, because the land is a grid of 8 m. Nothing but floats gets there. No
  road joins the two, so `World::route` between them is only the far end (`moor::same_shore`). Check with `cargo test -p tango_core sound::`.
  Eskil's boat lands on the beach below the slip (`crossing.rs`).
- `island/tumble.rs` is the landslip on that island's ocean side, and `world/slump.rs` the shape of one: a wall, a
  `shore`, `blocks` that slid down and lean back at the cliff, and a `ledge` left up the wall. What stands on it (the
  towers) are lava `Flow`s. The rain would wash a ledge away, so `Slump::young` keeps it off.
- `island/stitch.rs` is the wall right across that island's moors, the lakes on either side of it and the burn out of them.
  `world/dyke.rs` is the shape of such a wall. It says how far it stands above the ground, not how high, and goes on
  after the roads and the river, so neither lays it back: leave a gap in the `run`s wherever a road goes through. The burn
  cuts its own (Needle's Eye). Rock is lumpy where the land is steep, but not in running water (`left` in `World::detail`).
- `island/moor.rs` is Hagg End, the hamlet along the Lagoon Road there: its lots, lane, green, people and what
  they own. Houses there are `Walls::Stone` under a `Roof::Turf`. Children keep to the green on their own
  shore, and visits and errands stop at the water. Check with `cargo test -p tango_core moor::`.
- `island/mantel.rs` is the hill behind Saltgrass: a shelf with a tarn, the falls that everybody sees from the harbour,
  the stream down past the houses, and the Banister, a crest of rock that anything can come down and bush tyres go up.
  The Natter Track takes a rover with somebody on the trailer, which spins its wheels on dirt much steeper than 0.13, or
  turning off a road that climbs. Check with `cargo test -p tango_core mantel::`, and `outings::`, whose rides go there.
- `world/river.rs` is running water: the Spill, which `island/spill.rs` lays out with its tracks, boulders and
  pools, and the Natter. A stream that starts within `PIPED` of where the one before it stops is the same water out of a
  pipe under a road, and small things float through. Keep the ends 9 m from the middle of the road, or the channel
  undercuts it. Each `Bend` has a level, a
  half width and a depth. Speed comes from the fall, and `World::current`
  pushes rovers, cargo and balls alike. `River::settle` brings the hills to
  it, once before the roads are laid and once after. Rain on the mountain
  raises it (`spate`); `World::water_level` gives the depth at a ford. The lower ford stops a low rover after rain.
  `cargo test -p tango_core river::` checks the crossings. `parts/river.rs` and `river.wgsl` draw it.
- What grows where comes from `World::habitat` in `world/cover.rs`: water
  running downhill, shelter from the west wind, height and slope. `island/growth.rs` sets out stones, trees and low
  plants from it, and `world/tint.rs` colors the ground.
- `island/brambles.rs` plants the salmonberry bushes. `berries.rs` is the picking, the baskets and what becomes of the fruit.
  Check with `cargo test -p tango_core berries::`.
- `groves.rs` draws the trees and thickets and `tufts.rs` the low growth, each
  as a coarse shape seen from anywhere and fine leaf laid over it near the
  camera. See `grain.rs` for
  textures and shared air conditions, `soil.wgsl` for ground shading,
  `turf.rs` and `turf.wgsl` for everything that stands in the wind,
  `wild.rs` for rocks and the `Batch` that plants are built in,
  and `sky.wgsl` and `air.wgsl` for sky and cloud shadows.
- Clouds are solid things with an edge, not haze added up. `bank` in `air.wgsl` says where one stands, for the
  sky, its shadow and its reflection alike. `inside` in `sky.wgsl` builds it up with the lumps from `grain.rs`,
  and the march there looks for its surface and lights it once. The lumps push the bank about before it is
  looked up, or the walls of a cloud come out as upright stripes, and its height falls away before the top of
  the layer, or the tops come out sliced flat. A ray that only just misses counts for part of a pixel, which
  is what keeps the edges smooth.
- To find out what draws a stray line, have one shader after another return a blinding colour. Hair-thin dashes
  right across the sky turned out to be brows: a corner of the sheet an eye is drawn on had missed the head
  and was thousands of kilometres away. Sheets are now part of the head models, and a test checks that they lie on them.
- Anything drawn on the ground that is narrower than a pixel somewhere, such as a crack, a painted line or
  the edge of a patch, flickers when driven over unless it fades to its share of the pixel. In `soil.wgsl`, `band` uses `reach` and `textureSampleGrad` uses `dragged`. Both allow for
  `slide`, how far the ground goes by while a frame is taken (`Going` in `scene.rs`). Check it with
  `shimmer 0.005` and `shimmer 0.17`, and look at it standing still and driving, from both views.
- `wall` in `soil.wgsl` takes the texture of steep ground from the side. From above it would be drawn out into upright streaks.
- `sea.rs` and `sea.wgsl` draw the sea. The mesh is flat: the
  waves and surf are all shading, worked out from the wind and a chart of the
  depths. `sea.wgsl` and `soil.wgsl` repeat the size of the map.
- The map is [`parts/chart/`](../crates/tango_game/src/parts/chart), a second scene seen by a camera
  of its own on another render layer. `sheet.rs` prints what never changes (relief, roads, houses, trees)
  from the `World`, so new land and roads are on it without being added. `margin.rs` has what does
  change. Each layer there gives a string saying what it was drawn for, and is only drawn again when
  that differs. `view.rs` is where the map is looked at from and what hands do to it.
  What the driver knows is `Game::atlas` (`tango_core/src/atlas.rs`): names from signposts and visits.
  `net.rs` is for residents and signposts.
  Check with `cargo test -p tango_core atlas::` and `cargo test -p tango_game chart`.
- Heads are Blender models read by `faces/heads.rs`; [Models](MODELS.md) says how to edit one. Bodies are
  carved, not put together from balls: see `carve`, `join` and `tuft` in `faces/sculpt.rs`. Hair is rows of locks laid over a skull (`faces/hair.rs`). Ears bend at a second joint (`faces/ears.rs`).
- Everybody walks their own way, worked out from their body and face in
  `people_view/gait.rs`. Hip height and stride share one leg's reach: raise
  one and the other has to shorten, or the back foot leaves the ground early.
- Tails go by the same `mood` as the face. How each kind says it is one table
  in `people_view/tail.rs`. Check it from behind with `strip NAME 4 4 180`.
- Hair, scarf ends and long hems are not posed. They hang from the finished
  pose and the air goes past them, from the game's own wind and from the
  wearer moving (`people_view/loose.rs`). `strip NAME FRAMES DISTANCE DEGREES` shows it in motion:
  look at a coat, an apron, a runner and somebody broad.
- The fur round a neck is sculpted in `bodies/ruff.rs` and moved in
  `people_view/fur.rs`. `faces::bristling` selects expressions. Check it with `charge NAME SPEED` and then `strip`.
- Scenery made round the camera follows `Focus` in
  [focus.rs](../crates/tango_game/src/focus.rs). The camera asks
  `Focus::show` before it moves. A jump of over 20 m is a cut, and holds
  the old picture for up to 1.5 s while the next place is made ready.
  Growth that comes in squares gets this from `Squares::tend`.
- The ground is rings of squares, each four times as coarse as the last
  (`terrain.rs`). `rings.wgsl` turns the edge of each into the next, so
  no seam or step shows. Wheel tracks use `Draped` to bend with it.
- Typed commands are in `harness/commands/`, and observations in
  [report.rs](../crates/tango_game/src/parts/harness/report.rs). See [the playtest reference](PLAYTEST.md).
