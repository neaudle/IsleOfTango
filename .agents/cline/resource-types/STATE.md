# Agent state

- Objective: add more natural and manufactured resource types without a fixed resource-count ceiling and validate harvest accounting.
- Branch: `main`
- Working tree: resource additions are uncommitted and mixed with active core, content, CLI, documentation, and sim-doctor work. Do not commit shared files.
- Status: the scenario has six authored resources, including provisional salvaged cable and reclaimed steel. `Stats.harvested` is now a resource-sized vector with restore-shape validation; resource workplaces must be unique. Focused catalog and harvest/restore tests are present.
- Verification: Python TOML checks pass with nine resources (six natural, three manufactured), unique workplaces, valid meal references and stable legacy ordering; `git diff --check` passes. `cargo test -p sim_core --release --locked` compiles but only 34/40 tests pass. One failure is a stale exact item-count assertion; five roster/occupancy invariant failures need attribution. Targeted rustfmt finds no formatting issue in the changed files.
- Immediate next action: inspect and classify all six failing tests, fix only regressions caused by the new resource/item catalog, then run focused and workspace suites plus an actual month scenario.
