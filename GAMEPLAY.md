# Gameplay

For Tango’s immutable end goals, see [NORTHSTAR.md](NORTHSTAR.md) (**major story and ending spoilers**). This guide describes what is actually implemented.

This is the living guide to implemented player-facing gameplay. When adding or changing a feature, update the relevant section here in plain English. Keep README.md focused on the project overview and devlog; build, run and test instructions belong in HOWTORUN.md; do not append individual gameplay items to README. Document only what actually exists in this build, not proposed features, historical experiments or development plans.

### Getting around

The game opens in **Play stories**. Watch the island at 10×, with the people in the shot named below them. Press T to pause on a line. Choose **Stay with them** to keep following the featured resident when the story changes. When they’re doing something you can help with, look for a button like **Take the spoon** in the strip.

Click **Explore** or tap WASD or an arrow key to show the controls without interrupting the shot. Release the keys and press again to move. You can also click a person in the scene or press C to fly. To get the opening view back, choose **Play stories** if you’ve left the tour, then **Hide controls**.

The controls are a rail of large pictures down the left edge. Point at one and its name and what it does open beside it; nothing else moves. From the top: the day and clock, **Pause** (the two bars; a lamp-gold triangle resumes), the speed (**10×** and so on), **Skip ahead**, then **Back**, **Find** (Ctrl/⌘+F) and **Map**, then **Join in**, **Chronicle**, **Play stories** and **Bot** (your delivery bot: find it, drive it, direct it from above, leave it working), then the free camera, the three building switches and **View**. Each has its own picture: a volcano in the sea for the map, a gold spark for Join in, an open book for the Chronicle, a stone lamp for Play stories, a gull for the free camera, a star for Pin. Whatever is open or switched on is painted red. Everything you open shares one side panel. Pick another view to switch, or **Close** to give the whole screen back to the island.

In **Find**, click a result or use the arrow keys and Enter to go there. For an object, you’ll see its location or carrier. If its location is unknown, its history opens instead. **Inspect** opens details without moving the camera. **Follow** keeps a resident in view. **Back** returns to your results. When you click several people or places in the world with the inspector open, **Back** takes you to the view before you opened it.

**Skip ahead** runs the island flat out, then pauses. Choose **Sunrise** (the real one for the season: after eight in midwinter, before four in midsummer), an hour, a day, or until the selected resident does something else. Drag the slider to pick any hour of the day. To go further, set a number of days or pick the coming spring, summer, autumn or winter: you arrive at sunrise on that day. The island lives through every day in between, so everything that happens meanwhile is in the Chronicle. A long skip takes real time, about three and a half seconds a day on the development machine (a season is about five minutes); the button shows how many days are left and roughly how long the wait is. Pause to stop early. The clock counts days the way the Chronicle does; hover over it for the date, season and weather.

**Play stories** hands the camera to a live tour of events and everyday life. With Speech on at up to 40×, the camera brings two speakers into one shot. What they say rises between them, just above their heads: the newest line sits nearest, with a small tail pointing to whoever said it, and the lines before it stay stacked above, fading as they age. A line leans to the side its speaker is standing on. Talk looks the same everywhere, whether the camera is filming a story, you are following someone, or two people are chatting as you pass. Only when a close shot leaves no speaker in the picture do the lines rest in the lower part of the screen. People turn on their feet to face whoever they start talking to. Pause holds the current line. Choose **Skip to next talk** to run the island forward to the start of a conversation and turn Speech on. **Next story** changes shots without skipping time. You can still orbit, zoom or follow the resident to leave the tour. Clicking a speaker or their room, or choosing to stay with them, keeps the conversation on screen for a little while after the pair part.

Choose **Night away** in **Play stories** to follow a weekend outing. If nobody has plans yet, the whole island runs ahead for up to two weeks looking for one. **Other parties** switches between trips happening at the same time. **Next on this trip** skips to the next entry in that party’s **Trip journal**, from asking friends to coming home.

Before the leader packs, **Suggest gear** lets you ask them to take something or leave it behind. They may disagree. A tent can save a wet night, but a heavy pack leaves less room for finds. Once they set out, **If trouble comes…** lets you suggest waiting, walking out or fetching help. Watch for the people back home to notice an overdue party. **Back to stories** leaves the trip running.

In **Play stories**, choose **Watch a promise** to skip to an invitation. Listen to the answer, then use the button with both names, such as **Will Niko and Jules meet?** Hover over it for the place and time. The island runs ahead until that particular plan plays out. You might see a first date, a birthday outing, or someone giving up after a long wait. If they miss each other, stay for the reason.

**Left waiting** skips straight to someone giving up on a meeting. The first shot is of the one who waited, with a title saying whom they waited for. The camera then cuts to the one who never came, wherever they are, with a **Meanwhile** caption over them saying what kept them. Choose the question with the missing person’s name, such as **Will Sam apologize?**, to follow them for up to two days. They might agree to try again, in which case you can follow the next meeting too. Someone who waited twice may have had enough. **Stop searching** pauses the island where it is. Other searches run for up to three island days.

