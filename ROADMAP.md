# Roadmap

The [two-village baseline](PROGRESS.md) is playable. Step 2 is complete; step 3 is in progress. See [handoff](HANDOFF.md) for current work and verification.

1. Completed in v2. Stabilize the two-village slice. Replace [positional dependencies](docs/ARCHITECTURE.md) with keyed settlement and service references. Validate content before simulation, migrate v1 saves and check resumed replay. Prove the layout works with a third tiny test settlement and compare the default seed 42 month with the baseline.
2. Dining anchors and interior links through doors, stairs and table aisles complete. Public, household, staff and closed entry rules complete. Home bed anchors and ferry capacity/weather service complete. Extend workstation anchors alongside occupational constraints in step 5.
3. Complete for the bounded material slice. Route harvests to authored local destinations, persist bounded nonedible material inventory, consume authored daily material use, and let local meal/service stock and storage state affect work and meal plans. Seed-42 month/year audits and a 3-day scaling run are complete; continue monitoring shortages and material flows. Procurement is deferred until demand is defined for additional material types.
4. In progress. Expand subjective knowledge beyond one service fact. Competing accounts, selective recall and explicit mutual-help outcomes are implemented; communication permissions and individual ambitions remain.
5. Add detailed occupational and machine service constraints, then consent-based remote presence. Keep strategic powers outside everyday personal control.
6. Extend the regional map through measured population and transport increments. Reprofile before enabling parallelism by default. Keep render snapshots disposable and replay deterministic.
