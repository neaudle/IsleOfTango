# Development handoff

## Current objective

2026-12-17. Step 1 at 853e646. Step 2 dining seats at 59f397d, shared walks at 1546b0a and structured permissions in crates/sim_core/src/access.rs. Workshop and forge staff access is provisional for new runs. Historical saves retain embedded permissions. Next connect remaining furniture to room paths, then implement ferry capacity and weather, preserving reservations across save/load. Keep simulation independent from presentation. See docs/SPATIAL_MODEL.md and docs/ARCHITECTURE.md.

## Working state

74 residents, two villages. The Bevy preview and VS Code F5 launch work from the previous milestone. CLI owns durable SQLite history and now writes v2 JSON, upgrading v1 using crates/sim_cli/src/v1_layout.json. See docs/ARCHITECTURE.md for key resolution and PROGRESS.md for limitations. No known build failures. Keep canon separate per docs/WORLD.md.

## Verification

Release workspace build and 25 tests passed. Seed 42 month target/access-check/fresh.json matched target/walk-check/fresh.json except for two staff entry rules. Resuming target/walk-check/mid.json reproduced its prior month byte for byte. One-day benchmark through 1,000 passed. Bevy --capture verified cafe admission label target/access-check/target/tango-235.png. Year run and original v1 replay last exercised at 1546b0a. See PROGRESS.md.

    cargo build --release --workspace --locked
    cargo test --release --workspace --locked
    cargo run --release -q -p sim_cli -- --seed 42 --days 30 --report
