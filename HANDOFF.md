# Development handoff

## Current objective
User wants natural shared roads, foot traffic, trail formation and maintenance. See docs/WANTED.md for requested feature list. Replace straight spokes in walk.rs and scene.rs with a shared network for actual travel. Preserve concurrent skills and agent edits, no push.

## 2026-12-17
Counter portions and catchments verified. See PROGRESS.md and docs/RESEARCH.md. Reproduce seed 5 with target/release/sim_preview.exe 5 --minute 43200 --capture-chart. 117 tests passed on isolated release workspace in target/drainbase because concurrent craft changes were unfinished. Reconcile their new weather.precip with daily rain when integrated. Global counter preferences remain.
