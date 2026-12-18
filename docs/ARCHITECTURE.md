# Simulation architecture

The five crates form a star. Only `sim_core` owns the simulation. The CLI, doctor, inspector and preview depend on the kernel. No renderer, database or application crate is a kernel dependency. See the [run commands](../README.md) and [decisions](decisions/0002-state.md).

## One owner

`Sim::new` starts from [initial_state](../crates/sim_core/src/bootstrap.rs). A scenario can edit the detached state and roster before calling `Sim::restore`. Restore resolves content and reconstructs the schedule, occupancy, reservations, seats, drainage and roads. The doctor uses this same path for its five scenarios.

A live Sim has one writer. Read `state()` for world records, `get(id)` for a resident and `occupants(room)`, `inbound()` or `occupied_seats()` for derived views. The roster is a vector in content order. Resident, room, counter and item IDs are catalog ordinals. `SiteId` distinguishes settlement and landmark ordinals when both can occur. Preserve [content order](../content/README.md).

## One timeline

[Sim::advance](../crates/sim_core/src/lib.rs) moves to the next scheduled minute or requested endpoint. The queue sorts by minute and resident ID.

1. Process every midnight crossed, even with no due action. Weather streets, replenish supplies, consume daily materials and settle idle skill time.
2. Finish all due actions in resident order. Release reservations and apply physical, social and work effects.
3. Evaluate pending plans or score new choices against the same world. Parallel evaluation preserves order.
4. Commit in resident order. Recheck access and capacity, reserve space and schedule the next action. Accepted conversations can interrupt a peer and replace their scheduled finish.

[Events](../crates/sim_core/src/events.rs) carry their payload and parent IDs when appended. The ring holds 4,096 events. An event records a change. It does not execute it. Private reports, memories and observations belong to residents, separate from world truth.

## Where to change behavior

| Concern | Kernel modules and rules |
| --- | --- |
| Content | `build.rs` embeds the tree. `layout/tree.rs` resolves file keys. `layout.rs` validates references and builds lookup tables. `content.rs` holds definitions. |
| Space | `geography/ground.rs` is the one ground; `outposts.rs` makes far landmarks rooms joined by regional trails and submerged landmarks `Portal::Sea` rooms joined to a harbor (`Settlement.harbor`) by a water line sailed at `BOAT_M_PER_MIN`, with `production.rs::rough_water` as the gate; `walk.rs` has `WorldPos`. `sites.rs` builds the place index. `geography/` owns drainage and regional roads. `access.rs`, `walk.rs` and `walk/roads.rs` own permitted routes, physical paths and street condition. See [spatial model](SPATIAL_MODEL.md). |
| Decisions | `planning.rs` scores options. `actions.rs` checks, starts and finishes them. Bedtime meal estimates use permitted routes and the same pace and leg durations as movement. |
| Off-work errands | `errands.rs` weighs the authored errands (`content/craft/errands/`) for a free resident beside the pastime: free hours, hunger margin before the meal falls due, daylight, weather, tide, distance and the resident's own liking. The winner is a `Personal` plan with `Plan.errand`; `actions.rs` runs it as a real trip and `complete_errand` settles it with a seeded roll, a `errand/done` or `errand/thin` event and a memory. It never changes production or the pastime itself. |
| People | `social.rs` handles consent, favors and trust. `knowledge.rs` handles observation, reports and evidence. `skills.rs` handles practice, teaching and leisure. |
| Goods | `inventory.rs` owns transfers and tool wear. Each ItemStack holds count and remaining uses. Singleton tools can have authored components with harvest or carrying abilities and wear-triggered faults; a fault disables its component abilities based on the tool saved remaining uses. Existing base abilities still apply. `production.rs` tries crafting, maintenance, hauling and harvest in order. `duties.rs` picks what a shift is spent on from the authored duties of the resident's workplace (role, hour, not the one just done). The pick sets shift length, strain and the `work/duty` event, never what production yields. ResourceStock separates source, gathered and stored kilograms. Counter servings are a separate unit. |
| Station orders | `supply.rs` owns the island's order book (`State.orders`): the midnight count `write_orders` writes when a station's own shelf is out of a part its authored duties name (`Duty.needs`), the depot stock spoken for while the walk is walked, and the one keeper offered the `Act::Supply` walk out and back. A kept shift spends the part it was named for; a shift at a place with none of it is spent in the dark (`work/dark`, no skill). The kept shift also looks at that part: `inspect_duty_part` reads the condition off the container it lies on and tells it as `work/seen` (`Payload::Seen`: duty, part, room, container, uses, made) - an observation that asks, carries, mends and replaces nothing. Orders are written once per part and station and stay in the book when filled; nothing is asked of a place across the water, and nothing is resupplied on a schedule. More than one working place is served by that one path: `supply_runs` reads the destinations out of content (the authored store shelf on the cape, then `SHOPS` - the authored forge and its own tool cabinet), `write_orders` asks across all of them, `supply_at` gives a resident the run of the place they are posted to, and `duty_need` keeps a shift by the shelf of its own settlement, so the shop's spare is worn, asked for, walked and put down by the same book, depot and plan. The same walk walks back with the part it replaced: `worn_part` reads the station's worked-down part, `fill_order` swaps it for the fresh one in the same minute, and `hand_in` hands it into the depot's authored bin for spent parts (`supply/returned`, `stats.returned`) - never onto the cabinet serviceable stock is counted on, which `part_fits` keeps out of reach of a whole part and `hand_in` out of reach of a spent one. A report rides the same walk: `keeper_observation` copies the keeper's own `work/seen` telling into `CarriedPart.report` on the minute the part is put on the station's shelf, and `told_at_depot` tells it on the minute the carrier walks in at the depot, to the one resident standing in that room, through `remember` - an observation carried by a body, so the recipient's knowledge of it changes on the receipt minute and on no minute of the road, with no channel of its own and no conversation in it. A workshop also answers a part carried into it: `shop_at` reads the room's own workshop run out of content, and `swap_worn_for_spare` hangs the worked-out core a resident walks in with on that shop's own cabinet and puts the shop's whole spare in those hands, in the one arrival minute, by the one transfer every part is moved by (`supply/swap`, `stats.swapped`) - no order, no price and no barter in it. |
| Economy | `economy.rs` credits completed shifts and handles exchanges of carried spare meals between consenting conversational partners; `planning.rs` weighs accumulated currency against work. Balances are personal state; public services remain communal. |
| Environment | `weather.rs`, `conditions.rs`, `sky.rs`, `tides.rs`, `wind.rs` and `forecast.rs` provide conditions and forecasts from seed, time and geography. |
| Persistence | `state.rs` defines runtime records. `persistence.rs` restores and checks them. Use `save_view()` to serialize and `snapshot()` for editable copies. Trusted JSON saves are v3. Authored content remains v2. |

