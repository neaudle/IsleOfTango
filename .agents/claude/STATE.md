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

## Status 2026-12-17
Slices 1-13 are on `main` (fast-forward merged after each; `claude/living-world` equals main sans others' work). Preview modules mine: activity.rs, smoke.rs, lights.rs, ambient.rs. Capture helpers: `--capture-room N`, `--capture-town X Z SPAN`, `--capture-resident N [--close]`, `--list-carriers`, `--force-rain`.

## Canon vs local inventions (preview only)
Canon read from kernel: acts, rooms, trade/pastime, bag contents, weather, wind, occupancy. Local inventions with no authored backing: gulls, home furnishings, workroom benches/crates, chimneys, window glow, surf foam, wet sheet. They are decor and must never feed back into the kernel.

## 2026-12-17 merge pending
Branch `claude/wanted` (commit 'Pick wild berries on the upper meadow', rebased on main 63ae321) is verified but not fast-forwarded: the main tree has someone's uncommitted edits in crates/sim_core/src/tests.rs (rustfmt of my wild test), and in crates/sim_preview/src/{terrain,main,scene}.rs (regional road ribbons). Once they commit, run `git rebase main` in C:/IsleOfTango-claude2, rerun `cargo test --release -p sim_core -p sim_preview` with CARGO_TARGET_DIR=C:/iot-claude2, then `git merge --ff-only claude/wanted` from C:/IsleOfTango.
