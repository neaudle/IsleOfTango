# Implemented features

This is an implementation inventory, not a promise of future scope or a list of
established setting facts. Reproduction, replay and all kernel behavior remain
deterministic unless an external dependency or wall clock is deliberately
introduced. LLM generation and explanation are intentionally excluded.

This page describes local main, not unmerged work. See [WANTED.md](WANTED.md)
for the wishlist and [PROGRESS.md](../PROGRESS.md) for run evidence.

## Simulation kernel

- Stable resident IDs and deterministic seeded scheduling.
- Biological residents, engineered sophonts and autonomous Icons.
- Daily needs for hunger, fatigue, strain, sociability and thermal comfort.
- Sleep, work, rest, meals, travel, leisure, visiting and conversation.
- Utility-based plans, graph-style travel legs and stable conflict resolution.
- Paired meal and travel activities, reservations and restore-time occupancy rebuild.
- Weather seasonality, temperature, wind, fog and rain samples.
- Latitude-based sunrise, sunset, twilight and lunar phase queries (`sky.rs`).
- Semi-diurnal tide with spring and neap swing, exposed-flats flag, wind-driven wave height and sea state (`tides.rs`).
- Precipitation kind, snow depth, ground frost, humidity and visibility by elevation (`conditions.rs`).
- Window weather forecasts whose confidence fades with horizon (`forecast.rs`).
- Wind bearing and terrain sheltering or exposure by map position (`wind.rs`).
- Skill families built by the work and leisure a resident actually does, with
  self-efficacy, interest, rust and a night's settling.
- Authored leisure activities with their own venues, indoor hours and appeal to
  the body, taken up in the hours the day leaves over.
- Seasonal edible-source renewal and bounded source extraction.
- Natural fishery and forage resources routed to local meal services.
- Manufactured and recovered materials with explicit resource-origin labels.
- Edible harvest routed to authored local meal counters.
- Persistent bounded material inventory for authored nonedible resources.
- Authored room storage pantries plus backpack and bag containers with bounded item transfer and save/restore.
- Keyed resource definitions with no fixed resource-count ceiling.
- Authored multi-input workplace recipes consume stored materials and produce persistent tools.
- Recipe output capacity, daily-use reserves, tool durability and structured craft events.
- Data-driven meal varieties, carried items and household/service containers.
- Pantry, backpack and shopping-bag item transfer with capacity and ownership checks.
- Authored water and basalt maintenance demand at day boundaries.
- Large clock jumps apply crossed-day consumption and renewal in one refresh.
- Meal reserves, backup-counter fallback and supply-aware work selection.
- Each shift is spent on one authored duty of the resident's workplace (102 across 21 workplaces, `content/craft/duties/`), chosen by role, hour and a seeded roll. The duty sets shift length and strain and logs a `work/duty` event; it does not change what production yields. The preview places workers by stance (bench, desk, front, walking rounds or carrying). Limits: no counters or desks are drawn, and outdoor workplaces keep the old spot.
- Residents plan around a twice-daily wind bulletin: they skip crossings the ferry is expected to refuse and well-fed visitors head home ahead of a forecast gale (`weather/heed` event). Seed 42, 60 days: wind suspensions 594 to 365. Limits: one shared bulletin, ferries only (sea hauls, fog, rain and pastimes ignore it), nobody hears it from anyone.
- Exhausted sources and full material stores discourage work.
- Ferry capacity, directional reservation sharing, wind suspension and fog delay.
- Seeded replay, JSON save/restore and resume from trusted v3 snapshots.
- SQLite history with bounded ring content and archive transactions.
- Causal event parents, event filtering and public snapshot inspection.
- Bounded memories, observations, beliefs and trust changes.

## World and content

- Two detailed settlements: Kettle Reach and Lantern Bay, on one seeded island.
- Seeded sea stacks, skerries, and upland cinder cones with crater floors.
  Terrain also includes sea cliffs, tidal flats, and lava fields, with an
  authored airstrip and former military sites. This is one island, not an
  archipelago generator.
