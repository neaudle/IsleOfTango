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
and look up or change the controls. Going to another island closes the window and opens it again.

Choose **Center Ring** on the menu for a small, steady circle in the middle of the view.
It starts off. **Hints** are the buttons along the foot of the picture, shown when there is something for them to do,
and start on. **Render Scale** changes the 3D picture immediately, keeping the window, map and text at full size.
**Auto** fits the scene to roughly 1440×900 pixels in total, preserving the shape of the window.
It leaves smaller windows alone. **Native** uses every display pixel in the window.
Try **75%** or **50%** to draw fewer pixels on each axis if driving feels choppy.
**Sun Shadows** starts on **Near** for driving. Switch to **Far** for shadows on more distant scenery
at a higher rendering cost.
The game remembers these choices across islands in the same folder.
Passing visits and explicit `--save` files use the setting for that session only.

For a temporary experiment, press **F2** while playing or choose **Debug Menu**.
Pick a scene, park near a landmark or home, follow a resident, try equipment,
or set the time and weather. Use the mouse wheel or Page Up and Page Down
on long lists. Right-click or press Escape to go back.
The first action starts a **Test Copy**. You can combine actions on that copy.
The clock jumps set the scene immediately, skipping the simulation in between.
Choose **End Test and Restore Island** in the debug menu to return to the
original island and camera. Saves and quitting keep the original island.

An island is kept from the moment you begin to play on it. The game saves
every minute of play, when you pause after playing, and on normal exit.
Closing the window, choosing Quit and changing islands all wait for the final
save to finish in the background. If it fails, the window stays open and
the game stays paused while it retries automatically. You can retry immediately, go back,
or choose **Quit Without Saving** to leave the last saved copy as it was.
Islands are in `~/.local/share/isle-of-tango/islands` (or under `XDG_DATA_HOME`),
`~/Library/Application Support/Isle of Tango/islands` on a Mac and
`%APPDATA%\Isle of Tango\islands` on Windows. `--islands FOLDER` keeps them somewhere else,
`--open NAME` goes straight to one and `--new` starts one.

`--save my-island.save` uses that file instead, whether or not it exists yet.
Starting with a seed, `--at` or `--minute` and no `--save` gives a passing visit that is not kept.
Those three are for new islands only.
Menu islands keep the last distinct checkpoint beside the current one as
`NAME.save.previous`. If just the camera record fails its checksum, the
game keeps the latest island and starts you paused behind the rover.
The game can also recover a single overwritten byte in the current island
label or its line breaks when both checksums still match. A damaged camera
label can reset the view if the camera version is still recognizable.
If the current save is missing, empty or fails the island checksum,
the game tries the previous checkpoint and tells you when it opens an earlier save.
Progress since that checkpoint is lost. Deleting an island removes all its files.
If an unfamiliar file replaces a menu island during play, saving
stops before replacing it or the backup. Move that file aside to let
the game retry. Explicit `--save` paths still keep just one checkpoint.

Only one running game can write each island. Leave its empty `.lock` file
beside it. The system releases the lock when the game exits or crashes.

Islands go on when the game changes. If an update just adds or reorders loose
objects, your drive, Chompy’s work and everyone’s day continue where you left off.
New objects appear on the island. When an update adds objects or requires
the game to rebuild your island, it keeps the original file as
`NAME.save.before`. Rename that to `NAME.save` to go back.

After a rebuild, the rover stands still where you left it and people have
dropped what they were doing. Chompy keeps a load that still fits his grip. If you were throwing, fitting or setting
it down, he draws it back in and waits for you to try again.
Your cargo, parts, repairs and map, and what people
know and remember, are kept as far as the new game still has them.

The menu lists a file it cannot read as
`WILL NOT OPEN` and leaves it alone. An existing island opens paused.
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

These are the controls as they come. To change one, choose it under **Controls** on the menu, then press
the key, mouse button or controller button you want. If something else was using it, the two swap. Escape
(Menu) leaves it as it was, and **Standard Controls** puts everything back. The game remembers your controls
in the same way as the ring. The sticks, the wheel and the menu's own keys stay as they are.

