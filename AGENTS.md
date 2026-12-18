# Working on Isle of Tango

Read [HANDOFF.md](HANDOFF.md) for current coordination, then only the relevant code, tests, and links in [docs/README.md](docs/README.md). Do not load old progress logs or the whole wishlist by default.

## Coordination

- **Cline is paused after SharedCarry.** Do not launch, restart, or assign Cline new work unless nudl asks. SharedCarry may still be finishing; check the live worktree before changing files it owns. Do not wait on a Cline review or contribution to move your own work forward.
## Simulation and content

- A single simulation owns live state. Mutate it only inside `sim_core`; edit detached scenarios before `Sim::restore`. Emit truthful event payloads and keep resident knowledge separate from world truth. Rendering and camera distance do not change simulation rules. Keep canon separate from inventions, preserve authored TOML array order, and don't script outcomes or map social traits to species.
## Worktrees and landing

- Use an isolated worktree; use `scripts/new-worktree.ps1` when a seeded build helps. Keep build targets private to each checkout. Never overwrite, stash, or reset concurrent edits. Land only verified slices on clean local main; no push unless asked.
## Verification and handoff

- Use the smallest applicable verification in [docs/BUILD.md](docs/BUILD.md): a focused `unit -p CRATE FILTER`, static `check`, or a real preview capture. Reuse proof for unchanged code. No routine unfiltered smoke, integration, or full run per commit or review. Batch integration already includes smoke; run it after six deferred landings or two hours from the oldest one, whichever comes first. Use a broader gate early only for a specific risk that focused checks can't cover. Record deferrals and regressions; do not waive a known failure introduced by the change.
- Update [FEATURES.md](docs/FEATURES.md) for shipped behavior and limits. Leave a short current blocker or handoff only when another agent needs it; use Git for old work and log history.
