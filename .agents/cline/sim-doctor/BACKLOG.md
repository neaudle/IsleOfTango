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
10. `[done]` Per-resident inspection: `--resident <index>` reports one inhabitant's day
    shape, entropy, needs, bonds, belief with source and age, memory occupancy, plan
    counts and findings. `one_life_can_be_inspected_without_changing_the_world` proves
    the focused and unfocused runs end in the same serialised state.
11. `[done]` `--watch <index>` with `--every <minutes>` records what one inhabitant was
    doing, where and how they felt, on a widening interval so a month stays readable.
12. `[done]` The report carries the kernel's own utility trace for the focused
    inhabitant (`explain`): the needs that fed the decision, every candidate plan with
    its score, and the event the kernel says caused the action.
13. `[done]` Compare the anomaly findings, not only the scalars: `Report::diff_findings`
    counts findings per inhabitant, so a stall that moves from one resident to another
    reads as two changes. Measured seed 42 against seed 7 for a week: `stalled resident
    53 2 -> 4`, `stalled resident 52 1 -> 2`, while the stall total moves 6 to 7.
14. `[done]` Follow one inhabitant across a `--against` pair: `Report::diff_life`
    compares two `--watch` timelines for the same focused resident and names the minute
    the two lives parted, plus that inhabitant's activity budget. Measured seed 42
    against seed 7, resident 50, a week: 54 of 168 recorded minutes differ, first at
    minute 240.
15. `[next]` Branch determinism: run to a minute, save, restore that snapshot and finish
    the window on the restored world, then require the two halves to end in one state.
    The existing resume check only proves a round trip at the midpoint; this proves the
    snapshot is a usable branch point, which is what "branching a simulation from a
    historical snapshot" and "comparing alternate outcomes" need. Add it as a fourth
    `Checks` probe so `--check` and exit code 3 cover it.
16. `[next]` Distribution measurements (feature bank 27): the routine-variety distribution
    (activity-entropy mean and median, the share of residents whose day is one activity,
    the number of distinct activities per resident) and the social-degree distribution
    (conversation partners per inhabitant, minimum and median, and the share with one
    partner or fewer). Both are computed from data the harness already samples.
17. `[next]` More scenario packs for the reproducible list in feature bank 28: a shop
    drained of a commonly used resource, a workplace stripped of its staff, and a cold
    snap with heating unavailable. Inspect the kernel fields before writing each pack.
18. `[later]` Keep the last few utility traces in a `--watch` timeline so a diverging life
    can be explained at the minute it diverged, not only at the end of the window.
19. `[later]` Memory pressure: report memories and observations at capacity, which is
    how FIFO eviction starts to lose a belief the world still depends on. Done in 5.
20. `[later]` Hand these kernel observations to the mainline agent; the harness only
    measures them (recorded in `.agents/agent-sim-doctor.md`):
    - A quarter of resident-time is spent with a full memory queue: 24.3% of
      resident-samples in the baseline week are at the 32-memory cap, and 81.8% over a
      month. Feature bank section 8 asks for salience and forgetting by importance, not
      FIFO eviction.
    - Beliefs never expire. Nothing clears `Agent::belief`, so the closure rumour reaches
      70 of 70 residents and stays. Feature bank sections 7 and 8 ask for stale
      information to be distinguishable and for gradual forgetting.
    - Work has no fatigue-driven break: six residents chain six-hour work blocks in a
      week, and a month reports 35 stalls and 24 plan reversals.