| | Keyboard and mouse | Controller |
|---|---|---|
| Drive | W A S D or arrows | RT and LT, left stick |
| Handbrake | Space | A |
| Pulsejets, wings or crab steering | Hold Shift | Hold left stick click |
| Wind spring legs, release to leap | Hold E or right Ctrl | Hold RB |
| Look round, zoom | Mouse, wheel | Right stick |
| Look closer at somebody, something or a house | Hold right click or I | Hold LB |
| Chompy fetches, sets down or fits a part | Left click | X |
| Chompy hauls the rover along | Hold left click with nothing in his mouth | Hold X |
| Swing a load, then release to throw | Hold left click | Hold X |
| Back on its wheels | Left click | X |
| Headlamps | F | Up |
| Offer a lift, hitch or release the trailer, or open a workshop | H | B |
| Chase or driver's view | C | Right stick click |
| Free camera, and back | V | Left |
| Open or close the map | M | Right |
| Keep the map in the corner, or not | Tab | Hold Right |
| Tow home when stuck | Hold R | Hold Down |
| Let time go by | Hold T | Hold View |
| The time, and the sun, tide and rain to come | Tap T | Tap View |
| Pause and the main menu, or resume | Escape | Menu |

While the forecast is visible, tap T (View) again to pick the next event.
Keep tapping to move through the coming day, then hold the same button to wait.
The amber line marks when the Strand dries, low tide, sunrise, sunset or the end of a gale.
Time returns to normal there, or sooner if the rover moves, water reaches the wheels
or someone comes to help. Release early to slow back down. Let the forecast fade
to clear your choice.

In Cinema Tango, A and D (LB and RB) change subject and W (A) leaves the choice to
the director. Holding right click, I or B looks closer at whoever the picture is of.
The free camera flies with W A S D, E up, Q down and Shift to hurry (left stick, RT,
LT and RB).

The island waits while the map is open. Drag or W A S D (left stick) moves it, the wheel or
E and Q (RT, LT) zooms, a right drag (right stick) turns it and N (right stick click) puts
north back at the top. Click or Space (A) marks a stop, and X (X) rubs out the last. A
stop also goes once you reach it. Purple arrows at the edges of the corner map point to stops
beyond it. The way there is yours to find from the hills, the water
and the roads. Names come from signposts and from going there.

Try a quick tug on the handbrake as you turn on gravel. Let go of the brake, give it some
power and steer the way the tail is sliding. Ease off the steering as the nose comes back in line.

With something in Chompy's mouth, hold the button and turn the view to aim. Tilt up for a lob
or down for a low throw. With Hints on, amber dots show the expected flight and the outer ring
shrinks as Chompy winds up. When the rings meet and the dots turn green, let go. Hold on
for another swing if you miss the moment. Try driving as you throw for a longer pass.
The ring estimates first contact with ground, water or scenery. Loose cargo and moving
targets can get in the way, and a ball can bounce a long way past the ring.
To put it on the rack, tilt the view right down onto the rover and click. Boards and boxes stack, and a
pile stays put until you drive like you want it off.

When a neighbour invites you for salmonberries, stop beside them with an empty bed
and press H (B) to offer a lift. Wait for them to sit, then drive to the orange X
on the map. Take the bends gently. Stop within ten metres and leave room behind
the rover for them to climb down. Stay nearby and they can load the full basket.

Nose up to the orange and red fruit on a salmonberry bush with a clear bed.
Tap Chompy’s button to pick a mouthful or hold it to fill a basket. A spare basket
goes on the rack automatically. Take the bends gently and park by a front door
to share the fruit at supper.

There are sheep at Woolgather, on the grass below the Saddle Road. Come up slowly behind them and they move
off together, away from you. Go round wide, then press them gently towards the stone fold. Once most
are in, back off and the rest will follow. Rush at them and they scatter. The old ewe with the bell
is curious: creep away in front of her and she comes along, and the others come after her. Don't park by the ram.

One lamb, Biscuit, keeps wandering off. Ask around if nobody has told you where. Have Chompy pick it up by the scruff,
set it on the rack and take the bends gently. Put it down near the others and it runs to its mother.

On sand, snow and mud, watch how deep the back wheels sit when you load up. Bush wheels
ride higher and have less to push through. Try following your own tracks back through the snow.

When the wheels only dig, Chompy looks down and bobs. Hold his button and he sinks his teeth into whatever he can
reach, the ground or a rock or a post, and hauls the rover the way you are looking, bite after bite. Keep the wheels turning
to help him. In reverse he shoves it off backwards. Turf holds best. Mud, snow and sand tear, and paving
gives him nothing. It works in water too, wherever he can touch the bottom.

