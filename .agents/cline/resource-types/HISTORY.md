# History

- 2026-12-17: added two locally invented nonedible resource entries (salvaged cable and reclaimed steel), bringing the authored scenario to six resource entries. Added nearby salvage landmarks and documented these assumptions as local inventions in `docs/WORLD.md`.
- 2026-12-17: removed the fixed four-resource resolver limit, made harvest totals a `Vec<usize>` initialized and validated against authored content during restore, and rejected duplicate resource workplaces. Added catalog-growth and material harvest/restore tests.
- 2026-12-17: Python TOML parsing confirmed six resources and six unique workplaces. Targeted layout rustfmt and `git diff --check` passed. `cargo test -p sim_core --release --locked` could not load the workspace because `crates/sim_doctor/Cargo.toml` declares no target; no simulation result is claimed.
