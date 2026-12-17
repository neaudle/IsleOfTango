# Development handoff

## 17 December 2026 / Work duties: merged to main together with the weather bulletin and terrain edits

User: "everyone just stands at a counter", then "there should be a variety of different types of work". Work was one flat 100 minute `Act::Work`; only resource workplaces did anything distinct.

Done: 102 authored duties in `content/craft/duties/` cover all 21 workplaces (4 to 6 each, at least 3 stances, always one open to anyone at any hour). `duties.rs` picks one per shift from the resident's own workplace by role, hour and a seeded roll, never the one just done. The pick sets the shift length (`Agent.duty`, serde default, no save bump), strain (`effort`) and a `work/duty` event (`Payload::Duty`). It never decides production output; `complete_work` is unchanged. The preview publishes the duty in `Pose` and `activity.rs` places by stance: bench (back wall), desk (side wall, holds a book), counter (front), rounds and carry (walking routes that pause at each stop, so they show the walking gait).

Evidence (release): sim_core 95 tests (3 new in duties.rs), full workspace tests pass, formatting clean. Seed 42, 7 days: 95 of 102 duties used over 1,282 shifts. 90 days: no starvation (hungry_checks 23 and 34), failures unchanged in kind. The first draft averaged 82 minutes a duty and moved the monthly doctor `entropy_median` to 0.749 (bound 0.78 +/- 0.02); rescaling durations to a mean of 100 restored it. Keep the mean near 100 when adding duties. The audit chunk in sim_cli/src/audit.rs went from 720 to 360 minutes because one event per shift overran the 4,096 event ring.

Limits: the preview was only compiled, not looked at. Counters, desks and shelves are not drawn, so a "desk" worker faces an empty wall. Outdoor and bedroom workplaces (berry meadow, harbor quay, airstrip, lookout) fall back to the old drifting spot, so their stances change only the log, length and strain. Duty choice ignores skill, tools and need. A duty does not yet say what the production result was (`duty` and `harvest` or `craft` events are separate). FEATURES.md now lists duties and the bulletin.

Next: look at it in sim_preview and tune places. Let a duty depend on what the workplace has to do (queue at the counter, stock low). Tie a duty to its tool or recipe. Add outdoor stances. Then commit with the FEATURES.md line.

Tree note: mid-session the tree was reset with `git stash` and later restored. The weather and preview terrain edits below are another objective's; `cargo fmt --all` touched them for formatting only.

## 17 December 2026 / Current objective: residents plan around the weather bulletin

In progress (user asked for the coolest features). Baseline seed 42, 60 days: 249 `rough_seas` haul cancellations and 594 `ferry suspended by wind` failures because nobody anticipates wind. Plan: forecast.rs gets a 06:00/18:00 bulletin with lead-time error, planning.rs lets residents avoid or hurry ferry crossings and sea hauls on it, and a `weather/heed` event records the changed choice. Compare counts before/after and update this entry with the result.

## 17 December 2026 / Preview village-to-island seam (separate objective, uncommitted)

Done in crates/sim_preview (terrain.rs, ambient.rs, main.rs): `GroundPaint` repaints regional ground vertex colours when season or wet/snow changes so land beside a plate equals the plate; island vegetation takes the season hue; regional road ribbons rescale with zoom (`narrow_roads`) and are cut at plate edges. Verified by captures only (`--capture-town 300 500 1200|3000`, `--minute 5100|248000`), `cargo test -p sim_preview` passed. Left: plate rock rim, flat top and its own shoreline vs the 70 m relief coast still show a faint edge; sandy beach stair-steps west of the village. Two intermediate captures showed fat unmasked bands I could not reproduce after rebuilding. The sim_core changes in the tree belong to the weather task above.

## 17 December 2026 / Living history on main

Objective completed for this iteration. Read [sample chronicles](docs/CHRONICLES.md), [verification](PROGRESS.md) and [architecture](docs/ARCHITECTURE.md). The user wants autonomous work on observable lives and a continuing audit for implausible rules, especially food and travel. Prefer stories and consequences to adding detail for its own sake.

b0ef5dc introduced changing pastimes and aid. 6b907e8 added public return visits, limited counter knowledge, recovery during breaks and portable meals. The reader lives in sim_cli/src/stories.rs with CLI flags in main.rs and chronicle.rs. Follow --seed 7 --days 15 --follow "Tao Li" or --seed 42 --days 365 --follow "net making". Different hobby keys with the same name no longer start a trial. The reader only observes the current run. A save keeps ongoing obligations, trial progress and the active meal. Use fresh v3 runs for comparisons.

All 167 tests, release workspace all-targets build, formatting, 7/30/90/365 day audits and a packed meal trace passed. No interactive GUI inspection. The annual run still had 247 unmet hunger checks. Existing settlement service resets, abstracted assistance, holder-based tools and limited leisure for Icons remain. Finn owns the legacy bea-tote key and its display name now matches the owner.

## Next investigations

1. Trace a late hunger case through planning.rs, actions.rs and knowledge.rs. Compare authored workday openings against the common weekday work score. Check overnight opportunities and ferry suspensions. Keep the on-site meal tests and monthly doctor bounds.
2. In production.rs and actions.rs follow a shortage into a counter and a particular dish. Harvest kilograms, replenished servings and recipe ingredients still have separate accounting. Show what alternatives real residents take with their own information.
3. Follow the pump exchanged in the year sample. Establish identity before asserting it is the same copy. Let a concrete request for a tool affect work. Compare fresh histories for repeated favors and give rare developments priority. Leave the broader wishlist open.

Keep roster and TOML order stable. Use detached scenarios before Sim::restore, one live writer and complete typed events. Do not infer forgiveness or task completion from acceptance of help.