Stop inside the depot or beside a red-roofed workbench with the claw empty and the trailer unhitched.
Press H (B) to open the workshop. The tray shows assemblies you can make from
stored parts and parts within five metres. Use W A S D, the arrows or the D-pad to pick a
tile and press Space or Enter (A). The keys here can be changed under **Controls** too. Each button
in the workshop shows its key if there is room. Move to a marked mount on the rover and press again
to fit the amber preview. When groups appear above the rover, move left or
right to choose one, or down to fit a single part. Click a group to fit it
directly. Try **Rear** to change just the back tyres, or **High** to keep
the sides free when fitting a pair of jets on a long frame.
Drag empty space beside the lifted rover or use the right stick to orbit
and tilt. Q and E or the controller bumpers turn by one step. With the mouse,
drag a tile onto the rover, click a tile and then a socket, or scroll to cycle
choices. You can also click one wheel first, pick a replacement from the tray
and press Enter to change just that wheel.
To remove a part directly, click it on the rover. Check the coral highlight
and click again to store it. The stock motor slides out for a better look.
Esc, right click or B returns to the tray without changing anything.

Choose **Move** (M or right trigger) to rearrange fitted parts without
using spares. W A S D, arrows, D-pad or scroll preview each move. Space, Enter, A or the
on-screen Move or Swap button confirms it. You can also drag an installed
part straight to a blue socket to move or swap it, or onto the storage area
that appears over the tray. Release to commit, or drop in empty space
to cancel. Backspace or X undoes the whole
change. Try swapping the yellow rear pair with the middle pair on a long
rover, or lifting both side jets to the high mounts to make room for floats.

Choose **Setup** in the workshop (C or left trigger). Left and right
preview Chompy's socket. The outside sockets shift the arm 14 cm. Park
with that side next to the load to reach farther across a ditch.

Up and down adjust **ride height**. Low drops the frame 3 cm to keep a
load steady in bends. High lifts it 7 cm for ruts and rough ground.
Ease off before turning with a full bed up high. Try packing a spare
motor and check the clearance again. The estimate assumes level ground
and an even load. Press Enter (A) to fit both choices together, or click
a setting to fit it alone. Saved builds and undo remember both.

Try **Bush twins** with the four bush wheels. Choose **Both** to put all four on
the back of the short rover and keep the narrow front wheels. Or try **Road
twins** with the two spare road wheels on the Mantel. The extra tyres spread
a heavy load over soft ground. Watch the width at gates! Each outer wheel
needs a matching fixed wheel and takes the space of a float, leg or jet.
Remove the outside wheel first to free up that side.

With a frame and a matching pair of wheels you can fit all three together.
Try Road axle for a fixed rear axle or Swivel axle for rear steering. To shorten
the rover, unload it, select Remove and choose the rear frame on the rover.
Removed and replaced parts go into storage shared by all workshops. Press Tab
(Y) to store all nearby loose parts too, including spares on the bed. Backspace
or X on the controller undoes one change
at a time until you leave with Esc, right click or B.

Click **Pack** or press P (left stick click) to take spares along.
Up and down choose a nearby or stored part. Left and right cycle through
clear spots on the rack, shown in amber with the nose up. Press Enter (A)
or click Pack to load it. Select an aboard part and choose Store to put it
back. Esc (B) returns to the parts tray. Spares ride loose. Long parts can
sit across the rails on a short rover and slide off in a turn. Try the
long bed to carry them inside the rails. Stop and use Chompy to fit them
on the road.

Click **Builds** or press F (right stick click) to keep as many setups as
you like. The last card is the parked rover: save it there. Each one is named
after whatever is oddest about it, so two floats make a Raft and a tail jet
turns that into a Speedboat. On a saved card,
choose Fit to preview the setup and press Enter (A) to fit it, or
click Fit directly. Move right for Replace and Forget, and press twice to
go through with either. Forgetting a card loses no parts. The wheel diagrams
point left. Wide tyres are bush wheels, yellow ones steer, cyan wheels paddle, blue bars are
floats, cream bars are wings and coral bars are jets or legs.

Lost a spare? Open **Pack** at a workshop. Click **Away** or move up from
the first row to see parts you left behind. Each shows its distance and
direction. Choose **Recover** (Enter or A) to bring it into storage, then
press again to pack it. Undo puts it back where it was. Only parts you've
picked up with Chompy, taken off, stored or packed can be recovered.
Parts left on a trailer stay with it.

To take a second setup on the road, click **Pack** on its build card or
highlight Fit and press P (left stick click). The rack preview shows the
extra parts in amber. Anything already fitted or aboard counts. Enter (A)
loads the whole set and Backspace (X) undoes it. If the set won't fit, use
the regular Pack tray to choose individual spares.