## Detail and presentation

Each scheduled resident follows the same rules at every location and zoom. Each site reports what is actually present. A landmark within 1,500 metres of a town centre uses the nearest town as its regional road endpoint. Geographic X points east, Y south and Z up, in metres. The preview maps these to Bevy X, Z and Y.

Regional walking times are estimates. Residents move on the room graph, which now reaches far landmarks over trails. Resource sites can supply work without a simulated expedition. Of the 4,300 islanders, 74 have schedules and 4,226 are a headcount. No camera-driven simulation tiers exist.

`sim_preview/src/bridge.rs` owns Sim on a worker thread. It shares immutable roads and drainage and publishes a latest frame. Render frames can be skipped without skipping actions. The inspector uses egui. The CLI optionally archives SQLite history and the doctor measures behavior offline. Neither the camera nor archive changes a decision.

## Social continuity

actions.rs binds a session when Personal starts. Interruptions clear it. social.rs records aid and its origin on the bond and passes receptive conversations to pastimes.rs. Agent.hobby drives planning and Trial holds the previous choice and last evidence until resolution. New v3 fields default on older saves, so an in-flight legacy activity has no session credit and existing obligations lack origins. A fetch is one chain: the Decision of `Act::Fetch`, the lift and the delivery, joined by the request event id the kernel writes into `Payload::Fetch` and `Payload::Deliver`. The reader associates a later craft at that room using the same material, but cannot establish which kilograms it consumed. A delivery is logged before the carrier is written into the room reached, so the room of a delivery event is the room left and the reader reads the destination from the payload.

## Meals and revisits

Plan.packed identifies an inventory item. The planner chooses the current room for it. Actions retrieves it from an owned bag if needed, binds Agent.packed until consumption, and emits item use plus Eat with no counter. A portion in hand is also the only meal its carrier is offered: the counter is scored beside it only when the hands are empty, and offering it to fed hands measured 144 more hunger checks a year ([hunger investigation](investigations/hunger-counter-2026-12-17.md)). Only Agent.seat reserves a service place. Old home plans can fall back to a carried portion. Knowledge excludes these meals from closure decisions. A Bond's revisit location and time are spent on arrival. A Personal plan with a peer is a search for that person. Arrival rechecks availability before starting a conversation.

## Reading history

sim_cli/src/chronicle.rs feeds optional stories.rs from each verified ring interval. The reader groups typed events by originating exchange, tracks successive lessons by teacher and specialty, and associates uninterrupted packed item custody by actor and item. An earlier disagreement supplies context when the same pair helps later. Display IDs include supporting events, while Event.parents retains the kernel's causal evidence. The observer can see multiple private perspectives. Its text never enters a plan or save. For archived payloads use the existing full SQLite history.

## Stations and islands
A settlement entered by an authored `trail` centre room gets its path from `outposts.rs::lay_station_trails` (the regional road between the two town sites, ending at the centre; `Ground` gives such a centre a foundation). A ferry room carries its own crossing time (`FerryService.minutes`, read by `leg_minutes`). Another island is only a settlement across a ferry for now: `WorldPos.island` and island anchors (decision 0003, slice 5) are still future work, and `production.rs` still assumes 36 minutes for a cross-district haul.

Weekend leisure visits choose among the home settlement's authored visit destination and settlements that name the home settlement as their destination. Selection is seeded; existing travel, weather, and need rules still govern the trip.
