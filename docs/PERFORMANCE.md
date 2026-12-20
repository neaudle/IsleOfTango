# Measure simulation performance

From the repository root, run the scaling benchmark:

```sh
cargo run --release -p sim_cli -- --bench --seed 42 --days 3 --workers 4
```

The benchmark tries one, two, four and the requested number of workers,
skipping repeats. Without `--workers` it uses the machine's core count, up to
eight. It also checks that more workers give the same result as one worker:
the same saved island, decision count, event count and newest event.

To tell whether more workers might help:

- `wide_share` is the share of residents scored in groups large enough to split
  across workers. If it's low, extra workers have little to do.
- `evaluate_ms` measures the time spent choosing what residents should do. If
  most time is in `commit_ms`, `finish_ms` or `daily_ms` instead, extra scoring
  workers won't fix that.
- `largest_batch` shows the largest group that chose at the same time.

To measure a single month on the standard fixture:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --workers 1 --brief
```

## Compare runs

Use the same machine, build profile, seed, roster size, and number of simulated days. Compare elapsed time, scoring time and time spent applying decisions. Timing excludes world creation, worker-pool setup, final serialization and printing. Snapshot bytes measure saved state, not total process memory.

The [scaling report](../benchmarks/scaling.txt) records an early fixture and is the place for the next release benchmark. Do not use the old results as a baseline for the current island. Run the benchmark on the target machine before changing the worker threshold.

## Worker-count tuning status (December 2026)

Development-build measurements on an M5 (seed 42, three days, four warm alternating runs each) gave 0.833 s with one worker and 0.803 s with two for the 89-resident village, with overlapping ranges. One exploratory pair gave 2.981 s and 2.554 s at 500 residents, and 10.279 s and 6.289 s at 1,000. These figures are not release measurements, so no threshold or default changed: `MIN_PARALLEL_BATCH` stays 16, `sim_cli` keeps its capped default and Preview still advances the sim on its own thread with `parallel` off. Only scoring runs in parallel. Completion, daily systems and commits stay serial because they write shared state in canonical order. The release matrix above, with batch shapes and the parity check, is pending on a quiet host. Change the threshold only if that matrix shows a clear gain.

## Room route planning (December 2026)

Residents ask whether they can reach a room many times while choosing what to
do. The [route cache](../crates/sim_core/src/access/cache.rs) remembers one
search per starting room and set of access rights. People can share a search
only if they can enter the same rooms. Opening, closing, moving or adding a
room clears the old answers on the next lookup. Trips already underway keep
their plans. Outdoor routes, walking pace and weather still depend on current
conditions and aren't saved here.

The benchmark reports how often the game asks for a route (`route_queries`),
actually searches (`route_searches`), visits rooms in those searches
(`route_expanded`), and clears old answers (`route_invalidations`). A copy of
the simulation starts with no saved routes.

To check whether a cache change helped, run the same month on the old and new
revisions and compare `elapsed`, `evaluate_ms` and `decisions/s`. The
`access::tests::shared_route_trees_match_fresh_search_and_follow_a_closure`
test checks that cached routes match fresh searches, including after a closure.
