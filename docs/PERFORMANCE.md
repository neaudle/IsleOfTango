# Measure simulation performance

From the repository root, run the scaling benchmark:

```sh
cargo run --release -p sim_cli -- --bench --seed 42 --days 3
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

On a quiet host, run the release command three times on the same commit.
Use `--bench-reverse` in place of `--bench` for the second run so worker
counts run in descending order. Keep only complete runs that exit successfully
after comparing every worker count with the one-worker result. Record the host,
commit, cap and per-field medians for each roster and worker count.

The [scaling report](../benchmarks/scaling.txt) records an early fixture and is the place for the next release benchmark. Do not use the old results as a baseline for the current island. Run the benchmark on the target machine before changing the worker threshold.

## Worker-count tuning status (December 2026)

Development-build measurements on an M5 (seed 42, three days, four warm alternating runs each) gave 0.833 s with one worker and 0.803 s with two for the 89-resident village, with overlapping ranges. One exploratory pair gave 2.981 s and 2.554 s at 500 residents, and 10.279 s and 6.289 s at 1,000. These figures are not release measurements, so no threshold or default changed: `MIN_PARALLEL_BATCH` stays 16, `sim_cli` keeps its capped default and Preview still advances the sim on its own thread with `parallel` off. Only scoring runs in parallel. Completion, daily systems and commits stay serial because they write shared state in canonical order. The release matrix above, with batch shapes and the parity check, is pending on a quiet host. Change the threshold only if that matrix shows a clear gain.

The prior exact-commit Validation scenario passed on `4d3e0e373b14`
(`tests::parallel_batch_large_roster_matches_sequential`). The three-run
release matrix is pending. Keep the threshold at 16 until the release
measurements support a tuning decision. A worker-count comparison at 16
can show a throughput gain at that setting. To locate a different crossover,
repeat the release comparison with candidate batch thresholds and require
the same parity check. Keep Preview serial until a same-host Max comparison
with a bounded two-thread pool measures frame tails and simulation throughput.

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

## Preview frame time

The Preview has its own benchmark for the stutter an observer sees. Build a
release Preview and run the smoke pass, which compares the 91-resident village
with the 273-resident island on the same executable:

```sh
cargo build --release -p sim_preview
python3 scripts/frame-bench.py            # add --matrix for every view
```

Or run one roster directly:
`target/release/sim_preview 42 --frame-bench --frame-bench-roster island`.
It writes `target/frame-bench-rN.json`, where N is the resident count.

What a run does: it opens the normal window (1440 x 900, VSync on unless
`--frame-bench-no-vsync`, pipelined rendering on), warms each camera view
while paused so shaders and assets are loaded, then holds a fixed camera at
paused, 20x and Max. The smoke run uses the harbour only (about 30 seconds
after start-up). `--frame-bench-matrix` adds the crowded Reach cafe, the whole
island and Follow+News, about three minutes per roster. Run the matrix in
Validation, not on every commit.

Each row reports:

- `frame_ms`: time from one frame's start to the next, with p50, p95, p99,
  and `frames_over_33ms` and `frames_over_100ms` for visible hitches.
- `main_ms`: main-thread work per frame (`First` to `Last`). `wait_ms` is the
  rest of the interval: waiting on the render thread, the GPU and VSync.
- `refresh_ms` and `handoffs`: the main-thread snapshot handoff in
  `Feed::refresh`, including dropping the replaced snapshot and refreshing
  the ferry fleet, which runs every frame.
- `advance_ms`, `advance_ms_per_sim_minute`, `snapshot_build_ms`,
  `snapshots_missed` and `worker_busy_share`: the simulation thread. At Max
  the thread never sleeps by design. It advances 60 minutes per loop and
  publishes at most every 65 ms, so `worker_busy_share` near 1 at Max is
  expected, not a fault.
- `sim_minutes_per_sec`: simulated minutes advanced per real second.
- `meshes`, `visible_meshes` and `entities`: what the renderer had to
  consider, to tell crowd scaling from fixed scene cost.

The report's `meta` pins the commit (set `ISLE_BUILD_COMMIT` when building),
build profile, OS, graphics adapter, window size, present mode, seed, roster,
warm-up and start-up times (world simulated to the opening minute, and first
frame) separately from the measured rows.

GPU time is not measured. Bevy 0.18's render diagnostics record CPU spans on
Metal, not GPU timings. On a Mac, Apple's Metal HUD (`MTL_HUD_ENABLED=1`) can
show GPU time for the app's own process; don't change system-wide logging
or privacy settings to read more. Without GPU samples, a high `wait_ms` with
low `main_ms` points at rendering but stays unproven.

To decide what to optimize, compare paused with Max at the same camera:

- Frame tails grow at Max while paused stays smooth, and `refresh_ms` p99
  grows with them: the snapshot handoff on the main thread is the cost.
- Frame tails grow at Max and `main_ms` grows without `refresh_ms`: per-frame
  presentation work that follows sim changes, such as figures and labels.
- Frames stay smooth but `sim_minutes_per_sec` drops with the larger roster:
  the simulation itself (`advance_ms_per_sim_minute`), which is proposal
  scoring and daily systems, not rendering.
- Paused is already slow with the larger roster: scene cost that scales with
  residents (`visible_meshes`), independent of the simulation.

Baselines are pending: the first release runs on Mac belong to Validation.
Record them in [the scaling report](../benchmarks/scaling.txt) with the
commit and adapter from the report.

### Material writes only when the value changes

`Assets::get_mut` in Bevy 0.18 always queues `AssetEvent::Modified`, even if
nothing is then changed. The render world then re-extracts and re-prepares
that material on the next frame. `refresh_roads` used to call it on every
road and path material whenever any path's footfall (`tread`) moved, and at
Max that happens on almost every snapshot. It now reads each material first
and writes only those whose colour really changes (a wear band crossed). It
also leaves a road's `Transform` alone unless its width changed. Street lamps
and the light-station beacon do the same for their shared emissive materials,
which were rewritten every frame. What is drawn stays the same, and the
simulation is untouched.

The before/after numbers are pending. Compare `--frame-bench --frame-bench-matrix`
at Max on the parent commit and on this change (same seed, roster `island`, VSync
on): frame p95/p99, `frames_over_33ms`, `main_ms`, `wait_ms` and
`sim_minutes_per_sec`.
