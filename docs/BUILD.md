# Build and verify changes

From a worktree root, run the smallest check that covers your change. For a named regression test, use a filter from the test’s name:

```sh
python scripts/verify.py unit -p sim_core monthly_tool_transfers_and_wear_reconcile
python scripts/verify.py check
python scripts/verify.py status
```

The first command runs the named kernel test. `check` runs formatting and static checks without executing tests. `status` shows the latest result for each tier. See [contributor instructions](../AGENTS.md) for the verification policy.

## Verification tiers

Run these from any worktree root. Agents pick the cheapest tier that covers the change ([AGENTS.md](../AGENTS.md)).

| Tier | Command | Runs | Dec. 2026 wall time |
| --- | --- | --- | --- |
| static | `python scripts/verify.py check` | `cargo fmt --check`, `cargo check --all-targets` on the headless crates (`--graphics` adds preview and inspector) | 1-2 s warm |
| unit | `python scripts/verify.py unit [-p crate] [filter]` | unit tests of the crates changed in the working tree or branch; a name filter runs in 1-3 s | 2-20 s |
| smoke | `python scripts/verify.py smoke [filter]` | every headless unit test (sim_core, sim_cli, sim_doctor), executables in parallel | 35 s |
| integration | `python scripts/verify.py integration` | smoke plus `tests/` binaries, doc tests, and the graphics crates' build and tests | 45 s warm |
| full | `python scripts/verify.py full --background` | integration plus `#[ignore]` tests, release `sim_cli`, and the replay determinism check | minutes, in the background |
| status | `python scripts/verify.py status` | Each tier shows its last result, duration, age since completion, commit, Git status and log path. `stale` means the commit differs from HEAD. At HEAD, `dirty` means tracked files have staged or unstaged changes and `clean` means they have none. A running tier shows age since start and live progress (phase, executables done, tests passed and failed, elapsed time, executables still running) | instant |

Test tiers compile once with `cargo test --no-run` and launch the test executables directly. Logs and per-binary output go to `target/verify/`. A failed test prints its `failures:` section and log path. Progress lines appear as each executable finishes (`[unit] 3/5 sim_core/sim_core 400 passed 0 failed 12.3s`), and a failing test is named as soon as it happens, while its executable is still running. A heartbeat line with the running executables and their test counts appears every 10 s when nothing else has been printed; `ISLE_PROGRESS_SECS` changes that interval. Use focused review for documentation. For small code changes, use a focused unit test, static check, or real preview capture as appropriate. Reuse valid evidence for unchanged code. Integration already includes smoke, so one integration run covers both. Reserve broader checks for specific risks that focused coverage cannot address.

`cargo test` at the root builds only the headless crates (`default-members`). Name the graphical crates with `-p sim_preview -p sim_inspector`, or use `integration`.

## Time limits

Test times are reported so slow tests are visible. A slow result is not a
failure by itself. Each executable, build and slot wait still has a hard
limit so a hung task cannot tie up verification. Set a longer limit for a
milestone that genuinely requires a long simulation.

| Limit | Default | Override |
| --- | --- | --- |
| Optional per-unit-test budget | Off | `ISLE_TEST_BUDGET_UNIT` (e.g. `10000,30000`) |
| Optional per-integration-test budget | Off | `ISLE_TEST_BUDGET_INTEGRATION` (e.g. `30000,60000`) |
| Hard limit per test executable | 180 s for unit and smoke, 360 s for integration, 900 s for ignored tests | `ISLE_TEST_TIMEOUT` (seconds) |
| Test executable build (after it gets a slot) | 900 s | `ISLE_TEST_BUILD_TIMEOUT` (seconds) |
| Wait for a machine-wide slot | 600 s | `ISLE_SLOT_TIMEOUT` (seconds) |
| Doc tests (`cargo test --doc`, in `integration` and `full`) | 300 s | `ISLE_DOCTEST_TIMEOUT` (seconds) |
| Replay determinism check (in `full`) | 1200 s | `ISLE_REPLAY_TIMEOUT` (seconds) |

