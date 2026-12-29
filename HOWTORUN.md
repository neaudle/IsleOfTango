# How to run Isle of Tango

The playable Tango 2 game is the Rust binary `tango_game`. It handles input,
the play session, camera, rendering, interface and playtest commands.
`tango_core` runs the rover physics and island simulation without a window or GPU.

```
cargo run -p tango_game              # play (continues your save)
cargo run -p tango_game -- --new     # start afresh
cargo run -p tango_game -- --help    # keys and flags
cargo test -p tango_core             # physics and island checks, no GPU
cargo test -p tango_game             # game session and input checks
cargo test --workspace               # both crates (plain cargo test runs only tango_core)
```

Add `--offline` on machines that build from vendored crates.

## Keys

| | |
|---|---|
| W / S, Up / Down | throttle, brake and reverse |
| A / D, Left / Right | steer |
| Tap Shift | hold current forward speed, tap again or press a drive pedal to cancel |
| Hold Ctrl + mouse | Click the speedometer to hold or release speed, drag up or down to adjust held speed. Click or drag the drive selector, tyre valve or lamp switch. |
| − / + or mouse back / forward | decrease / increase held speed, hold to repeat. The = key works without Shift. |
| Space | handbrake |
| H | switch headlights until dawn or dusk |
| O | cycle the dashboard through Drive, Trail and Quiet |
| Y | cycle Normal, Crawl and Boost |
| B | switch tyre pressure between road and soft ground |
| U | at a charging post: take the spanners down, change the rover's setup and move its parts |
| Q | cycle pointer assist → manual arm → look |
| Middle click | toggle a close view of the claw in chase camera |
| 1 | switch mouse motion between looking and moving the arm |
| Mouse | look around by default, point in assist |
| R / F | run the boom out / in |
| Z / X | turn the claw left / right in either arm mode |
| Left click / right click | close the claw on what it touches / let go |
| E / G | click the dial under the screen on the rover's nose, forward / back |
| I | tap to inspect or close, hold and move the mouse to point |
| T (hold) | lever the rover back onto its wheels |
| 2 | with the line winch fitted: throw its hook the way you are looking; once it is out, wind in / stop |
| 3 | line winch: pay out / stop. A metre of slack lets a set hook drop free |
| S, then Enter | back the tail up to the ring on a sled's nose to hitch it / let the sled go |
| Backspace (hold) | tow the rover alone to safe ground (30 island minutes). After a steep drop, the tow stays uphill until you climb back or find good footing 30 m from the landing |
| V | chase camera / mounted camera |
| J | cycle mounted camera damping |
| K | wipe the mounted camera |
| C | free camera |
| N | Cinema Tango: watch the island live |
| Alt (hold) + mouse | hold a viewing angle around the rover |
| Wheel, trackpad scroll or pinch (Mac) | zoom in chase, claw close-up or mounted view |
| M | planning map, pins and GPS |
| Shift + M | show or hide the minimap |
| L | scroll through the logbook and pin a destination on the map |
| P, Escape | pause; close a panel or open the menu |
| F6 / F9 | save / load |

## Controller

Plug in an Xbox, PlayStation or similar controller at any time and use it
alone or along with the keyboard and mouse. The hints on screen name the
buttons of whichever you used last. PlayStation players: A B X Y are
× ○ □ △, View is Create and Menu is Options. The pause menu lists them all.

| | |
|---|---|
| RT / LT | go / brake and reverse, as hard as you squeeze |
| Left stick | steer |
| Right stick | look around, or aim the arm |
| RB | hold current speed, then LB slower and RB faster. LT or a fresh squeeze of RT lets go |
| A | close the claw / let go |
| B | handbrake; puts the card away while parked |
| X | tap to inspect or close, hold and use the right stick to point |
| Y | cycle pointer assist → manual arm → look |
| LB / RB with the arm out | turn the claw under the pointer, run the boom in manual, haul in or push off once the claw has bitten |
| Click left / right stick | chase or mounted camera / claw view. While aiming, hold the right one to look around |
| D-pad left / right | choose one of the rover's switches. In manual arm mode these turn the claw |
| D-pad up / down | throw that switch |
| View / Menu | map / pause |

The D-pad row over the switch box holds everything else: drive mode, tyres,
lamps, the screen, zoom, dashboard, logbook and more. It lists only what the
rover can use now, so the winch appears once it is fitted. On its side or
flooded, the rover puts the switch that helps in your hand.

On the map the left stick moves a crosshair and A drops or lifts a pin. In
the logbook and menu the D-pad moves a ring from button to button and A
presses it. On Cinema Tango, LB and RB change channel and A lets the island choose.

Windows reads Xbox-type controllers. A PlayStation pad there needs Steam
Input or a similar layer. Linux needs read access to `/dev/input/js*`.

Press M to unfold the depot's chart and plan a trip. Click to drop a pin or
click near it to lift it. The way there by road is dashed in red with its
length, from the last place in your logbook, or from the rover with GPS on.
Places you have been to are drawn in ink. Ones you have only heard of are a
pencil ring. Saltgrass is drawn again larger in the corner, and you can pin
things there too. Spills, soakings, helping hands and the like are scribbled
where they happened. Point at a place or a scribble to read about it.

Shift + M puts a north-up map in the corner while you drive. It shows
800 m across, centred on your pin or the last place you discovered.
Tick GPS on the planning map to see your rover on both maps and have
the minimap follow it. GPS and the minimap start off each session.
The minimap steps aside while you inspect something or aim in assist.

In chase view, middle click to look down over the claw while parked.
Middle click again or drive away to return to your driving angle.
Each view remembers its own zoom and orbit.

In chase view, move the mouse to watch the wheels or look behind while
reversing. While driving, the view starts easing back after 1.6 seconds
without mouse input. Hold Alt to keep the angle or look while using the arm. When you park for a
handoff, the camera eases aside if the rover and visitor line up. Use Alt
to take over the view for the rest of that stop. The camera moves in and
up beside walls and pulls back out when there is room again.

Press O in chase or mounted view to change what the little screen on the
dashboard shows. Drive shows the four wheels and the ground under them.
Trail shows how the rover lies: the horizon tips with a side slope and
drops as the nose climbs, each rung of the ladder is ten degrees, and the
compass runs along the top. Both follow the rover even when the camera
stays level. Quiet keeps the wheels and slides the switch box out of
sight until something on it moves.
Each session starts in Drive.

The drive breathes through the louvred vent on the tail. When the air
over it starts to waver, the drive is working hard: a loaded climb, soft
ground or a stall. It pours off near the limiter and comes off as steam
when the rover is wet from rain or a ford. Ease off or park and watch it
thin out as the drive cools. The depot's cooler shows the same.

Soft ground keeps the marks of whatever crossed it: your wheels, the sled,
the depot's cooler, neighbours' boots and the flock. Snow and wet sand
pack down, so your own tracks are the easy way back. Turf that is driven
over again and again wears to bare earth, which rolls fast when dry and
turns to grease in the rain. Spinning the wheels digs a hole; back out of
it before it gets deep. Soft tyres press more lightly. Marks fade in a day
or so, sooner in rain, and a worn path takes weeks to grow over. Look at a
track and press I to read who came by and which way they were going.

Where a gravel road or a track is cut under a steep bank, loose stones
sit on the bank above it, and a good soaking brings some of them down. A
few are already lying in the road on the first day. A stone the size of
a loaf fits between the wheels. Catch it with a tyre and it
pulls the steering. A rock is too tall to straddle and nearly the
rover's own weight: steer round it, shove it slowly, or take it in the
claw and drag it off. Rain only shifts stones still on their original ledges. Press I on one to read how it got there.

