# Runtime boundaries

sim_core is the authority. A Bevy ECS World stores resident components indexed by stable content IDs. Rooms and counters use content ordinals. Never reorder existing entries without a migration. All physical coordinates are f64 metres. The island origin is geographic metadata. X increases east, Y south and Z up. The preview maps them to Bevy X, Z and Y and narrows to f32 only for display. See [space](SPATIAL_MODEL.md).

sim_cli runs without renderer, graphical resources or database requirements. It batches SQLite history in transactions every 720 simulated minutes when requested. Counts are cumulative, timing covers only the current run. The kernel retains 4,096 events, 32 memories and 12 observation IDs per person. Archive overflow returns an error. Version 1 JSON snapshots include content, clock, pending actions and the event ring. Reservations and occupancy are rebuilt and verified. The seed and integer timestamp key random draws. Wall-clock timings are excluded from saves. Only load trusted local saves.

sim_inspector is the original lightweight egui map. sim_preview is the separate Bevy 3D client. Its bridge moves one Sim into a private owner thread. A bounded command queue carries rate, step and inspection focus. A single latest immutable Arc contains action segments, counters, recent events, selected details and weather. The producer only attempts a nonblocking swap. The client may skip published frames without skipping kernel events. Content is copied once. Scene meshes and the palette are created once. Character transforms interpolate the active segment and visibility follows camera state. Simulation minutes are paced by monotonic time independently of Bevy frames. Max advances in 60-minute chunks. The bridge is absent in headless runs.

## Version 1 content and save dependencies

- In [sim_core](../crates/sim_core/src/lib.rs), `Sim::new` parses embedded [village.toml](../content/village.toml) with `unwrap`. The loader lacks a separate reference validation pass. Room indices below 40 belong to Kettle Reach. The remaining indices belong to Lantern Bay.
- `choose` computes meal destinations from a 40-room stride. `counter` maps rooms 1, 2, 41 and 42 to slots 0 through 3 in stock and seat arrays. Observation, daily restocking and harvest also depend on this layout. [Social logic](../crates/sim_core/src/social.rs) associates private closure beliefs with a district.
- [CLI load](../crates/sim_cli/src/main.rs) deserializes a pair of state and agents and checks both versions before `Sim::restore`. Stock is saved. Seats, occupancy and reservations are derived from agent activities. A migration must preserve the meaning of references in pending actions, beliefs and event history.
- District lookups also appear in CLI reports, [inspector projection](../crates/sim_inspector/src/main.rs), [preview scene](../crates/sim_preview/src/scene.rs) and [panel](../crates/sim_preview/src/panel.rs). Track the planned change in [roadmap step 1](../ROADMAP.md).

## Development

Run cargo fmt --all, the release workspace tests, the month, and any affected benchmark. Compare saves at identical simulation minutes. Preserve seed and command inputs for regressions. See [kernel](SIMULATION.md) and [decisions](decisions/0001-kernel.md).