There is no News feed: what is happening now is what **Play stories** films, and what came of it is in the Chronicle. **Chronicle** opens on the finished stories, newest first, each under a headline that says who it is about and how it came out; click a headline to read its surviving events in order. Besides favors, feuds, storms and visits, it tells the small scenes between two people in their own words: a friend left waiting and the apology after, someone saying how they feel and the answer they got, a burnt pot and the diner who mentioned it, the last helping given up, a first fish, a bluff called at the dice cups or a caller who was wrong, a supper for a neighbour who eats alone and the walk back to say thanks. A friend who crosses the water to visit really carries news between settlements: a falling-out, a quarrel mended, a new friendship, a keepsake given. The host may not believe it, and whoever does believe it thinks differently of the people in it; a visit is told as a story only when such news crossed with it. **Today** and **Search** sit above the list. A day's page tells only what was out of the ordinary, latest first, in the words of what happened; what was out of the ordinary at a place is on that place's own page under **Remembered here**, and what two residents have been through together is under **Relationships** on a resident's Life page. **Follow now** in a story takes you to the resident's current activity, closes the panel and slows speeds above 10× to 10×. **Back** returns to the page.

In the overhead view, orbit with Q/E, tilt with Up/Down or hold Shift and drag with the middle mouse button to do both. Scroll to zoom. These controls keep following the action. Play stories resets the zoom at the next shot. To leave the action, pan with WASD or drag with the middle mouse button. The camera holds its height across hills unless it needs room above the ground. When following a resident, it tilts to see over ridges.

Toggle **Free camera** (the gull) on the rail, or press C. Fly with WASD, rise with Space, descend with Ctrl and hold the right mouse button to look around. L locks or releases mouse look. Flying has five speeds: Walk (2 metres a second), Jog (6), Glide (20), Fly (60) and Soar (200). Press X for the next faster one and Z for the next slower one ([ and ] do the same), or click one of the five rising bars at the foot of the screen; the lit bars and the name beside them always show the speed you are flying at. A flight starts at the speed that suits its height. The wheel is optional and sets any speed in between: two steps double or halve it. Hold Shift for a temporary 4× boost. Flying speed leaves island time alone. P saves a photo.

**View** has destinations, speech bubbles, sound on Mac, camera reset and controls.

**Feedback questions** are for playtesters: the **?** button at the foot of the rail. The game keeps the developers' list of questions in step by itself, using the Git access your computer already has to that list: it fetches the questions when the game starts and whenever you open the card, and sends each answer the moment you save it. There is nothing to set up, no file to name and nothing to merge. The first time on a computer, click **?** once; after that the questions are there at every start, and the button shows how many are unanswered. Without access to the list the card says so and nothing else changes. A card low on the left shows one question at a time, most pressing first. **Go** buttons take you to the scene the question is about: they find the resident, place, object or activity, open the menu or page in question (or start the free camera), and run the island ahead when the scene needs a certain day, a time of day or someone to start (hover a button to read what it will do; Pause stops it). Some buttons take the wheel of a bot or start a story search directly. The card hides while you look. Click **Answer question** to return to your draft, even while driving or watching a story. Choosing another scene while driving parks the bot. You can also reopen the card with **?**. Write a note first if you like, then choose **Resolved**, **Partly resolved**, **Still wrong** or **Use your judgment**. That saves your answer immediately and moves to the next unanswered question. You can also **Save note only** or skip a question with **Next**. An answer given offline is kept on your computer and sent the next time the list can be reached. Hide puts the card away. (Starting the game with `--feedback-requests FILE` reads and writes a plain file instead.)

Labels over the island mean something is out of the ordinary: an empty salt counter, a stopped bench, a closed crossing, a full inn. Hover over a shop or workshop to see its status. Select a place for details. Free flight keeps speech and activity labels within 80 metres of the camera. On the wide map, settlement outlines and names are clickable.

**Map** (M) shows the island in daylight even during a storm. A gold ring marks the person, place or ferry you were watching. Click a name or its mark to visit. Use Back to return to the chart.

- **Towns** shows settlements in mint and places to visit in gold. Point to an entry beside the map to highlight its location. Click the sentence under a town to follow a resident there right now.
- **Routes** shows roads, tracks, trails and ferries. Point to a route for details. Zoom in for footpaths. The key and live departures sit beside the map. Click a passenger to follow them.
- **Nature** shows landmarks and wildlife habitats. Check the list for visibility before you go.

**Seasons and woods** — The moor changes colour through the year: bleached straw in winter, a yellow-green flush in May, deep green in July and russet in October. Most of the island is open tundra, but spruce groves stand in the deepest valleys and in stands the settlements planted beside themselves, with alder and willow thickets along wet ground and at the edge of the spruce. The spruce stay dark all year. The thickets bud in April, turn russet and yellow in October and stand bare through winter, the willow shoots gold. Skip ahead to a season to see it.

**Weather** never hides what you are watching. In free flight, look up to see cloud banks gathering on the hills and drifting with the wind. At night you can see stars between them and watch moonlight catch their edges. Once the camera rises to the cloud or over it, the cloud thins to a veil on the ground and sea beneath, so the island stays readable from any height; only far ground toward the horizon sinks into it. Rain is drawn under the cloud, not above it. Clouds drift at a calm pace even when time runs fast.

