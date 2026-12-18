# Build and verify changes

From a worktree root, run the smallest check that covers your change. For a named regression test, use a filter from the test’s name:

```sh
python scripts/verify.py unit -p sim_core monthly_tool_transfers_and_wear_reconcile
python scripts/verify.py check
python scripts/verify.py status
```

The first command runs the named kernel test. `check` runs formatting and static checks without executing tests. `status` shows the latest result for each tier. See [contributor instructions](../AGENTS.md) for the verification policy.

**Docs-only patches:** if Rust is unchanged and `check` fails on an existing workspace format error, report it as a baseline failure and do not reformat unrelated source in the doc patch. Say that you ran a Markdown/diff check, not a passing Cargo check. Patches that change source still need `check` to pass.

## Verification tiers

Run these from any worktree root. Agents pick the cheapest tier that covers the change ([AGENTS.md](../AGENTS.md)).

| Tier | Command | Runs | Dec. 2026 wall time |
| --- | --- | --- | --- |
| static | `python scripts/verify.py check` | `cargo fmt --check`, `cargo check --all-targets` on the headless crates (`--graphics` adds preview and inspector) | 1-2 s warm |
| unit | `python scripts/verify.py unit [-p crate] [filter]` | unit tests of the crates changed in the working tree or branch; a name filter runs in 1-3 s | 2-20 s |
| smoke | `python scripts/verify.py smoke [filter]` | every headless unit test (sim_core, sim_cli, sim_doctor), executables in parallel | 35 s |
| integration | `python scripts/verify.py integration` | smoke plus `tests/` binaries, doc tests, and the graphics crates' build and tests | 45 s warm |
| full | `python scripts/verify.py full --background` | integration plus `#[ignore]` tests, release `sim_cli`, and the replay determinism check | minutes, in the background |
| status | `python scripts/verify.py status` | last result of each tier with commit and log path | instant |

Test tiers compile once with `cargo test --no-run` and launch the test executables directly. Logs and per-binary output go to `target/verify/`. A failed test prints its `failures:` section and log path. Use focused review for documentation. For small code changes, use a focused unit test, static check, or real preview capture as appropriate. Reuse valid evidence for unchanged code. Integration already includes smoke, so one integration run covers both. Reserve broader pre-merge checks for specific risks that focused coverage cannot address.

`cargo test` at the root builds only the headless crates (`default-members`). Name the graphical crates with `-p sim_preview -p sim_inspector`, or use `integration`.

## Worktrees

```powershell
powershell -NoProfile -File scripts/new-worktree.ps1 -Name my-task -Branch claude/my-task
```

Creates `../IsleOfTango-my-task` from `main` and seeds its `target\` from the current checkout. Seeding saves little for the headless crates (the workspace crates always rebuild) but removes the ~220 s Bevy build from a first `integration` run. Keep one `target\` per worktree. Remove finished worktrees (`git worktree remove`) so their targets do not accumulate; a headless target is ~0.75 GB, with graphics ~7 GB.

## Integration batching

Use a dedicated integration worktree and keep targets private. Land routine reviewed changes on local main with focused verification. Reuse valid evidence for unchanged code; do not rerun it during review. Run one integration check on the combined snapshot after six deferred landings or two hours from the first deferral, whichever comes first. Run a broader check before landing when a risky save, replay, scheduling, or crate-contract change cannot be covered by focused verification. Do not run full per merge. Track the tested commit and publish a follow-up for any deferred check. On failure, narrow the suspect range and prioritize a focused fix rather than repeatedly running full.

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
6. **Contention between worktrees.** CPU is the shared resource (memory stayed above 38 GB free, the SSD was not a limit). Four unrestricted agents all finish together at 134 s, so everyone waits for everyone. Machine-wide slot files (`%TEMP%\isleoftango-locks`, released by the OS if a process dies) allow two concurrent compiles (`-j` = cores/2) and one test run. Results: 41 s, 76 s, 113 s, 149 s. Total work takes about 11% longer than unrestricted but the mean wait drops 29% and the first agent is unblocked in a third of the time. Two test slots gave a similar mean (105 s). Name-filtered runs skip the queue. Override with `ISLE_SLOTS_BUILD`, `ISLE_SLOTS_TEST`, `ISLE_SLOTS_FULL`, `ISLE_BUILD_JOBS`, `ISLE_TEST_THREADS`.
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
