# Backlog (sim-doctor)

1. `[done]` `sim_doctor` crate: measured budget, needs, travel, social, failures,
   kernel cost, three determinism checks, five anomaly detectors, five scenario
   packs, text and JSON reports, `docs/DOCTOR.md`.
2. `[next]` Report a per-resident day profile (activity minutes per simulated hour)
   so a stalled routine is visible as a shape, not just a count. The sample grid
   already produces the data.
3. `[next]` Relationship-graph metrics: distinct conversational partners per
   resident, mutual-bond density, and the longest bond-strength gap between people
   who share a room, which makes social stratification measurable.
4. `[later]` Rumour spread measurement: the kernel publishes report and reroute
   counts; add per-settlement reachability of the closure belief over time.
5. `[later]` Memory pressure: report memories and observations at capacity, which
   is how FIFO eviction starts to lose a belief the world still depends on.
6. `[later]` Compare two runs: `--against <report.json>` so a kernel change can be
   reviewed as a metric diff instead of a prose claim.
7. `[later]]` Work-block observability: the baseline week reports six residents that
   chain work blocks for six simulated hours. That is a kernel design question
   (utility has no fatigue-driven break), not a harness defect, so hand it to the
   mainline agent instead of changing the kernel here.
8. `[later]` Add a CI workflow step that runs `--check` on a one-day window.