Kettle Reach and Lantern Bay are built along their water. Homes are small cottages in a row or two round the cove, each facing down to the shore with its own entry, shed and yard; the larger houses are shared by four friends. The halls, shops and workshops stand behind them on the made ground round the market. Zoom in on a cottage and its roof lifts: beds along the back wall, the stove in the corner with two chairs, the table by the door.

Reach has children and a school. On weekdays they gather in the fenced yard beside the blue Schoolhouse before the nine o'clock bell, sit two to a desk for lessons, run out again at noon and go home after three. Find **Schoolhouse** and open its roof to watch a lesson. A child's Life page tells what they put a hand up for and what they showed the grown-up at home that evening.

In the rain, watch a resident walking with an umbrella. They tuck one elbow in and keep the canopy upright as they walk.

Watch two residents talking side by side on a settle. They turn their heads to meet each other’s gaze, nodding as they listen even while their knees point into the room.

When wolves, foxes and cats feel low, their ears droop out to the sides. Watch the hound’s floppy ears. They swing with each stride and lift forward when the other resident speaks.

You can tell the three cats apart from a distance. The lynx has tall black ear tufts and a bobtail. The shorthair has round cheeks and a thin tail, and the longhair has a wide mane and a high, plumed tail.

Look for dragons with high horns, swept horns or tight curls. The curled horns frame amber eyes, while the other two have sea-green eyes. They glance around and blink, close their eyes to sleep, and prick their ears before nodding to a speaker. Low spirits pull their ears down and lift the inner ends of their brows. When a line appears over a conversation, the dragon speaking it moves their jaw.

Residents' talk rises between the two speakers above their heads, the newest line nearest them and up to three earlier lines fading above it (one earlier line for people you are only passing). Follow or select one of the speakers and their lines include what was said before you arrived; they stay for a few seconds after the pair part (and for as long as you like while paused). A resident's **Now** page keeps their last talk in full, with a button to the other speaker. To find a talk, open **Join in**: **Conversations** lists the pairs talking right now, and **Listen to** takes you to one, following a speaker at no more than 10×. **Skip to next talk** runs the island ahead to the opening line of a new exchange and follows a speaker. Both listening options turn Speech on.

While a line is on screen, watch the bodies as well as the words. Each line is said the way it is meant: an apology bows the head over clasped hands, anger squares up with a fist on the hip and a jabbing finger, a refusal draws back behind a raised hand, a complaint about the weather throws both arms at the sky, thanks bring a hand to the heart and smiling eyes, worry wrings the hands, a question tips the head over an open palm, and tiredness lets everything hang. Brows knit or lift to match. The listener answers in kind: rocking back from a sharp word, sagging at a no, nodding slowly once an apology has landed. The feeling stays in the shoulders for a moment after the words run out, and both always turn to the person the line is for. Plain remarks keep the ordinary talking hands.

Listen for a familiar pair talking about who helped whom. When someone offers a hand again, either of them may bring up the place they worked together last time. Sometimes a simple “How did it go?” brings out a story about another neighbour who pitched in.

When two residents fall out, listen for the cutting remark or the favor someone waited too long to get back. Days later, one of them can quote the words that started the fight. If the first apology goes badly, the next conversation can be as short as asking whether it’s still too soon. Sometimes the one who turned the other away comes back first.

Hover over a resident to see what they're doing. Click to open **Now**, where you can follow them, join their activity or whisper a suggestion. They decide whether to act on it. **Life** shows their goal, plans, food, family and pastimes, links to their diary and stories, and keeps relationships, memories, needs and belongings folded until you open them. Choose **Pin** on a resident or place. The **★** count on the rail opens your pinned list. Click a name to inspect it, **Follow** to watch a resident or **Go** to visit a place.

In Reach, inspect the **Relay yard** to see what’s powering the café and workshop. Roof panels run the machinery and use spare power to pump water uphill. After dark the turbines draw down that reservoir, then a biodiesel generator takes over. The green lamp on the generator lights when the engine runs. A limited batch of biodiesel arrives each morning. Watch the reserves over a stretch of wet weather. Charging docks cut out first when reserves run low, then the workshop benches stop so the café can keep food cold. A broken workshop feeder still needs a repair even in full sun.

Click a place to see who is there now and what it offers: meals, the ferry, the clinic, a shop, a workbench. Under **On the table**, click a dish to see who cooked it, where the ingredients came from and who ate it. Click it again to fold the history away. Check the greenhouse or a grower’s home to see how the crops are doing. The hall yard shows who asked for shelter and who is using it in the rain. Open **Upkeep and supply** for materials, supplies, heating, power, fuel and deliveries. Click the fridge or cold store there to see inside.

### Drive a delivery bot

Choose **Drive delivery bot** from the opening story strip or **Join in**. A little wheeled cooler waits at the Lantern Bay ferry depot. The market sells coarse salt and the kelp shed needs it for curing. The counts on screen come from their shelves. Other deliveries can beat you there. If a salt delivery was missed and the market is running low, you can offer a bag there while the crew handles the scheduled load.

