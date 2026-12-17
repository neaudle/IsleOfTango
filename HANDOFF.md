# Development handoff

Updated 2026-12-17 against simulation commit `f41272f` on `main`. Check `git status --short --branch` and `git log -3 --oneline` before resuming. Preserve unrelated edits.

## Current objective

The next simulation task is [roadmap step 1](ROADMAP.md), replacing positional settlement and meal references. No migration work has started. The repository handoff, maintenance instructions, roadmap and architecture updates are complete. Local documentation links resolved. Check the separate preview work below before editing shared files.

## Completed and partial work

- The deterministic kernel runs 74 residents across Kettle Reach and Lantern Bay. The CLI supports v1 JSON saves and optional SQLite history. The egui inspector and Bevy preview display the simulation. See [run instructions](README.md) and [milestone evidence](PROGRESS.md).
- Movement is room-scale. Props lack interaction anchors. The preview retains recent events only. Use the CLI for durable history. One closure belief drives meal rerouting. Daily replenishment masks shortages and depleted stone has no replacement path.
- The wider island remains background. Follow [world precedence and local inventions](docs/WORLD.md) when interpreting the [original brief](docs/BRIEF.md).

## Verification

Rechecked on 2026-12-17 from the repository root. Release build and all 15 tests passed. At minute 43,200 the CLI matched the [recorded month](PROGRESS.md) with 95,049 completions, 507 failed actions, 586 crossings, 203 reroutes and zero invariant violations. Visual checks and year-long results are from the previous milestone only.

```powershell
cargo build --release --workspace --locked
cargo test --release --workspace --locked
cargo run --release -q -p sim_cli -- --scenario village --seed 42 --days 30 --report
```

## Next steps

1. Before changing the schema, preserve a trusted v1 save mid-run and the uninterrupted seed 42 result. Use fresh paths under `target/`.
2. Trace [v1 assumptions](docs/ARCHITECTURE.md) from `content/village.toml` through `crates/sim_core/src/lib.rs` and `social.rs`. Add a checked resolver for settlement, room and service keys. Test duplicate, missing and invalid references.
3. Replace positional lookups across core, CLI and both clients. Migrate v1 snapshots before restore. Check active travel, meals, stock and beliefs against uninterrupted replay at the same minute.
4. Exercise a tiny third settlement with noncontiguous room ordering in tests. Keep the default roster unchanged. Repeat release checks and investigate any seed 42 differences before marking step 1 complete.

## VS Code preview launch

Complete. [.vscode/launch.json](.vscode/launch.json) starts the release preview with `random`. The user pressed F5 and the preview window opened with seed 787448440. See [README](README.md) for replay. Formatting, release workspace build and all 15 tests passed. Seed 42 reached minute 43200 with 586 crossings. No preview work pending.
