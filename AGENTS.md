# Working on Isle of Tango

These rules apply to every agent (Claude Code, Codex, runner workers) and to manual sessions. `CLAUDE.md` only imports this file. Read [HANDOFF.md](HANDOFF.md) for current open issues, then only the relevant code, tests, and links in [docs/README.md](docs/README.md). Do not load old progress logs or the whole wishlist by default.

## Simulation and content

- A single simulation owns live state. Mutate it only inside `sim_core`; edit detached scenarios before `Sim::restore`. Emit truthful event payloads and keep resident knowledge separate from world truth. Rendering and camera distance do not change simulation rules. Keep canon separate from inventions, preserve authored TOML array order, and don't script outcomes or map social traits to species.

## Worktrees, branches and landing

- Work in your own worktree, never in another agent's. Create one with `powershell -NoProfile -File scripts/new-worktree.ps1 -Name <task> -Branch <agent>/<task>`; it goes under `Worktrees\Game\` in the standard layout. Keep build targets private to each checkout. Never overwrite, stash, or reset edits you did not make.
- Branch prefixes: `<agent>/<task>` for your own work; `pipeline/<job>/aN` belongs to the runner (do not edit, rebase or delete those); `draft/*` holds preserved, unmerged experiments, which change only when someone selects one for integration.
- Land only verified slices, by fast-forward or a reviewed merge, on a clean local `main`. Remove your worktree when the work has landed or been abandoned.
- Keep `main` in sync with `origin`. Before landing, `git fetch origin` and bring local `main` up to `origin/main` (fast-forward, or rebase your branch onto it and re-verify if it moved). Right after a slice lands, `git push origin main`. Push only fast-forwards: never force-push, and if the push is rejected, fetch and integrate rather than overwrite. Push only `main`; `<agent>/*`, `pipeline/*` and `draft/*` branches stay local unless the owner asks.
- How the project folders, the runner and manual sessions fit together is in the runner repository's `OPERATING.md` (in the standard layout, `..\Runner\OPERATING.md`).

## Verification and evidence

- Use the smallest applicable verification in [docs/BUILD.md](docs/BUILD.md): a focused `unit -p CRATE FILTER`, static `check`, or a real preview capture. Reuse proof for unchanged code. No routine unfiltered smoke, integration, or full run per commit or review. Integration already includes smoke; run it on the combined snapshot after several landings or before a risky change lands. Record deferrals and regressions; do not waive a known failure introduced by the change.
- Visible or behavioral changes need evidence, not only passing tests: a preview screenshot (`scripts/capture-visual.py`), a before/after pair, or a simulation trace (`sim_cli` stories or `scripts/trace-event.py`). Put it in the change description or `docs/visual/`.
- Update [FEATURES.md](docs/FEATURES.md) for shipped behavior and limits. Leave a short current blocker in HANDOFF.md only when another agent needs it; use Git for old work and log history.
