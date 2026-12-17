# Backlog (sim-doctor)

1. `[done]` `sim_doctor` crate: measured budget, needs, travel, social, failures,
   kernel cost, three determinism checks, five anomaly detectors, five scenario
   packs, text and JSON reports, `docs/DOCTOR.md`.
2. `[done]` Per-resident day profile: `routine` reports asleep, working, travelling,
   at-home and at-work minutes per settlement and hour, rendered as a day shape.
3. `[done]` Relationship metrics: `bonds` reports directed and mutual bonds, mean and
   peak trust, bondless residents and mean conversation partners.
4. `[done]` Rumour spread: `spread` reports how far the closure belief travelled, the
   peak carried at once, the peak carried second-hand and a bounded spread curve.
   Measured baseline, seed 42, one week: all 70 biological residents hear it, peak 70
   at once, 19 of them second-hand, first at minute 375.
5. `[next]` Report a per-resident activity histogram so a stalled routine is visible
   as a shape per inhabitant, not just a settlement average.
6. `[next]` Memory pressure: report memories and observations at capacity, which is
   how FIFO eviction starts to lose a belief the world still depends on.
7. `[later]` Compare two runs: `--against <report.json>` so a kernel change can be
   reviewed as a metric diff instead of a prose claim.
8. `[later]` Hand these kernel observations to the mainline agent; the harness only
   measures them:
   - Beliefs never expire. The kernel never clears `Agent::belief`, so the closure
     rumour reaches 70 of 70 residents and `holders` grows to the whole village and
     stays there. The kernel gates the avoidance on `belief.day == now / 1440`, so the
     stale beliefs do no harm, but nothing in the world decays. Feature bank sections 7
     and 8 ask for outdated information to be distinguishable and for gradual
     forgetting.
   - Work has no fatigue-driven break. The baseline week reports six residents that
     chain work blocks for six simulated hours, and the day shape shows the settlement
     working only in hours 09 to 11.
9. `[later]` Add a CI workflow step that runs `--check` on a one-day window.
