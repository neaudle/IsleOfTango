# Agent state (sim-doctor)

- Objective: behavioural evaluation and diagnostics tooling for the kernel, as an
  independent read-only consumer of the public kernel API.
- Branch: `main`. Crate: `crates/sim_doctor` (new leaf crate, workspace glob `crates/*`).
- Status: shipped and green. 39 release tests pass (`cargo test -p sim_doctor
  --release --locked`): 31 library, 4 binary, 4 integration. Commits: `Add behavioural
  evaluation and diagnostics harness`, `Measure the daily routine and the bond
  network`, `Measure how the closure rumour spreads`, `Measure memory pressure and
  per-resident routine shapes`, and the run-comparison follow-up.
- Verified behaviour, seed 42, 74 residents, seven days: state `16d71428bdc92f28`,
  replay, worker and resume checks all identical, 23,077 completions, 8,925
  decisions, 134 crossings, 0 dropped events, 55 ms for 745,920 resident minutes,
  1.57 us evaluate and 2.78 us commit per decision, 6 stall findings (residents
  50-53 chain work blocks for six hours), 0 failure loops, 0 reversals, 0 starved,
  0 isolated. Budget: Sleep 30.1%, Personal 18.7%, Work 18.6%, Eat 9.8%, Travel 8.4%.
- Storm pack, same seed and week: 0 crossings and 84 ferry suspensions, with the
  same need pressure, so the ferry is the only cross-settlement dependency.
- Immediate next action: nothing is blocked. Candidate follow-ups are in
  `BACKLOG.md`.
- Do not touch: `crates/sim_core/**` and `crates/sim_cli/**` (two other agents are
  mid-edit there: `authored_meals_and_carried_items_persist_and_restore` in the
  kernel and `audit_folds_every_event_without_touching_the_kernel` in the CLI are
  red in the shared tree), `HANDOFF.md`, `PROGRESS.md`, `README.md`,
  `docs/ARCHITECTURE.md`, `docs/FEATURES.md`, `docs/SIMULATION.md`, `docs/WORLD.md`,
  `content/village.toml`, `benchmarks/audit.txt`, `.agents/cline/*.md`,
  `.agents/cline/resource-types/`, `.agents/agent-observability.md`,
  `.agents/agent-tools.md`.
- Files owned: `crates/sim_doctor/**`, `docs/DOCTOR.md`,
  `.agents/agent-sim-doctor.md`, `.agents/cline/sim-doctor/**`.
- Note: `.agents/cline/STATE.md`, `BACKLOG.md`, `HISTORY.md` and `BLOCKERS.md`
  belong to the mainline agent. This agent keeps its memory in this subdirectory.
- Shell note: Windows PowerShell `Set-Content -Encoding utf8` writes a BOM; use the
  editor tool for Rust sources.
