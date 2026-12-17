# Runtime boundaries

sim_core is the authority. A Bevy ECS World stores resident components indexed by stable content IDs. Rooms and counters use content ordinals. Never reorder existing entries without a migration. All physical coordinates are f64 metres. The island origin is geographic metadata. X increases east, Y south and Z up. The preview maps them to Bevy X, Z and Y and narrows to f32 only for display. See [space](SPATIAL_MODEL.md).

sim_cli runs without renderer, graphical resources or database requirements. It batches SQLite history in transactions every 720 simulated minutes when requested. Counts are cumulative, timing covers only the current run. The kernel retains 4,096 events, 32 memories and 12 observation IDs per person. Archive overflow returns an error. Version 2 JSON snapshots include content, clock, pending actions and the event ring. Reservations and occupancy are rebuilt and verified. The seed and integer timestamp key random draws. Wall-clock timings are excluded from saves. Only load trusted local saves.

sim_inspector is the original lightweight egui map. sim_preview is the separate Bevy 3D client. Its bridge moves one Sim into a private owner thread. A bounded command queue carries rate, step and inspection focus. A single latest immutable Arc contains action segments, counters, recent events, selected details and weather. The producer only attempts a nonblocking swap. The client may skip published frames without skipping kernel events. Content is copied once. Scene meshes and the palette are created once. Character transforms interpolate the active segment and visibility follows camera state. Simulation minutes are paced by monotonic time independently of Bevy frames. Max advances in 60-minute chunks. The bridge is absent in headless runs.

## Version 2 content and migration

[Layout resolution](../crates/sim_core/src/layout.rs) validates unique keys, room membership, destinations, paired local meal counters, people and resource references before simulation. Each settlement names its center, gathering place, visit destination and primary and backup services. Objects name their room and daily supply per resident. Only the built-in fixture scales seat counts for benchmarks. Room, settlement and object ordinals remain stable within embedded content. This preserves routes, active plans, private beliefs, event IDs and random streams. The derived lookup tables are rebuilt on restore. New content must go through Content::parse or Sim::restore before use.

The CLI converts trusted v1 snapshots using [frozen metadata](../crates/sim_cli/src/v1_layout.json) for the original 62 rooms and four counters. Mixed versions and unknown counter layouts fail. The original embedded content, including stock and capacity overrides, survives migration. See [spatial constraints](SPATIAL_MODEL.md). Resources still have four harvest totals.

## Dining anchors

Object.tables contains room-local centers in metres. Object::chair derives six anchors per table. The kernel assigns the lowest available slot when a meal starts and releases it at completion. Agent.seat persists across save and restore. Older saves default to the original table coordinates and assign occupied seats in resident order. The preview applies room orientation and labels slots starting at one. Synthetic benchmarks can exceed the physical chair count. Sim::position and the preview share [walk links and seat paths](SPATIAL_MODEL.md). Occupancy, commitments and contact still use room membership.

## Entry rules

[Access resolution](../crates/sim_core/src/access.rs) uses public, household, staff and closed rules. Older content keeps its private and restricted flags. Explicit entry rules cannot override either protection. A shared home grants household access. An assigned job grants staff access only at that room. Neither grants access to closed areas. The inspector answers direct admission for the selected resident. Routing checks each intermediate room. Content validation checks required destinations from home before scheduling. Restore checks current, reserved and planned destinations. The household-only route helper has no job credential.

## Development

Run cargo fmt --all, the release workspace tests, the month, and any affected benchmark. Compare saves at identical simulation minutes. Preserve seed and command inputs for regressions. See [kernel](SIMULATION.md) and [decisions](decisions/0001-kernel.md).
