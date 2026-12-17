# Runtime boundaries

sim_core is the authority. A private Vec<Agent> holds residents in content ID order. Only the preview depends on Bevy. Rooms and counters use content ordinals. Never reorder existing entries without a migration. All physical coordinates are f64 metres. The island origin is geographic metadata. X increases east, Y south and Z up. The preview maps them to Bevy X, Z and Y and narrows to f32 only for display. See [space](SPATIAL_MODEL.md).

sim_cli runs without renderer, graphical resources or database requirements. It batches SQLite history in transactions every 720 simulated minutes when requested. Counts are cumulative, timing covers only the current run. The kernel retains 4,096 events, 32 memories and 12 observation IDs per person. Archive overflow returns an error. Version 3 JSON snapshots include content, clock, pending actions and the event ring. The clock stores minutes. Restore rebuilds the queue from resident end times, plus reservations and occupancy. Each batch applies crossed midnights (street weathering, supplies, skill settling), finishes due actions, evaluates plans read-only and commits them in resident order. The seed and integer timestamp key random draws. Wall-clock timings are excluded from saves. Only load trusted local saves.

sim_inspector is the original lightweight egui map. sim_preview is the separate Bevy 3D client. Its bridge moves one Sim into a private owner thread. A bounded command queue carries rate, step and inspection focus. A single latest immutable Arc contains action segments, counters, recent events, selected details and weather. The producer only attempts a nonblocking swap. The client may skip published frames without skipping kernel events. Content is copied once. Scene meshes and the palette are created once. Character transforms interpolate the active segment and visibility follows camera state. Simulation minutes are paced by monotonic time independently of Bevy frames. Max advances in 60-minute chunks. The bridge is absent in headless runs.

## Kernel navigation

[lib.rs](../crates/sim_core/src/lib.rs) exposes the public API and owns the clock, event log and batch order. New games and restored games enter the same kernel. Start with the relevant row.

| Change | Implementation | Contract |
| --- | --- | --- |
| Authored fields | [content](../crates/sim_core/src/content.rs) | Keep defaults and ordinal references compatible with embedded saves |
| Runtime records | [state](../crates/sim_core/src/state.rs) | Agent components, plans, events, statistics and saved state |
| Initial conditions | [bootstrap](../crates/sim_core/src/bootstrap.rs) | Seed a roster and inventories, then call restore |
| Saves and invariants | [persistence](../crates/sim_core/src/persistence.rs) | Restore derived indices and occupancy, snapshot and check |
| Daily supply and jobs | [production](../crates/sim_core/src/production.rs) | Refresh before finishing actions, try crafting before harvest |
| Goals | [planning](../crates/sim_core/src/planning.rs) | Score after every due completion, read only during parallel evaluation |
| Skill and leisure | [skills](../crates/sim_core/src/skills.rs) | Practice, self-efficacy, interest and rust by skill family, the pastime the content authors, and the working day the resident keeps |
| Activity transitions | [actions](../crates/sim_core/src/actions.rs) | Commit plans in stable order, acquire and release reservations, apply elapsed needs |
| Conditions | [weather](../crates/sim_core/src/weather.rs) | Sample deterministic weather, rain and room temperatures |

Focused tests live with their subsystem. [Kernel tests](../crates/sim_core/src/tests.rs) cover scheduling, shared setup and whole-roster behavior.

- [Layout](../crates/sim_core/src/layout.rs) resolves content keys. [Access](../crates/sim_core/src/access.rs) gates entry and [walk](../crates/sim_core/src/walk.rs) builds movement paths.
- [Social](../crates/sim_core/src/social.rs) selects contacts, interrupts activities on acceptance and updates directed bonds. [Knowledge](../crates/sim_core/src/knowledge.rs) owns observation, bounded memory, service reports and decision evidence. Pass the accepted event ID into sharing so the report can cite it.
- [Inventory](../crates/sim_core/src/inventory.rs) owns container transfers, direct use and carried meal selection. Planning, starting and finishing a home meal all query `carried_meal`. A meal removed during the action provides no further relief at completion.
- [Simulation rules](SIMULATION.md) describe daily replenishment, production and needs. See sim_cli for archives and sim_doctor for offline diagnostics.

## Headless tools

