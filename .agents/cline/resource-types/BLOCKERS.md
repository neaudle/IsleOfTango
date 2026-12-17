# Blockers

- `crates/sim_doctor/Cargo.toml` is discovered by the workspace glob but has no `src\lib.rs`, `src\main.rs`, `[lib]`, or `[[bin]]` target. Cargo fails before compiling `sim_core`. The sim-doctor agent owns that crate; do not modify it.
- `.agents/agent-tools.md` claims `crates/sim_core/src/lib.rs`, `crates/sim_core/src/layout.rs`, and `content/village.toml`. The current shared handoff also describes recipe/crafting work in those files. Preserve and reconcile the live changes before further edits or commits.
- `docs/ARCHITECTURE.md` is under the observability claim and still contains the old fixed-resource-count description; reconcile it with the owner after validation.