The full integration preset has a larger executable budget because concurrent simulation suites can take over three minutes even on a passing run.

The two budget variables take two numbers in milliseconds, warning time first, separated by a comma. `ISLE_TEST_TIMEOUT` sets one value for every executable in the run, so it also replaces the 900 s limit for `#[ignore]` tests. When the doc tests or the replay check run out of time, the script prints `[integration] timed out after 300 s` (or the `full` equivalent) and the tier fails.

### Milestone proofs

A long proof with a reliable short counterpart can be marked `#[ignore = "milestone proof, ..."]`. It runs in the `full` tier (900 s limit) and, by hand, when the work it covers reaches a milestone. Each one has a short routine test that catches the same regression.

| Milestone proof | Warm time | Routine test |
| --- | --- | --- |
| `errands::scenario::residents_go_on_errands_across_a_season_without_going_hungry` (two seeds, errands on and off, 90 days each) | ~80 s | `python scripts/verify.py unit -p sim_core errand_boundary` (~4 s) |
| `invariants::tests::three_seeds_for_a_fortnight_break_no_invariant` (daily audits across 14 days for each seed) | Pending isolated Validation | `invariants::tests::three_seeds_cross_the_first_midnight_without_breaking_invariants` |

To run one by itself, with a 900 s limit:

```
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib errands::scenario::residents_go_on_errands_across_a_season_without_going_hungry -- --ignored --exact
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib invariants::tests::three_seeds_for_a_fortnight_break_no_invariant -- --ignored --exact
```

For a warm `sim_core` library timing audit, build the test executable once
with `cargo test -p sim_core --lib --no-run`. Run the printed executable from
`crates/sim_core` during an idle test slot and retain the full output so every
test over 10 seconds is visible. Use the default dev profile and record the
thread count with the result. For a serial measurement with a 900-second cap:

```
RUSTC_BOOTSTRAP=1 perl -e 'alarm 900; exec @ARGV' /absolute/path/to/test-exe -Z unstable-options --report-time --test-threads=1
```

### Reading the results

After a test run, the script prints one row per test executable. The row starts with `ok`, `FAIL` or `TIME`. If you explicitly enabled a per-test budget, going over it also produces a `FAIL` row.

Under each `FAIL` or `TIME` row the script also prints one `rerun:` line for each failing or unfinished test, ready to paste: `python scripts/verify.py unit -p CRATE NAME` for a unit test, or `python scripts/verify.py integration NAME` for a test in a crate's `tests/` folder. In the ignored-tests phase of `full` the line is a `cargo test ... -- --ignored --exact` command instead, because the tiers do not run ignored tests on their own. A passing run prints no `rerun:` lines.

A `TIME` row means the executable hit the hard limit and was killed. Usually a simulation loop hung: a loop waited for something that never happened, so it never ended. Under the row the script prints:

1. `Unfinished tests:` followed by test names. The script asks the executable for its full list of tests (with the same name filter) and removes every test that has a result line (`ok`, `FAILED` or `ignored`) in the log. What is left had started but not finished, or had not started yet. Tests run in parallel, so the list can hold several names. The hung test is among them. To find it, run each name alone with the `rerun:` lines printed under the row. The one that hits the limit again is the hung test. If the list cannot be read, the script says `Could not list unfinished tests` or `none listed`.
2. The last 40 lines of that executable's output, and the path of the full log under `target/verify/`.

Every test run ends with `slowest tests`: the five slowest tests across all executables, with their times. Use it to spot tests that have gotten slower.

## Worktrees

```powershell
powershell -NoProfile -File scripts/new-worktree.ps1 -Name my-task -Branch claude/my-task
```

