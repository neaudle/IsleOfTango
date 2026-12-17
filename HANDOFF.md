# Development handoff

## Current objective

2026-12-17. Step 1 complete at 853e646. Step 2 dining anchors complete in sim_core, content/village.toml and sim_preview. Next author door waypoints and interior routes. Reconcile room-local rotation in scene.rs with kernel coordinates and test upper floors and access before changing travel durations. Then address remaining furniture, permissions and ferry constraints. Keep presentation independent and preserve trusted saves.

## Working state

74 residents, two villages. The Bevy preview and VS Code F5 launch work from the previous milestone. CLI owns durable SQLite history and now writes v2 JSON, upgrading v1 using crates/sim_cli/src/v1_layout.json. See docs/ARCHITECTURE.md for key resolution and PROGRESS.md for limitations. No known build failures. Keep canon separate per docs/WORLD.md.

## Verification

Locked release workspace build and tests passed (19). Seed 42 month matched byte for byte across v1 migration and fresh v2. Original local fixtures under target/prekeys12345.json and target/prekeys43200.json, pre-seat v2 reference target/newkeys.json. Latest target/diningfresh.json and target/diningresume.json match. One-day benchmark passed through 1000 residents. Seed 42 Bevy --capture verified six diners and distinct inspector seat numbers in target/inspector-check/target/tango-235.png. Year checks from earlier milestone only.

    cargo build --release --workspace --locked
    cargo test --release --workspace --locked
    cargo run --release -q -p sim_cli -- --seed 42 --days 30 --report