- Wild destinations residents can walk to for open-air hobbies.
- Keyed settlement, room, object, service and resource references.
- Keyed material-processing recipes with same-settlement inputs and workplace storage.
- Authored room membership, parents, doors, stairs, counters and public/private access.
- Household beds, dining tables and stable seat assignments.
- Staff, household, public and closed entry rules.
- Stable ordinals that preserve replay and migration behavior.
- Active saves rebuild pending actions from end times. Older development saves are unsupported.
- A third tiny settlement used as a layout and restore test.
- Synthetic rosters used for scaling and benchmark validation.
- Islands, landmarks, climate, housing, jobs and fictional 2410 context.

## Social behavior

- Directed trust, confidence, exchange and decline outcomes.
- One dated belief topic with evidence, speaker and confidence.
- Credible local closure reports, report receipt and meal rerouting.
- A reroute metric that excludes residents who would choose the backup anyway.
- Competing activity opportunities, invitations and duty/community preferences.
- Personal goals, skills and mood as descriptive or bounded utility inputs.
- Little adventures and off-work errands (beachcombing, tide pools, mending before a blow, a pot to a neighbour, a forage walk, a far lookout, barter, an evening line, a favour at the workshop, checking the moorings): one a day at most, a real walk out and back, chosen beside the pastime from free hours, hunger margin, daylight, weather, tide, distance and the resident's own liking, and settled with a seeded good or thin result. Limits: nobody goes with anyone, nothing is brought home, and no place is learned or named yet.
- Privacy between resident observations and private belief state.
- Icons service frames rather than sleeping or consuming biological meals.

## Spatial behavior

- Metres-based island coordinates and stable content room indexes.
- Manhattan and vertical route costs over explicit walk links.
- Door offsets, stair landings, room-local table aisles and bed approach paths.
- Reversible traversal and bounded in-room occupancy.
- Public, household and staff route admission checks.
- Scheduled ferry crossings between settlements.
- Shared 16-seat ferry capacity and deterministic 36-minute clear-weather crossing.
- Preview paths, positions and room occupancy derived from the kernel.
- Regional road network derived from the seed's relief: settlement road, landmark tracks, contour-following routes that merge into existing roads, graded bridges over narrow gaps, demand-weighted shortcut loops, relaxed curves, cut-off places (`Sim::network`, `sim_cli --roads`).

## Presentation

- Headless CLI reports, saves, resumes, history archives and benchmarks.
- CLI audit folding for events, failure reasons, service stock and resource flow.
- CLI chronicle: daily and weekly summaries, event search and parent-chain traces (`--chronicle`, `--search`, `--trace`).
- egui inspector for the map and selected resident details.
- Bevy 3D preview with resident following, camera controls and room inspection.
- Seeded low heath and grass patches on the landscape; fruit in the upper meadow
  follows actual berry stock, thinning with harvest and returning with regrowth.
- Paused starts, fixed-minute starts and deterministic screenshot capture.
- **Island** zooms out to the continuous 3D island; **Chart** opens the 2D map.
  The town terrain has tapered coastlines, and Kettle Reach has a detailed
  harbor, pier, and repair shed.
- **News** shows notable recent events and a census; its **Auto camera** picks
  a subject from those events. Bookmarks are session-only.
- **Follow view** opens a fixed picture-in-picture camera for the selected
  resident, not a second independently steerable view.
- Furnished homes, occupied windows and chimneys, and visible work and dining
  poses. Tools and carried meals reflect known task or inventory state. For
  an observed home meal, see the [seed-42 trace](../.agents/claude/evidence/MEAL-JOURNEY.md).
- Residents who depart on the same leg can appear side by side. This renders
  matching journeys; it does not create shared plans or group conversations.
- Talkers face each other, and idle residents can glance and breathe. These
  are visual cues, not new social decisions.
- Rain, wet ground, snow, wind-driven trees and surf, seasonal vegetation
  colors, and gulls at the landings. The gulls are ambience, not simulated residents.
- Room roofs, upper floors, cutaways, overlays and event filtering.
- A bounded latest-frame bridge that does not change kernel sequencing.
- Independent presentation projections that do not feed kernel state.

## Verification