Press V to drive through the lens on the right side of the nose. Move
the mouse to look to either side or up at a neighbor. Scroll or spread two fingers on a Mac trackpad
to zoom in. Tap Alt to return to the road. J cycles from
soft to steady to rigid and back. Steady smooths out more of the bumps.
Rigid follows every movement of the chassis.

Neighbours put up with a knock or two. Run into the same one again while
they still have it in mind and they set their feet and stop you with their
hands. Past their patience they pick the rover up, wheels turning or not,
and put it somewhere else, each in their own way. Knocking a child over
annoys every grown-up who sees it. Say hello or thanks on the screen (E / G)
to settle it, even in mid-air, or back off, wait a few seconds and wiggle or
nod. Straight after a knock that only looks like more driving. Or get away: they
are strong, but not as fast as you are. It wears off in a few minutes.

Press N for Cinema Tango. The rover stays parked where it is and a camera goes
to whoever is doing the most watchable thing on either island right now:
Maro carrying Renn's dinner out to Auklet, Auklet on the Saddle Road, the
ferry crossing, the flock coming home, Tove at her skiff. The strip at the
bottom names who is on and what they are doing. Each subject gets a wide
shot to say where they are, then closer ones; somebody on the move is met
from ahead with room to walk into, and a thing changing hands is shown side
on with both parties in frame. Left alone, the set moves on when something
better starts or a quiet subject has had its turn. In the evening it looks in
through people's windows, and once everybody is in bed it falls back on the
landscape. A and D step through everybody by hand and stay
with whoever you pick, across whatever they do next, until you press W to
let the island choose again. Hold Tab to run the island faster while you
watch. N or V goes back to the rover, and C leaves you flying free from
where the set was looking. It is always live: nothing is staged for the
camera and watching changes nothing.

Spinning the front tyres in mud or snow throws spray onto the nose camera,
even while driving in chase view. Press K in mounted view for one sweep
out and back. The wiper needs battery power. The chase view stays clear.

The ground is worth a look up close. Turf, gravel, sand and rock each have
their own grain, and near the camera the turf stands up as grass, with
buttercups, clover and daisies where it grows thick and dry straw higher
up. It leans with the wind, parts around the rover and stays down in
wheel tracks for as long as the marks last.

Roads are worn, and it pays to look ahead. Gravel packs hard and pale in
two wheel lines, which roll easier than the loose stones between them.
Potholes keep to one side for a stretch before they change over, so there
is always a way past; they stand full of water in the wet, and a wheel that
drops into one finds loose stones at the bottom. Tarmac is cracked and
patched with darker tar. Slabs of bare rock break through the turf on the
steeper hills, and grip better than the grass around them.

The island has weather. Banks of cloud drift in from the south-west and
cross both islands in a couple of island hours, so the east shore can be
dry while Saltgrass is under a shower, and a dark bank down the bay is rain
on its way. The thick of a bank rains. The road stays wet for an hour or
so afterwards, and on a still early morning fog lies on the low ground.
High ground stands in the cloud when the lid comes down: the Saddle Road
climbs out of the rain into fog. The sky is the same for a given hour
however you get there, so a save, a ferry crossing or a long wait all come
back to the weather that was due. The shadows that cross the hills belong
to the clouds overhead, sunset lights them from below, and the stars come
out on a clear night.

Wet ground drives differently. Asphalt, rock and the ferry's steel deck
lose about a quarter of their grip, a dirt track turns slick and heavy,
mud gets deeper, and wet sand packs down and carries better than dry. The
panel puts an amber WET before the surface name while it matters, and adds
a line for RAIN or FOG with how far you can see. Rain beads on the nose
camera, faster the quicker you drive into it; K sweeps it off, and the
beads dry by themselves once the shower has gone over. Fog or a heavy
shower brings the headlights, the street lamps and lit windows on in the
daytime.

People go in when it rains hard and come back out when it eases. Ibuki
goes on fishing, and Halla keeps to her deck. Anybody will come out into the
wet for a parcel of theirs that turns up at the door, and Maro still
carries Renn's dinner out to Auklet. Washing stands out from the line in a
stiff wind.

Headlights and red tail lamps come on at dusk and draw 12 W. Press H to
override them until the next dawn or dusk. White reversing lights draw
another 4 W while backing up. On both rovers the red lamps brighten and a
strip on the lid lights up under braking, including strong motor braking when
you lift off the throttle. They draw an extra 4 W and return to their
usual state at a stop. A flat battery or flooded electrics cut the lights.

Water over the lid drowns the drive: the wheels and lamps are dead, but the
arm has its own potted box and goes on working. Open the claw view with Q
(Y on a controller) to see the outline of the sunken rover and its arm.
Large green dots mark shallower ground within reach, small amber ones
deeper ground. Point at the bed to check the depth. Set the claw into the bed
ahead (left click) and draw the boom in (F) to haul the rover up the shore,
bite after bite; a bed under water holds the claw much better than dry
sand. Once about half the tub stands clear, water pours from the vent on
the tail and thins as the box empties (about 12 s), then the drive wakes.
It runs weak and misses beats for a while, the lamps dropping out with each
one and the vent spitting, and dries faster on the move or with the blower
turning and slower in rain. Going under again drowns it again. Holding
Backspace for a tow still works at any point. In a playtest, `at X Z` sets
the rover down in the sea and the report's `drive_damp` (1 full .. 0 dry)
and `flooded` say how it is getting on.

The dashboard is a set of real dials in the lower left. The big one is
speed, with the island clock in a slot in its face and a green clip on the
rim where a held speed is set. The brass one is what is left in the
battery, red for the last fifth, and the small one under it is how hard the
battery is being drawn on. Five windows under the screen light up only when
something needs doing: battery, drive heat, water, the arm at its limit,
and a green one while charging. A blinking window is one to act on now.
The faces are lit from behind after dark.

The four tyres on the screen steer with the rover. More green bars mean
more weight on that wheel. A glowing amber tyre is skidding, a hollow amber
one is off the ground, and an amber drop means the ground is wet. The word
under them names up to two surfaces when you straddle a verge.

The painted plate beside the dials is the rover's switch box: the drive
selector (Y) between a tortoise for Crawl and a hare for Boost, the tyre
valve (B) between a round tyre for the road and a flat one for soft ground,
and the lamp switch (H). A knob or lever is where you put it and goes there
at once. The gauge and the jewel lamp beside it are what the machine has
done about it. Throw the valve up for the road and the amber lamp burns
while the compressor runs and the needle climbs back to its blue mark; with
water in the electrics or a flat pack the lever still goes up, the lamp
only blinks and the needle stays where it was. The green lamp is lit only
while the headlamps really are. The gauge beside the drive knob is the
drive's temperature, with an amber band from 65°C and a red one from
80°C, and the red lamp under it means Boost is unavailable.

Changing drive mode keeps cruise engaged. Normal and Boost share a speed
setting. As Crawl slows you down, the green clip follows you down to
crawling speed. Shift back up and it stays there. To get to Boost from
Normal with less speed loss, tap Y twice in quick succession.

