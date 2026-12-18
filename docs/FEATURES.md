# Implemented features

This page follows the features on local main. See [WORLD.md](WORLD.md) for setting and local inventions, [WANTED.md](WANTED.md) for proposed work, and [PROGRESS.md](../PROGRESS.md) for past runs.

## Simulation kernel

- Stable resident IDs and deterministic seeded scheduling.
- Biological residents, engineered sophonts and autonomous Icons.
- Daily needs for hunger, fatigue, strain, sociability and thermal comfort.
- Sleep, work, rest, meals, travel, leisure, visiting and conversation.
- Utility-based plans, graph-style travel legs and stable conflict resolution.
- Paired meal and travel activities, reservations and restore-time occupancy rebuild.
- A resident at the Lantern Bay depot can send a physical postcard with a different
  resident already carrying a station part to Storm Cape Light. The carrier keeps
  the card until they arrive at the station store with the named keeper present and
  awake. The delivery event identifies the sender, carrier, keeper and card serial.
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
- Residents who know the current wind bulletin can change their plans before a ferry crossing or an offshore outing. The `weather/heed` event records a choice changed by the forecast.
- Exhausted sources and full material stores discourage work.
- Ferry capacity, directional reservation sharing, wind suspension and fog delay.
- Seeded replay, JSON save/restore and resume from trusted v3 snapshots.
- SQLite history with bounded ring content and archive transactions.
- Causal event parents, event filtering and public snapshot inspection.
- Bounded memories, observations, beliefs and trust changes.

## World and content

- Kettle Reach and Lantern Bay are the two main settlements. Storm Cape Light is reached by trail from Lantern Bay, and Kittiwake Island by its own ferry.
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
- Social life ([SOCIAL.md](SOCIAL.md)): sharp words or a favor left a week unreturned can end in a falling-out; each side keeps its own version of who was in the wrong, avoids the other until they have cooled (by `community`), and a conscientious or forgiving side seeks them out first to make amends. Friendships form between those who trust and meet often and are sought out. News of what happened (help, gifts, friendships, quarrels) is held privately, passed on in conversation by the sociable, believed by the trusting, shifts opinion of the people in it, and can be retold with the blame turned round. A friend of both can urge a quarrel mended. Limits: only conversation and unpaid favors start quarrels; nothing sends anyone to visit a friend; circles are observer-side only. Seed 42, 30 days: 77 falling-outs, 38 made up, 27 new friendships, about 1,270 tellings.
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
- Ferry seats are shared in both directions. The Bay crossing has 16 seats and takes 36 minutes in clear weather. Kittiwake has eight seats and takes 24 minutes. See [map and movement](SPATIAL_MODEL.md).
- Preview paths, positions and room occupancy derived from the kernel.
- Regional road network derived from the seed's relief: settlement road, landmark tracks, contour-following routes that merge into existing roads, graded bridges over narrow gaps, demand-weighted shortcut loops, relaxed curves, cut-off places (`Sim::network`, `sim_cli --roads`).

## Presentation

