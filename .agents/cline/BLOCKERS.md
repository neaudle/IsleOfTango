# Blockers

- `crates/sim_cli/src/main.rs` is under a concurrent observability claim and may currently fail due to its ongoing harvest-pattern and integer-type edits.
- Workspace validation should wait for the observability agent to stabilize owned CLI files, but core-only validation is proceeding independently.
- Release workspace suite: `legacy_active_snapshot` fails with restored seat occupancy 4 vs fresh 1. It is in the observability-owned CLI file and was already present in handoff before this change; exact continuation is awaiting the owning agent or a core migration investigation without editing that file.