Press Y once from Normal to creep at about 2 km/h on level ground, forward
or backward. Use Crawl to line up the claw. Press Y again for Boost when
a climb needs more torque, then once more for Normal. Boost can spin the
tyres and draw more current. On a long climb the extra power heats the
drive. Switch back to Normal to cool it while still climbing, or fit the
blower for longer pulls. Pushing against a wall costs charge even at
a standstill. The screen warns DRIVE HOT at 65°C. At 80°C the
converter cuts out and Boost pulls like Normal. Hotter still, the drive
limits torque in every mode. Ease off or park to cool down. Boost comes
back automatically below 70°C if still selected. Changing modes keeps
the heat and cannot bypass the cutoff.

Press B as you leave the road. The tyres vent to 30 kPa in three seconds,
so they sink less and grip better in mud, sand and snow. On pavement, press
B again for better range. The pump takes six seconds to reach 90 kPa and
draws 65 W. You can keep driving and reverse the change at any time.

A new game (no save yet, or `--new`) starts with the depot's old cooler
part-stripped. Its lid rack, nose screen and lamp bar lie on a pale canvas
tarp a few metres ahead, with three rolled pennants (orange, blue, yellow)
beside them.
Pull up beside one, lift it with the claw and set it down on the lid; once it
has lain still for a moment it seats and is part of the rover. Until then the
rover does without: a bare lid lets a load slide off, there is no face or sign
to show anybody (E / G do nothing), and H has no lamps to switch. Fit them in
any order, or drive off without. One pennant flies at a time; set another on
the lid and the old one drops beside the rover. The rover's card (I) lists what
is not fitted, and each part's card says what it does. A save from before this
loads with everything on. With the spanners down (U, below) the same parts go
on and off by hand, without the crane. Playtests start fully fitted: type `kit bare` to
get the new-game yard and `kit full` to put everything back; the report's
`wear.fitted` lists what is on.

Two fittings are kept at the Halfway Hut. A drive blower, a long drum fan in a tin
shroud with a faded orange cover, lies by the charging post at the Halfway
Hut. Set it on the lid like the others and it seats across the back of the
rack. It cuts in when the drive passes 45°C, turns faster the hotter the
drive gets and runs on until it is back under 32°C: you can watch the drum
go round and the amber pilot lamp burn. It sheds heat about twice as fast,
so slow heavy going in sand, mud or on a steep pitch that used to end in
LIMIT inside half a minute can mostly be kept up. It costs up to 16 W while
it turns, the back strip of the rack floor (a long load on the rails still
rides over it), and 1.2 kg high on the tail, which takes grip off the front
wheels where a climb is at its limit. Close the claw on it to lift it off
again. The spanners can bolt it across either end. In a playtest, `kit blower` fits it.

Look by the bench for the orange line winch. Set it on the lid to fit it
beside the crane. Face uphill and tap 2 to cast, then tap 2 again to wind
in. Keep the brake on while the hook digs in. The drum eases off as the
line tightens. Release the brake and drive with the pull. A slide back
can still rip the hook out. Aim over a low boulder to catch it on the
way in for a firmer hold. Sand gives way more easily, and
bare rock offers no grip. Tap 3 to pay out until the hook drops free,
then 2 to bring it home. The spanners can bolt it to the nose or the tail,
independently of the crane. In a playtest, `winch` fits it and `winch throw`,
`winch in`, `winch out` and `winch hold` operate it.

Strips of black embossing tape in the bottom right corner give the keys
for what the rover is doing right now: W A S D until you have driven a few
metres, the arm keys when something lies within its reach, how to let go
and turn a load once it is in the claw, where a fitting goes, E / G when
somebody is standing in front of the screen, I when you first park and M
once you are well away from the yard. A strip peels off for good once you
have done the thing (twice, for the claw), or after 45 seconds on show if
it is only a reminder. Continuing a save skips the driving, looking and map
strips. The Quiet dashboard (O) hides them all, and every key is listed in
the pause menu (Escape).

