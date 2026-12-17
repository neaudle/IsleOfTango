# Agent claim: tools in the item system

## Objective

Integrate durable tools with authored workplace recipes. Tools should improve
harvest output from matching local storage or a resident's carried inventory,
wear through use, persist their condition, and appear in structured events.
Workplace-specific tools must be crafted rather than issued for free.

## Files owned

- `crates/sim_core/src/lib.rs`
- `crates/sim_core/src/layout.rs`
- `content/village.toml`
- `docs/SIMULATION.md`
- `.agents/cline/HISTORY.md`
- `.agents/cline/BLOCKERS.md`

## Coordination

Preserve the pre-existing item, meal, container and CLI diffs. The user
authorized integrating tools with the existing item model. `HANDOFF.md`,
`crates/sim_cli/**`, `docs/ARCHITECTURE.md`, `.agents/cline/STATE.md`,
`.agents/cline/BACKLOG.md` and `crates/sim_doctor/**` remain outside this
claim because they contain concurrent changes.

## Validation blocker

`cargo test -p sim_core --lib --locked` currently stops before compilation:
the workspace discovers `crates/sim_doctor`, whose manifest has no declared
target. Do not repair that crate from this task.