Try saving a build with two floats, undoing the refit and packing that
build. On the short bed both floats ride on the rails. Slow down early
and stop by the water.

Once you have saved a build, press **H** (**B**) on solid ground away
from the workshop with Chompy empty and the trailer unhitched. In
**Roadside**, save your current setup on the last card for the trip back.
Choose the raft and press Enter (A) to fit both floats. Backspace (X)
undoes a swap. Escape (B) puts the cards away. On the far bank, switch
back to put the floats on the rack again. Leave room for them!

Roadside swaps use only fitted parts and spares on the rover. Keep the same
frame and bed. If the rack is full, Chompy can still swap individual parts
and put them down beside you.

The workshop reuses parts already fitted, in storage or within reach.
A missing part stops the whole swap. Backspace (X) undoes a refit in one go
and leaves the saved setup intact. Chompy keeps his hat across swaps.

Chompy can also change parts anywhere. Stop and pick one up. When Chompy
bobs with it, click to fit it. If something has to come off for it, that is in Chompy's mouth, to keep or put back.
To pack one for later instead, look down at the rack or the trailer and click.

With a part ready to fit, the little picture beside the buttons shows the rover from above, nose up.
Amber marks where the part will go. Tap the handbrake (Space or A) while stopped to cycle through the
mounts for a wheel, float, wing, leg or jet. Turn the view to aim by hand again. If Chompy is holding the part
he just took off, tap the handbrake to preview another swap. Click or press X to fit it.

The rover itself is a bare ladder frame with things on it: a wheel on each hub, a motor between the rails and a flatbed on top. Stop,
turn the view and tilt it down until one of them is in the middle, and click: Chompy takes it off. Click again and it goes back on, or turn
towards another hub first to put a wheel there. The bed has to be empty to come off. Wheels go on one at a time and need not match. It will limp on three, drive
with no bed, and with no motor go only as far as Chompy can drag it. If you leave yourself stranded, tow home: whatever it is short of is put back on.

One of them, by the run up to the heap of earth near the Jetty, has a big key in it. With that on, back up and watch
the key. It stays wound for as long as you like, and the lever holds it while you get your foot down.

Floats, pulsejets and spring legs come one at a time and bolt on at the left, the right or the tail. With one in Chompy's mouth, a faint copy shows where
it would go. Turn the view towards a side of the rover, or towards its tail, to put it there instead. To take one off, turn the same way and
get the piece in the middle of the view, with nothing in his mouth, and click.
Where it goes matters: one float leaves the rover leaning, and one pulsejet on a side sends it round in circles. The trailer
needs the tail to itself.

On the Mantel, the green shelf above Saltgrass, you can find a second frame by the workbench, with a bed of its own. Beside it are two road wheels and two yellow swivel wheels.
Chompy links it on behind, if there is room there and no trailer in the way. It holds more, and with a wheel on each of its hubs has six to grip with, but wants wide bends.
Fit the yellow pair on the very back for tight corners, even on the short rover. At a walk they swing the tail out, so leave clearance on the outside. They straighten as you pick up speed. On the middle axle with road wheels behind, they turn with the nose instead.
To take the frame off, look down at the back of the bed and click.

For a **crab walk**, choose the swivel wheels on their own at the Mantel
workbench and fit the rear pair to the short rover. Leave jets and
wings in storage so the equipment control is free. Hold Shift (left stick
click) and drive at a walk. The yellow wheels now turn the same way as the
front pair. Try forward-right then reverse-left to step right without
turning your nose away from a load. Keep holding Shift as you let go of
the pedal to stop short. Release Shift for tight turns again.

Try it on floats to edge up to a dock. On the long rover, fixed middle
tyres get in the way. Store those two wheels and keep the yellow pair at
the very back to crab with a longer bed.

For a quiet crossing, take two floats down Button Brae at the Nab. Head for
the Button and look for two orange and turquoise paddle wheels near the cap.
Use Chompy to swap both rear wheels, tossing each old tyre aside before
picking up the next drum. The floats keep the returning scoops out of the
water. Steer with the pedal up to spin on the spot, or back out of a cove
with S (left trigger). The narrow rubber runners have less grip ashore.