Slow down near people on the quay. Someone within eight metres may call out for salt. The bot has no voice and no keys for talking: it answers with its arm, and you move the arm (see **The arm** below). Dip the claw up and down two or three times for yes, which takes the run and selects that shop. Swing it from side to side for no. With nothing asked of you, the same swing is a wave: someone on foot ahead of you within about fourteen metres waves back and may have a job or a hello. You can also ignore the call and drive on. Low shelves take priority over spare bags. A request lasts up to three island hours. If another delivery gets there first, keep the bag for another stop. To call a run off, go back to whoever asked and swing the arm at them. You keep the cargo. The first request you fill for each stop earns a little pin on the cooler. Look for a fish or a sprig of kelp on the back of the cooler. Residents remember completed runs. Open **Join in → People you’ve helped** to follow a caller, then check their **Life** page for the last delivery.

You see the bot from just behind and above, so the cooler, its arm and whatever is in the tray are always in the picture. The view trails your turns. If a wall, a van or a stack of crates would come between you and the bot, the view rises over it or comes in closer instead. When someone speaks to the bot, the view swings round to put them and the bot in the same picture, and goes back behind as you drive off. If the speaker is out of sight, their name card says how far away they are and on which side, and the street map marks them. Press **V** for the bot’s own lens, low to the ground, and **V** again to see the bot.

While you are at the wheel the island keeps the bot’s time: one island second for each real second, whatever speed you were watching at, so people walk at a walking pace and you can catch up with someone on foot. Parking gives you your old speed back. Time the bot can only sit through runs at 20× by itself: a job on the depot bench, charging on the lead, or being left facing the wall. To let time pass anywhere else, stop and hold **T**; let go and it is real time again. The pause button on the left rail still stops the island. People on foot stop for the bot when they have business with it: someone calling out to you, waving back, or about to be handed the plate in your tray stands where they are and turns to you while you are within a few metres. Drive off, finish, or dither for half a minute and they walk on briskly to catch up with their day.

The keys are listed as caps along the bottom of the screen. The ones that would do something right now light up: **E** when you are stopped within reach of a load, **Left click** when the open claw is over something it can grip, **Right click** when it is holding something, **R F** when the wheels are slipping.

On your first drive the bot faces a loading pad at the ferry depot. It looks for a gap in the crowd and among the parked vans when you start. The pad stays in that spot for the rest of the session. On the street map, the green triangle shows where you are and which way you face. North stays up. The gold circle marks your next stop. The map zooms in as you approach. Press **M** to see the depot and both shops together, then **M** again to return to the local map. The bot keeps rolling while you look.

1. Choose a job on the **Jobs** board at the top right: click a row or press its number. **Tab** still steps through them. Look for a low shelf with room. Beside the orange pad, grip the bag with the claw and set it in the tray, or press **E** and the bot swings it aboard itself.
2. Drive with **W/S** and turn with **A/D**. Pick a route around buildings and blue water. Within 12 metres, a pin marks the pad when it’s in view. Its centre turns green within reach. A hard crash can knock the bag off. Find the bag on the map and pick it up with the claw or with **E**.
3. Hold **Space** to brake within 2.2 metres of the pad. Lift the bag out of the tray with the claw and let it go over the pad, or press **E** to unload. If the shelf filled up, pick the other shop on the board. Each of the first five deliveries adds an orange stud to the back of the cooler.
4. Drive back for another load, press **Esc** to park and return to stories, or press **L** to leave the bot working by itself (see **Leaving it working** below). Parked, the bot and its cargo stay where you left them.

**A hot plate for someone who missed a meal** — Around breakfast, lunch and supper some people in town are still at their work and hungry. Each of them is a **Hot plate for** row on the Jobs board, with the dish, the kitchen it would come from and where they are now, and the **M** map shows where each one is. With an empty tray, click a row or press its number. The gold circle moves to the nearest kitchen with something still in the pot. Someone hungry may also call out as you pass: dip the arm to take the errand, swing it to pass.

1. Park at the kitchen’s orange pad and grip the covered dish with the claw and set it in the tray, or press **E**. It is a real serving. The pot and the counter each have one fewer.
2. The gold circle now follows the person. If they are indoors it waits at their door. The bar shows how long the plate stays hot.
3. Stop beside them, lift the dish out of the tray with the claw, hold it out to them and open the claw. **E** does the same for you. Let go of a plate anywhere else and it is lost. They answer in their own words. Someone hungry eats it on the spot and may thank the cook later. Someone busy keeps it for after. Someone who has just eaten sends you on, and the plate stays in your tray. Pick another **Plate to** row on the board to offer it to someone else nearby.

The tray holds one thing, so finish a salt run before fetching a plate. The first plate you hand over adds a little bowl charm to the back of the cooler. People you feed appear in **Join in → People you’ve helped**, and their **Life** page and diary remember it. If another resident carries them a bowl first, the errand closes by itself.

