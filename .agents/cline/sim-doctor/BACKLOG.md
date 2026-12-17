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
5. `[done]` Memory pressure: `memory` reports mean occupancy and the share of
   resident-samples pinned at the kernel's 32 memory and 12 observation caps.
   Measured baseline, seed 42, one week: mean 19.26 memories, 62 of 70 residents at
   the cap at once, 24.3% of all resident-samples full.
6. `[done]` Per-resident routine shape: `shapes` reports the three flattest residents
   with their own 24-glyph day, their dominant activity and an activity entropy.
7. `[done]` Long-run soak: `a_month_of_autonomous_simulation_stays_inside_its_measured
   _bounds` pins the measured seed-42 month. A month exposes what a week hides: 24 plan
   reversals and 35 stalls appear, peak hunger moves 440 to 531, unmet meals per
   settlement move 5 to 32, the longest trip moves 60 to 90 minutes, and 81.8% of
   resident-samples sit at the memory cap against 24.3% after a week.
8. `[done]` Kernel observations handed over in
   `.agents/agent-sim-doctor.md` under "Measured for the kernel owner": memory at the
   cap, beliefs that never expire, work with no fatigue-driven break, and long-run
   drift, each with the command that reproduces it.
9. `[skipped]` A CI workflow that runs `--check` on a one-day window. Deliberate: the
   repository has no `.github/` and `cargo test --workspace` already runs the harness,
   so this would be new shared infrastructure for another agent to own.
10. `[next]` Per-resident hour profiles for every inhabitant, not only the three
    flattest, behind a `--resident <index>` flag so an observer can inspect one life.
8. `[next]` Hand these kernel observations to the mainline agent; the harness only
   measures them:
   - A quarter of resident-time is spent with a full memory queue. The kernel drops the
     oldest memory at 32 and the oldest observation at 12, and 24.3% of resident-samples
     in the baseline week are at the memory cap, so the world is shedding its history
     continuously. Feature bank section 8 asks for salience, forgetting by importance
     and emotional weight, not FIFO eviction.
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
