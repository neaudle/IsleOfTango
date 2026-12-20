# Simulation architecture

One core library runs the whole simulation. Everything else only reports on it or shows it: the command-line tool reports and archives events, the doctor checks behavior, and the inspector and preview display the island. All of them depend on that core, which is the `sim_core` crate. See the [run commands](../README.md) and [state decision](decisions/0002-state.md).

## One owner

At the start, the world is built from a ready-made starting state, [initial_state](../crates/sim_core/src/bootstrap.rs), through `Sim::new`. A scenario can edit that detached copy of the state and the list of residents before the simulation takes it over with `Sim::restore`. Restoring looks up the authored content and rebuilds everything that can be worked out from the state: the schedule, who is in which room, reservations, seats, drainage and roads. The doctor uses this same path for its five scenarios.

A running simulation has exactly one writer. To look at it without changing it, read `state()` for world records and `get(id)` for one resident. Use `occupants(room)`, `inbound()` or `occupied_seats()` for views worked out from the state. The residents are kept in a list in the order the content files give them. Residents, rooms, counters and items are identified by their position in the content catalog. Where a settlement and a landmark could both be meant, `SiteId` tells their positions apart. Preserve [content order](../content/README.md).

## One timeline

Time jumps from one scheduled minute to the next, or to an endpoint someone asks for. This is [Sim::advance](../crates/sim_core/src/lib.rs). The queue is sorted by minute, then by resident ID.

1. Handle every midnight that was crossed, even if no action was due. Streets weather, supplies are replenished, daily materials are used up and idle skill time is settled.
2. Finish every action that is due, one resident at a time in ID order. Reservations are released, and the physical, social and work results are applied.
3. Work out what each resident does next. Residents with a pending plan have it evaluated, and the others have new choices scored. All of this looks at the same world, and doing it in parallel keeps the order.
4. Commit the results one resident at a time in ID order. Each is checked again for access and room, then reserves space and has its next action scheduled. An accepted conversation can interrupt the other person and replace the time their current action was due to finish.

[Events](../crates/sim_core/src/events.rs) are the record of what happened. Each one carries its details and the IDs of the events that caused it when it is added. The history buffer holds 4,096 events (`causes::RING`). [Causes](../crates/sim_core/src/causes.rs) types some parents as evidence (`Why::Witnessed`, `Custody`, `Disrupted`, `Follows`, `Answers`, `Talk`) carrying the resident, place, thing and minute it stands on; an untyped parent reads as `Why::Recorded`, which is how older saves load. Every view looks causes up through the one `causes::Lookup` trait (the kernel over its ring and chronicle, Preview's search over its read-only `causes::Node` copy, the CLI's `--trace`), so kept, remembered-only and expired causes are explained the same way everywhere; `Sim::reach()` reports what is still kept. An event only records a change; it does not make the change happen. Private reports, memories and observations belong to the residents, separate from what is true in the world.

## Where to change behavior

Find the everyday thing you want to change, then look in the modules listed under it.

### Content

The authored game content is read in and checked before play.

- `build.rs` embeds the content tree in the program.
- `layout/tree.rs` turns file keys into the things they name.
- `layout.rs` checks that references point at something real and builds the lookup tables.
- `content.rs` holds the definitions.

### Space

This is the ground, the water and the ways between places. See [map and movement](SPATIAL_MODEL.md).

- `geography/` builds the ground, the drainage and the regional roads.
- `outposts.rs` joins distant landmarks to the road network by trail, and joins destinations across the sea by boat.
- `access.rs` checks who is allowed to use a route. `access/journey.rs` is the one access answer, `Sim::access`: the permitted room route, the mode (foot, wheels, boat), the first step with open ground weighed against it, and temporary closures (the surged apron, a broken gangway) as a typed `Blocked` reason. Departure, the planner's estimates and Preview's drawn route and refusal text all read it; a refused departure logs `Payload::Access`. `Content::route_answer` is its room half; `route_for` is the same answer without the reason.
- `walk.rs` describes paths, and `walk/roads.rs` describes the condition of the streets.
- `walk/open_ground.rs` surveys lines across open ground between public outdoor places when a scenario is built (never across sea, standing water, cliffs or walls) and decides at each departure whether a walker cuts across instead of following the room route. Weather, load and vehicles keep walkers to the route. Each pass treads the line like a trail, so a well-used line becomes a desire path. A walk across open ground is `Agent::crossing`; `Content::travel_leg` is the ground it covers.

### Decisions

This is how a resident picks what to do and then does it.

