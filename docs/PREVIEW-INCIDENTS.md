# Preview incident stories

Start at [the incident boundary](../crates/sim_preview/src/incidents.rs). The road
producer reads the truck, roadside recovery and delivery events. The salt
producer reads the pinned missed load, the carrier's trip and freight. Each
supplies a story ID, status and camera target. The individual News cards own
their wording. The observer opens a room or follows a resident from the target.

These are the source files to open for the same narrow camera-target change.
Sizes are whole-file bytes from this migration, excluding tests and documentation.

| Story | Before | After |
| --- | --- | --- |
| Truck | `observer.rs` (38,550) | `incidents.rs` + `incidents/road.rs` (2,465) |
| Salt | `observer/salt_story.rs` + `freight.rs` (34,413) | `incidents.rs` + `incidents/salt.rs` (2,854) |

For wording, open `observer/road_story.rs` or `observer/salt_story.rs`.
The previous salt card read Freight's carrier predicate directly. The same
predicate now serves both the story and the visible hand load.

## Focused check

Run the test with the following command. It uses event and fleet fixtures and
opens no window. On a warm build, run it again and record the command's elapsed
time. The exact-commit timing is pending.

```sh
time cargo test -p sim_preview --lib incidents::tests::freight_incident_targets -- --exact
```

## Native Validation

Ask a reviewer unfamiliar with this implementation to find one live truck
breakdown and one already-resolved truck incident at Max using only normal News
controls. Provide the landed build and starting points with the relevant
incidents present. Let the reviewer find the story and camera controls
independently. Record whether the live view finds the stopped truck and whether
the resolved view finds the recorded delivery or unloading location. Use normal
play zoom and record what is visible there. Also check that the missed salt
story still leads to the carrier during the run and the salt counter after
restock, with its Log links available.
