# Development handoff

## Current objective

2026-12-17. Verified inventory extraction and home meal accounting after the content and social changes. Next audit service meals in sim_core/src/lib.rs (finish, eat_update). One stock unit currently reduces hunger and can add a carried portion. Check intended serving sizes, bag limits and legacy counter behavior before changing stock accounting. Preserve the home-meal test in inventory.rs.

## Coordination

Check git status, worktrees and .agents/ before editing. Preserve cline resource-types, tools and sim-doctor records and observability CLI audit claim. Their earlier no-target, roster and CLI failures predate integration. See .agents/agent-{tools,observability,sim-doctor}.md and .agents/cline/. No push requested.

## Current state

74 people in two villages. Keyed resources, multi-input recipes, tool wear, carried items and storage are integrated at 1e52c37. CLI audit and sim_doctor diagnostics are present. Keep simulation authoritative, knowledge private and local inventions separate from canon. See ROADMAP.md and docs/ARCHITECTURE.md.

Use content/README.md for the 11 embedded TOML files and docs/ARCHITECTURE.md for module ownership. social.rs owns contact and favors, knowledge.rs owns service reports and memory. One favor per direction, recorded at acceptance. No task output from help yet.

## Verification

Locked release workspace build and 110 tests passed. Seed 42 month and year matched pre-inventory-refactor saves. Month matched day-15 restore. sim_doctor checks one and four workers. Seed 7 month also passed invariants. See PROGRESS.md for hashes and behavioral measurements.

Run cargo test --release --workspace --locked and cargo build --release --workspace --locked. For observations run target/release/sim_doctor.exe --seed 42 --days 30 and target/release/sim_cli.exe --seed 42 --days 365 --report.