**Bumps, dents and a bell** — The cooler is small and light, and everything around it is solid. Parked trucks, vans and the utility cart stop it. Hit one fast and it bounces back, rocks on its wheels and may come away dented. Above about 4 m/s whatever is in the tray goes over the side: a salt bag can bounce away across the street, and a plate is lost on hitting the ground. Each dent costs top speed and drags the steering to one side, and at three the axle is bent and the bot can only limp. Drive back to where you first loaded and press **G**. If someone is working at the depot they beat the dents out and have something to say about it. With nobody in, the cradle does it slowly. Every repair leaves a riveted patch.

People are solid too, and they have weight and balance of their own. Roll gently up to someone and the bot simply stops, and a person walking into a stopped bot shoulders it out of their way. Press on and they give ground a step at a time. Bump them and they sway, or take a step to catch themselves; hit them harder and they scramble two or three steps with their arms out; hit them at speed and they go over, lie there a moment, get up, look at you and walk back to what they were doing. How hard a blow that takes depends on the two weights: a laden bot hits harder, a child is thrown further, and someone old cannot step as far or as fast to save themselves. A wall behind them holds them up, and someone reeling into a neighbour passes the shove on. Anyone who sees the bot coming fast steps out of its way if they have time; not everyone is looking, but once the bot wears a bell everybody hears it. The arm is solid to them as well: the claw stops at a person, a touch makes them look round, and a bag of salt swung or thrown into someone makes them step, or sit down. A plate held out is never a blow. Whoever you hit turns round and tells you what they think. They remember: a first knock is let off by anyone you have helped, a second is counted, and after a third they tie a bell on the bot. Drive into the same person again and they pick it up, carry it back to the depot and leave it facing the wall for a few minutes. Two deliveries without hitting anybody and whoever tied the bell on takes it off. Knocks are forgiven after half a day each. Icons do not move and do not mind. People standing nearby turn to look at a hard crash. Their diaries record all of it.

**Tips, parts and wear** — People thank the bot out of their own pockets. Someone whose street request you filled tips two (three if their shelf was empty), whoever is minding a shop tips one for a bag nobody asked for, and a plate that gets eaten is worth two or three. Nobody tips money they have not got. A line on the bottom bar says who tipped and how much you now hold. Tips are only ever spent when you choose to.

Stop where you first loaded and press **P** (or click **Parts and charging**) to turn the board over to the depot. Parts are fitted by whoever is working there at the time: the price goes into their pocket, the job takes a couple of island minutes on the bench, and they tell you what they think of it. With nobody in, nothing can be fitted. Every part gives something and takes something:

- **Quad tyres** (5) climb steep ground without spinning, but the bot is a fifth slower and thirstier.
- **Rewound motor** (8) is half as fast again and quick off the mark, with half the range and tyres that wear twice as fast.
- **Tray rails** (4) keep the load in through a hard knock, and their weight makes the bot slow to pick up speed.
- **Skiff fender** (4) takes a crash without a dent, and anyone you bump feels it more.
- **Second cell** (6) doubles the range, and the bot is slower and worse on a slope.
- **Kerb feelers** (4) are for a bot left working alone: it seldom sticks and it stops for people. At the wheel the wires catch, and the load tips out sooner.
- **Homing lamp** (5) sends a bot left alone home to the lead before its cell runs flat, and it will not start a run it could not get back from. The lamp never goes out: a fifth less range.
- **Hot box** (5) lets a bot left alone carry hot plates as well as salt. It sits high and is worse on a slope.

A fitted part shows on the bot. Having one taken off is free and it stays on the depot shelf with your name on it, so you can set the bot up for the job in hand.

The cell runs down as you drive: about two kilometres on the stock bot. The bottom bar shows what is left. Press **C** at the depot to go on the lead, which is free there, and drive off whenever you like. A flat cell leaves only a crawl on the reserve. Tyres wear with distance. Worn ones stop slowly and let go on slopes; a new set costs two tips at the depot.

**Leaving it working** — Leaving the wheel is a choice. **Esc** parks the bot where it stands. **L** leaves it working: it sets off by itself along the streets people walk, fetches a real bag from the depot for whichever shelf is shortest and carries it there, and earns the same tips you would. Everything it does is what you would have done by hand, so shelves fill, pockets empty and the cell and tyres wear while you watch stories, skip ahead or do something else. A tag over it says what it is about.

As it comes, it is not good at this. Nobody is steering, so it weaves, sticks on steps, in ruts and in the wet, and stays stuck until someone close by walks over and pushes it free, which they will have something to say about. Now and then it drives into whoever is standing where it was going, and those knocks count exactly like yours: a bell, then a trip home facing the wall. Nothing tells it the cell is low, so sooner or later it stops dead in the road. After an hour or two of daylight somebody wheels it back to the depot and puts it on the lead, and says what they think of whoever left it out. The three parts above each cure one of these. With all three it keeps itself going for days and feeds people too.

The **Bot** button on the left rail is always there. Its colour shows whether the bot is working or in trouble, and hovering says what it is doing. Click it to **Find it** (the camera goes to the bot), **Drive it** (you take the wheel where it stands, with whatever is in its tray), **Leave it working** or **Stop it here**. While it works you can also tell it to **Wait where you are**, **Carry on with the round**, or **Send it to** the depot, a shop, or any building you have clicked on first; it goes there and waits. The menu keeps the last few things that happened to it.

