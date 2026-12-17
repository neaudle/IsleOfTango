# Roadmap

[Wanted features](docs/WANTED.md) tracks the living-world goals. Current priority is shared roads, foot traffic, trail formation and upkeep.

The [two-village baseline](PROGRESS.md) is playable. Step 2 is complete; step 3 is in progress. See [handoff](HANDOFF.md) for current work and verification.

1. Completed in v2. Stabilize the two-village slice. Replace [positional dependencies](docs/ARCHITECTURE.md) with keyed settlement and service references. Validate content before simulation, migrate v1 saves and check resumed replay. Prove the layout works with a third tiny test settlement and compare the default seed 42 month with the baseline.
2. Dining anchors and interior links through doors, stairs and table aisles complete. Public, household, staff and closed entry rules complete. Home bed anchors and ferry capacity/weather service complete. Extend workstation anchors alongside occupational constraints in step 5.
3. In progress for the expanded resource catalog. Route natural edible harvests and nonedible natural/manufactured materials to authored local destinations, persist bounded inventories and origin labels, consume authored daily material use, and let local stock affect work, meal and recipe plans. Continue verifying seed-42 month/year behavior and shortages. Procurement remains deferred until demand is defined for each additional material type.
4. In progress. Expand subjective knowledge beyond one service fact. Competing accounts, selective recall and renewable directional favors are implemented; communication permissions and individual ambitions remain.
5. In progress. Local extraction and workshop production now use keyed recipes, bounded materials and persistent tool output. Next deepen occupational task requirements and product use; then add consent-based remote presence. Keep strategic powers outside everyday personal control.
6. Extend the regional map through measured population and transport increments. Reprofile before enabling parallelism by default. Keep render snapshots disposable and replay deterministic.

7. Regional relief now controls marine harvesting and appears on the Island chart. Catchments now influence spring yield. Next connect terrain to local streets. Keep surveys, ferry approaches and simulation consequences consistent. See [research](docs/RESEARCH.md).

8. Private counter retries complete. Surplus-only packed meals and overnight hunger budgeting complete. Investigate replacing direct stock preferences with observed availability.
