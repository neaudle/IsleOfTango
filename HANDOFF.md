# Development handoff

## Current objective

2026-12-17. The kernel, CLI and diagnostics refactor is verified. The other agent is restarting. Check git status, active worktrees and .agents/ before choosing a task. Preserve unrelated .agents/ and docs/FEATURES.md edits. No push requested.

Next available investigation, if unclaimed, is counter meal accounting in sim_core/src/actions.rs (finish and run_plan). One stock unit currently reduces hunger and can add a carried portion. Establish intended serving sizes and bag limits before changing behavior. Keep the home-meal regression in inventory.rs.

## Current state

74 residents across two settlements. Start at [architecture](docs/ARCHITECTURE.md) for module ownership and [content](content/README.md) for the 11 ordered TOML files. The kernel split is ebc6f78 and CLI split is e209740. Main still exports the same public Rust types and uses v2 saves. Service knowledge remains private. Favors are recorded at acceptance and do not produce goods.

## Verification

Locked release build and 111 tests passed. Seed 42 month, year and four-worker continuation from day 15 matched pre-refactor saves. The focused month reports with one and four workers matched all non-timing fields. Seed 7 audit and month save also matched. See [progress](PROGRESS.md).

Run cargo test --release --workspace --locked and cargo build --release --workspace --locked. Observe with target/release/sim_doctor.exe --seed 42 --days 30 --workers 4 --resident 73 or target/release/sim_cli.exe --seed 42 --days 365 --report.