- `decide.rs` scores the options. Its helpers are `decide/outings.rs` and `decide/housework.rs`.
- `actions.rs` checks an action, starts it and finishes it.
- Bedtime meal estimates use only routes the resident may take, with the same walking pace and leg durations as real movement.

### Off-work errands

A free resident can choose an errand instead of a pastime. The errands are authored in `content/craft/errands/`.

- `errands.rs` weighs the errands. It looks at free hours, how much hunger margin is left before the next meal falls due, daylight, weather, tide, distance and how much the resident likes the errand.
- The winner becomes a `Personal` plan with `Plan.errand`. `actions.rs` runs it as a real trip.
- `complete_errand` then settles it with a seeded roll. It records an `errand/done` or `errand/thin` event and a memory.
- It never changes production or the pastime itself.

### People

How residents deal with each other, and what they learn and practice.

- `social.rs` handles consent, favors and trust.
- `affairs.rs` holds what a conversation leaves behind. That means quarrels and rifts that steer `contact`, amends, friendships and news that spreads by mouth. See [SOCIAL.md](SOCIAL.md).
- `knowledge.rs` handles what residents observe, the reports they pass on and the evidence they hold.
- `skills.rs` handles practice, teaching and leisure.
- `lost_found.rs` follows one personal thing left at a counter table: who saw it set down, who found it, who named the owner in conversation, and how it went back by hand or by a counter cabinet, all on the thing's own serial.

### Goods

Goods are the things residents carry, use up and make. Each of these has its own rules.

**Items and tools.** `inventory.rs` owns the moving of goods between holders and the wearing out of tools. Each `ItemStack` holds a count and the uses it has left. A tool that exists as a single item can have authored components, such as one for harvesting or one for carrying. A component can break through a wear-triggered fault. A fault turns off that component's abilities, depending on how many uses the tool has left. The tool's base abilities still work.

**Making things.** `production.rs` tries crafting, maintenance, hauling and harvest, in that order.

**What a shift is spent on.** `duties.rs` picks the task for a shift from the authored duties of the resident's workplace. It goes by role and hour, and avoids the one just done. The pick sets the shift length, the strain and the `work/duty` event. It never changes what production yields.

**Natural resources.** `ResourceStock` keeps three kilogram counts apart: what is at the source, what has been gathered and what has been stored. Counter servings are counted in a separate unit.

### Station orders

A station can run short of a part that one of its duties names. `supply.rs` handles what follows.

- At midnight it records an order for the missing part.
- A keeper can reserve that part at a depot and carry it back.
- A shift that needs the part uses it when it is there. Otherwise the shift records `work/dark` and earns no skill.
- Filled orders stay in `State.orders`.
- Deliveries stay on the same side of the water and arise from shortages.

### Economy

Residents earn and spend currency, and the balances are personal.

- `economy.rs` credits completed shifts. It also handles exchanges of carried spare meals between residents who talk and both consent.
- `decide.rs` weighs the currency a resident has built up against working.
- Public services remain communal.

### Environment

`weather.rs`, `conditions.rs`, `sky.rs`, `tides.rs`, `wind.rs` and `forecast.rs` give the conditions and forecasts. They work them out from the seed, the time and the geography.

### Persistence

Saving and loading the world.

- `state.rs` defines the records kept while running.
- `persistence.rs` restores them and checks them.
- Use `save_view()` to serialize, and `snapshot()` to get a copy you can edit.
- Trusted JSON saves are v3. Authored content remains v2.

### Resident lifecycle and remembrance

Use `active_residents()` and `active_resident(id)` when choosing a new participant from the roster or a saved relationship. Room occupants already come from the occupancy index. History resolves names from the full roster. Today both roster queries include every saved resident.

1. **Make resident IDs survive roster changes.** Keep roster slots addressable and persist whether each resident takes part in play. Existing v3 saves should load with everyone active. Restore and audit must agree on who has wake-ups, occupancy, seats and travel reservations. Check both an existing save and a saved scene with an inactive resident in a middle slot. The inactive resident's name and historical relationships should still resolve, and the next day's community, household and workplace choices should skip them. Cover outstanding plans and commitments as well as fresh choices.
2. **Resolve one loss and its aftermath.** Only enable the natural death scenario once the lifecycle transition can close or hand over active commitments. Use the item registry and holder records to account for personal belongings, loans and carried goods before and after the transition. Keep the memorial's time, venue and actual attendees in durable state. Let surviving housemates, friends and coworkers make their own choices, including declining to attend. Use an existing home or job for a lasting change and let the observer find it after the gathering ends. Compare with a matched scene that keeps the resident active. Resume around the loss and the gathering, and check names, attendance and item custody at the next shift.