The pulsejets are a long way west, where the Hook Road gives out, two of them. Hold Shift (left stick click)
and they push, on the ground, up banks the tyres cannot hold and in the air. The pipes redden as they heat. When they cough, let go:
if they get too hot they go out until they have cooled. Driving on cools them faster than standing. Mind who is behind you.
Each pipe goes out and cools quickly if either end dips underwater. Keep Shift held and it catches again when clear and cool enough.
For a fast crossing, try a jet on the tail with a float on each side.
For twin jets, fit the second frame and both floats, then choose the pulsejet
set at the Hook Road workbench. The pipes ride high above the spray. Steer
under power and coast between bursts to cool them. Removing the frame at a
workshop stores its wheels and high jets with it.

For a **jet turn**, fit a pulsejet on each side, low or high. Try it on
open water. Light both jets, hold the handbrake (Space or A) and steer
for about half a second. Straighten the stick or release the steering key
while holding both thrust and brake. The other pipe catches the spin.
Let go of the brake to drive out. Your nose comes round before your
momentum does! Try the same move over a jump.

Each pipe has a green thrust bar above a heat gauge. L and R are the
sides, HL and HR the high mounts and T the tail. Watch the outside pipe
in a long turn. If it overheats or dips underwater, the other jet can
swing you around. Release thrust to coast and cool down.

Two gull wings lie by the workbench on the Mantel. Fit one on each side. They sit
on raised rails, leaving room underneath for floats, jets or spring legs.
Try the grass just east of the falls.
Get a good run downhill and hold Shift (left stick click) at the edge. Keep holding to glide. Steer to bank
and tap reverse to lift the nose and slow down for landing. Release Shift to fold up. A wingtip brushing
a bank pulls both wings in. Leave room to turn.

With both wings and a tail jet you can take off from a stretch of level grass. Build speed on the
wheels for three seconds, then hold Shift as you keep driving forward. With the wings out,
forward (W or right trigger) fires the jet. Ease off forward to glide and cool the pipe.
Keep holding Shift throughout (left stick click on a pad). Try two short burns with a glide
between them. Start the second while you still have room to dip before you climb again.
AIR shows forward airspeed in metres per second. Aim for about 11 on the run-up with an empty
starter rover. Cut power before the red bars fill.
If HOT appears, glide until the jet is ready again.

For a steeper climb, fit both jets under the wings. For a **floatplane**, fit
a float under each wing and one jet on the tail. Paddle out past the rocks
and line up a long stretch of clear water. Hold forward and Shift together
(right trigger and left stick click). The floats skim higher as speed builds.
Spray keeps the pipe cool until you lift clear. Watch the heat then, ease off
forward to glide and keep the wings level as you touch down.

Try a ridge with the wind blowing into its face. Take off into the wind, then bank along the edge
to stay in the rising air. The wind arrow points where the air is going, with the rover's nose up.
WIND gives horizontal wind speed, LIFT tells how fast the air is rising and CLIMB tells how fast
you are rising, all in metres per second. A negative number means down. With a strong headwind
you can hang almost still over the edge. Bank away to spend that height on a long glide.
The instruments appear with the wings out and Hints on.

Two spring legs lie in the grass behind the Fling, and a third by the near end of the broken bridge at the Gut. Hold E (RB) and
they squash, with a red rod rising out of the cap as they tighten. Let go and they kick. One on each side makes the rover leap, and at speed it
leaps a long way: let go just before the edge. A tap is a hop. One leg by itself rolls you over, one on the tail throws the tail over the nose,
and all three squashed tight turn a whole front flip. The feet need something solid to push against.

To **bounce**, start with a pair on level grass. Wind them tight, release to jump,
then hold E (RB) again on the way up. When the spring gauge flashes **BOUNCE**,
let go. The feet reach down for about a third of a second. Catch the ground
before the tyres do and the landing winds the springs even tighter. Try
stringing three jumps together, then take a running start. Watch where
you’re coming down. If one foot finds a bank first it can tip you sideways.

The spring gauge fills as you wind and turns green at full compression.
Shift (left stick click) also winds the legs when no jets, wings or crab
steering use that control. With swivel wheels you can line up sideways
while winding the springs independently.

To **trim a jump**, keep the pedal steady over the edge, then lift off.
With the wings folded, tap forward (W or RT) to spin the wheels up and
raise the nose, or reverse (S or LT) to dip it. The rover keeps turning
when you let go. Tap the other pedal to catch it. At full wheel speed
there's little lift left. Try tapping the handbrake (Space or A) over
the heap by the jetty to bring the nose down, then get back on the gas.
With three legs, try a standing flip where somebody can see you.

