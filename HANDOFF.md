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
2026-12-17 Codex at 0df4b56 on main. Current priority is splitting sim_core/lib.rs and sim_doctor/metrics.rs by responsibility, preserving public paths, event order, report output and exact replay. Defer serving changes. Avoid CLI shortage worktree edits.
User confirms other agents stopped and requests broad restructuring. Include CLI and diagnostic ownership boundaries. Preserve preexisting .agents edits.
Kernel scheduler extracted from schema, runtime records, bootstrap, persistence, actions, planning, production and weather. Tests redistributed. Validation in progress.

42 release core tests and seed-42 month hash match after module split. Consolidated four tool initialization paths into Content::initial_tool_uses. Rechecking.

42 core tests passed after tool consolidation. Seed-42 year matched the pre-refactor snapshot byte for byte. Core navigation updated. Next CLI and diagnostics.
