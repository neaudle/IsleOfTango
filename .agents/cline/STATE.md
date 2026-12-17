# Agent state

- Objective: maintain and document the project while preserving the concurrent observability agent's claimed CLI and progress files.
- Branch: `main`
- Working tree: mainline core, layout, content and docs are already modified plus concurrent observability CLI changes.
- Status: competing service-account handling remains in concurrent core edits and has a focused test. The speculative recall experiment was reverted. The sim-doctor manifest currently blocks Cargo validation.
- Immediate next action: wait for `crates/sim_doctor/Cargo.toml` to gain a target, then rerun core/workspace tests and commit only validated work.
