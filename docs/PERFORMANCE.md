# Measure simulation performance

From the repository root, run the scaling benchmark:

```sh
cargo run --release -p sim_cli -- --bench --seed 42 --days 3 --workers 4
```

For each roster size the command runs once with one worker and once with the requested worker count. To measure a single month on the standard fixture:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --workers 1 --brief
```

## Historical benchmark results

Windows x86-64, stable Rust release profile opt-level 2. The December 2026 reports are [month](../benchmarks/month.txt), [history](../benchmarks/history.txt), [year](../benchmarks/year.txt), and [scaling](../benchmarks/scaling.txt). They use the older 74-resident fixture for the village case. Raw reports include decision and event throughput, summed proposal and commit times, queue depth and serialized snapshot size. Timing excludes world creation, initial pool setup, final serialization and printing. Commit includes logging and scheduling. Completion processing is outside the two phase timers. The sim_cli summary now also reports completion time (`finish_ms`) and midnight daily-system time (`daily_ms`).

The seed 42 month ran in 0.22728 s without archiving, about 11.4 million simulated seconds per real second. With batched SQLite history it took 1.47046 s including 1.229 s spent flushing. Transactions cover at most 720 minutes. The 335-day continuation ran in 2.45746 s. Serialized state grew from 1,520,664 to 1,672,638 bytes as social ties developed. This is a proxy, not process RSS. At both endpoints the queue had 74 entries, active memories 2,368 entries and the event ring 4,096 entries. The archive counted 4,486 to 5,426 events per complete day during the month.

The archived scaling benchmark covers three days per case with one and four workers. At 74 residents single-threaded throughput was 12.19 million simulated seconds per second versus 9.26 million. At 1,000 the measurements were 860,878 and 893,213. Treat small differences as noisy. Larger populations reuse profiles and expand capacity. They do not represent a populated archipelago. sim_cli now defaults to the available cores, capped at 8; proposal scoring only goes parallel for batches of at least `MIN_PARALLEL_BATCH` residents, and `--workers 1` forces a sequential run. Re-run on target hardware before optimizing.

Those numbers predate the batch threshold. Even with `parallel` set, `Sim::advance` now fans scoring out to rayon only when a batch holds at least `sim_core::MIN_PARALLEL_BATCH` (16) due residents. Smaller batches are scored on the calling thread. Commit order is unchanged. The threshold is a starting guess and has not been measured on target hardware; re-run the benchmark before tuning it. The `parallel_batch*` tests in `crates/sim_core/src/tests.rs` check that parallel and sequential runs agree.