- Headless CLI reports, saves, resumes, history archives and benchmarks.
- CLI audit folding for events, failure reasons, service stock and resource flow.
- CLI chronicle: daily and weekly summaries, event search and parent-chain traces (`--chronicle`, `--search`, `--trace`).
- Follow a resident (`--follow "Ada Cho"`, with `--days N`): read one resident's days as a narrative: each choice with the need behind it and what counted for or against it, the walk there, who they met, what went wrong, and where they stand now (needs, held intention, closest ties). Repeated choices collapse into one line. Add `--stories`, `--logbook` or `--social` to use the name as a filter instead.
- Storms in `--stories`: each storm or cold snap is one "Storms" line, from the forecast (who brought word, how many made ready) through the onset (start time, force, how many it laid low, who took whom in) to its end (the first aftermath logged once the spell had actually ended, and who helped clear up), closing with how many island-history moments the spell's events left and the first of them. Storm lines are printed outside the `--limit` page so a busy week does not crowd them out. Limits: the aftermath the kernel sometimes logs at a dawn while the spell is still blowing is not told as its end; road and harvest damage counts live only in event wording and are not told.
- Island logbook (`--logbook`): see voyages and catches, boat repairs, changed plans after weather bulletins, goods and exchanges, and off-duty errands. Filter by name with `--follow` and open event numbers with `--trace`. Entries cover the observed interval and name catches only when the harvested resource was recorded.
- egui inspector for the map and selected resident details.
- **Why** in the preview inspector: the selected resident's last decision in words, with the options it beat and by how much, the need behind it, the next queued plan, and a "Changed plans" line when the wind bulletin talked them out of something. A gold caption under the selected resident shows the choice. The kernel keeps the four closest options (`Agent::weighed`) and the bulletin's put-off option (`Agent::gave_way`) at each decision; nothing reads them back into planning. Evidence: [why readout](visual/why-readout/README.md). Limits: the need shown is current, not as it stood at the decision; workshop and queued plans keep the previous explanation; only the bulletin is named as a reason to change plans (illness and closures are not).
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
  an observed home meal, see the [seed-42 trace](investigations/meal-journey/MEAL-JOURNEY.md).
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
- World-invariant audit (`sim_core/src/invariants.rs`): `Sim::audit()` returns every broken structural invariant as a `Violation` (families Reference, Placement, Occupancy, Stock, Claim, Resume) instead of panicking; debug builds run it once per simulated day into `Sim::violations()`, `Sim::check()` is its asserting form, and `sim_doctor` lists violations under `invariants` and exits 3 on any. Limits: stackable goods are bounds-checked, not conserved across the whole island; beds and workstations carry no explicit claim to audit; `audit_resume` compares an in-memory restore, the serialized round trip stays in `sim_doctor`.
- Native preview screenshots for visual inspection on supported graphics hardware.

Workplace tools start in local storage. Workers can take them, return them before travel and pass them during accepted help. Exchange and handover events remain separately inspectable. Berry tools and recipes are at the upper meadow. Tool identity is by item kind and holder.

Midnight applies accumulated skill rust before actions finish, including when no resident is due at midnight.

The day turns at minute `day * 1440` exactly: `Sim::advance` stops the clock at each midnight to run the daily systems (street weather, storms, supplies, skills, loans, orders, community, ecology), so their events carry the midnight minute and a run ends in the same state however it is cut into `advance` calls. Before this the daily systems ran at the first minute a resident came due after midnight, or at the caller's `end` when that fell on midnight, so a chunked (audited, previewed) run and an unbroken run disagreed on event times and on deadlines reckoned from the clock (storm illness, order `asked`, overdue loans).

The island map and report share town centres, annex membership and resource sites. Map marker size indicates resource activity. Regional walk times are estimates. Bedtime meal decisions include travel home and to breakfast.

Stored and carried tools use the same item stack and wear rules. The final use retires a tool. Harvest and haul use the same selection logic. The CLI, preview, inspector and doctor read live state through the kernel. Scenario edits happen before initialization.

