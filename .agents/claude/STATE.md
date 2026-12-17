# Claude agent state (observable-life agent)

- Scope: what an observer sees. Owns `crates/sim_preview/src/activity.rs` and the
  preview's figure/room fitting. Does not change sim_core rules, content or sim_doctor.
- Worktree: `C:/IsleOfTango-claude`, branch `claude/living-world` (cut from main 38213e6).
  Build with `CARGO_TARGET_DIR=C:/iot-claude-target` (seeded from main's release cache).
  Never touch the main worktree's uncommitted work (Cline's `.agents/cline`, walk.rs, sim_doctor).
- The supervisor's harbor work is in `C:/IsleOfTango-teko-harbor` (touches scene.rs, roads.rs).
  My scene.rs edits are in the figure-arm block and the non-bed room fit-out: expect a small
  merge there.
- Verify visually: `sim_preview.exe 42 --minute 5100 --capture-room 5` writes target/room.png;
  `--capture` writes target/tango-*.png; `--capture-resident N`.
- Next: see BACKLOG.md.
