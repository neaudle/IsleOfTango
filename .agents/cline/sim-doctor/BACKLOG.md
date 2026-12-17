# Backlog (sim-doctor)

1. `[done]` `sim_doctor` crate: measured budget, needs, travel, social, failures,
   kernel cost, three determinism checks, five anomaly detectors, five scenario
   packs, text and JSON reports, `docs/DOCTOR.md`.
2. `[done]` Per-resident day profile: `routine` reports asleep, working, travelling,
   at-home and at-work minutes per settlement and hour, rendered as a day shape.
3. `[done]` Relationship metrics: `bonds` reports directed and mutual bonds, mean and
   peak trust, bondless residents and mean conversation partners.
4. `[next]` Report a per-resident activity histogram so a stalled routine is visible
   as a shape per inhabitant, not just a settlement average.
5. `[next]` Rumour spread measurement: per-settlement reachability of the closure
   belief over time, from the kernel's report and reroute events.
6. `[later]` Memory pressure: report memories and observations at capacity, which is
   how FIFO eviction starts to lose a belief the world still depends on.
7. `[later]` Compare two runs: `--against <report.json>` so a kernel change can be
   reviewed as a metric diff instead of a prose claim.
8. `[later]` Work-block observability: the baseline week reports six residents that
   chain work blocks for six simulated hours, and the day shape shows the settlement
   working only in hours 09 to 11. Both are kernel design questions (utility has no
   fatigue-driven break and Work wins every daytime decision), so hand them to the
   mainline agent instead of changing the kernel here.
9. `[later]` Add a CI workflow step that runs `--check` on a one-day window.