**Direct it from above** in the same menu turns the island into the bot's map. The camera goes over the bot and stays with it as it rolls (pan away and it lets go; **Back to it** returns). The way it is going is drawn on the ground as a dashed line to a ring at the door it is making for. Point at a building, or at the ground near one, and a ring and a line of words show where a click would send it; click, and it sets off there by the streets and waits. A parked bot starts working when you send it. Under the bot a small strip says what it is doing, with **Drive** (take the wheel), **Wait** or **Carry on** (hold where it is, or go back to its own round), **Park** and **Done**; **Esc** also stops directing. The island runs at 10× while you direct unless you had it faster. It still goes only to places and waits by their doors, it still sticks and bumps into people on the way, and it cannot yet be sent to a bare spot of ground.

When you take the wheel again, a card at the top lists what it did while you were away: bags, plates, tips, metres, who pushed it free and whom it hit. Press **Read** to put it away.

**The arm** — The claw follows the mouse. Wherever the pointer is over the world, the claw goes to the first thing under it that the arm can reach: the ground, the lid of the cooler, or thin air at the end of the arm. **R** runs the arm out and **F** draws it in, to 2.2 metres at most. Because you look down on the bot from behind, drawing the arm in also lifts the claw towards you. Four small orange marks on the ground show what the claw is over. They grow when shutting or opening the claw there would do something. Hold **Alt** and move the mouse to look round without moving the arm; let go and the view swings back.

**Left click** shuts the claw and **right click** opens it. Shut it on a bag or a covered dish and you have it. A held load trails the claw and swings when you stop, and it falls from wherever you open the claw, with whatever speed the arm had, so you can toss a bag as well as place one. It counts as delivered when it comes to rest on the shop’s pad, as loaded when it lands in the tray, and as handed over when you open the claw with a plate held out to the person it is for. A bag can glance off a wall or a van, bounce, and skid downhill. Watch where it settles. If you fall short, try nudging the bag onto the orange pad with the bumper. Come in slowly or you’ll send it right across. A crash shakes a held load out of the claw. Clicks on the Jobs board and the other panels never work the claw.

**Roads** — Roads are built things. A road is a bed of gravel raised a hand's width above the turf, with a shoulder and a bank down to the ground, and where roads meet they share one level pad. The bot, the trucks and people's feet all stand on that bed. On gravel, a shoulder or a track the bot runs at its full speed; on open turf it is a fifth slower, so the long way round by road is often the quick one. On a hillside the road is banked up on its downhill side. The bank is too steep for the stock bot to climb, so join the road where it meets the ground, or come down off it wherever you like. Tracks between places are two ruts with grass up the middle, and footpaths are only worn into the turf: they widen where more people walk and carry no advantage for wheels.

**Climbing with the claw** — The cooler leans with the ground. Loaded wheels lose their grip sooner on steep climbs. Try crossing the slope diagonally or reverse to flatter ground. Or put the claw on dry ground ahead and shut it: the claw bites and stays where it is. Now **F** draws the arm in and hauls the cooler up to the claw, and **R** pushes it away. You can haul sideways or backwards, too. Right click lets go. Driving off against a planted claw drags it free.

### The island’s own bots

Yours is not the only cooler on wheels. A kitchen that has a pot on and somebody in its town gone hungry gets a bot of its own, up to four on the island: **Biscuit**, **Number Nine**, **Limpet** and **Old Pim**, each a different colour and mended by somebody different. A bot waits beside its kitchen door. When someone has worked through a meal, or has gone properly hungry somewhere there is nothing to eat, it lifts one real serving off the pot and sets out along the streets with a covered dish on its lid. It never goes indoors. It hands the plate over at the door, goes home, and sits on its lead for the best part of an hour before going out again. Come close and a small tag names it and says what it is carrying and for whom.

Nobody is driving them. A bot weaves as it goes and follows its route to the letter, so now and then the island gets the better of it: a doorstep, wet ground, a slope, a rut, or it simply loses its bearings and stands turning from side to side. Wet weather and darkness make this likelier. It stays exactly where it stuck, wheels turning, until someone who is really close by notices, walks over, says what they think of it and pushes it free. At night that can take hours, and the plate under its lid goes cold. Whoever gets the plate hears about it. The story camera will cut to a rescue while it is going on, and a rescue that ends with the plate arriving is told in the Chronicle under **The bots**. Ordinary rounds stay out of the highlights.

People leave things on a bot they have to do with. The third plate it brings someone, or the second time the same person has had to push it, earns it a red ribbon, a paper star, a sprig of lupin, an old knitted cap or a little pennant, in that order, one from each person. They stay on.

While you are driving your own bot, a stuck bot that nobody has come for yet can be knocked loose: drive up against it. Its plate then goes on to whoever was waiting.

### Watching a whisper

