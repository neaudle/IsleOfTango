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

## The feeder outage: one cause chain across views

The Relay Yard feeder fault is the first News story read entirely from the
kernel's typed cause links (`sim_core::causes`). The producer is
`incidents/power.rs`. It starts at the latest `outage` event and walks
forward only through `Follows` links (diagnosed, part collected, part
installed, restored, work resumed). It collects the shifts that name the
outage with a `Disrupted` link. It never matches by time, place or wording,
so News shows the same chain the Log's "What led to this" traces.

The chain is history; whether the Workshop has power now comes from the live
grid. Both the News card (`observer/power_story.rs`) and the place inspector
for Relay Yard and the Workshop (`panel.rs`, `feeder_record`) print them on
separate "Then" and "Now" lines. Every control goes through
`navigation::go`, so Backspace or Back returns to the previous camera,
resident and panels:

- each step opens that event in the Log, with its causes and effects;
- "Then · Relay Yard" and "Now · Workshop" open the place inspector;
- "Live · follow" appears while someone is doing repair work;
- "Trace the cause in the Log" opens the latest step and its chain.

The bridge pins the outage and later power events from the kernel ring
(4,096 events), so the card outlives the short recent window. A finished
outage leaves the front page two days after its last step; the Log and
Chronicle still hold it.

Retired: the separate Top-stories rows for each feeder stage and moved
shift, which the card now tells (hidden through the same "owned event" filter
the salt story uses). Still shared: the Island Life work note while the
feeder is isolated, the map label over the generator, and the lit windows.

The seeded control is `--reach-power with-part` (or `without-part`, which
stops at "waiting for part"). In ordinary play the fault fires once per run
at day 1, 14:00, if the island has a Relay Yard operator.

## Focused check

Run the test with the following command. It uses event and fleet fixtures and
opens no window. On a warm build, run it again and record the command's elapsed
time. The exact-commit timing is pending.

```sh
time cargo test -p sim_preview --lib incidents::tests::freight_incident_targets -- --exact
cargo test -p sim_preview --lib incidents::tests::feeder_outage_story_follows_typed_links_and_survives_restore -- --exact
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