For a **spring launch**, try a leg on each side under a pair of wings
and a jet on the tail. Run up on grass, hold E (RB) for a second and
start holding Shift (left stick click) just before takeoff. Release only
E (RB) to kick off. Stay on the throttle for another half second, then
lift off the throttle while holding the wings open to glide.

An empty trailer stands in the depot yard. Back up to its bar and it is on, and
H (B) lets it go or takes hold of it again. Its four wheels are driven off the rover's pedal and
braked by its handbrake, so with it on you get away quicker and climb what you could not alone.
Backing up, steer as you would without it. Loaded, it is slower away and swings wide
if you take a bend flat out. Let the wheel go and it pulls straight. Stand still in line and it draws up close enough for Chompy to
load. If one of the two goes over, the other heaves it up again. Stop by a front door with fish
on it and they will help themselves.

Somebody with a long walk will wave at an empty trailer. Stop beside them and they climb on: one
grown-up, or two children. They point the way they want to go. Stop near there and they get
down. They are heavy, and they have only their hands to hold on with, so go easy round the bends.

With a board in his mouth by a broken bridge, click and he lays it in the gap.
There is an orange umbrella in the depot yard. With it in his mouth, click and he puts it up, and click again and he
shuts it. Open, it drags at the rover and catches the wind. It slows a fall, and on floats it is a sail.
If a gust snatches a neighbour’s umbrella, try parking across its path. If nobody catches up with it, show it to a local for directions back to its door.

Above Loft Row, follow the steam to the Simmer, where neighbours stop to soak their feet.
There are benches about the village too. Whoever is on their way home with tired legs may stop at one, and move along for a friend.
To say hello, park nearby and swing the steering left, right, left. Or face someone and flick the headlamps twice (F or D-pad Up).
Try rocking forward and back for a nod. Even with their feet in the water, neighbours can answer from their seats.

Just below the Bay Road a swing hangs off a yellow mast. Park uphill of it and click, and Chompy gives whoever is on it
a push. When you do it is everything.

Where Loft Row runs out, above the village, stands the Fling. Put anything on its platform, park with the red lever
in Chompy's reach and hold his button. He pumps, the red float climbs the mast, and it turns to where you look. Let go and
away it goes, with you watching. Any press or pedal brings you back to the rover. Heavy things go furthest.
Drive on to the platform yourself, up to the chock, and there is a red bar there for him too.

Drive into a wooden house hard enough and a board comes off it. Whoever lives there nails one back up when it is
light and dry. They'll pick up fallen siding in their yard themselves. If it blew away, bring the painted
board back or use a spare from the depot. Leave it by the hole or park there with it on the rack.
A mismatched patch keeps its colour.

When a red lantern goes up the white mast by the depot, a gale is a few hours off. It is on the almanac too (T), so you
can wait it out. It shoves the rover about, less behind a house or a bank, and everybody goes in. When it is over,
look along the beaches for glass floats. Leave one by somebody's door, or keep it.
Hold I or LB over a float to see where it washed up. Try it on a fish to see who caught it,
or on cargo to see who carried it and where they started.

Tins of paint stand about with the lids off. There is one in the depot yard. Clip a fresh spill
with one side and the rover pulls that way under power. Ease off and steer into the slide.
The tyres grip again while they are still leaving coloured tracks.
If you would rather have the rover its old colour, find some deep water.

Somebody waving at you from their step may be short of something. Stop beside them and they tell you, in words and
with their hands, what it is, where it goes and where they last saw one. On a new island a neighbour comes over to you first.
What people have asked for or told you of is in your notebook, on the map (M). Bring it or don't. Somebody whose wall or boat
you have helped put right may know where a part for the rover was left.

Found something and no idea what it is for? Unless it is a part for the rover, stop by a neighbour, or outside their door, with it in Chompy's mouth, and
see what they make of it.

On the grass by the Quay there are trestles with string round them, and timbers lie about the island that would go on top. They are long and
heavy, and a trailer takes several. Put them down there and see what it turns into, and who comes.

By the Jetty a boat lies upside down with three boards gone from its bottom. It is Eskil's. Put boards down
beside it, or park there with some on the rack, and see what comes of it.

Nobody has fish until that boat goes out. Eskil takes home what he catches, unless Chompy gets to it first. Left by any
door, it is taken in there, and a good big one is more than one house can eat. Be about at dusk to see who comes round. Paddle about near his float and nothing will bite.

There was an engine on that boat once. Whoever has the boat back in the water will miss it, and can show you where it was left.
With it on, there are people on two islands who might like to meet.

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