In **Now**, tick **Follow and pause at each turn** before choosing a suggestion. The camera moves in for the first reaction. If the resident takes the idea to heart, choose **Watch what happens**. The whole island runs quickly while they’re busy, then slows for the walk. **Skip walk** speeds up the rest of the trip. Time pauses at each development, even if the person they wanted to see just left.

Step through the conversation over the speakers’ heads with **Next line** and **Previous**, then choose **See outcome**. **Hear it again** repeats the words with time still paused. **Close** or **Stop here** leaves the island paused. You can pick up a pending suggestion from that resident’s **Now** page or choose a normal speed to carry on.

### Looking inside

Click a roof or a wall to open the building. The roof and the walls facing you move out of view. Back restores the previous view. Three pictures on the rail switch what you see of buildings, and light up while on. **Cutaway** (open walls with someone inside) opens or closes the selected building. During a story tour it follows the filmed room. Turn off **Upper floor** (the stairs) to see the ground floor alone, or **Roofs** (the house) to look into all buildings. Hover over any of them for its name.

When people overlap, right-click to choose a name or follow someone. The list holds still while people move. You can also pick the room, a fridge or a generator under the pointer. In free flight the right mouse button controls the camera.

### Returning a favor

When someone lends a hand in public, the person they helped may go back around the same time on a later day. If they miss each other, watch for a second trip over the next three days. The visitor can try the helper’s workplace during a posted shift. The helper might be out or turn them down. When the second trip pays off, look in **Chronicle** for both walks and what they said.

### After the answer

Watch **Courting** in the Chronicle. After a first date, one of the pair may tell a trusted friend when the other is out of earshot. If someone asks a friend out and gets a no, they may turn to another friend instead. Follow either friend to see who shows up and what they say. If one leaves the other waiting, they can still seek them out and apologize.

### Growing families

A couple who share a home with a spare bed can decide to raise a child. Look for **New residents** in the Chronicle. Both parents stay with the newborn on the first night. After that, one can take the evening turn while the other gets time to themselves. A housemate may save the last helping for a hungry parent on duty. If the larder is bare, a friend in the room can give them a spare portion instead.

After a month, watch between five and nine in the evening. When a parent gets down on the floor to play, their first game goes into **Family history**. Follow the other parent to see when they pick it up too.

### Join in

Open **Join in** from the rail or quick menu. If you’re already following someone with the panel closed, a play button appears by their feet when you can join. Pick someone fishing to play on the shore. Cooking, dice and target practice open in the side panel. You can also play or watch tic-tac-toe, watch football or follow a run. Closing the activity panel or switching views hands control back.

If nobody is ready, **Skip to play** or **Skip to watch** runs the island until the activity begins, for up to three days. The time that passes counts for everyone. Any speed command cancels the search.

Turn on "Lend everyone a steady hand" to give residents a better chance when they fish, cook or practise at the range on their own.

### Running the ridge

In **Join in**, look under **A run or a workout**. Paired runs come first. Choose **Watch** beside both names to follow them up the ridge and back at the slower runner’s pace. Finishing together builds trust.

Runners can make plans for their next day off. They meet at Hill path between 10:00 and 16:00 and wait up to half an hour for each other. If bad weather keeps the ridge closed throughout that window on Saturday, they can try again on Sunday.

### Football at Hill path

**Skip to watch** waits for all four players. If too few turn up, the search continues past practice. **Watch** frames both goals at 60×. Each side gets two attacks. The match clock in each player’s inspector runs from kickoff to the last shot.

### Tic-tac-toe at the café

**Join game** puts you in the seat of the resident whose turn comes next. **Skip to play** waits for both players to sit down. Click an empty square to place your X or O. The island runs through the other resident's reply and pauses for you. A dot marks the last move. Get three in a row to win.

Choose **Watch** or **Hand back and watch** to let the residents play at 60×, about four seconds per move. You can join again mid-match. Wins, losses and draws affect the residents just as they do when they play on their own.

### Dice cups at the Beer Hall

Take a player's cup to see their dice. A bid of "three fours" means there are at least three fours across everyone's cups. Raise the number of dice, keep the count and raise the face, or call the last bidder a liar. A call lifts every cup. If the bid holds, the caller loses a die. Otherwise the bidder loses one. The last player with dice wins.

Use "Skip to" to reach your turn. Give the cup back at any time to let the resident play on.

### Cooking for the table

Take the cook's spoon. If several dishes are available and the pot hasn't been seasoned yet, you can change the menu. Hold to pour salt and release in the marked band. Then hold to raise the heat and release to let it fall. The pot takes time to respond. A burnt dish costs servings, and diners can tell the cook what they thought.

### The target range

Two residents of the Reach shoot at the targets on the hill path: three arrows a turn, three turns each. The bull scores 3, the red 2, the outer 1. Each archer's aim steadies with practice, and wind across the range widens everyone's.

Join a round from **Join in** once two archers are shooting. The island runs straight to your archer's turn and stops. A ring wanders over the target: click the target or press **J** to loose an arrow when the ring crosses the centre. Hold too long and the arrow goes by itself. The score, the result and the practice belong to the resident. **Give the bow back** whenever you like.

### Fishing

