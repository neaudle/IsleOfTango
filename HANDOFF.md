# Development handoff

## Current objective
User wants natural shared roads, foot traffic, trail formation and maintenance. See docs/WANTED.md for requested feature list. Replace straight spokes in walk.rs and scene.rs with a shared network for actual travel. Preserve concurrent skills and agent edits, no push.

## 2026-12-17
Counter portions and catchments verified. See PROGRESS.md and docs/RESEARCH.md. Reproduce seed 5 with target/release/sim_preview.exe 5 --minute 43200 --capture-chart. 117 tests passed on isolated release workspace in target/drainbase because concurrent craft changes were unfinished. Reconcile their new weather.precip with daily rain when integrated. Global counter preferences remain.
Isolated road work under target/drainbase. Added shared approaches via visibility graph and weighted joins, persisted surface fields. Still need wear, maintenance, travel cost, rendering, tests and merge.
Shared segment traffic now wears roads and compacts footpaths. Weather affects travel. Workshop repairs spend local material and a work shift. Checking regression runs in isolation.
Replaced preview spokes, aligned vegetation clearance, added live Roads overlay and --capture-roads. Building isolated preview.
Core and month passed. Doctor flagged resident 27 at 7997. Event trace shows successful leisure and conversations at yard 8, not failed travel. Investigating detector.
User clarified master wishlist belongs in WANTED.md and ROADMAP.md only. Road capture displayed 172 compacted sections, 69 repairs. Added road tests and same-room leisure/conversation diagnostic correction.
Validated 805 unique tasks in 36 categories, eight linked milestones and local targets. Kept docs/FEATURES.md unchanged. Road build tests passed 121 tests in isolation. Next multi-seed runs and merge.
