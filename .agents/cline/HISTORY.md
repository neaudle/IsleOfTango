# History

- 2026-12-17: restored repository handoff, confirmed branch `main` and inspected concurrent work. `cargo test -p sim_core --release --locked` passed 28 release tests. Core resource delivery tests cover service routing, bounded material inventory, restore and legacy empty inventory.
- 2026-12-17: added optional authored `daily_use` for nonedible resources, added a 29th core test for two daily depletion cycles, and fixed day refresh to run even when `advance` ends on an empty event batch. `cargo test -p sim_core --release --locked` passed 29 tests.
- 2026-12-17: 30-day seed-42 run ended with 434 crossings, 559 failures, and zero invariant violations. Water/basalt harvest reached 2380/1345 kg. 365-day seed-42 run ended with 5504 crossings, 7807 failures, and zero invariant violations; water/basalt harvest reached 9080/3020 kg. Release workspace tests passed 28/29 tests; `legacy_active_snapshot` remains a CLI-owned blocker.
- 2026-12-17: committed Step 3 consumption/depletion as `893a9e1`. Three-day 15/74/100/500/1000 benchmark completed with 1 and 4 workers; no invariant reports. Remaining workspace suite blocker is `legacy_active_snapshot`.