Choose **Fishing from the shore** in **Join in** to follow an angler at Reach Harbor and run to the next bite. To watch at your own pace, select an angler and take the rod from **Life** whenever you like. You can also suggest fishing to a free resident of the Reach.

Watch the float. When it starts to twitch the picture goes out to it. A twitch is just a nibble. When the float disappears and the water boils, press **Space** or click the water. The sooner you strike after it vanishes, the deeper the hook sets; a late strike holds only lightly and shakes loose on less slack.

The fight is played on the water, with no panel. Hold **Space**, or hold the mouse button anywhere on the water, to reel. Lean the rod left or right with **A** and **D** (or the side arrows); once you have clicked the water the rod leans toward the pointer instead, with the middle of the picture as rest, until you touch a lean key again. A small row of key caps along the bottom edge lights up when the fight wants them. While you hold a rod these keys belong to the rod, not the camera or the clock.

The picture stays close on the fish, drawn larger than life while it is out, so you can read it by its body. It thrashes and throws spray on a run, swims steadily while you lead it, and rolls onto its side once it is spent. A run carries it across the picture. As it comes in the angler comes into view, and the fish is life size again when it is lifted out. The kelp bed that lies to one side of every stand floats in the scene. One short word beside the fish says what to do, with marching arrows on the side to lean toward and a thin thread underneath for the strain on the line.

A hooked fish runs out and to one side, and the arrows beside the cue show which way to lean. Leaning against a run turns the fish: it takes less line, the line stays tight without cranking, and the fish tires much faster. A spent fish turns on its side, stops running and comes straight in. Between runs a tight line leads the fish wherever the rod leans, so walk it away from the kelp before the next run. Cod, flounder and sculpin make for the kelp on purpose. In the weed nothing can be reeled and the stalks saw at the line; lead the fish out within a few seconds or it winds the line in and takes the hook. Small fish still come in for a hand that only reels. Big ones don't.

A nod of the rod warns you what’s coming. Ease off for a quick dart from a greenling or rockfish. Cod, flounder and sculpin dive longer, so give the reel a short turn if the line starts to go slack. **Reel through a char’s jump** to take up line as it comes toward you. The line itself shows the strain, turning amber and then red before it parts and sagging when it goes slack; the thread under the cue shows the same thing, snapping at the right end and shaking the hook loose at the left.

A hard run can take back a quarter of the cast. Watch the bend in the rod. Let the fish pull while the tip bends down, then crank when **Tiring!** appears. A fight that never goes into the red or the weed is called clean when the fish is on the bank. You gain line fastest just after a run, and each run wears the fish out.

The clock holds after each catch or miss. Cast again with a **scrap** for a quick bite or **whole bait** for a better chance at a big fish. Tap a bait to cast straight ahead, or hold it and release as the ring sweeps across the water. Aim for **Char** in the clear for a better chance of a jumper. The narrow **Cod** strip runs along the kelp. Overshoot into **!** and you’ll start the fight in the weed, where sculpin and flounder often bite. Lead the fish back toward open water as soon as you hook it.

A broken line costs a hook and five minutes. After a late miss the angler may stay for one last quick cast. A full creel or two broken lines end the outing.

**Give back** lets the resident carry on. Whatever you land goes into their creel and can end up in the café kitchen.

### What the island is made of

Everything made on the island comes from a short list of materials, and each has one source.

- **From the sea and the land:** cod off the south shoals and halibut from Kittiwake's outer water; shellfish and kelp; wild berries; potatoes from the terraces, eaten fresh and milled into potato flour; spring water; sea salt from the pans; driftwood, the island's only timber; basalt from the cut; medicinal lichen.
- **From the mainland:** rice and tinned luncheon meat. A freighter calls at Lantern Bay once a week and every settlement's shop is filled from it. It will not come alongside in a gale: it stands off and tries again each morning. Between calls the shelves only go down, so a late boat is a week when a household can run out of rice.
- **From the old installation's stores:** reclaimed steel, salvaged cable, radio spares, tarred rope, canvas, linen and paper. The piles are large but slow to renew.

Food follows from that. The canteens cook what was landed that day: cod chowder, cod and shellfish over two scoops of rice, base stew with luncheon meat, noodles and kelp, potato pies and hash, berry loaf and kissel. When nothing has come in they fall back on luncheon meat fried rice from the pantry. At home a household cooks from its larder: fish ball soup, seaweed soup, potato pancakes with berry preserve, smoked fish over rice, fried rice and base stew, and it shops when a staple runs out. Open a plate to see who cooked it and what went into the pot.

Tools follow too. A gaff is a driftwood pole with a steel hook, a net is tarred rope with cable and basalt sinkers, a cooking pot is steel, a whetstone is basalt, soap is fish oil and wood ash. Driftwood and steel are stored at the Bay, so a Reach bench that runs short sends someone across for a load.

At the Reach workshop, watch a toolsmith shape a basalt blank, then hand the bench over to an apprentice. The apprentice needs three hours of work with that same mentor, including the 45 minutes spent shaping their own blank. They can build up the time over several days. Once they qualify, they can make chisels, drills and hand sledges and teach the next apprentice.
