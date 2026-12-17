# Development handoff

## Current objective

2026-12-17. Continue research-led visible world slices. Regional relief and rough-sea harvesting verified. Next investigate the outage food-search loop via sim_doctor --scenario outage --days 3 --seed 5 --resident 0. Distinguish personal knowledge of failed counters from public sea conditions. Preserve other agents' resource work, .agents and docs/FEATURES.md. No push.

## Current state

74 residents across two settlements. See docs/ARCHITECTURE.md and content/README.md. Core geography.rs owns relief and directional fetch. production.rs gates marine work. Preview Island chart uses bridge.rs and panel.rs. Survey landmarks take precedence over approximate relief. The local Bevy ground is still flat. Counter meal accounting remains open. Check git status, worktrees and agent claims before editing.

## Verification

Locked release workspace build and 113 tests passed. Seed 42 year and seeds 42/7 months ran. Day 15 plus four-worker continuation matched direct month. See PROGRESS.md and docs/RESEARCH.md. Reproduce screenshot with target/release/sim_preview.exe 42 --minute 723 --capture-chart. Output target/chart.png.