- [CLI run control](../crates/sim_cli/src/main.rs) owns options, pacing and summaries. [Audit](../crates/sim_cli/src/audit.rs) consumes the bounded event ring. [Storage](../crates/sim_cli/src/storage.rs) migrates trusted saves and writes the SQLite archive.
- [Doctor configuration and events](../crates/sim_doctor/src/metrics.rs) expose the existing public API. [Evaluation](../crates/sim_doctor/src/metrics/evaluate.rs) reads [interval samples](../crates/sim_doctor/src/metrics/evaluate/samples.rs) before advancing and folds newly emitted events afterwards. Sampled travel durations and event counts have different precision.
- [Routine distributions](../crates/sim_doctor/src/metrics/routine.rs), [serializable reports](../crates/sim_doctor/src/metrics/report.rs), [text rendering](../crates/sim_doctor/src/metrics/render.rs) and [run comparisons](../crates/sim_doctor/src/compare.rs) are separate from the measured run.
- [Replay](../crates/sim_doctor/src/metrics/replay.rs) validates the grid and configures explicit Rayon pools for parallel measurements. Resume checks round-trip JSON and reapply the worker setting. Exclude wall-clock timings from comparisons.

## Version 2 content and migration

The [content index](../content/README.md) describes the `content/` tree: one TOML file per item, recipe, room, resident and so on, embedded by `sim_core/build.rs` and assembled by `layout/tree.rs`, which resolves key references to the indices the simulation uses (ids follow file-name order within a kind). `layout::village_toml()` returns the assembled document that feeds startup and migration tests.

[Layout resolution](../crates/sim_core/src/layout.rs) validates unique keys, room membership, destinations, paired local meal counters, people and resource references before simulation. Each settlement names its center, gathering place, visit destination and primary and backup services. Objects name their room and daily supply per resident. Only the built-in fixture scales seat counts for benchmarks. Room, settlement and object ordinals remain stable within embedded content. This preserves routes, active plans, private beliefs, event IDs and random streams. The derived lookup tables are rebuilt on restore. New content must go through Content::parse or Sim::restore before use.

The CLI reads trusted v3 saves directly through serde. Use save_view for serialization and snapshot for an independent editable copy. The v2 content format is independent of the save version. Resource definitions hold initial kg. State.resources owns current source, gathered and stored quantities in a single row per resource. See [spatial constraints](SPATIAL_MODEL.md). Resource harvest totals are sized from embedded content. Resource origins distinguish natural sources from manufactured materials; older resource definitions default to natural.

## Dining anchors

Object.tables contains room-local centers in metres. Object::chair derives six anchors per table. The kernel assigns the lowest available slot when a meal starts and releases it at completion. Agent.seat persists across save and restore. Older saves default to the original table coordinates and assign occupied seats in resident order. The preview applies room orientation and labels slots starting at one. Synthetic benchmarks can exceed the physical chair count. Sim::position and the preview share [walk links and seat paths](SPATIAL_MODEL.md). Occupancy, commitments and contact still use room membership.

Resolved content caches the biological diner population for each settlement. Meal planning uses that cache for reserve thresholds instead of rescanning the resident roster at each decision.

## Household beds

Room.beds holds room-local mattress centers. The resolver assigns household members in stable resident order, skipping machines. Positions during sleep and initial wake use the shared path to the foot of the bed. A quarter minute at each applicable boundary covers approach or departure. The reservation is permanent within this static roster. Occupied homes in the default fixture have one bed per biological resident. Legacy saves with no bed layout and overflow residents in the synthetic benchmark use room anchors.

## Entry rules

[Access resolution](../crates/sim_core/src/access.rs) uses public, household, staff and closed rules. Older content keeps its private and restricted flags. Explicit entry rules cannot override either protection. A shared home grants household access. An assigned job grants staff access only at that room. Neither grants access to closed areas. The inspector answers direct admission for the selected resident. Routing checks each intermediate room. Content validation checks required destinations from home before scheduling. Restore checks current, reserved and planned destinations. The household-only route helper has no job credential.

## Ferry service

The ferry room's optional service data defines concurrent capacity, a maximum departure wind and a fog delay. One shared reservation counter covers crossings in either direction and is rebuilt from active travel during restore. New departures above the wind limit wait until the next 180-minute weather sample; fog adds its configured minutes to the trip at departure. Conditions do not cancel or alter an in-flight crossing. Older saves without ferry service data retain the legacy room capacity, climate wind maximum and zero fog delay.

## Resource delivery