## Detail and presentation

Every scheduled resident follows the same rules wherever they are and however far the camera is zoomed. Each site reports what is actually present there. A landmark within 1,500 metres of a town centre uses the nearest town as the end point of its regional road. Geographic X points east, Y south and Z up, in metres. The preview maps these to Bevy X, Z and Y.

Regional walking times are estimates. Residents move on the room graph, which now reaches far landmarks over trails. Resource sites can supply work without a simulated expedition. The standard village fixture (`VILLAGE`) schedules the 89 curated residents. The default playable roster (`ISLAND`) adds two seeded civilians per curated resident, for 267. The wider population is setting background. No camera-driven simulation tiers exist.

The preview also draws a quay and dry apron at the landward end of each hand-placed harbor slip. These are rendered geometry only; the shared ground and routes are unchanged.

The preview runs the simulation on a worker thread, in `sim_preview/src/bridge.rs`. The thread shares the roads and drainage, which do not change, and publishes the latest frame. A frame can be skipped when drawing without skipping any actions. The inspector uses egui.

A boat outing is read in one place: `sim_core/src/voyage.rs`. `Sim::voyage` gives the crew, boat serial, mooring, water and stage (outbound, working, afloat, returning) from the resident's own state, and `Catch::of` reads a haul made at sea back from its harvest event. Each frame `Pose::voyage` carries that read unchanged. The skiff hull and wake, the sailor's pose, the inspector and supply captions, the progress bar and News's "now" line and catch headline all use it, so a change to how a sailor or a catch is described belongs in `voyage.rs`. The CLI can archive history to SQLite, and the doctor measures behavior offline. Neither the camera nor the archive changes a decision.

## Social continuity

Helping someone, and what comes of it, is tracked from the moment an activity starts.

- `actions.rs` binds a session when a `Personal` activity starts. Interruptions clear it.
- `social.rs` records aid and where it came from on the bond between the two residents. It passes receptive conversations to `pastimes.rs`.
- When help interrupts work, it records and applies relief after accounting for the work already done.
- `Agent.hobby` drives planning. `Trial` holds the previous choice and the last evidence until it is resolved.
- New v3 fields default on older saves. An activity in flight from a legacy save therefore has no session credit, and existing obligations have no origins.

A fetch is one chain of events: the Decision of `Act::Fetch`, the lift and the delivery. The kernel writes the request event ID into `Payload::Fetch` and `Payload::Deliver`, and that ID joins the chain. The reader links a later craft in that room that uses the same material, but cannot tell which kilograms it used. A delivery is logged before the carrier is written into the room they reach. So the room on a delivery event is the room left, and the reader takes the destination from the payload.

## Meals and revisits

A resident can carry a meal and eat it later, and can go back to a place where they met someone.

