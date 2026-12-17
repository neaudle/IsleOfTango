# Blockers / dependencies for other agents

- Kernel has no workstation or tool object: preview derives bench positions from room geometry.
  If a kernel workstation reservation lands, `activity::station` should read it instead.
- `Room.domain` is authored in no content file; room trade cannot select the tool yet.
- Main worktree does not compile with others' uncommitted skills edits at times; build here instead.