Both coolers are built on the same old logistics frame, and it can be read
from outside. The body is a shallow tray lying just over the tyres with the
lid flat on top, and what is heavy hangs low between the wheels: the battery
in an open niche on the right, held by a strap, and a service hatch with the
charge socket on the left. The drive case and the tyre pump sit across the
tail, and the pump's flywheel turns while the tyres fill. At each corner a
pair of wishbones holds the hub motor, with a coil spring laid between them:
the coils close up under a load or over a bump and open as a wheel drops
away. Under the nose a servo pushes a rack across and two tie rods turn the
front wheels. The nose itself is a closed steel cowl behind a tube guard, and
the arm (Auklet's beacon) is bolted to the top of it.

The rover can be set up differently, and the spanners for it hang on the
charging posts: the depot yard, the Halfway Hut, the Ramsfold wool yard and
the jetty once its battery is in. Park beside one and press U. W and S choose
between ride height, springs, wheelbase and gearing, A and D move the chosen
one a hole (two either side of how it left the depot), and U or Escape hangs
the spanners up again. The wishbones and springs wind to the new hole over a few
seconds while you watch, and the card reads off what the machine now
measures: centimetres under the belly, spring rate, axle spacing, pull and
top speed. Away from a post the setup is what it is until the next one.

Below the settings the card lists the rover's parts, on it or lying within 7 m.
Click one and it is in your hand, with an outline round each place it goes:
click an outline to bolt it on, or the ground to lay it down beside the rover.
With the keys, W and S reach the parts too, A and D move one between off, tail
and nose, and Enter takes it on to its next place. On a controller, use the
D-pad to choose and move, A to cycle a part and B to finish. The right stick
turns the view. The crane, the line winch
and the blower each go on either end. The rack's rails run up to whatever
stands on the lid, so a crane on the tail leaves the front clear, and with
crane and winch off the whole lid carries. The crane comes off like the rest:
Q has nothing to work until it is back on, and it waits where you left it. The
bar under the list shows the weight on each axle. Nothing that shares the lid
moves while a load is on it, nor the winch while its hook is out; the line
across the top says why.

Three burns run down to the sea: Tarn Burn out of Mirror Tarn, Kelp Burn
across Point Road at Kelp Ford, and Fold Water across Fold Road at Fold
Wath. In dry weather a ford is a splash. After rain the water comes up over
an hour or so, runs faster and browner, and takes hours to drop; it pushes
on whatever of the rover is under it. A banded depth staff stands at the
downstream edge of each ford: press I near it to read the depth, whether it
is rising or falling, and how high the cooler's belly rides.
Nothing tells you which is better, because none is. Jacked right up it wades
deeper water and clears more, and goes over in a hard swerve on dry asphalt
that the stock cooler only slides through. Slammed, it drags its belly
through mud and snow. A short wheelbase turns in less room and lifts its
nose on a steep face; a long one is the other way about. Geared for pull it
walks up a hill that drags it backwards when geared for speed, and runs out
of breath 10 km/h sooner on the flat. Soft springs sit lower and keep the
wheels on rough ground, firm ones stand flatter. The rover's card (I) says
how it is set up, and the record notes each time it drove off a post
changed.

From look, press Q for a close view. Move the pointer over an item and wait for the
green grab prompt. If the jaws are too narrow, hold Z or X to turn them
across the short side. You can also turn a load above the rack before
releasing it. Left-click to take it, move over the rack, sled, ground or
jetty cradle, then right-click to let go. Clicking acts immediately, even
mid-swing. Hold Alt and move the mouse to see around the rover. Press Q
again for manual arm control and once more to look around. Outside
pointer assist, 1 switches directly between manual arm and look.

With a load in the claw, point at a spot on the rack or sled deck.
Try parking with the crane beside the sled so you can reach both ends.
The outline shows where the load should land. Aim near the middle to
centre it, or turn a parcel across the rack with Z / X and tuck it at
one end to leave room for another. Amber warns that the load would sit
over a rail or stack on other cargo. Give the arm time to settle before
you release. A stack can topple as soon as you open the claw if its weight
is not over what it stands on. Set squarely, or crossways with its middle
over the one below, it stays.

Closed on nothing loose, the claw bites whatever it is touching. Lower it
to the ground ahead and left-click. In the Q view, point at the ground,
a rock or a narrow post and wait for “Click to bite”. The pointer follows
the hold as you pull and shows when the claw starts to slip. Once closed,
the fingers set into turf, dirt, gravel, mud, sand or snow, or lock onto
rock, a marker post, a fence rail or anything else narrow enough to close
on. Asphalt and the ferry's deck give them nothing. With a hold, F draws
the boom in and hauls the rover up to its claw, R pushes it away, and the
mouse in manual mode swings the nose round the hold; the motors let the wheels roll while
the boom is working and hold them again when it stops, so a bank can be
climbed a reach at a time: bite, haul, let go, reach again. Throttle and
arm work together. The arm pulls harder than the wheels do, but only as
hard as the ground holds: turf takes nearly all of it, mud and snow about
half, sand less, and past that the fingers rake through (the panel says
CLAW raking through) and keep what resistance there is. Rock and posts do
not give; drag the rover off one and the fingers come away. Right-click
lets go. The first time the wheels spin and get nowhere, a strip of tape
suggests it.

Tap I (X on a controller) to inspect the centre of the picture or the
crane pointer. To pick something else in the shot, hold the button and
point with the mouse or right stick. Four green corners mark the subject.
Release to open its card. Tap again to close, or hold and point elsewhere
to switch subjects. Escape cancels pointing or closes the card.
Chase and mounted views reach 45 m, free camera and Cinema Tango 160 m.
Driving well away also puts the card away. People, parcels
and loose things, sheep, Auklet, the ferry, your own rover, houses, the
depots, chargers, the skiff, the relay, the carding engine, the old mast,
signposts and the timetable can all be looked at.

The card says what the thing is, how it stands this minute (who is out and
how far, where a dead charger's battery has got to, how far along a job is,
what is on a rack) and then what has happened to it, newest first with the
day and hour. The island keeps that record as things happen: every time a
thing is picked up, stowed, set down, handed over, loaded onto Auklet,
dropped off the rack on the road (with the speed) or fished out of the
water; every time the rover goes over, is set upright, takes a hard knock,
is carried home or crosses on the ferry; who pointed the way where. A
parcel's card, the card of whoever took it and the rover's own card tell the
same handover. Somebody the rover has not met yet is described by their
looks until they have been met. A building's card includes what happened on
its doorstep. The record is part of the save.

Loose things are real objects. The 7 kg battery in the depot yard powers the
Saltgrass Jetty charger for as long as it sits in the cradle beside the post:
park right beside it (the arm is short), pick it up, set it on the lid rack,
drive it down, and set it in the cradle. The arm holds less the further out it
reaches, and whatever rides on the rack can slide off.

Four islanders live around Saltgrass, each with their own day: Maro
keeps the depot yard, Tove is doing up a skiff on the green by the jetty road,
Ibuki fishes from the jetty, and Renn minds the relay mast at the top of the
Saddle Road. They look up and wave when the rover comes by, step out of its
way, and stop it if it runs into them. The two parcels in the yard are theirs:
the tape on each matches its owner's clothes, the instrument panel names who a
parcel is for once it is aboard, and the logbook (L) keeps the list. Bring a
parcel to its owner and stop beside them; they lift it off the rack
themselves, and the work it was for gets done while you watch or while you are
away. If the rover ends up on its side near somebody, they come over and set
it back on its wheels.

Most of the houses in Saltgrass and Ramsfold have somebody living in them,
forty-nine more neighbours with crab pots, firewood, washing and fish racks
to see to. The boarded-up ones stay empty. Some streets keep their own company
of an evening, and the children of the east street go about in a gang: park
near them and all three get down in front of the lens, until it moves. They know each other. Two who pass on the road nod or stop for a
word; two with work side by side talk over it, take turns, nod along and
sometimes laugh. Somebody on their way somewhere stops once and only nods to
the next. Each settlement has a fire barrel with two benches, by the
depot yard and by the shed at Ramsfold: a few people eat there at midday, and
between about six and nine in the evening it is where everybody is. Look at
somebody for a moment and the screen says who they are talking with. A rover
that stops by gets a glance and a wave, and the talk goes on.

What they talk about is real, and a card over whoever is speaking shows it in
pictures: something one of them saw, somewhere worth going, a load that is
waiting, a thing somebody still needs, the weather. Stop within eight metres and
the nearest conversation has words as well. News starts with whoever was there
to see it and gets about by being told, so tip over at the fire and it may be
known across the settlement by evening; after two and a half days it is
forgotten. A place you hear named goes on the map in pencil, as if a signpost
had pointed to it.

Spin the wheels on the spot for a few seconds within thirty metres of
somebody (mud, sand, snow or a bank too steep to grip, not a wall, a ewe or
a neighbour in the way) and whoever is nearest and free comes round to the
end the rover is trying to get away from, sets both hands on it and leans
in. They push only while the throttle is held their way, as hard as it
takes to bring the cooler up to a walk, and step after it for up to five
metres or until it rolls off by itself. Let off and they wait a moment,
then stand back; reverse and they go to the nose instead. A heavier-built
islander pushes harder. Nobody comes out through hard rain for it, and
nobody whose wall the rover went through. The rover's card and theirs keep
the push. In a playtest the report's `bogged` counts the seconds spent
spinning.

The rover shows where it has been. It starts with a few old scrapes from
before your time. Mud climbs the tub from the wheels on wet
ground, sand and shingle, and comes off in rain or a ford; dry asphalt adds
none. A knock harder than 9 km/h leaves a scrape for good on the panel that
took it. And six of the islanders, once the rover has done their job, walk
over when it is next parked beside them and fix something of their own to it:
Tove a stripe of hull paint, Ibuki a cork float, Renn an aerial ribbon, Maro a
stores tag, Bram a tuft of wool, Sorrel her flock mark. They will not try it
on a moving rover, and all of it is kept in the save. The rover's own card
(I, parked, looking at nothing else) says how dirty it is, where the newest
scrape came from, and who gave what and why.

Saltgrass and Ramsfold are board houses in strong paint gone thin in the
weather, under tin roofs. There are more houses than people: the ones with
nobody in them are faded, and a few are bare grey with boards across the
windows. Round them stand lean-tos, oil tanks, woodpiles, rain barrels,
washing lines and, by the harbour, crab pots, fish racks and upturned
dinghies. All of it is solid; none of it is in a road or a doorway. Lamps on
poles down the streets, over the depot door and at the head of the jetty come
on at dusk. A house somebody lives in keeps a lamp lit by its door all
night, and its windows are lit only while that person is indoors and still up
(until half past eleven), so a dark window means they are out or asleep. Pull
up outside and look in: there is a real room behind the glass, and whoever is
home may be cooking, eating, reading, dancing or talking by the stove. Two
boats lie on moorings off the jetty, with bollards and timber piles round
its head.

A ferry crosses the Narrows to the low island in the east. Follow the
signpost out of the bay along the Narrows Road to the Narrows Slip; the board
beside the slip has the times (it leaves the west side at 06:00, 10:00, 14:00
and 18:00, comes back two hours later each time, and lies at the west slip
overnight). When the ramp is down, drive up the slip onto the deck and stop;
the instrument panel says when it sails. The lamp on the wheelhouse flashes
for the last few minutes, the ramp comes up, and the deck carries the rover,
whatever is on its rack and anything left loose on the plates across in 70
island minutes. Stay and watch the crossing, or hold TAB while parked (on the
deck or anywhere else) and the island's time runs ten times as fast. Halla is
the skipper and rides every crossing. The map shows the ferry's line and
where the boat is once you have found or heard of a slip.

You will have company on it. There is a shelter with a bench by each slip, and
neighbours with a rucksack on wait there for the boat, walk on when the ramp
is down, stand along the rail for the crossing and get off at the other side.
People ashore wave the boat off and wave it in. Mattis goes west for the
letters on the 08:00 and is back on the 10:00 with them; Lusa has somebody to
measure for a jumper on the 12:00; Hedda goes over on the 16:00 for the news.
Odde minds the west slip from the cottage across the road from Halla's. Pia
is his: she takes the 10:00 to play with Kesi and Rafi, and he goes over on
the 18:00 to bring her home on the last boat. Look at a shelter (I) to see who
is waiting.

Four more people live on the east island. Ramsfold, up the road from the
landing, has a sheep pen that Sorrel keeps (she walks down to meet the
afternoon boat), a wool shed where Bram is waiting for a drive belt for his
carding engine (the third parcel in the depot yard), and a charging post in
the shed yard. The Table Track climbs on from there to the Lamp Rooms, an old
bunker where Kaede grows salad under pink lamps; the crate of greens outside
is for the depot, and Kaede or the panel will tell you so once it is aboard.

Sorrel's flock is eight ewes and two lambs, each with her red mark on the
rump. They sleep in the pen, come out through the gap a little before seven,
and spend the day grazing the brow between the pen and the sea; Sorrel calls
them in after six and they file home round the fence. They are solid: a ewe
stops the rover. Come at them fast and they bunch and run from you, come
slowly and they only lift their heads. One that gets driven far off stays
where it is until dusk unless you work round behind it and walk it back to
the others, which Sorrel notices if she is near. The dark ewe with the bell
is not afraid of anything on wheels and will trail after a rover going at a
walk. The logbook keeps a line on the flock once you have met it.

Somebody the rover has done right by may have a place to show it. Bring Tove
her hull paint, stay parked near her by day, and she walks over, waves, points
the way and sets off on foot. Follow her: she looks round to see that you are
coming, waits and waves if you fall behind, and stands the rover up if it goes
over. Drive off instead and she shrugs and asks again another time. She goes
to Raft Cove, east of the harbour along the beach, where sea otters lie in the
kelp. They are wild. They sleep, roll, dive and crack urchins on their chests.
Come at them fast, wade in or flash the lamps and they all go under and come
up further out. Stand still on the sand for ten seconds and a young one swims
in to look at you; wiggle or nod at it and see. They are there whether or not
anybody has shown you.

The rover has no voice. It has a small round screen on its nose, a grid of
green lamps behind dark glass, and a repeater of it beside the instrument
panel because the driver sits behind it. Left alone the screen shows a pair of
eyes: they blink, follow whoever is standing in front, screw up at a knock,
go glad when somebody waves or takes a parcel, cross out when the electrics
flood. E and G click its dial round five detents: the eyes, an open hand
(hello), a heart (thanks), a battery with one bar left and a question mark. A sign has to stay up half a
second before anybody takes it as meant, and it goes back to the eyes after
seven. Only somebody who can see the glass answers: within nine metres, in
front of the nose, with the rover moving slower than a brisk walk. A hello
gets a wave and a thank-you gets a nod. The question mark asks about whatever
unclaimed thing is aboard: whose is this? Somebody whose own day takes them
past the place it is missing from turns and points an arm at wherever its
owner is right now; anybody else shrugs. Maro knows the whole village's
things, Renn up at the mast knows none of them, and everybody knows where the
jetty's battery goes. The logbook keeps who pointed and whereabouts.

The battery sign says the rover is running flat. Shown to somebody when the
pack is under 30%, it gets a nod: they come round to the left flank with a
yellow crank pack, get down beside the rover and wind a fifth of a battery
into it over nine seconds while the gauge climbs. Stay put until they stand
back; drive off early and you keep only what went in. Each islander's pack
is good for one winding a day. Anybody whose pack is spent, or who can see
the rover has plenty left, points an arm at the nearest working charging
post instead and its name goes on the map. Auklet has no hands and only
looks. The logbook keeps who wound you a charge.

With no cargo to ask about, face a local and click G once from the eyes.
They point towards a favourite place you haven't visited. Look on the map
for its name in faint ink. Ask again for another suggestion. Once you've
heard of all their haunts they can still give a bearing, and once you've
been to them all they shrug. Try following a lead to the end of a road
and looking around for something the islander might recognise.

The rover also talks with its body, screen or no screen. Parked within a
dozen metres of somebody, tap A, D, A to swing the front wheels: a hello,
and they wave. Tap W, S, W to lurch on the spot: a nod, which somebody who
has met the rover nods back to and a stranger only watches. Tap H twice to
blink the lamps. A free islander up to 45 m ahead can wave back.
Someone fetching or carrying a parcel, bringing a gift or coming to help
can nod in passing at close range. A hello or thanks on the screen works
too. Give them a moment while they lift or set something down.
Auklet answers a wiggle or a flash with its open hand. Nothing counts
while the rover is driving off, on its side or without a lamp bar to blink.

Islanders are heavy, and they stand on two feet you can drive into. Creep up
against somebody and they lean on the rover and stop it. Tap their shins and
they take a step to save themselves; hit them harder and it is several, arms
out. From about 20 km/h most of them come down on top of you: they may end up
sat on the lid, or go over the back, and their weight can tip the rover over
too. The child goes over sooner. Speed, angle, their size and the ground
decide it, so no two go quite alike. What they were carrying is dropped, and
so is their good mood: they shake their head, get up and glare for a bit. A wiggle, a
nod (after a few seconds) or a hello on the screen puts that right. Anybody near looks round. Auklet
can do it to them too, and somebody shoving a bogged rover can pitch forward
when it comes free. The logbook keeps who you knocked off their feet.
Playtest commands `nod`, `wiggle` and `flash` make the same taps, and the
report's `face.gesture` says what the body last said.

Outside the village the land is not empty. Boulders and ribs of rock stand
wherever the ground is steep or a road was cut into the hill, and willow
thickets fill the hollows out of the wind; both are solid, so a line across
country has to be picked. Tussock, heath and lupine give under the wheels.
Signposts stand at the junctions with a painted board for each way on (cream
for the made road, ochre for gravel, rust for a rough track) and the distance
by road in kilometres. Coming up to one puts the places it names on the map,
fainter than the ones the rover has been to. Marker poles follow the gravel
roads. Halfway up the Saddle Road a lay-by is cut into the hill for the
rescue hut: level ground, a bench with the bay below it, and a charging post
that works like the one in the depot yard.

Three things lie lost at the far ends of the roads: a glass net float in a
torn net on the black sand of Cinder Strand, the lamp off the old signal mast
at Lantern Point, and a paddle by the boat skids on the shore of Mirror Tarn.
Nobody sent for them and nothing on them says whose they are. Pick one up and
the logbook notes what it is and where it lay; carry it past the right person
and they wave it down, lift it off the rack and put it where it belongs. The
lamp is lit on its crate in the depot yard every evening after that. The
paddle is longer than the rack: lay it corner to corner on the rails or take
the bends gently. The Saddle Road now runs on past its old end, down across
the bluff to the sand itself.

The rover is not the only cooler on the island. Auklet works out of the depot:
slate grey with an orange nose bar, an amber beacon where the arm would be,
and amber lamps on its screen. It keeps a round of its own. Every day a little after
noon Maro carries Renn's dinner, an enamel tin under a red cloth, from the
sorting crate to its rack; at half past twelve it sets off up the Saddle Road
at a walking pace, and at the relay Renn lifts the tin off and sets
yesterday's empty in its place for the trip home. It is the same machine on
the same physics as the rover: the tin rides loose on its rack, it is solid
to drive into, and it can be knocked over (whoever is near sets it up again).
It stops for a rover parked in its way, waits a few seconds, backs off and
goes round. Show it the open hand and it shows one back; a heart makes its
eyes glad. If its tin ends up on the road, the tin is yours to carry: Maro
points up the hill when asked whose a full one is, and Renn takes it off the
rack. The logbook keeps a line on where Auklet is once you have met it.

The lean-tos and sheds are boards on a frame, and a cooler is heavy. Bump one
at a crawl and you get a scrape on the paint as before; go into one at more
than about 14 km/h and the boards give: the rover stops dead, and the wall
keeps a hole with the dark inside showing and what came out of it lying on
the grass. The hole belongs to whoever lives nearest. If they saw it happen
(or heard it and came round) they know at once; if nobody was about they
find out the next morning, or sooner if they walk past. They come and stand
at it, and until it is put right they have an arm out at the hole instead of
a wave for you, will not answer the screen about anything but their own
things, and keep their keepsake. Left alone, they walk to the nearest timber
stack the next morning (bundles of boards lie by the depot wall and in the
Ramsfold wool yard), carry a bundle back and nail it up. Or carry one
yourself: a bundle rides on the rack like anything else, the screen says
whose wall it is for and which way, and the keeper lifts it off as soon as
you pull up, mends the wall there and then, and has a wave for you again.
The patch stays: new pale boards across the old paint, going grey over a
couple of weeks. Auklet can do the same damage if it is shoved, and if
nobody saw it the rover gets the blame all the same. Look closely (I) at a
lean-to, a bundle or the keeper to read what happened, who knows, and who
mended it; open holes are listed in the logbook.

There is regular work for anybody who wants it. A board stands in the depot
yard, and another at Ramsfold. A painted card goes up for every load that is
packed and waiting: where it waits, what it is, where it is wanted, in three
pictures. Nothing is pinned on the map. Ibuki's split cod goes from the end of
the jetty to the drying rack in the depot yard, stove fuel from the depot up
to Renn, and sheep nuts from the depot over to Sorrel; once Bram's carding
machine has its belt, there is wool to bring back from Ramsfold. Take the load
with the crane like anything else. A little cooler hangs on its card while it
is aboard, and whoever it is for lifts it off when you pull up near them.
What you brought is there to see and goes down as it is used: fish on the
rack, wool in the bin, nuts in the trough, and smoke over the bunker for as
long as the stove has fuel. In a day or a few they run short and the card is
back. Leave a card alone and after a couple of nights a neighbour sees to it;
nothing is lost. The slate on the board gets a chalk mark for each load you
bring, and after the third Maro puts ribbed matting on the rover's lid, where
a load slides less. Look closely (I) at a board, a store or a load to read
about it.

Pause with Esc or Menu and choose **Games** to start a new game or return to
another one. Switching saves your current game first. Launching normally
continues the last game you selected. `--new` creates a separate game.

Game 1 stays at `~/.isle-of-tango/tango2/save.json` (or under `$TANGO_SAVE_DIR`).
Additional games live in numbered folders such as `game-2/save.json`.
`current-game` records the selected number. F6, Save & Quit and closing the window
write a temporary file beside it, then replace the save once the write succeeds.
If saving fails, the game stays open. Retry or choose Quit Unsaved in the menu.

If loading fails, the existing file is protected from writes. Check the island
seed or restore the file from your backup and retry with F9. Switching away from a protected game leaves any unsaved changes behind.

A save names everything it refers to: residents and places by name, loose
things by tag, a damaged building by where it stands. A later build can add,
remove or reorder any of these and an earlier save still loads, with each
line of history on the right person and thing. Whatever a build no longer
has drops out of the story. When adding to the island, give a new thing a
tag of its own and never reuse a retired name (`tango_core/src/roster.rs`).

Loose things are files too. A **kind** of thing is a file in
`tango_core/src/cargo/kinds/`: its size, its weight and what people call
it. `tote.rs` is `ItemKind::Tote`, and a save knows it by that name, so the
file is never renamed. How the kind looks is the file of the same name in
`tango_game/src/parts/things/kinds/`; until somebody writes that one it is
drawn as a plain box of the right size, so the two halves can land on
different days. **One thing** lying somewhere on the island is set down
either by the errand it belongs to (`thing` in that errand's file) or, if
it is nobody's errand, by a file in `tango_core/src/island/stock/`. The
build finds all of these; there is no list to add to. Things stand in the
game's list in no promised order: find one with `island::tagged`, never by
number, and never "the first parcel".

Each islander is a file in `tango_core/src/island/residents/`: who they
are, where they live, how their day goes, where they like to walk and what
a neighbour would say they are doing. Each errand or lost thing is a file
in `island/errands/`. The build finds every file, so a new neighbour is a
new file and nobody else's is touched. The file name in capitals (`MARO`,
`PAINT_ERRAND`) is their place in the game's lists. People and errands
stand in name order, so that place moves when somebody arrives: write
`island::MARO`, never a number, and never let what the player sees depend
on the order of a list.

The other households are files in `island/households/`, one for each house:
who lives there and what they do with their hours, in terms of the things
already standing in their yard (`home.chores`) and a place at the fire
(`fire`, 0 to 6, one person to a place at a time). `tests/neighbours.rs`
walks everybody through a day and says who gets stuck or shares a spot.
`home.call` is a place at somebody else's step and `knot` one in a huddle.
`slip` is a place at one of the ferry's slips.

Anybody given a place on the other island goes there by the ferry
(`people/passage.rs`); nothing else has to be said. Start that stretch of
their day early enough to walk to the slip (a couple of hundred metres takes
an island hour and a half) and start the next one while the boat home still
has its ramp down. With no boat that gets them there in time to be any use
they stay at home. `tests/passage.rs` follows them over and back.

How often a person gets a turn is `people/pace.rs`: every physics step with a
rover beside them or something in their hands, every eighth otherwise, a few
people on each step. So anything per second in `people` goes by the `dt` it is
given, never by `STEP`, and anything drawn asks `Game::shown_person` where they
are. `--example crowd` says what a minute costs with a hundred or three
hundred of them.

A place somebody takes the rover to see is a file in `island/sights/`: the
place itself, and a `sight` giving who shows it, the errand that has to be
delivered first, where they stand and what they point at. The walk there is
`people/lead.rs` and is the same for everybody.

A load that goes round again and again is a file in `island/runs/`: who packs
it, who uses it up and in how many days, where it is set down at either end,
and the three pictures on its card. `FISH_RUN` and the rest are made from the
file names. The `tag` is what a save knows it by, so it is never changed. How
the store at the far end looks is in `tango_game/src/parts/runs_view.rs`.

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
`Event::Wall(..)`, and its `history` says what the ledger keeps. A file of
the same name in `tango_game/src/notices/` gives the lines across the top
of the screen; without one the events pass unannounced. Two people adding
two features add two sets of files and never edit the same line.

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

`tango_core/tests/saves/` holds a save written by the game under every
format it has had, each the same drive to Saltgrass Jetty and two hours
parked there. `cargo test -p tango_core --test saves` loads them all. Leave
those files as they are. When the format changes, write the next one with
`cargo run -p tango_core --example story` before changing it.

## Why Rust and Bevy

- **Rover physics.** The rover is a rigid body on four sprung, driven wheels
  with a brush tyre model, written by hand in `tango_core::rover` and stepped
  at a fixed 240 Hz. It is deterministic, so a drive that tips the rover in a
  test tips it the same way in the game, and every number that matters
  (spring, motor curve, grip per surface) is one field in a plain struct that
  later upgrades can change. A frame seldom lands on a step, so whatever
  moves is drawn carried on to the moment of the frame (`Game::shown`,
  `shown_pose`, `shown_rover`): a new view of something that moves should
  place it with those, and it will cover even ground at any display rate.
- **Fast builds and playtesting.** Only `tango_game` depends on Bevy.
  Test the core directly for physics and island rules. Use the game to
  check how those rules feel and what players can see and do.
- **Scalable simulation.** The world is a pure function of a seed and an
  authored layout, sampled on demand; the simulation is ordinary data stepped
  by ordinary functions. Hundreds of residents can be stepped without a frame
  being drawn, and Bevy's ECS is there for the parts that are drawn.
- **Cross-platform.** Rust and Bevy build the same source for macOS, Linux and
  Windows.
- **Headless testing.** `tango_core` needs no GPU. The real game also renders
  without a window for captures and scripted play, below.

## Where a change goes in the game window

`tango_game` is built so a new feature mostly adds files of its own:

- **Something drawn** is a file in `src/parts/` (or a folder there with a
  `mod.rs`) with a `plugin` function that adds its own systems to a stage of
  the frame (`Input`, `Simulate`, `Show`, `Camera`, `Surroundings`,
  `Report`). The build finds it; nothing lists the parts.
- **How the land and sky look**: `World::surface_colour` in the core gives
  each point of ground its colour (the chart mixes its own). In `src/parts/`,
  `grain.rs` paints the close-up pictures and holds `Air`, the sun, wind and
  cloud the ground, grass and sky all share. `soil.wgsl` lays the grain on the
  ground, `turf.rs` and `turf.wgsl` grow the grass, `sky.wgsl` paints the
  sky, and `air.wgsl` says where the cloud is, so a cloud and its shadow
  always agree. Shrubs and rocks are in `wild.rs`.
- **How a kind of loose thing looks** is a file in `parts/things/kinds/`
  named after the kind (above). It can add systems of its own, as the lamp
  and the dinner tin do.
- **A key** goes in `parts/input.rs`, and what it does is a method on `Play`
  in `parts/play.rs` so the playtest commands can do the same thing. For a
  controller, give that key a button in `press` in `parts/pad/mod.rs` or a
  place on the D-pad row in `parts/pad/rail.rs`, and word its hint with
  `play.pad.say`. A button on a panel goes through `mark` in `parts/hud/rail.rs`.
- **A panel or instrument** is a file under `parts/hud/`; `hud/mod.rs` only
  decides which ones are up. The dashboard's metal is printed from a Blender
  model by `assets/console/console.py`; `console.rs` paints the needles,
  scales and lamps over it, measuring in the same points, and `icon.rs` has
  its pictures. To move a dial, move it in both and print again.
- **The chart** is `parts/hud/map/`. `drawing.rs` inks the sheets from the
  world once, on a thread of its own as the game opens. `hand.rs` has the
  alphabet and the small pictures, and `notes.rs` picks what in the ledger is
  worth a scribble. A new kind of deed gets its picture in `drawn` there.
- **A playtest command** goes in the file for its part of the game under
  `parts/harness/commands/`, and anything it should report in a function in
  `parts/harness/report.rs`.
- **A line across the top of the screen** for something that happened goes in
  the feature's own file under `notices/`.

`cargo test -p tango_game` presses real keys against the session and types
real playtest commands, without a window.

## Tools without a window

```
cargo run -p tango_core --example map -- island.png            # the whole chart
cargo run -p tango_core --example map -- depot.png 2400 2200 400
cargo run -p tango_core --example journey -- "Windy Saddle"    # a stand-in drives there by road
cargo run -p tango_core --example round -- 8                   # Auklet's day, hours to run
cargo run -p tango_core --example houses                       # every house and who lives in it
cargo run -p tango_core --example day -- Pell                  # a day among the neighbours, following one of them
cargo run -p tango_core --example crowd -- 18                  # what 56, 100 and 300 people cost, at this hour
cargo run -p tango_core --example forecast -- 3                # the weather to come, days to print
cargo run -p tango_core --example burns                        # each burn's fall to the sea and its fords
```

Captures render the real game to PNGs under `target/` and print a one-line
JSON report (`Windowless capture: {...}`):

```
tango_game 42 --minute 660 --capture-harbor --windowless-capture LABEL
tango_game 42 --capture-town 2600 2400 160 --windowless-capture LABEL
tango_game 42 --capture-views '[null,[2600,2400,160]]' --windowless-capture LABEL
```

Scripted play uses a mailbox folder:

```
tango_game 42 --isolated-playtester-v1 MAILBOX LABEL --windowless
```

The game writes `response-0.json` and a frame when it has opened. Drop
`request-N.json` (N = 1, 2, ...) into the folder and it answers with
`response-N.json` and `frame-N-1.png`. Island time only passes while a request
is being answered. A request is `{"action": ...}` with one of:

| action | does |
|---|---|
| `forward`, `back` | hold the throttle forward or in reverse |
| `still` | look without releasing controls (use the typed command `stop` to release) |
| `observe` with `seconds` (1-10) and `speed` (`1x` or `MAX`) | let the island run |
| `map`, `chronicle` with `open` | open the map; open or close the logbook |
| `command` with `text`, or `visit-town` with `town` | a typed game command, including driving and tool use (see below) |
| `close` | quit |

Each answer's `presentation.pacing` says how the frames of that request
went on this machine: how many, the mean and worst frame time, how many took
over twice the usual one, and the mean and worst time in each stage of the
game's own work (`input`, `simulate`, `show`, `camera`, `surroundings`, then
`handover` to the engine, `interface` for laying out the instruments and
panels, and `tidy` for the engine's end of the frame: placing, measuring
and culling everything drawn). What is left of a frame is the renderer's.
`moved` is how many drawn things were put somewhere new in an average
frame. `tidy` and the renderer both grow with it, so a view that re-places
something standing still shows up there: write places through `settle` in
`rest.rs`. The typed command `rest off` re-places everything every frame the
way the game once did, and `rest on` puts it back, to time the same drive
both ways. A windowless run never goes faster than 60 frames a second, so
read the worst figures, not the mean, when hunting a hitch.

