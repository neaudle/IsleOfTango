# Development handoff

## 2026-12-17 / Architectural overhaul on main

Objective complete for this pass. The incoming edits are preserved at 93f90be. The clean baseline was c4b3f3c. The temporary baseline worktree is gone. Earlier agent notes are in Git. The previous inventory syntax, berry tool, favor tracking, save migration and monthly hunger blockers have been resolved.

Read [architecture](docs/ARCHITECTURE.md) and [decisions](docs/decisions/0002-state.md) for ownership. A single ordered roster drives all scheduled residents. Scenario changes go through Sim::initial_state and Sim::restore. Consumers read Sim::state and derived views. Events are atomic. One ItemStack owns count and wear. ResourceStock tracks source, gathered and stored kg. The preview shares the site index and road network. Use fresh v3 saves.

[Verification](PROGRESS.md) covers the release build, formatting, 161 passing tests, a full month, a four-worker resume and a 15-person week. Graphical clients were built and tested without interactive inspection.

## Next work

1. In sites.rs, access.rs, actions.rs and production.rs trace a real door-to-site round trip. Currently regional times are estimates, hauling uses shift arithmetic and outposts have no independent resident schedules.
2. Trace a batch of food into a counter and then a meal. Reconcile direct service harvests and daily replenishment with stored ingredients. Keep private knowledge distinct from availability.
3. Profile realistic population growth before changing simulation resolution. Only 74 residents are active. Synthetic benchmarks override capacities. Tool stacks still identify copies by kind and holder. Resource flows and stock are inspectable but a full economy is open.

Keep the broader [wishlist](docs/WANTED.md) open. No canon or authored population expansion was attempted.