Resources have keyed definitions, natural or manufactured origin, a local workplace and destination. Edible harvest is added to that room's meal service stock; nonedible harvest first lies at its source in the per-resource `State.field` vector and is hauled to `State.inventory` by a later work shift at that room, as trips sized by a vehicle tool (`Item.carry_kg`, `Item.pace`) or by hand, wearing the road sections and the vehicle; inventory respects its authored storage capacity. A missing `field` vector starts empty. The destination and service ordinals are rebuilt from keys on restore. Old saves without destinations route food to the local primary service and material to the town center; a missing inventory vector starts empty. Empty local food stock affects meal selection and harvest-work utility. Exhausted sources and full stores reduce the work score. Each nonedible resource can name an aggregate daily demand; day-boundary refresh consumes it for every crossed day and is included in save/restore state. Recipes consume surplus above the daily reserve. Worn tools can be replaced from local production. Individual material procurement remains open. See [the feature inventory](FEATURES.md), which intentionally excludes LLM integration.

## Development

Run cargo fmt --all, the release workspace tests, the month, and any affected benchmark. Compare saves at identical simulation minutes. Preserve seed and command inputs for regressions. See [kernel](SIMULATION.md) and [decisions](decisions/0001-kernel.md).

## Regional exposure

[Geography](../crates/sim_core/src/geography.rs) generates regional relief in metres from the world seed. Restore derives eight fetch distances per submerged landmark. Keep survey positions and seed fixed during a run. Sim::sea samples a public three-hour wind direction. Production discounts exposed marine jobs and rechecks at completion before inventory or tool use. The preview reads the same conditions through Frame and caches a relief texture. No new save fields. Existing saves can diverge from prior versions after their next decision.

## Private meal retries

An empty counter or closed primary service records a personal deadline in Agent.retry_meal. Full seats alone still permit a quick retry. Planning checks the alternate, then leaves other goals and carried meals available. Decisions and the inspector expose active deadlines. Old saves default to an empty map. Existing stock scoring still reads local totals directly.

## Packed meals
A counter deducts the seated serving on entry. On completion a diner without a meal can take one extra from stock above the local half-population reserve if their bag and item stack permit. The items/packed event identifies this second portion. Eating at home consumes inventory. Planning uses a full sleep interval as the hunger margin before the 430 threshold. The resident inspector lists carried food.

## Drainage
Sim rebuilds a 200 m grid from seed on restore and shares it read-only with the preview. Priority-Flood gives spill levels, then reverse traversal accumulates land area along steepest descents or earlier flood parents on flats. Pools show possible standing water at least 1.5 m deep. Channels start at 80 ha. The spring uses the largest local drainage within 400 m as a recharge proxy. Each midnight uses the preceding three daily rain samples and caps yield at authored renewal. No groundwater transport or dynamic lake volume. The CLI audit renew field remains the ceiling. The island chart reports the next gross increment.

Meal planning now includes the counter service time in the overnight margin and prefers a carried portion once hunger reaches its food value.

## Local street network

[Roads](../crates/sim_core/src/walk/roads.rs) builds shared approaches inside the existing access graph. Civic destinations connect first. Other doors can join earlier approaches to the same hub, with existing lengths weighted at 0.38. A visibility graph searches corners of padded oriented footprints. Links are split into sections of up to 32 m, with separate door aprons. Inward and outward legs follow identical points in reverse. Interior and ferry rules remain independent. The room graph still selects the hub. There is no live shortcut search or grade model.

State.surfaces follows derived section order. An older snapshot starts with fresh surfaces. A nonempty incompatible count fails restore. Preserve section ordering or migrate when changing geometry. Arrivals record passages. Track compaction reduces the cost of walking, and rain and disuse reduce compaction. At midnight rain and traffic wear roads. Travel time uses equivalent distance at departure and stays fixed during a leg. After crafting has first refusal, a workshop shift can patch the worst eligible local road instead of harvesting, using two kg of surplus basalt or reclaimed steel. This abstracts the crew trip. A Repair event records the section and material.

The preview uses the same links for walking, vegetation clearance, appearance and inspection. Toggle Roads and hover a section. Wear of 55 or more qualifies for repairs. A tread score of 20 marks a visible track. The status window counts both towns.

## Sites and level of detail

[sites.rs](../crates/sim_core/src/sites.rs) resolves one spatial index for every named place. A SiteId identifies a settlement or landmark. Counts describe actual rooms, residents and resource sources. Every resident uses the same scheduler, regardless of camera or location. A landmark within 1,500 metres of a town centre uses the nearest town as its regional road endpoint. The preview shares the kernel road network. Regional walking estimates are advisory. Residents currently move on the room graph. The population beyond the roster is a count only.