- `Plan.packed` identifies an inventory item. The planner chooses the current room for it. `actions.rs` takes it from an owned bag if needed, binds `Agent.packed` until it is eaten, and emits item use plus Eat with no counter.
- A portion in hand is also the only meal its carrier is offered. The counter is scored beside it only when the hands are empty. The test `a_portion_in_hand_is_the_only_meal_its_carrier_is_offered` checks that choice. Use the [current hunger report](DOCTOR.md#hunger-at-year-scale) to measure how it plays out.
- At bedtime, a counter meal that covers the estimated overnight deficit gets the same priority boost as a due packed meal. The counter estimate includes the route home and the route from home to breakfast.
- Only `Agent.seat` reserves a service place.
- Old home plans can fall back to a carried portion.
- Knowledge excludes these meals from closure decisions.
- A `Bond`'s revisit location and time are spent on arrival. The planner uses those memories and the estimated walk to look for an arrival within an hour of the original encounter's time of day.
- A `Personal` plan with a peer is a search for that person. On arrival, availability is rechecked before a conversation starts.

## Reading history

The command-line tool can turn the event record into readable stories.

- `sim_cli/src/chronicle.rs` feeds the optional `sim_core::stories` from each verified interval of the history buffer. The Preview folds the same `Stories` and `narrative::Lives` on its sim thread (`sim_preview/src/chronicle/stories.rs`) for the Chronicle's Stories page and each resident's own days.
- The reader groups typed events by the exchange they came from, follows successive lessons by teacher and specialty, and links uninterrupted packed-item custody by actor and item.
- An earlier disagreement supplies context when the same pair helps later.
- Display IDs include supporting events, while `Event.parents` keeps the kernel's causal evidence.
- The observer can see several private perspectives. Its text never enters a plan or a save.
- The CLI logbook uses the same event stream. It links catches to the resident's outbound voyage to that room. It joins faults and repairs by hull serial and fault kind. It finds the choice a forecast affected through its parent event ID.
- The harvest payload includes an optional resource ID, because several resources can share one landmark.
- For archived payloads, use the existing full SQLite history.

## Stations and islands

A station gets its approach path from the regional road network through `outposts.rs::lay_station_trails`. The lighthouse uses this to connect to Lantern Bay. Ferry rooms give their own crossing times through `FerryService.minutes`, which `leg_minutes` reads. `WorldPos` carries an island ID. Coordinates on different islands still need a shared reference frame before the simulation can measure distance between them.

Weekend leisure visits choose among the home settlement's authored visit destination and the settlements that name the home settlement as their destination. The choice is seeded. Existing travel, weather and need rules still govern the trip.

## Build layout

Only the three headless crates are built by default: `sim_core`, `sim_cli` and `sim_doctor`. They are the `default-members` in the root `Cargo.toml`. `sim_preview` and `sim_inspector` carry the Bevy and egui dependencies. They are built only by name, or by the `integration` and `full` tiers. The dev profile uses `opt-level=1` because tests step whole simulated worlds. [BUILD.md](BUILD.md) has the measurements, the verification tiers (`scripts/verify.py`) and the rejected alternatives.

## Objects and chores

Individual objects and household chores have their own modules. Details: [OBJECTS.md](OBJECTS.md).

- `things.rs` is the single registry of individual objects.
- `objects.rs` moves, lends and wears them.
- `households.rs` generates home containers and stock.
- `chores.rs` runs the chore mechanism over the ordinary act timeline.
- `State.things` is only the save form.

## How residents decide (decision core)

All choice goes through `crates/sim_core/src/decide.rs`; nothing else scores options.

1. `Sim::choose(i)` builds a `Ctx` (body, hour, `Needs`, the counter they would eat at).
   A workshop job in hand or a queued `agent.plan` is a standing order and is returned unweighed.
2. Every `Provider` in `PROVIDERS` offers options through `Offers::add(need, act, to, score, peer)`:
   `Body`, `Shift`, `Haulage`, `Repose`, `Leisure`, `Festival`, `Company`, `Errands`, `Chores`.
   Chores, errands and talk put forward up to three options each.
3. Every `Bias` in `BIASES` returns a nudge per option, written on the option's `Reason` by name:
   `Urgency` (needs), `Temperament` (personality), `Bonds` (relationships), `Memory`,
   `Commitment` (the held `Intention`), `Agenda` (the next `Step` of the small plan).
4. Illness and the wind bulletin are constraints with the last word; they sign their changes too.
5. The best option is taken. `Plan.why: Reason` rides on the `utility/choose` event;
   `Sim::intend` updates `agent.intention`, `agent.agenda` and `agent.interruptions`.

Scoring lives with its provider: talk partners in `decide.rs` (`talk_partners`), errands in
`decide/outings.rs`, chores in `decide/housework.rs`, the feast in the `Festival` provider.
Friendship and rifts are weighed only by the `Bonds` bias, never by a provider.
Still outside the core: `leisure_offer`/`leisure_appeal` (skills.rs), `order_offer` (supply.rs),
`material_request` (production.rs); Food, Sleep and Purpose do not use the `Needs` curves yet.

To add behaviour, add a `Provider` or a `Bias` and list it in the registry. Read a choice back with
`Sim::why(i)`, `Sim::needs(i)`, or `Reason::explain()` on the event's plan.

## Social fabric (sim_core/src/fabric.rs)

Standing is per observer and lives on the observer's own `Bond`: `trust`, `respect` (largely hearsay), `rivalry`, `owed`, `feud`. Opinions travel only in accepted talk (`confide`), bent in the telling and weighed by the hearer's trust in the teller. Rivalry >= 20 opens a feud (`social/feud`, Outcome::Refused), friends take sides, and the `Standing` bias in decide.rs keeps feuding residents out of each other's rooms; face-to-face dealings, aid (`fabric_owe`) and a mutual friend's good word wear it down to `social/mend`. Read-only queries: `regard`, `renown`, `circles`, `feuds`, `feuding`. Nothing here is covered by tests yet.
