# Development handoff

## Current objective

2026-12-17. Roadmap step 1 complete. Begin step 2 with stable dining seats and authored interaction anchors in sim_core, content/village.toml and the sim_preview bridge, scene and pose code. Then add door waypoints and interior routes, permissions and ferry constraints. Keep presentation independent and preserve trusted saves.

## Working state

74 residents, two villages. The Bevy preview and VS Code F5 launch work from the previous milestone. CLI owns durable SQLite history and now writes v2 JSON, upgrading v1 using crates/sim_cli/src/v1_layout.json. See docs/ARCHITECTURE.md for key resolution and PROGRESS.md for limitations. No known build failures. Keep canon separate per docs/WORLD.md.

## Verification

Locked release workspace build and tests passed (18). Seed 42 month matched byte for byte across v1 migration and fresh v2. Original local fixtures under target/prekeys12345.json and target/prekeys43200.json, v2 reference target/newkeys.json. Visual and year checks from earlier milestone only.

    cargo build --release --workspace --locked
    cargo test --release --workspace --locked
    cargo run --release -q -p sim_cli -- --seed 42 --days 30 --report