Creates `Worktrees\Game\my-task` beside the main checkout (standard layout: `<project>\Game` and `<project>\Worktrees\Game`; on a plain clone it falls back to a sibling `IsleOfTango-my-task`) from `main` and seeds its `target\` from the main checkout. Seeding saves little for the headless crates (the workspace crates always rebuild) but removes the ~220 s Bevy build from a first `integration` run. Keep one `target\` per worktree. Remove finished worktrees (`git worktree remove`) so their targets do not accumulate; a headless target is ~0.75 GB, with graphics ~7 GB.

## Integration batching

Push routine game changes first; run focused verification on the exact landed
commit in the background. Keep pre-push privacy and protected-file checks in
place. See the [testing guide](TESTING.md) for how to choose a focused check.
Run one `integration` check on combined main after six landings, or two hours
if changes are waiting. Do not run `full` per merge. On failure, narrow the
suspect range and prioritize a repair instead of repeatedly running `full`.

## Historical build measurements

Measured on 18 December 2026 on Windows 10, Ryzen 7 5800X3D (8 cores, 16 threads), 64 GB RAM, NVMe SSD, and Rust 1.100.1. Builds in other worktrees on the same machine can affect timings. Re-measure before changing the workflow.

"Before" is main at `1c2fbfd` (dev profile `opt-level=0`, `link.exe`, whole workspace, agents using `cargo test --release`, the most common command in the handoff history). All timings alone on the machine unless noted. Edits append a function to `crates/sim_core/src/sky.rs`; `scripts/bench-build.ps1` reproduces them.

| Workload | Before | After |
| --- | --- | --- |
| Cold dev build, workspace (Bevy included) | 105 s | n/a: headless default is 42-55 s; graphics add ~220 s once |
| Cold release build, workspace | 229 s | unchanged (release profile untouched) |
| Edit, then `cargo test -p sim_core --release` (build + 113 tests) | 28.8 s (15.8 s of it build) | `verify.py unit -p sim_core`: ~20 s (1.6 s build) |
| Edit, then `cargo test --release --workspace` (build + all tests) | 146.7 s (37.9 s build) | `verify.py integration`: 45 s, graphics crates included |
| Edit, then check | `cargo check` not in the habit; `fmt --check` 0.5 s | `verify.py check`: 1.6 s |
| sim_core test suite in the dev profile | 106 s | 16 s |
| sim_doctor lib suite in the dev profile | more than 80 s (one test 80 s) | ~25 s (that test 10 s) |
| New worktree, first headless build | 42-55 s cold | 34 s after `new-worktree.ps1` seeding (workspace crates must rebuild) |
| New worktree, first `integration` run (graphics included) | 273 s cold build + 45 s | 74 s total after seeding from a donor that has built graphics (3.6 GB copied) |
| Four agents, each editing then running `smoke` at once | not measured (would be ~4x unrestricted) | first result 41 s, mean 95 s, last 149 s; unrestricted: all four at 134 s |

### What dominated, and what was done about it

1. **Test execution in the unoptimized profile.** A cold look at the old cold workspace build showed 105 s wall for 685 s of summed compile time (parallelism 6.5x), but incremental rebuilds were already cheap (sim_core 1.7 s, workspace 6.4 s). The time went to running simulations unoptimized: even `sky::moon_cycles_through_its_phases` took 4.3 s, and sim_core's suite 106 s. `opt-level=1` gave 0.87 s and 16 s; `opt-level=2` was equal within noise and `opt-level=1` links no slower. Incremental compilation stays on, so sim_core rebuilds in under 2 s. Release builds were the agents' workaround (15.8 s per edit, no incremental); that is no longer needed.
2. **One serial test.** `isolation_tracks_completed_contact_instead_of_initial_bonds` looped 21 week-long worlds and cost 80 s, longer than everything else combined. Seeds are independent, so they now run on rayon with the same per-seed assertions plus the same final check.
3. **Graphics dependencies in every build.** Bevy and egui are 440 of 492 compile units. `default-members` now keeps them out of plain `cargo build/test/check`. Opt-level 1 makes a cold Bevy build slower (dev workspace from scratch is now 273 s inside `integration`, versus 105 s at opt-level 0), which is why it is paid only by the batched integration worktree, once, and amortized by seeding.
4. **Linker.** `rust-lld` (ships with the toolchain, set in `.cargo/config.toml`) cut workspace relinks from 6.1 s to 4.3 s. Linking is a small part of the total.
5. **Test binaries ran one after another.** `cargo test` executes binaries sequentially. `verify.py` runs them concurrently: the headless suites took ~58 s serially, 33 s in parallel.
6. **Contention between worktrees.** CPU is the shared resource (memory stayed above 38 GB free, the SSD was not a limit). Four unrestricted agents all finish together at 134 s, so everyone waits for everyone. Machine-wide slot files (`%TEMP%\isleoftango-locks`, released by the OS if a process dies) allow two concurrent compiles (`-j` = cores/2) and one test run. Results: 41 s, 76 s, 113 s, 149 s. Total work takes about 11% longer than unrestricted but the mean wait drops 29% and the first agent is unblocked in a third of the time. Two test slots gave a similar mean (105 s). Name-filtered runs skip the queue. Override with `ISLE_SLOTS_BUILD`, `ISLE_SLOTS_TEST`, `ISLE_SLOTS_FULL`, `ISLE_BUILD_JOBS`, `ISLE_TEST_THREADS`, `ISLE_PROGRESS_SECS` (seconds between heartbeat lines, default 10). Time limits (see [Time limits](#time-limits)) are overridden with `ISLE_TEST_TIMEOUT`, `ISLE_TEST_BUDGET_UNIT` and `ISLE_TEST_BUDGET_INTEGRATION`.
7. **A race the concurrency test exposed.** `a_broken_report_is_named_not_guessed` wrote a temp file with no process id in its name, so concurrent worktrees deleted each other's file and failed at random. Its name now includes the process id. Write new tests that touch shared locations the same way.

### Measured and rejected

- **sccache.** Headless cold build 42 s without, 41 s with a warm cache (68 hits, 10 misses): the critical path is proc-macros and build scripts, which it does not cache, plus the workspace crates. For a cold Bevy workspace it hit 73% but took 187 s against 183 s uncached, because build scripts embed their `OUT_DIR`, which differs per worktree, and the misses cascade to every dependent. Not worth a required tool.
- **One shared `CARGO_TARGET_DIR` for all worktrees.** Registry dependencies are shared perfectly (a second worktree compiled nothing), but so are the workspace crates: Cargo decides freshness for path crates from source mtimes, so a worktree whose files are older than another worktree's build is silently treated as up to date, and an alternating pair would rebuild or, worse, reuse the other's code. Builds would also serialize on Cargo's directory lock. Do not do this.
- **Seeding instead.** `scripts/new-worktree.ps1` checks the branch out first, then copies a donor's `target\` (0.75 GB headless, 0.8 s; 3.6 GB with graphics). Dependencies are fresh, workspace crates rebuild because their sources are newer, and each worktree keeps a private target directory.
- **Reduced-detail or mocked simulation for tests.** Not done. The simulation tests exercise the real kernel; faster execution came from the compiler profile and parallelism, not weaker tests.

### Bottlenecks observed in that run

- **Longest single tests**: `errands::scenario::residents_go_on_errands_across_a_season_without_going_hungry` (~15 s), `inventory::tests::monthly_tool_transfers_and_wear_reconcile` (~8 s), and several sim_doctor week-long evaluations (10-20 s each under parallel load). They set the floor of `smoke` (~33 s); the next gain is splitting or shortening them, which needs a decision about what each one must prove.
- **sim_core compile**: 14 s cold, 1.6-2 s incremental; it is one crate, so a change anywhere in it recompiles most of it. Splitting content parsing from the kernel would help only if the rebuild rate justifies it; measure first.
- **Cold graphics build** (273 s); paid once per target directory.
- **Machine saturation**: four agents running `smoke` together are CPU-bound. The slots bound the damage but cannot create CPU.

## Tools

- `scripts/verify.py` as above. `scripts/bench-build.ps1 -Label x` repeats the edit-and-rebuild benchmark. `python scripts/timings-summary.py` summarizes the newest `cargo build --timings` report (`cargo test --no-run --timings`).
- Per-test times: `RUSTC_BOOTSTRAP=1 <test exe> -Z unstable-options --report-time` (the executable path is printed by `cargo test --no-run`).