Use the typed command `minimap` to press Shift + M. With the planning map
open, `gps` toggles tracking and `pin X Z` clicks the chart at world coordinates.

Typed commands: a place name sets the rover down there; `drive PLACE` or
`drive X Z` hands the wheel to a stand-in driver that keeps to roads;
`at X Z [HEADING]`; `throttle V`, `steer V`, `brake`, `stop`, `lights`, `dash` (cycle dashboard), `gear` (cycle drive mode), `tyres`, `dial N` (N clicks of the
screen dial, negative for back), `battery PERCENT` (a tool: runs the pack down or up), `right`,
`recover`; `cast off` (Enter: lets the sled on the tail hook go), `sled` (a tool: sets the rover a metre ahead of the sled's ring, tail to it, ready to back up) and `sled KIND` (a tool: sets the nearest loose thing of that kind on the sled's deck; the report's `tow` entry says whether it is hitched, how hard the rope pulls and what rides on it); `heat C [auklet]` (a tool: sets the drive temperature); `creep X Z` (a slow straight line that stops within 0.1 m, for
parking beside something); `arm SWING LIFT`, `boom V`, `wrist V`, `grip`, `release`, and
`reach rack|cradle|battery|parcel|tote` or `reach X Y Z`, which works the arm
towards that spot; `assist` toggles the close view and `point X Y` moves
its pointer in screen heights from centre (right and down are positive,
`point 0 0.13` aims at the rack in the default view); `cam chase|mount|free`, `clawcam` (middle click),
`glance DX DY [WHEEL]` (chase or mounted Alt drag in pixels, optional scroll steps),
`glance off` releases Alt, `wipe` runs the wiper and `damping` cycles the mount setting; `pause`, `resume`, `save`. The last command saves and reloads in
`MAILBOX/session/`, separate from your regular island.
`look` presses I, `look off` puts the card away, and `look rover|auklet|ferry|ewe|NAME|KIND` or
`look house|depot|bunker|charger|jetty charger|skiff|relay|signpost|timetable|shelter|engine|hut|mast` opens the card for
that one (the nearest of its sort); the report's `look` entry carries the card's lines.
Use `cinema` or the `watch-now` action to enter Cinema Tango. `cinema NAME`, `cinema auklet`, `cinema flock`,
`cinema ferry` and `cinema rover` stay with one subject, `cinema next` and `cinema prev` step a channel, `cinema auto` lets
the island choose and `cinema off` goes back to the rover. While it is on, the report's `cinema` entry says who
is on, the line under their name, how the shot is framed and what else is on offer.
The report lists `signposted` places (named by a signpost or a local, not yet visited) beside `logged`.
An islander's name sets the rover down beside them, or outside their nearer
front window if they are at home, and `drive NAME` drives to them. Tools for looking at their day: `clock HOUR [MINUTE]` moves the island
clock on and stands everybody where that hour has them, `weather
fair|overcast|drizzle|rain|wet|fog` puts one sky over the whole map and
`weather auto` hands it back (the report's `sky` entry says what is over the
rover, and each islander's `sheltering` whether the rain has sent them in), `load KIND` sets the
nearest loose thing of that kind on the rack, `tip` rolls the rover onto its
side, and `watch NAME [DISTANCE] [DEGREES]` / `watch off` points the camera at
somebody (`watch rover` looks back at the rover's nose). `charge NAME KMH [DEGREES]` (a tool) starts
the rover 1.3 m from somebody and already going that fast at their shins, from that many degrees
round from in front of them; `watch NAME` afterwards shows them getting up. The report's `face`
says what the screen shows, and each islander's entry says whether they are
waving, nodding, shrugging or pointing, and what they are saying (`says`).
`listen` parks beside the nearest two people talking, `listen NAME` beside
that person. For Auklet: `auklet` sets the rover down
beside it, `auklet ahead N` in its way and facing it, `auklet behind N` on
its tail, `auklet tip` rolls it over, `auklet relay [METRES]` puts it that
far short of the mast with its load, and `watch auklet` and `drive auklet`
work as they do for a person. The report's `auklet` and `tins` entries say
where it is on its round, what is on its rack, and where each tin stands.
For the ferry: `ferry` sets the rover down on its deck, `ferry slip [METRES]`
on the slip it is lying at or bound for, facing the water, `wait SECONDS`
does what holding TAB does (the rover has to be parked), and `watch ferry
[DISTANCE] [DEGREES]` looks at the boat from off its beam. The report's
`ferry` entry says where it is, which berth, how the ramps stand, when it
next sails and whether the rover is aboard. For the sheep: `flock [METRES]`
sets the rover down that far south of the middle of the flock, `ewe [METRES]`
in front of the dark ewe and facing away from her, and `watch flock` /
`watch ewe` look at them. The report's `flock` entry says where each sheep
is, what it is doing, and how many are penned or astray.
For somebody who has had enough of the rover: `provoke NAME` sets it down in
front of them with their patience gone. What they do about it is up to them.
For being shown somewhere: `favour NAME` settles the errand that earns it and
parks the rover near them, `follow` has the stand-in driver go along behind
whoever is leading (say it once they have set off), `otters [METRES]` sets the
rover on the sand that far from the water at Raft Cove, and `watch otters
[DISTANCE]` and `cinema otters` look at them. The report's `otters` entry says
what each is doing.
For regular work: `board` and `board east` park in front of a job board,
`run fish|fuel|feed|wool aboard` sets that load on the rack, `run fish there`
parks where it is wanted, `run fish 0.4` says how much of the last load they
have left, `look board` and `look store` open the cards, and
`watch smoke [DISTANCE] [DEGREES]` looks at the stovepipe on the saddle. The
report's `runs` entry lists each load with where it is, whether its card is up,
what is left of the last one and how many the rover has brought.
For the rover's wear: `mud 0..1` sets the mud, `keepsakes` puts every one on
at once (for looking, not earned), and the report's `wear` entry lists the
mud, each scrape with the panel it is on, and each keepsake with its giver.
For the setup: `setup` presses U, `setup ride|springs|wheelbase|gearing N`
takes the spanners down and moves that one N holes (negative for back), and
the report's `setup` entry gives the holes, whether the rover is at a post,
whether it is still winding, the strut, belly and axle measurements, the
`layout` (which end carries what), `rack_m` (how far forward and back the rails
run) and `parts` (each one within reach and where it is). `bench` opens the setup card,
`bench crane|rack|winch|blower|screen|lamps ground|on|nose|tail` moves a part
(`nose` or `tail` for the crane, winch and blower, `on` for the others),
`bench point X Y` moves the pointer (screen heights from the centre, right and
down positive) and `bench click` clicks there.

For a controller that is not there: `pad` followed by any of `ls X Y`, `rs X Y`
(right and down are positive), `lt V`, `rt V`, `hold BUTTON`, `let BUTTON`, one
`tap BUTTON`, `sony`, `idle` (everything let go) and `off`, as in
`pad rt 0.7 ls 0.3 0`. Sticks and held buttons stay put until told otherwise.
The report's `pad` entry gives the D-pad row, the switch in hand and the crosshair.
For the board walls: `ram NAME` sets the rover down 14 m out from a clear
wall of NAME's lean-to, facing it (hold forward to go through), `hole NAME`
breaks that wall as if at 20 km/h and parks the rover 4 m off, `load boards`
puts a bundle on the rack, `watch hole [DISTANCE] [DEGREES]` looks at the
newest hole, `look lean-to` opens its card, and the report's `holes` entry
lists each one with its keeper, who saw it, whether it is known, looked at,
open, boarded or mended, and whether the keeper is sore at the rover.

## What is not here yet

Sound (no audio library is available to this build yet), talking with the islanders beyond the four signs on the screen (you can listen, not join in),
looking back at something Cinema Tango missed (it is live only),
a gate on the Ramsfold pen, anybody from Saltgrass taking the ferry (it is
too far to walk to the slip), and houses that break (only lean-tos and sheds do, and a hole is
mended with boards, never argued or paid for).
