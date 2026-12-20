# Measure simulation performance

From the repository root, run the scaling benchmark:

```sh
cargo run --release -p sim_cli -- --bench --seed 42 --days 3 --workers 4
```

For each roster size the command runs with one worker, then two, four and the requested count (default: the machine's cores, capped at 8), skipping repeats. It stops with an error if any count ends in a different saved world, event total, decision total or newest event than the single-worker run. Each line also reports the shape of the scoring batches: `batches` (non-empty scoring batches), `wide_batches` (batches of at least `MIN_PARALLEL_BATCH`, the only ones that can leave the calling thread), `wide_share` (the fraction of scored residents in those batches) and `largest_batch`. A low `wide_share` means extra workers have nothing to do. A high one, together with `evaluate_ms` that is large compared with `commit_ms + finish_ms + daily_ms`, shows where parallel scoring has headroom. To measure a single month on the standard fixture:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --workers 1 --brief
```

## Historical benchmark results

Windows x86-64, stable Rust release profile opt-level 2. The December 2026 reports are [month](../benchmarks/month.txt), [history](../benchmarks/history.txt), [year](../benchmarks/year.txt), and [scaling](../benchmarks/scaling.txt). They use the older 74-resident fixture for the village case. Raw reports include decision and event throughput, summed proposal and commit times, queue depth and serialized snapshot size. Timing excludes world creation, initial pool setup, final serialization and printing. Commit includes logging and scheduling. Completion processing is outside the two phase timers. The sim_cli summary now also reports completion time (`finish_ms`) and midnight daily-system time (`daily_ms`).

The seed 42 month ran in 0.22728 s without archiving, about 11.4 million simulated seconds per real second. With batched SQLite history it took 1.47046 s including 1.229 s spent flushing. Transactions cover at most 720 minutes. The 335-day continuation ran in 2.45746 s. Serialized state grew from 1,520,664 to 1,672,638 bytes as social ties developed. This is a proxy, not process RSS. At both endpoints the queue had 74 entries, active memories 2,368 entries and the event ring 4,096 entries. The archive counted 4,486 to 5,426 events per complete day during the month.

The archived scaling benchmark covers three days per case with one and four workers. At 74 residents single-threaded throughput was 12.19 million simulated seconds per second versus 9.26 million. At 1,000 the measurements were 860,878 and 893,213. Treat small differences as noisy. Larger populations reuse profiles and expand capacity. They do not represent a populated archipelago. sim_cli now defaults to the available cores, capped at 8; proposal scoring only goes parallel for batches of at least `MIN_PARALLEL_BATCH` residents, and `--workers 1` forces a sequential run. Re-run on target hardware before optimizing.

Those numbers predate the batch threshold. Even with `parallel` set, `Sim::advance` now fans scoring out to rayon only when a batch holds at least `sim_core::MIN_PARALLEL_BATCH` (16) due residents. Smaller batches are scored on the calling thread. Commit order is unchanged. The threshold is a starting guess and has not been measured on target hardware; re-run the benchmark before tuning it. The `parallel_batch*` tests in `crates/sim_core/src/tests.rs` check that parallel and sequential runs agree.

## Worker-count tuning status (December 2026)

Development-build measurements on an M5 (seed 42, three days, four warm alternating runs each) gave 0.833 s with one worker and 0.803 s with two for the 89-resident village, with overlapping ranges. One exploratory pair gave 2.981 s and 2.554 s at 500 residents, and 10.279 s and 6.289 s at 1,000. These figures are not release measurements, so no threshold or default changed: `MIN_PARALLEL_BATCH` stays 16, `sim_cli` keeps its capped default and Preview still advances the sim on its own thread with `parallel` off. Only scoring runs in parallel. Completion, daily systems and commits stay serial because they write shared state in canonical order. The release matrix above, with batch shapes and the parity check, is pending on a quiet host. Change the threshold only if that matrix shows a clear gain.

## Room route planning (December 2026)

Room routes (`Content::route_for`, `route_answer`, `Sim::access`, `planned_route`) used to rebuild the portal lists and run a fresh breadth-first search on every query. Providers ask "can I get there?" many times per decision, so this ran dozens of times per resident choice. [`access/cache.rs`](../crates/sim_core/src/access/cache.rs) now keeps one finished search tree for each starting room and set of *effective* entry rights. Residents share a tree only when the rules of entry admit exactly the same rooms for them: a home that isn't a household room and a job that isn't a staff room count as no rights. Each lookup compares every room's parent link and entry rule with the ones the trees were built on. Any access or connector change (a room closed, opened, added or re-parented) drops all trees at the next query. Travellers' plans aren't touched. Open-ground choice, closures, pacing and weather are still worked out at departure and aren't cached. Answers are identical to a fresh search, so the simulation and its event stream don't change.

The sim_cli summary line now ends with `route_queries`, `route_searches`, `route_expanded` (rooms reached by those searches) and `route_invalidations`, counted from world creation. Before this change every query was a search, so `route_queries` is the old search count and `route_searches` is the new one. These count simulation work only: a cloned world, such as a Preview snapshot or a fork, starts with its own cold cache. To compare timing, run the month benchmark above (`--workers 1` and `--workers 4`) on this commit and on its parent, and compare `elapsed`, `evaluate_ms` and `decisions/s`. `access::tests::shared_route_trees_match_fresh_search_and_follow_a_closure` checks parity, sharing and invalidation, and prints the cached and fresh repeated-query timings.
