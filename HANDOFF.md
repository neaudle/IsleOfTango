# Development handoff

## 17 December 2026 / Living history on main

Objective completed for this iteration. Read [sample chronicles](docs/CHRONICLES.md), [verification](PROGRESS.md) and [architecture](docs/ARCHITECTURE.md). The user wants autonomous work on observable lives and a continuing audit for implausible rules, especially food and travel. Prefer stories and consequences to adding detail for its own sake.

b0ef5dc introduced changing pastimes and aid. 6b907e8 added public return visits, limited counter knowledge, recovery during breaks and portable meals. The reader lives in sim_cli/src/stories.rs with CLI flags in main.rs and chronicle.rs. Follow --seed 7 --days 15 --follow "Tao Li" or --seed 42 --days 365 --follow "net making". Different hobby keys with the same name no longer start a trial. The reader only observes the current run. A save keeps ongoing obligations, trial progress and the active meal. Use fresh v3 runs for comparisons.

All 167 tests, release workspace all-targets build, formatting, 7/30/90/365 day audits and a packed meal trace passed. No interactive GUI inspection. The annual run still had 247 unmet hunger checks. Existing settlement service resets, abstracted assistance, holder-based tools and limited leisure for Icons remain. Finn owns the legacy bea-tote key and its display name now matches the owner.

## Next investigations

1. Trace a late hunger case through planning.rs, actions.rs and knowledge.rs. Compare authored workday openings against the common weekday work score. Check overnight opportunities and ferry suspensions. Keep the on-site meal tests and monthly doctor bounds.
2. In production.rs and actions.rs follow a shortage into a counter and a particular dish. Harvest kilograms, replenished servings and recipe ingredients still have separate accounting. Show what alternatives real residents take with their own information.
3. Follow the pump exchanged in the year sample. Establish identity before asserting it is the same copy. Let a concrete request for a tool affect work. Compare fresh histories for repeated favors and give rare developments priority. Leave the broader wishlist open.

Keep roster and TOML order stable. Use detached scenarios before Sim::restore, one live writer and complete typed events. Do not infer forgiveness or task completion from acceptance of help.
