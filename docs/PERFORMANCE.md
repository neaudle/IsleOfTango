# Measure simulation performance

From the repository root, run the scaling benchmark:

```sh
cargo run --release -p sim_cli -- --bench --seed 42 --days 3 --workers 4
```

For each roster size the command runs with one worker, then two, four and the requested count (default: the machine's cores, capped at 8), skipping repeats. It stops with an error if any count ends in a different saved world, event total, decision total or newest event than the single-worker run. Each line also reports the shape of the scoring batches: `batches` (non-empty scoring batches), `wide_batches` (batches of at least `MIN_PARALLEL_BATCH`, the only ones that can leave the calling thread), `wide_share` (the fraction of scored residents in those batches) and `largest_batch`. A low `wide_share` means extra workers have nothing to do. A high one, together with `evaluate_ms` that is large compared with `commit_ms + finish_ms + daily_ms`, shows where parallel scoring has headroom. To measure a single month on the standard fixture:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --workers 1 --brief
```

## Compare runs

Use the same machine, build profile, seed, roster size, and number of simulated days. Compare elapsed time, scoring time and time spent applying decisions. Timing excludes world creation, worker-pool setup, final serialization and printing. Snapshot bytes measure saved state, not total process memory.

The [scaling report](../benchmarks/scaling.txt) records an early fixture and is the place for the next release benchmark. Do not use the old results as a baseline for the current island. Run the benchmark on the target machine before changing the worker threshold.

## Worker-count tuning status (December 2026)

Development-build measurements on an M5 (seed 42, three days, four warm alternating runs each) gave 0.833 s with one worker and 0.803 s with two for the 89-resident village, with overlapping ranges. One exploratory pair gave 2.981 s and 2.554 s at 500 residents, and 10.279 s and 6.289 s at 1,000. These figures are not release measurements, so no threshold or default changed: `MIN_PARALLEL_BATCH` stays 16, `sim_cli` keeps its capped default and Preview still advances the sim on its own thread with `parallel` off. Only scoring runs in parallel. Completion, daily systems and commits stay serial because they write shared state in canonical order. The release matrix above, with batch shapes and the parity check, is pending on a quiet host. Change the threshold only if that matrix shows a clear gain.

## Room route planning (December 2026)

Room routes (`Content::route_for`, `route_answer`, `Sim::access`, `planned_route`) used to rebuild the portal lists and run a fresh breadth-first search on every query. Providers ask "can I get there?" many times per decision, so this ran dozens of times per resident choice. [`access/cache.rs`](../crates/sim_core/src/access/cache.rs) now keeps one finished search tree for each starting room and set of *effective* entry rights. Residents share a tree only when the rules of entry admit exactly the same rooms for them: a home that isn't a household room and a job that isn't a staff room count as no rights. Each lookup compares every room's parent link and entry rule with the ones the trees were built on. Any access or connector change (a room closed, opened, added or re-parented) drops all trees at the next query. Travellers' plans aren't touched. Open-ground choice, closures, pacing and weather are still worked out at departure and aren't cached. Answers are identical to a fresh search, so the simulation and its event stream don't change.

The sim_cli summary line now ends with `route_queries`, `route_searches`, `route_expanded` (rooms reached by those searches) and `route_invalidations`, counted from world creation. Before this change every query was a search, so `route_queries` is the old search count and `route_searches` is the new one. These count simulation work only: a cloned world, such as a Preview snapshot or a fork, starts with its own cold cache. To compare timing, run the month benchmark above (`--workers 1` and `--workers 4`) on this commit and on its parent, and compare `elapsed`, `evaluate_ms` and `decisions/s`. `access::tests::shared_route_trees_match_fresh_search_and_follow_a_closure` checks parity, sharing and invalidation, and prints the cached and fresh repeated-query timings.
