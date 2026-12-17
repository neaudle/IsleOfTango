# Development handoff

## Current objective

2026-12-17. Step 2 ferry capacity/weather service is complete; next roadmap objective is Step 3 household logistics using existing stocks. Before beginning, checkpoint and commit the verified household-bed/preview and ferry work. Ferry service is content-authored: shared bidirectional capacity, wind suspension at departure, departure-time fog delay and reservation rebuild on restore. Its 16-seat/48-km/h/12-minute settings are provisional. Release build and all 31 tests pass. Seed-42 month/year and three-day scaling run completed with zero invariant violations. Fresh/resumed month snapshots match (SHA-256 55AF332ADB2440FB2EAE7223C4FA03D448C2BE48DB8E3E063E6E493E531A96B7). Native capture ran on the RTX 3090 and the beds/cafe frames were inspected. Failure audit showed 153 wind suspensions in the month. See PROGRESS.md for details.

## Working state

74 residents, two villages. Household bed anchors, selectable preview starts and ferry service are implemented but still uncommitted. Changed files should form one coherent checkpoint; preserve the unrelated/earlier edits in the worktree and do not push. `cargo build --workspace --release --locked` and `cargo test --workspace --release --locked` pass (31 tests). Fresh/resumed save comparison passes. Ferry validation includes a core-level legacy fallback test. Temporary preview captures and history database were removed. The current two-village run reports 454 month crossings/680 failures and 5,966 year crossings/8,992 failures. Keep canon separate per docs/WORLD.md.

## Verification

Baseline: `cargo test --workspace --release --locked` passed 27 tests; before ferry changes seed 42 had 586 month crossings/507 failures and 7,720 year crossings/6,730 failures, with no invariant violations. Current verification: workspace release build and all 31 tests pass; fresh/resumed month hashes match; month/year reports and scaling benchmark completed; failure audit confirmed wind closures; native Bevy capture succeeded and beds/cafe were inspected. `git diff --check` passed with line-ending warnings.

    cargo build --release --workspace --locked
    cargo test --release --workspace --locked
    cargo run --release -q -p sim_cli -- --seed 42 --days 30 --report
    cargo run --release -p sim_preview -- 42 --minute 0 --capture
