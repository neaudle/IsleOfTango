# Development handoff

## Current objective

2026-12-17. Verified renewable favors and two-sided partner counts. Fixed mutual trust counting in sim_doctor/src/metrics.rs. Seed 42 month had 372 reciprocal positive pairs vs 628 reported. Added independent directed-edge test in tests/evaluation.rs. All 109 tests passed, report confirmed 372. Next fix home meals in sim_core/src/lib.rs. Finishing a meal checks only the first occupied inventory slot and can erase hunger without using food when equipment precedes the meal.

## Coordination

Check git status, worktrees and .agents/ before editing. Preserve cline resource-types, tools and sim-doctor records and observability CLI audit claim. Their earlier no-target, roster and CLI failures predate integration. See .agents/agent-{tools,observability,sim-doctor}.md and .agents/cline/. No push requested.

## Current state

74 people in two villages. Keyed resources, multi-input recipes, tool wear, carried items and storage are integrated at 1e52c37. CLI audit and sim_doctor diagnostics are present. Keep simulation authoritative, knowledge private and local inventions separate from canon. See ROADMAP.md and docs/ARCHITECTURE.md.

Use content/README.md for the 11 embedded TOML files and docs/ARCHITECTURE.md for module ownership. social.rs owns contact and favors, knowledge.rs owns service reports and memory. One favor per direction, recorded at acceptance. No task output from help yet.

## Verification

Locked release workspace build and 109 tests passed. Seed 42 month matched day-15 restore, including four-worker checks in sim_doctor. Year completed without invariant failures. See PROGRESS.md. Existing unused mut warning in sim_core container test. Run cargo test --release --workspace --locked and cargo build --release --workspace --locked.
