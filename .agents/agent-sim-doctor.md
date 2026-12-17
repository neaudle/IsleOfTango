# Agent claim: behavioural evaluation and diagnostics harness

Agent id: `sim-doctor` (this session). Status: shipped.

## Task

Add a new leaf crate `crates/sim_doctor` that runs reproducible scenarios through the
public kernel API and reports measured behavioural metrics plus structured anomaly
findings: stalled residents, repeated failure loops, decision oscillation, activity
starvation, social isolation, idle share, per-activity minute budgets, throughput and
timing, cross-run and resume determinism checks. Motivation: roadmap 27 (automated
behavioural evaluation) and 23 (causal inspection) have no tooling today; the `--audit`
consumer reports shortages and stock, not inhabitant behaviour, and the kernel ring only
keeps 4,096 events so behaviour cannot be inspected over a month today.

## Files owned

- `crates/sim_doctor/**` (new crate: library, binary, integration test)
- `docs/DOCTOR.md` (usage and metric definitions)
- `.agents/cline/sim-doctor/**` (this agent's working memory)

## Deliberately untouched

`crates/sim_core/**` and `crates/sim_cli/**` are under active concurrent edits
(selective-recall work in flight, `--audit` work uncommitted). `HANDOFF.md`,
`PROGRESS.md`, `README.md`, `docs/ARCHITECTURE.md` and `benchmarks/audit.txt` stay with the
`observability` agent. This crate is a read-only consumer of the public kernel API and the
workspace glob `crates/*` picks it up, so no shared manifest is edited.

## Determinism note

The harness never mutates authoritative state beyond a documented scenario pack that
clones a fresh `Sim` and edits its content before the first advance. Anonymised samples
are stored by resident index, so scenario packs must not reorder `people`.

## Measured for the kernel owner

Four things the harness measures in the current kernel that the feature bank treats as
gaps. The harness only measures them; nothing here is changed in `sim_core`. Reproduce
with `cargo run --release -p sim_doctor -- --days 7` and `--days 30` at the default seed
42 and the full fixture.

- Personal memory is permanently full. The kernel keeps 32 memories and 12 observations
  per resident and drops the oldest, and the report shows 24.3% of resident-samples at
  the memory cap after a week and 81.8% after a month, with mean occupancy 29.0 of 32.
  The world is therefore shedding its own history continuously, oldest event first,
  which is the opposite of section 8 (salience, forgetting by importance, emotional
  weight). A salience-ordered eviction policy is the smallest change that fixes it.
- Beliefs never expire. Nothing clears `Agent::belief`, so the closure rumour reaches 70
  of 70 biological residents by minute 375 and stays at 70 forever. Behaviour is gated on
  `belief.day == now / 1440`, so yesterday's belief is inert, but the resident carries no
  trace of knowing it is stale. Section 7 asks for outdated information to be
  distinguishable from current information.
- Work has no fatigue-driven break. Six residents chain six-hour work blocks in the
  baseline week, and over a month that becomes 35 stall findings and 24 plan reversals.
- Long runs drift. From a week to a month, peak hunger moves 440 to 531, unmet meals per
  settlement move 5 to 32, and the longest trip moves 60 to 90 minutes. `crates/sim_doctor
  /tests/evaluation.rs` pins the measured month in
  `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds`, so a change that
  makes any of these worse fails the suite.
- Conversation is spread unevenly, and a week hides it. The `variety` rows measure the
  spread: over a week the loneliest inhabitant talks to 1 inhabitant while the busiest
  talks to 20 (median 9, entropy median 0.82) and 3 inhabitants have one partner or
  none; over a month the spread narrows to 5 to 37 partners (median 25, entropy median
  0.78) and nobody is left on their own. Reproduce with `--days 7` and `--days 30`.

## Comparing two runs (`--against`)

`--against <report.json>` is how a kernel change gets reviewed as a measured diff. It
now reports three things, because the scalar diff alone hid two classes of change:

- **behaviour** named metric moves, wall-clock metrics excluded.
- **findings** moves counted per inhabitant. The metric list compares totals, so a stall
  that moves from one resident to another reads as no change. Measured at the full
  fixture for a week, seed 42 against seed 7: `stalled resident 53 2 -> 4` and
  `stalled resident 52 1 -> 2`, while the stall total moves 6 to 7. Reproduce:
  `cargo run --release -p sim_doctor -- --days 7 --watch 50 --every 60 --json > a.json`
  then the same command with `--seed 7 --against a.json`.
- **life** where one focused inhabitant diverged, minute by minute, plus that
  inhabitant's activity budget. Both sides need `--resident`/`--watch`, and the section
  says so when a side recorded no life. Measured seed 42 against seed 7 for resident 50
  over a week: 54 of 168 recorded minutes differ, first at minute 240.

## Verification status

`cargo test -p sim_doctor --release --locked` passes 53 tests (41 library, 7 binary, 5
integration). `cargo test --workspace --release` is green across the workspace, including
the kernel and the CLI. `cargo fmt --all --check` and clippy report nothing in
`crates/sim_doctor`.