- Locked release build and workspace test workflows.
- Seeded replay and save/resume determinism tests.
- Content validation, incompatible save rejection and restore checks.
- Dining, bed, door, stair, access and ferry capacity tests.
- Resource routing, inventory bounds and day-boundary depletion tests.
- Month and year invariant runs, replay checks and scaling benchmarks.
- Native preview screenshots for visual inspection on supported graphics hardware.

Workplace tools start in local storage. Workers can take them, return them before travel and pass them during accepted help. Exchange and handover events remain separately inspectable. Berry tools and recipes are at the upper meadow. Tool identity is by item kind and holder.

Midnight applies accumulated skill rust before actions finish, including when no resident is due at midnight.

The island map and report share town centres, annex membership and resource sites. Map marker size indicates resource activity. Regional walk times are estimates. Bedtime meal decisions include travel home and to breakfast.

Stored and carried tools use the same item stack and wear rules. The final use retires a tool. Harvest and haul use the same selection logic. The CLI, preview, inspector and doctor read live state through the kernel. Scenario edits happen before initialization.

## Changing pastimes and favors

A positive conversation with a trusted acquaintance can prompt a trial of their pastime. Social inclination and duty affect uptake. Three distinct practice days, enjoyment and trust decide whether it sticks. A stalled trial lapses after ten days at activity completion. Only uninterrupted leisure sessions at the chosen destination count. Icons can suggest activities but their schedules currently provide no leisure hours for trials. Assistance reduces existing strain by up to 60 before both spend half an hour helping. Repayment links to the first outstanding exchange when recorded. These rules are local inventions.

## Lunch away from home

Residents eat a carried meal in their current room in 25 minutes, including at an empty counter. No additional serving or dining seat is required. A traveler can unpack food from a personal bag. A counter with surplus can supply one extra serving before a weekday shift even without a bag. Bag owners can also pack at other times. The meal planner sees stock at its current counter and relies on beliefs and retries elsewhere. While a portion is in hand the planner offers no other meal, so a packed lunch never replaces a counter visit; measured on seed 42, a portion is still eaten at hunger 238 and a morning check is never reached from the bag. Sleep and rest have separate fatigue effects. Serving supply still resets daily and packaged meals do not spoil.

A person who owes someone a favor can return once to the original public meeting place to look for them. They may find the person busy or absent. The planner uses remembered locations and local access, without tracking a distant person.

## Reading connected events

