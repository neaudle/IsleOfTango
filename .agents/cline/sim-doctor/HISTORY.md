# History (sim-doctor)

- 2026-12-17: read `HANDOFF.md`, `ROADMAP.md`, `PROGRESS.md`, `docs/ARCHITECTURE.md`
  and the kernel; confirmed the `observability`, `tools` and mainline `cline` agents
  held `sim_cli/src/main.rs`, `content/village.toml`, `sim_core/**` and the shared
  progress files. Chose independent work: a new leaf crate that only reads the
  public kernel API.
- 2026-12-17: added `crates/sim_doctor`, a behavioural evaluation and diagnostics
  harness (roadmap items 23, 27 and 28).
  - `anomaly.rs` pure detectors: stall streak, consecutive failure loop, plan
    reversal, activity starvation, social isolation, plus unit tests.
  - `metrics.rs` `evaluate` runs a scenario and samples every resident on a fixed
    grid: activity minutes, per-settlement needs and hunger minutes, travel legs
    and sampled leg minutes, social activity, failure reasons, kernel timing and
    throughput, and three determinism checks (same-seed replay, one worker against
    four, save plus restore at the midpoint) compared by a state hash.
  - `scenario.rs` scenario packs: baseline, newcomer, storm, outage, isolation.
  - `main.rs` command line (`--seed --days --minutes --people --chunk --workers
    --scenario --stall-minutes --failure-loop --reversals --json --check --list`),
    exit codes 0, 1, 2, 3.
  - `tests/evaluation.rs` four integration tests over real runs; `docs/DOCTOR.md`
    documents every metric and finding.
- 2026-12-17: validation. `cargo test -p sim_doctor --release` passed 32 tests
  (24 library, 4 binary, 4 integration). `cargo fmt --all --check` clean; clippy
  reports only the two style lints the kernel already reports. Measured baseline,
  seed 42, 74 residents, seven days: state `16d71428bdc92f28`, all three determinism
  checks identical, 23,077 completions, 134 crossings, 0 dropped events, 55 ms per
  745,920 resident minutes, 1.57 us evaluate and 2.78 us commit per decision.
  Observed findings: six six-hour work streaks by residents 50 to 53. Storm pack:
  0 crossings, 84 ferry suspensions, unchanged need pressure.
- 2026-12-17: added `--resident <index>` and `Report::focus`: one inhabitant's own day
  shape, activity entropy, need peaks, bond and conversation counts, the belief they
  carry with its source and age in minutes, memory and observation occupancy, their own
  completed and failed plan counts, and only the findings that name them. Two defects
  came out of reading the real output: the block printed a hunger line for icons, which
  the kernel gives no appetite, and the memory sentence read "below cap at the memory
  cap". `one_life_can_be_inspected_without_changing_the_world` asserts the focused and
  unfocused runs end in the same serialised state, which is what keeps observation out
  of the simulation. 42 release tests pass.
- 2026-12-17: added `Report::metrics`, `Report::diff`, `Report::diff_wall` and
  `Report::same_state` in a new `compare` module, plus `--against <report.json>` and
  `--timings`, so a kernel change can be reviewed as a metric diff. Two design
  decisions came from watching real output: wall-clock metrics are excluded from the
  behaviour diff because they moved by 64% on every run and buried the behavioural
  change, and the diff sorts by the size of the move in either direction because a
  collapse to zero is the change an observer came to read. Verified on a real pair:
  storm against baseline at seed 42 for a week reports `share Wait +670.9%`,
  `crossings 134 -> 0`, `travel max minutes -50%`, `failure partner busy +47.4%`.
  39 release tests pass.
- 2026-12-17: incident. A PowerShell pipeline that indexed a `$null` array wrote an
  empty string over `compare.rs` and destroyed 300 lines that were not yet committed.
  Recovered by rewriting the file from the design recorded in this log, and the full
  suite confirms the rebuild. Rule recorded in `BLOCKERS.md`: never rewrite a source
  file with PowerShell array surgery; use the editor tool.
- 2026-12-17: added `memory` and `shapes`. `memory` reports how full the kernel's
  bounded personal memory is: the kernel drops the oldest memory at 32 and the oldest
  observation at 12, and in the baseline week 24.3% of all resident-samples sit at the
  memory cap with 62 of 70 residents pinned there at once, so the world is shedding its
  history continuously. `shapes` reports the three flattest residents with their own
  24-glyph day, their dominant activity and an activity entropy, which makes a routine
  that has gone flat visible per inhabitant. 34 release tests pass.
- 2026-12-17: added `spread`, the closure rumour's reach. Direct holders are residents
  whose belief names itself as the source, hearsay holders name the speaker they heard
  it from, so the split between reading the sign and hearing about it is measured
  rather than assumed. Baseline, seed 42, one week: 70 of 70 biological residents hear
  it, peak 70 at once, 19 second-hand, first at minute 375. The isolation pack drops
  the hearsay peak to 16, which is the check that the metric responds to a social
  intervention instead of reporting a constant. Recorded the kernel fact behind the
  saturation: nothing ever clears `Agent::belief`, so the count only grows.
- 2026-12-17: added `routine` and `bonds` to the report. `routine` is per settlement
  and hour of day: asleep, working and travelling minutes plus time in the
  resident's own home and workplace, rendered as a 24-glyph day shape. `bonds` is the
  bond network at the end of the window: directed and mutual bonds, mean and peak
  trust, bondless residents and mean conversation partners. Measured baseline, seed
  42, seven days: Kettle Reach `SSSS.....WW..........SSS`, Lantern Bay
  `SSSSS....WWW.........SSS`, 1,183 directed bonds, 347 mutual, mean strength 2.15,
  peak 27, nobody bondless, 8.97 partners each. 33 release tests pass.
- 2026-12-17: fixed four of my own test expectations against real data (the opening
  wake block is not a stall, `Wake` is now a waiting activity, per-resident findings
  need a window of two days, a coarse grid rounds short legs up), and one scenario
  defect (the outage pack must also zero starting stock).
