# Implemented features

This is an implementation inventory, not a promise of future scope or a list of
established setting facts. Reproduction, replay and all kernel behavior remain
deterministic unless an external dependency or wall clock is deliberately
introduced. LLM generation and explanation are intentionally excluded.

## Simulation kernel

- Stable resident IDs and deterministic seeded scheduling.
- Biological residents, engineered sophonts and autonomous Icons.
- Daily needs for hunger, fatigue, strain, sociability and thermal comfort.
- Sleep, work, rest, meals, travel, leisure, visiting and conversation.
- Utility-based plans, graph-style travel legs and stable conflict resolution.
- Paired meal and travel activities, reservations and restore-time occupancy rebuild.
- Weather seasonality, temperature, wind and fog samples.
- Seasonal edible-source renewal and bounded source extraction.
- Edible harvest routed to authored local meal counters.
- Persistent bounded material inventory for authored nonedible resources.
- Authored water and basalt maintenance demand at day boundaries.
- Large clock jumps apply crossed-day consumption and renewal in one refresh.
- Meal reserves, backup-counter fallback and supply-aware work selection.
- Exhausted sources and full material stores discourage work.
- Ferry capacity, directional reservation sharing, wind suspension and fog delay.
- Seeded replay, JSON save/restore and resume from trusted v1/v2 snapshots.
- SQLite history with bounded ring content and archive transactions.
- Causal event parents, event filtering and public snapshot inspection.
- Bounded memories, observations, beliefs and trust changes.

## World and content

- Two detailed settlements: Kettle Reach and Lantern Bay.
- Keyed settlement, room, object, service and resource references.
- Authored room membership, parents, doors, stairs, counters and public/private access.
- Household beds, dining tables and stable seat assignments.
- Staff, household, public and closed entry rules.
- Stable ordinals that preserve replay and migration behavior.
- Frozen v1 layout metadata and migration checks.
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

## Presentation

- Headless CLI reports, saves, resumes, history archives and benchmarks.
- CLI audit folding for events, failure reasons, service stock and resource flow.
- egui inspector for the map and selected resident details.
- Bevy 3D preview with resident following, camera controls and room inspection.
- Paused starts, fixed-minute starts and deterministic screenshot capture.
- Room roofs, upper floors, cutaways, overlays and event filtering.
- A bounded latest-frame bridge that does not change kernel sequencing.
- Independent presentation projections that do not feed kernel state.

## Verification

- Locked release build and workspace test workflows.
- Seeded replay and save/resume determinism tests.
- Migration, legacy content, content validation and restore checks.
- Dining, bed, door, stair, access and ferry capacity tests.
- Resource routing, inventory bounds and day-boundary depletion tests.
- Month and year invariant runs, replay checks and scaling benchmarks.
- Native preview screenshots for visual inspection on supported graphics hardware.

## Explicit boundaries

- No LLM inference, language-model planning or LLM-generated social behavior.
- No romance or health progression system.
- No strategic political control or military gameplay.
- No detailed products, individual procurement, supply contracts or replacement economy.
- No collision, hearing or line-of-sight simulation.
- No detailed terrain mesh, acoustic model or moving-obstacle avoidance.
- No operational rail, air or regional freight network beyond the modeled ferry.
- No blanket cross-platform replay or wall-clock performance claim.
