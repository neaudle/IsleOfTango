# Backlog

1. `[done]` Added a half-local-population meal reserve so planning diverts before the preferred counter reaches exhaustion.
2. `[active]` Material stores saturate at capacity (water 1780/1800, basalt 1195/1200) with `daily_use` below inflow; add maintenance demand or surplus export so extraction stops by demand, not by a full store.
3. `[next]` Add deterministic per-resource balance and destination stock to `--report` (inventory is currently invisible there; `--audit` is owned by the observability agent).
4. `[later]` Finish crossed-day rollover verification and commit.
5. `[later]` Add a core test that a nonedible harvest routes to the settlement center (currently only covered by a scratch test).
6. `[later]` Extend subjective knowledge with competing accounts and recall.
7. `[later]` Add detailed workstation and machine-service constraints.
8. `[later]` Add consent-based remote presence and regional transport increments.
9. `[later]` Decide the fate of `crates/sim_cli/examples/probe.rs` (keep as a scenario tool with a docs note, or delete).

