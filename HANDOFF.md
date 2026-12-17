# Development handoff

## Current objective

2026-12-17. Step 1 complete at 853e646. Step 2 dining seats at 59f397d, followed by shared door, stair and dining paths in crates/sim_core/src/walk.rs and both clients. Next centralize private, restricted and public access checks across routing and inspector overlays. Validate unreachable goals before scheduling. Then remaining furniture anchors and ferry capacity/weather. Keep simulation independent from presentation. See docs/SPATIAL_MODEL.md for spatial limits.

## Working state

74 residents, two villages. The Bevy preview and VS Code F5 launch work from the previous milestone. CLI owns durable SQLite history and now writes v2 JSON, upgrading v1 using crates/sim_cli/src/v1_layout.json. See docs/ARCHITECTURE.md for key resolution and PROGRESS.md for limitations. No known build failures. Keep canon separate per docs/WORLD.md.

## Verification

Release build and all 22 tests passed. Seed 42 fresh and resumed saves under target/walk-check match at minute 43,200. Original target/prekeys12345.json replay and fresh run equal target/diningfresh.json after removing door_x. Legacy doors remain centered. Year run and one-day benchmark through 1,000 completed. Bevy --capture checked cafe frame target/walk-check/target/tango-235.png. See PROGRESS.md.

    cargo build --release --workspace --locked
    cargo test --release --workspace --locked
    cargo run --release -q -p sim_cli -- --seed 42 --days 30 --report