The [CLI](../README.md#read-the-island) follows a person, place, activity or item name through selected events. Stories include opposing reactions, earlier disagreements, missed attempts to repay help, transmitted closure reports used in meal plans, changing interests, tool handovers, lessons and packed food eaten elsewhere. Exact IDs lead back to the event history. A decline in trust does not prove a grudge. Help about a task does not establish that the work was completed. The same tool type may represent different copies. Reports use templates and have no effect on resident knowledge.
- Hikers walk out to far landmarks (Cold Spring, Magazine Tunnels and others) along the regional trail, 55 to 107 minutes each way, and wear it as they go. Limits: only hiking goes there; no work or hauling yet; the walk is timed by distance and climb, not weather or load.
- The preview draws one continuous ground and one road style from a room to the whole island. Limits: faint grid shading on mountains at distance, decor (sheds, aprons, piers) is still hand-placed, sea hauls and the ferry still jump rather than travel over water.
- Basalt is cut at Basalt Cut: a workshop worker with a pure harvest shift walks the trail out, works at the outpost room and walks home (about 5 hours). Limits: basalt only; the worker does not carry a meal or tool, ignores weather, and the trips raise hunger checks (43 to 106 over 90 days, seed 42).
- Seafaring (first slice): South Shoals and Ribbon Beds are rooms on open water (`sea-south-shoals`, `sea-ribbon-beds`, `Portal::Sea`), joined to the nearest harbor (Reach harbor, the Bay ferry quay) by a straight water line that is checked clear of land. A boat crosses it at 200 m/min (12 km/h, +5 min in fog) and holds eight people at a time (the room's capacity). Nobody puts out when the sea over the ground is over its closing wind (`too rough to put out`, retried at the next three-hour mark); a crew already out comes home. Groundfish, shellfish and kelp are now expeditions: the cooperative, harbor and kelp-shed crews do pure harvest shifts out on the water under the same hunger and daylight gate as the basalt trips. Fishing, rowing and sailing take the venue `offshore`, so an evening pastime is an hour afloat, taken only when the sea is calm, the sail out and back fits the body's hunger and the boat is home by 21:00. Seed 42 and seed 7, 90 days: 28 and 35 residents go out; hunger checks 152 and 56 against 124 and 96 with everyone fishing from the shore, nobody over 520 hunger afloat. Subsequent vessel work gives boats individual hulls, wear and faults, and the preview draws boats on offshore legs. Limits: no owner, fuel, crew roles or skill requirement; one straight line per ground and no route round headlands; ferry crossings remain jumps; only two offshore grounds, so sea stacks and skerries are not destinations yet.
- Driftwood is gathered at Storm Cape the same way by the bay-ferry crew (authored `expedition = true`; seed 42, 90 days: hunger checks 212 to 204 on the audit's per-resident count, 100 tests and the doctor week and month pass). Spring water (Cold Spring) was tried and rejected: hunger checks 212 to 292; both together made the doctor week report an oscillating resident.
- The weather bulletin is no longer one shared belief: a resident knows the current bulletin only if they heard it, on the radio at home (75% keep it on, seeded), at the notice by the ferry quay, from a neighbour in conversation (60% chance when one has it and the other does not), or off the board at the landing place of a station reached on foot, where the keeper posts the day's weather for the relief that walks out (the lighthouse yard, `light-yard`); `weather/heard` events record the channel (`Agent.heard`, `Payload::Heard`: 0 radio, 1 quay, 2 neighbour, 3 station notice, 4 a word carried by hand from the settlement that had it; a word is told only to the resident it names, on the minute its carrier arrives where they stand). Seed 42, 60 days: wind-suspended ferry departures 365 to 490, heeded choices 563 to 471, 5,123 radio, 1,478 neighbour hearings; workspace tests and doctor pass. The station notice rests on one focused case (`cargo test --locked -j 2 -p sim_core a_walk_out_to_the_lighthouse`, debug): a Bay resident set down in the lighthouse yard logs `weather/heard` "at the station notice" with channel 3 and the current bulletin minute, and the same resident in the bay pavilion logs nothing. Limits: no garbling in the retelling, no one who deliberately ignores it, no shared-hardship bonding yet, no loudspeaker or other quay channels; no run-level count of station hearings has been measured, and the bulletin is still only priced against ferry legs, so nothing at the cape is planned by it.
- More items and crafting (content only): 8 new dishes (`beet-shellfish-pilaf`, `harbor-hotpot`, `groundfish-beet-hash`, `fisherman-skillet` at Reach; `sweet-kelp-pancakes`, `berry-glazed-kelp`, `kelp-berry-leather` at Bay; `shellfish-kelp-bake` is defined but on no menu yet) each cooked from two or three edible harvests, and 10 new harvest tools (salt skimmer, lichen scraper, driftwood wedge, jigging reel, beet spade, kelp mitts, berry picking pole, spring ladle, whelk pot, splitting wedges), each crafted at its own workplace from stored materials of the same settlement and each helping the harvest there. Limits: no new mechanics. Recipes still take resources, not other items, so there are no item-from-item combinations yet; clothing has no recipes or effect in the simulation, so no clothing was added.

- Preliminary local exchange: completed shifts earn personal units; savings modestly reduce the appeal of work. Conversational partners can barter spare carried meals or sell a spare to someone with no meal. Prices and wages are provisional; public services remain free, and there is no employer treasury or general market.

A walk for a material is told as one errand: the choice that asked for it by name, the load lifted at the room that had it, the load put in a store and a later job consuming the same material there. The request event id joins the choice, pickup and delivery; the later craft is associated by material and room. The story cannot establish whether that craft consumed the delivered kilograms or depended on the walk.
- Two more settlements. Storm Cape Light is a lighthouse station of five (head keeper, lamp keeper, signal engineer, storekeeper, cook) at the cape, reached from Lantern Bay by a 9 km trail laid on the road network (about two hours each way); it has a mess, store, tower, fog signal house and two homes, and annexes Storm Cape, so the driftwood trip now ends at the station. Kittiwake Island is a hamlet of ten (boat shed, smokehouse, weather hut, store, hall, three cottages) in open sea south of Lantern Bay on its own ferry leg (24 minutes, 8 seats, the bay ferry's wind and fog limits). Their people work, eat, sleep and visit Lantern Bay, and the preview draws both. Limits: local inventions, plain English names; no harvests, recipes or tools of their own; the island is a flat pad of ground with a coast blended into the sea, not a modelled island with relief; Bay residents can visit Kittiwake; the ferry is still a jump, not a leg over water.
- A station that runs out asks the island for a spare, and one of its keepers walks for it. The lamp and the fog signal duties name the part they cannot be done without (`Duty.needs`, authored on the two lighthouse duties); a shift spent on such a duty where the station's own shelf has none is spent in the dark: the minutes are the body's own, no skill is earned, and the island logs `work/dark` (`stats.dark`). The midnight count writes one line in the order book (`State.orders`) naming the part, the depot and the station, and the keeper posted there is offered the walk on the work clock: out to the Lantern Bay ferry depot along the same trail every other trip uses, the depot's own stock spoken for the order the minute they set out, the part lifted at the cabinet, and the same walk walked back with it in hand. Typed `supply/ask|reserve|lift|deliver|defer` events carry the order id and the choice that asked for it, so a chronicle can join ask to carrier to arrival. Seed 42, 30 days: the light's shelf is found out at m1440, keeper 76 is made the carrier at m1942 (the bay's cabinet falls from 1 lamp to 0), lifts at m2075 and puts it on the station's shelf at m2208 (the station's shelf rises 0 to 1, once); 4 shifts were spent in the dark before it landed, and the bay's own shop had made itself another lamp by the end of the month (`supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape`). Limits: one part, one station, one depot and one delivery per order, and no order is written while one for that part and station already stands open; no returns, no scheduled resupply and no general logistics; nothing is asked of a place across the water; the walk ignores weather; other duties name no parts. The same shift is also the look taken at the part: a shift spent on a duty a part is named for tells `work/seen` with the condition that part is actually in on the station's own shelf (`Payload::Seen` carries the duty, part, room and container ids and the uses left of the uses it was made with). Seed 42: keeper 74 on the tower's own lamp duty at m445 tells "150 of 200 uses left" for a lamp its shifts have worked to 150 (`supply::tests::the_lamp_the_keeper_looks_at_is_the_one_on_the_station_shelf`, debug). Limits: it is an observation only - nothing is asked, carried, mended or replaced because of it, the shift wears the part by the one use it always wore, and a station out of the part is told as it was, `work/dark`.
- A station order is one part in one holder, and a station asks again when its spare is used up. The part leaves the depot's cabinet the minute a keeper commits to the walk and is given up only on the minute a valid transfer puts it in an empty slot of a storage container standing in the room that asked: a keeper turned aside on the cape road gives the spoken-for lamp back to the depot's cabinet, a depot that has made another lamp in the meantime has no free slot so the order keeps the lamp it was given, and a station whose shelf already holds a lamp is not written over - the carried lamp stays in the hands that lifted it and the order stays open. The walk is walked, not teleported (every leg timed, no ferry and no boat between the depot and the cape), and a keeper who arrives to that full shelf is put back on the clock the same minute (`start(Wait, 5)`): the lamp they cannot put down costs them the minute of setting it down, not the rest of their day, and once the station's own lamp wears out the same walk walks again and the order that opened is the one that closes. A filled line stays in the book as history and never blocks a later ask, so the tower's spent lamp is asked for a second time. Measured on seed 42, 30 days: asked m1440, landed m2208, asked again m2880, with 2 asks, 2 lines and 2 deliveries; a second lamp is walked over only once the depot has made one (`supply::tests::a_light_that_runs_out_again_is_asked_for_again`, `...a_keeper_turned_aside_gives_the_depot_lamp_back`, `...a_depot_with_no_room_for_it_keeps_the_lamp_in_the_order`, `...a_station_shelf_that_is_full_keeps_the_lamp_in_hand`). Limits: a part with nowhere to be put down is held by the order, not set down on the step; no scheduled resupply and no general logistics (the way home is the walk a station order already walks, below).
- A report travels on the walk it belongs to. The look the keeper's own shift took at the station's lamp (`work/seen`) is written into the order's carried record on the minute the lamp is put on the station's shelf, walks home over the cape in the keeper's keeping (`CarriedPart.report`, a `state::Seen` copy of the keeper's own telling), and is told on the one minute the keeper walks in at the depot, to the one resident standing in that room: that resident gains the observation (the telling's own event id in `Agent.observations`, its detail in `Agent.memories`) and the telling is logged as `work/seen` at the depot, caused by the keeper's look. Nobody is told on the road and nobody is told before the keeper is standing there; a depot with nobody in it is told nothing, and the report stays in the keeper's keeping until somebody is. Seed 42: keeper 74 (Ned Crane) looked at m445 (look #1493), wrote it at the light m822 and told it at the ferry depot m1034 to resident 42 - "signal lamp at the Lighthouse tower on the Spare gear shelf: 150 of 200 uses left, told at the Ferry by keeper Ned Crane". One focused case (`supply::tests::the_depot_hears_the_keeper_s_look_on_the_minute_the_keeper_walks_in`, debug): the depot resident's knowledge is identical at the set-out, on the minute the report is written at the station and on the minute before the keeper walks in, and grows by exactly one observation and one memory on the arrival minute; the payload told at the depot carries the wear read off the station's own shelf, and the keeper and that resident share no conversation event in the run. Limits: the report is the keeper's own look at the part the walk is for - nothing is invented for the sake of a walk, and a keeper who never looked at the lamp carries nothing to tell; one recipient, chosen in content order from the people standing in the depot; no garbling, no refusal and no reply; no conversation, notice, radio or bulletin carries it; and nothing the depot learns makes the island do anything - no order, walk, mending or worked hour follows from it.
- The walk back carries the worked-down part home. A station keeps its part until a replacement comes over the cape, and the hands that bring the fresh one take the worked-down one - a part with a quarter of its made uses left (`worn_part`) - off the station's shelf the same minute the fresh one is put on it, and carry it back on the walk the order already walks (`carry_home` offers the same plan, walked the other way). It is handed into the depot's own bin for spent parts (`bay-ferry-spent-bin`, a storage container of the ferry depot that is not the cabinet spares are counted on), told as `supply/returned` with the order id, and counted once in `stats.returned`; a part only spoken for at the depot is never one of these (`CarriedPart.home`), and the island's whole-part stock is untouched by the trip - `part_fits` will not lay a serviceable part among spent ones. Measured on seed 42 (`supply::tests::the_worn_lamp_walks_home_with_the_keeper_that_brought_the_new_one`, debug): a lamp worked to 50 of its 200 uses is taken up at the light's own shelf, the fresh one lands in its place so the station keeps one lamp, whole, and keeper 77 walks the worn one into the bay depot, whose cabinet holds 0 lamps the minute the walk starts and 0 the minute it is handed in, with every lamp the island owns still accounted for. Limits: one part, one way home, and only on a walk the island already walks; the bin has one slot per part, so a second spent lamp of the kind has nowhere to go and stays in the keeper's hands; nothing mends a spent lamp yet, so a part in the bin is out of the island's serviceable stock for good; a station that had no part of its own sends nothing home.
- The same run is walked to a second working place. The repair shop in Lantern Bay keeps a spare of the island's one part on its own tool cabinet (`bay-forge-cabinet`, authored stock the shop opens with, seeded in `bootstrap.rs`) and works it on the shift that fits a replacement piece (`bay-forge-fit`, authored `needs = "signal-lamp"`); a shop that has worked its spare out is written into the same book, asked of the same depot, and served by one of its own people on the same walked plan. Nothing is invented for the shop: no second depot, transport, book or inventory - the shop's spare is a slot in a container the island already counts, and the walk is a town walk, ferry-free and boat-free leg by leg. The destinations are read out of content (`supply_runs`: the cape station's authored store shelf, then the authored shop's own cabinet), the ask is written across all of them by the one midnight count, a resident is offered the run of the place they are posted to (`supply_at`), and a shift is kept by the shelf of its own settlement (`duty_need`), so the tower's lamp shift is kept by the station's store shelf as the shop's bench shift is kept by the shop's cabinet. Measured on seed 42 (`supply::tests::the_shop_that_runs_out_of_its_spare_is_walked_one`, debug): the shop's cabinet reads 0 spares on every minute of the 8-minute walk and 1 on the minute the carrier walks in, with the depot's cabinet one lamp down from the minute the walk is spoken for and no lamp back on it - "signal lamp: carried from the Ferry to the Forge, 1 on the Forge tool cabinet". Limits: one part, one depot, one delivery per order, and one shop; a shop is served by the depot of its own town, so a place with no depot of its own is served only on the cape road; the walk ignores weather, as the supply walk always has; nothing is asked of anywhere the ferry goes out to.
- A workshop answers a worked-out core carried into it with the whole spare lying on its own cabinet. The hands that walk into a shop the depot keeps supplied, carrying a part of the shop's own kind worked down to a quarter of its uses or less, are answered on the one minute they walk in: the shop's whole spare comes off its cabinet into those hands and the core is hung in the slot the spare left, by the one transfer a part is always moved by (`give_part_in`, `part_fits`), each part keeping the wear it came with. Told once as `supply/swap` (`Supply::Swapped`, `stats.swapped`), on the order book's no line at all: the swap is asked for by nobody, so nothing is paid, priced or ordered for it. Measured on seed 42 (`supply::tests::the_worn_core_carried_into_the_shop_is_swapped_for_its_spare`, debug): keeper 42 walks into the Forge at m4 carrying a lamp worn to 40 of its 200 uses, and the cabinet reads `(1, 200)` in the hands `(1, 40)` on every minute of the walk and `(1, 40)` on the cabinet with `(1, 200)` in the hands on m4, with the island's 3 lamps all still accounted for and the shop's own shifts working the core it was given down to 38 uses by m1440. Limits: one workshop, one part, one swap per arrival, and no barter, price, mending or salvage in it; a shop whose own spare is worked out has nothing to give, a cabinet with no free slot gets its spare back on the same minute it gave it up, and a resident who walks in with a whole part keeps it. The island rarely arranges the meeting on its own - a seed-7 fortnight of the whole island produced 0 swaps, because a worked-out part in the hands that walk into a workshop is a coincidence; the rule is landed, the opportunity is not scheduled.
- A word travels on the walk it was given on. A resident standing in the depot's room on the minute the station's part is lifted there leaves the day's weather with the hands walking out of it - named for the one keeper who keeps the very shelf that part is for, and carrying no more than the news the speaker has actually heard (`Agent.word`, a `state::Word` naming the speaker, the addressee, the room it was spoken in and the bulletin it carries) - and that keeper hears it on the one minute the carrier walks into their room: `Agent.heard` moves to the bulletin the speaker had, the telling lands in `Agent.memories` and `Agent.observations`, and it is heard as news is always heard here (`weather/heard`, `Payload::Heard` channel 4, "carried by hand from over the water"), told once as `word/carried` (`Payload::Word`, `stats.words`) with the `word/spoke` telling that gave it in charge as its cause. Nobody is told on the road and nobody but the person it is named for is told by it at all: keepers go on reading the station's own board and taking the weather from each other, and the word itself reaches exactly one pair of ears. Measured on seed 42 (`supply::tests::the_keeper_a_word_is_named_for_hears_it_on_the_minute_the_carrier_walks_in`, debug): resident 42 (Pia Vale) spoke the word at the ferry depot m1993, keeper 74 (Ned Crane) carried it over the cape and back, and keeper 77 (Rafe Oyelaran) heard it m2126 in the provision store - "the day's weather told to Rafe Oyelaran as Pia Vale gave it, carried from the Ferry by Ned Crane" - with the storekeeper's knowledge identical on every minute of the walked trip and one observation and one memory larger on the arrival minute, and the keeper standing in the same room told nothing by it. Limits: one word per walk and one addressee; the word is the weather the speaker holds, not news composed for a walk; it is told only where its addressee is standing when the carrier arrives, and stays in the carrier's keeping where they are not; the island rarely arranges the meeting on its own - a seed-7 fortnight of the whole island produced 0 carried words; and there is no post here - no box, no round, no routing, no reader: a word is a thing in a resident's keeping, and a word unsaid is a word kept.