The doctor bounds hunger over long runs. For each resident it reports peak hunger, the number of samples above the kernel's 430 threshold, and hungry mornings (the time between waking and the first meal). Mornings are bucketed near, middle or far by the kernel's own walk estimate from home to the nearest counter (`Sim::walk_estimate`, read-only). The report states pass or fail for a maximum peak and for the maximum share of hungry mornings, overall and for far homes. Limits: the result is sampled on the doctor's grid, the default bounds are a first yardstick rather than tuned values, and the buckets are the village's own thirds. See [DOCTOR.md](DOCTOR.md#hunger-at-year-scale).

## Changing pastimes and favors

A positive conversation with a trusted acquaintance can prompt a trial of their pastime. Social inclination and duty affect uptake. Three distinct practice days, enjoyment and trust decide whether it sticks. A stalled trial lapses after ten days at activity completion. Only uninterrupted leisure sessions at the chosen destination count. Icons can suggest activities but their schedules currently provide no leisure hours for trials. Assistance reduces existing strain by up to 60 before both spend half an hour helping. Repayment links to the first outstanding exchange when recorded. These rules are local inventions.

## Lunch away from home

Residents eat a carried meal in their current room in 25 minutes, including at an empty counter. No additional serving or dining seat is required. A traveler can unpack food from a personal bag. A counter with surplus can supply one extra serving before a weekday shift even without a bag. Bag owners can also pack at other times. The meal planner sees stock at its current counter and relies on beliefs and retries elsewhere. While a portion is in hand the planner offers no other meal, so a packed lunch never replaces a counter visit; measured on seed 42, a portion is still eaten at hunger 238 and a morning check is never reached from the bag. At bedtime, a counter meal that would cover the overnight deficit gets the same priority boost as a due packed meal. Sleep and rest have separate fatigue effects. Serving supply still resets daily and packaged meals do not spoil.

A person who owes someone a favor can return once to the original public meeting place to look for them. They may find the person busy or absent. The planner uses the remembered location and estimates an arrival within an hour of the original encounter's clock time. It checks availability on arrival.

## Reading connected events

The chronicle can follow an accepted favor to a later decision to walk back for the helper. The decision names the accepted exchange by event ID. The story cites both events and names where the favor took place and where the resident decided to set out. A separate event records the outcome of the visit.

The [CLI](../README.md#read-the-island) follows a person, place, activity or item name through selected events. Stories include opposing reactions, earlier disagreements, missed attempts to repay help, transmitted closure reports used in meal plans, changing interests, tool handovers, lessons and packed food eaten elsewhere. Exact IDs lead back to the event history. A decline in trust does not prove a grudge. Help about a task does not establish that the work was completed. The same tool type may represent different copies. Reports use templates and have no effect on resident knowledge.
- Hikers walk out to far landmarks (Cold Spring, Magazine Tunnels and others) along the regional trail, 55 to 107 minutes each way, and wear it as they go. Limits: only hiking goes there; no work or hauling yet; the walk is timed by distance and climb, not weather or load.
- The preview draws one continuous ground and one road style from a room to the whole island. Limits: faint grid shading on mountains at distance, decor (sheds, aprons, piers) is still hand-placed, sea hauls and the ferry still jump rather than travel over water.
- Basalt is cut at Basalt Cut: a workshop worker with a pure harvest shift walks the trail out, works at the outpost room and walks home (about 5 hours). Limits: basalt only; the worker does not carry a meal or tool, ignores weather, and the trips raise hunger checks (43 to 106 over 90 days, seed 42).
- Seafaring (first slice): South Shoals and Ribbon Beds are rooms on open water (`sea-south-shoals`, `sea-ribbon-beds`, `Portal::Sea`), joined to the nearest harbor (Reach harbor, the Bay ferry quay) by a straight water line that is checked clear of land. A boat crosses it at 200 m/min (12 km/h, +5 min in fog) and holds eight people at a time (the room's capacity). Nobody puts out when the sea over the ground is over its closing wind (`too rough to put out`, retried at the next three-hour mark); a crew already out comes home. Groundfish, shellfish and kelp are now expeditions: the cooperative, harbor and kelp-shed crews do pure harvest shifts out on the water under the same hunger and daylight gate as the basalt trips. Fishing, rowing and sailing take the venue `offshore`, so an evening pastime is an hour afloat, taken only when the sea is calm, the sail out and back fits the body's hunger and the boat is home by 21:00. Seed 42 and seed 7, 90 days: 28 and 35 residents go out; hunger checks 152 and 56 against 124 and 96 with everyone fishing from the shore, nobody over 520 hunger afloat. Subsequent vessel work gives boats individual hulls, wear and faults, and the preview draws boats on offshore legs. Limits: no owner, fuel, crew roles or skill requirement; one straight line per ground and no route round headlands; ferry crossings remain jumps; only two offshore grounds, so sea stacks and skerries are not destinations yet.
- Ecology and harvests: only sea and shore food follows the wild stocks (`ecology::SEAFOOD`): a groundfish catch scales with the fish shoals and a shellfish gather with the shellfish (each 40..120% of a good year), and only those catches count toward what thins the stocks next day. Kelp, berries, sea beet, gardens and the bakery are unaffected. Limits: the catch still thins shoals and shellfish together; kelp has no living stock of its own.
- Scarcity restraint: the `Restraint` bias ("scarcity" on a reason) weighs each stock on its own. Below 70% of a good year, a shift whose workplace harvests that stock (fishing on thin shoals, shore gathering on thin shellfish) loses 2 points per 5% short, and talk for company gains 1 point per 5% short of the scarcest stock. Other work, gardens and berries included, is not touched. Limit: restraint works only through the resident's own job, not through errands or hobbies.
- Driftwood is gathered at Storm Cape the same way by the bay-ferry crew (authored `expedition = true`; seed 42, 90 days: hunger checks 212 to 204 on the audit's per-resident count, 100 tests and the doctor week and month pass). Spring water (Cold Spring) was tried and rejected: hunger checks 212 to 292; both together made the doctor week report an oscillating resident.
- Residents can hear the current bulletin on the radio, at the ferry notice, from a neighbour, or at the lighthouse yard. `weather/heard` records the channel. The station test in `forecast.rs` follows a Bay resident who learns the current bulletin on arrival at the lighthouse yard.
- Residents turned back at the same ferry quay by wind in the same three-hour block bond (`social/stranded`, `Payload::Stranded`): trust +2 each way, +3 when neither had heard the bulletin, a shared memory each. Seed 42, 60 days: 427 turn-backs, 929 bonding pairs. Limits: only ferry wind refusals count (not sea hauls, fog or a cold walk), the trust gain is flat, and no one reacts to who was warned and went anyway.
- A resident who has heard the current bulletin does not put out to sea (pastime outings or sea-resource shifts) when it expects wind above the boats' limit at any time on the round trip; residents who have not heard it still go by the sky. Test `forecast::a_bulletin_that_expects_high_seas_keeps_only_those_who_heard_it_ashore`. Limits: wind only. A 6 km/h earlier margin pushed Lantern Bay to 61 unmet meals in the doctor month (bound 60), so the limit is the boat limit itself; the effect on sea work over a season is unmeasured.
- Errands can bring home finds: beachcombing, tide pools, forage walks and the far lookout may end with a keepsake (glass float, driftwood burl, urchin test, chiton plate, ptarmigan feather, agate pebble, whale vertebra) logged as `Payload::Find`, which a resident may later give to a friend as a `Payload::Gift` whose causes lead back to the find. Test `errands::a_find_is_kept_then_given_to_a_friend_and_traced_back`. A gift warms both bonds (trust +2 giver, +4 receiver) and lifts both moods, and both remember it. Limits: keepsakes have no use beyond being given; only one kind is held at a time per giver per receiver.
- Bulletin news drifts and some ignore it: a resident who hears the bulletin from a neighbour believes a wind off by up to 8 km/h more than the teller (`Agent.wind_slip`, logged on `weather/heard`), radio and notices are exact, and about one resident in ten (seeded, `ignores_bulletin`) never plans by it. Test `forecast::a_retold_bulletin_drifts_and_some_residents_ignore_it`. Limits: wind only; ignorers are fixed per seed, not a personality trait yet.
- Road wear turns into repair: a civic road section gains wear from each day's passes (1 point per 30 passes on a dry day, more in rain, at most 20 a day) plus storms. When it first crosses 40% (`ROAD_WORN`) a `roads/worn` event names the section (by the door it leads to), its passes and wear, and the town's mending bench (basalt at the Reach workshop, reclaimed steel at the Bay forge). The bench's next shift patches the worst worn section before any crafting, spending 2 kg from the store (or from the pile awaiting haul) for 50 wear; the `roads/repair` event names the worker, workplace, day and time of the shift, material and kg, and has the worn report as its parent. Worn road work keeps the worker at the bench instead of a field trip and adds to the shift's appeal. Tests `walk::roads::tests::roads_*`. Limits: only towns with a basalt or steel bench mend roads; one patch per shift; the preview still shades wear at 55%.
- Walking is slower in bad weather: gale 50+ km/h +25%, 35+ +10%, rain +10%, fog +10%, frost +10% (`actions.rs::weather_drag`), applied to street and trail legs at planning time. Limits: not applied to ferry or sea legs (they have their own limits), and not to a leg already under way.
- Lunch is a habit of the person: by a seeded draw about 55% of residents wrap a portion at the counter as before, 30% always buy where they are and never wrap one, and 15% wrap a portion only every other day (`actions.rs::lunch_habit`, `LunchHabit`). Test `lunch_tests::residents_differ_in_how_they_take_lunch_and_buyers_never_wrap_a_portion`. Limits: habits are not yet shaped by money, the shop or the weather, and are not shown in the inspector.
- The chronicle tells keepsakes and shared strandings (`stories.rs`): a find opens a story, a gift continues it along the kernel's cause links ("Lena Pask found the ptarmigan feather on day 12, at Kittiwake landing... On day 13 ... gave it to Teddy Quill. Both trusted the other a little more for it."), and residents turned back together are told as "Stranded together" with who had the warning. Test `the_chronicle_tells_a_find_a_gift_and_a_shared_turning_back`.
- Crews turned back from a slip by rough water bond like ferry passengers (`share_hardship` on `too rough to put out`). Test `crews_turned_back_from_the_slip_by_rough_water_bond_too`.
- A lit lighthouse shortens ferry fog delays: while the station shelf holds a signal lamp (`supply.rs::lighthouse_lit`), the ferry's fog delay is halved; a station that has run out of lamps pays the whole delay until the keeper carries one over the cape. Test `supply::a_lit_lighthouse_halves_the_fog_delay_on_the_ferry`.
- Community life (`community.rs`, daily at midnight; tests in that file): **weather moods** (a bright still day lifts everyone by 4-8 mood points, a wet gale or fog drags them down, each resident by their own keenness); **birthdays** (seeded day of year; closest friends (trust 10+, up to eight) are glad, and the closest with a spare keepsake gives it; chronicle "Birthdays"); **feast evenings** on days 172, 266 and 355 (Midsummer feast, Harvest supper, Midwinter lantern night): free residents gather at their town's hall 17:00-21:00, meet up to six others (trust +1, familiar +1 each) and sometimes exchange keepsakes (chronicle "Feasts" counts the attendance); **colds** (seeded chance rising with exposure, catching round a household at 25% a day and a workplace at 4%, one to two days indoors with plans scored for rest and sleep; "Colds" in the chronicle names who they caught it from); **neighbour care** (a bonded friend in the same town leaves a carried meal, or a keepsake if none, and both bonds warm); **recovery** (event and a lift); **first autumn gale and first summer fog** each year as world news remembered by all; **crew pride** (a kept lamp shift +4 mood, a dark one -6); **keepsakes at home** (resting at home lifts mood 2 per keepsake held, up to 3); **moonlit evenings** (outdoor pastimes appeal +12 on still bright evenings under a >80% moon); **storm nights** (wind 45+ km/h at dusk pulls residents to the town hall); **tales** (talking, a resident may mention an errand keepsake and the other's interest in that kind of outing rises by 40, `social/tale`). Measured: seed 42 monthly doctor entropy median moved 0.76 to 0.78, so its bound is 0.77 +/- 0.02. Limits: no snow in this climate, so no first snow; colds do not yet cost production or ferry crossings beyond the missed shifts; festivals are fixed days not a calendar of the town's own; obligations from gifts were tried and dropped because the favor reconciliation test counts `owed` against accepted exchanges.
- More items and crafting (content only): 8 new dishes (`beet-shellfish-pilaf`, `harbor-hotpot`, `groundfish-beet-hash`, `fisherman-skillet` at Reach; `sweet-kelp-pancakes`, `berry-glazed-kelp`, `kelp-berry-leather` at Bay; `shellfish-kelp-bake` is defined but on no menu yet) each cooked from two or three edible harvests, and 10 new harvest tools (salt skimmer, lichen scraper, driftwood wedge, jigging reel, beet spade, kelp mitts, berry picking pole, spring ladle, whelk pot, splitting wedges), each crafted at its own workplace from stored materials of the same settlement and each helping the harvest there. Limits: no new mechanics. Recipes still take resources, not other items, so there are no item-from-item combinations yet; clothing has no recipes or effect in the simulation, so no clothing was added.

- Preliminary local exchange: completed shifts earn personal units; savings modestly reduce the appeal of work. Conversational partners can barter spare carried meals or sell a spare to someone with no meal. Prices and wages are provisional; public services remain free, and there is no employer treasury or general market.

A walk for a material is told as one errand: the choice that asked for it by name, the load lifted at the room that had it, the load put in a store and a later job consuming the same material there. The request event id joins the choice, pickup and delivery; the later craft is associated by material and room. The story cannot establish whether that craft consumed the delivered kilograms or depended on the walk.
- Two more settlements. Storm Cape Light is a lighthouse station of five (head keeper, lamp keeper, signal engineer, storekeeper, cook) at the cape, reached from Lantern Bay by a 9 km trail laid on the road network (about two hours each way); it has a mess, store, tower, fog signal house and two homes, and annexes Storm Cape, so the driftwood trip now ends at the station. Kittiwake Island is a hamlet of ten (boat shed, smokehouse, weather hut, store, hall, three cottages) in open sea south of Lantern Bay on its own ferry leg (24 minutes, 8 seats, a 48 km/h wind limit and a 15-minute authored fog delay). Their people work, eat, sleep and visit Lantern Bay, and the preview draws both. Limits: local inventions, plain English names; no harvests, recipes or tools of their own; the island is a flat pad of ground with a coast blended into the sea, not a modelled island with relief; Bay residents can visit Kittiwake; the ferry is still a jump, not a leg over water.
- A station that runs out asks the island for a spare, and one of its keepers walks for it. The lamp and the fog signal duties name the part they cannot be done without (`Duty.needs`, authored on the two lighthouse duties); a shift spent on such a duty where the station's own shelf has none is spent in the dark: the minutes are the body's own, no skill is earned, and the island logs `work/dark` (`stats.dark`). The midnight count writes one line in the order book (`State.orders`) naming the part, the depot and the station, and the keeper posted there is offered the walk on the work clock: out to the Lantern Bay ferry depot along the same trail every other trip uses, the depot's own stock spoken for the order the minute they set out, the part lifted at the cabinet, and the same walk walked back with it in hand. Typed `supply/ask|reserve|lift|deliver|defer` events carry the order id and the choice that asked for it, so a chronicle can join ask to carrier to arrival. Seed 42, 30 days: the light's shelf is found out at m1440, keeper 76 is made the carrier at m1942 (the bay's cabinet falls from 1 lamp to 0), lifts at m2075 and puts it on the station's shelf at m2208 (the station's shelf rises 0 to 1, once); 4 shifts were spent in the dark before it landed, and the bay's own shop had made itself another lamp by the end of the month (`supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape`). The walk's last minute belongs to the keeper: the arriving plan is the one hand that fills the shelf, and the keeper is put straight back on the island's clock for the standing pause it costs when a plan comes apart (`actions.rs::FAIL_PAUSE`, the same pause a failed plan already costs) - so a station shelf that is already full keeps its keeper walking: the carried lamp stays in their hands, the deferral is told as `supply/defer`, the order stands open, and the same walk closes the order that first arrival opened. Measured on the walked road (`supply::tests::a_station_shelf_that_is_full_keeps_the_lamp_in_hand`): every leg from the depot to the light ferry-free and boat-free, the keeper `Travel` on every minute of it, the arrival minute telling `defer` with the keeper still scheduled, and the order closed with one lamp whole on the station's shelf. Limits: one part, one station, one depot and one delivery per order, and no order is written while one for that part and station already stands open; no returns, no scheduled resupply and no general logistics; nothing is asked of a place across the water; the walk ignores weather; other duties name no parts.
- A station order is one part in one holder, and a station asks again when its spare is used up. The part leaves the depot's cabinet the minute a keeper commits to the walk and is given up only on the minute a valid transfer puts it in an empty slot of a storage container standing in the room that asked: a keeper turned aside on the cape road gives the spoken-for lamp back to the depot's cabinet, a depot that has made another lamp in the meantime has no free slot so the order keeps the lamp it was given, and a station whose shelf already holds a lamp is not written over - the carried lamp stays in the hands that lifted it and the order stays open. A filled line stays in the book as history and never blocks a later ask, so the tower's spent lamp is asked for a second time. Measured on seed 42, 30 days: asked m1440, landed m2208, asked again m2880, with 2 asks, 2 lines and 2 deliveries; a second lamp is walked over only once the depot has made one (`supply::tests::a_light_that_runs_out_again_is_asked_for_again`, `...a_keeper_turned_aside_gives_the_depot_lamp_back`, `...a_depot_with_no_room_for_it_keeps_the_lamp_in_the_order`, `...a_station_shelf_that_is_full_keeps_the_lamp_in_hand`). Limits: a part with nowhere to be put down is held by the order, not set down on the step; no returns, no scheduled resupply and no general logistics.
- Place standings and nicknames follow what lately happened (`history.rs`). Each place keeps a fading count of its recent marks (`PlaceMemory.recent`: one per kind of thing per day, halving every three days). Standing is the balance of recent good against recent bad on a scale of -24 to 24, damped where little happens, so a busy place no longer climbs just by being busy: -14 and under reads ill-starred, to -6 uneasy, to 5 ordinary, to 13 well-liked, above that beloved. Quarrels, feuds and strandings count in full; routine trouble (refusals, mishaps, weather, breakages) is capped and can make a place uneasy but never ill-starred. A nickname needs a well-established recent trait, is dropped when that trait fades or is outweighed two to one, and is replaced when another trait is established; `History.namings` records each change and `island_chronicle` prints them (`name: day N — ...`). Weekly notables hold exactly one trouble moment (a quarrel if there was one) in weeks that had trouble and none otherwise. Tests `history::tests::*` (synthetic event sequences for each reputation word, a rename, a dropped name, the notables rule, and a seed 42 month). Limits: a place is re-judged only when something is logged there, so a room nobody enters keeps its name; the resident's own feeling for a place (`felt`) is unchanged and does not fade; the seed 42 distribution after this change has not been measured in this slice.

## Preview visuals

- The sea is an animated shader surface with depth tint, wind-driven chop and surf foam along every shore; it replaces the flat slab. Harbour slips are dug under the Reach and Bay piers so the piers stand over water. Limits: slips are a presentation device (not kernel geography); no reflections; harbour water is not calmer than open water.
- Terrain has fine relief outside settlements, a moss/ochre/peat/basalt/snow palette driven by height and slope, dark shingle beaches and a tileable procedural detail texture. Limits: the kernel's hill masses are unchanged; streams and ponds follow the kernel drainage but are faint at island scale, no wetlands.
- Public buildings carry a pictogram signboard beside the door (cross, cup, striped awning, gear, flag). Limit: no lettering.
- Roads and street ribbons follow the same ground surface as the terrain. The towns carry tussock mounds and boulders instead of pines.
- `python scripts/capture-visual.py` regenerates fixed reference scenes under `docs/visual/`; see [VISUAL.md](VISUAL.md).


## Physical objects and household chores

Residents keep individual tools and household equipment (pot, broom, basin, mending kit, whetstone) in home cupboards and carry them in two hands; food and supplies sit in home larders and shop shelves. They cook, eat from the larder, sweep, wash, tidy, mend, shop and put away, borrow from neighbours at the door and return, are chased when late, and break off and resume chores. Limits and evidence: [OBJECTS.md](OBJECTS.md).

- **Home or the counter.** A resident away from home whose own larder holds a cooked dish weighs going home to eat beside the counter. Each pays a third of its real walk in minutes (`walk`, `walk home`); the counter also pays `eating out` (4 at a workday midday, 22 at breakfast and supper hours, 12 otherwise) and a home meal gains `family table` (8) when another of the household is in. The costs only decide where: `appetite` lifts the best meal back to what the counter alone was worth, so when a meal is eaten is unchanged, and with no dish at home the counter scores exactly as before. Limits: the home option is not offered while both counters are being waited out or while a portion is in hand, larders start without cooked dishes, and the yearly counter/home split has not been re-measured.
- **Shared coast outings.** Two hungry residents who reach the same shore outing can split one spare carried serving. An already reserved meal stays with its owner. One portion is consumed, each resident receives half the hunger relief, and both remember the sharing event. This does not schedule joint trips, so it requires a coincident outing.

## Workshop, learning, and offshore work

- Workshop residents can take a worn workplace tool through inspection and repair at two distinct stations, then return it. Stations have limited occupancy; the same physical tool is moved rather than duplicated.
- A learner can request another specialty from their previous teacher. Only the named teacher can fulfill that request, and the log distinguishes asking from completing a lesson.
- The preview keeps an actual vessel visible with residents working offshore. Workers wait at the harbor if their vessel is unavailable. Fishing cannot begin on a dry fallback tile; shore fishing still needs a valid fishable water target.
- The quay joins the pier to the harbor service yard in the preview, without changing routing. A water shading seam remains. Zoom-related road mesh rebuild stalls and one Bay Quay foundation clipping case are reproduced but not fixed.
