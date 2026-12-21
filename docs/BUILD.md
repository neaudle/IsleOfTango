# Build and verify changes

From a worktree root, run the smallest check that covers your change. For a named regression test, use a filter from the test’s name:

```sh
python scripts/verify.py unit -p sim_core a_workplace_tool_handover_return_and_wear_reconcile
python scripts/verify.py check
python scripts/verify.py status
```

The first command runs one simulation test. `check` checks formatting and compilation without running tests. `status` shows the latest results. See [how to choose a useful check](TESTING.md) before reaching for a bigger one.

## Verification tiers

Run these from the root of your worktree. Each step does more work than the
one above it. Start with the check that can actually catch your mistake.

| What you need | Command | What it checks |
| --- | --- | --- |
| Does it format and compile? | `python scripts/verify.py check` | Formatting and compilation of crates that run without a window. Add `--graphics` for Preview and Inspector. |
| Does this one behavior work? | `python scripts/verify.py unit -p CRATE NAME` | Tests whose names match `NAME` in one crate. Leave out `-p CRATE` to check changed crates, or leave out `NAME` to run all unit tests in the selected crates. |
| Do the basic tests still pass together? | `python scripts/verify.py smoke` | Unit tests for the crates that run without a window. |
| Does combined main hold up? | `python scripts/verify.py integration` | Smoke, integration tests, doc tests and the graphics crates. Run this in Validation, not after every edit. |
| Do the slower checks still hold? | `python scripts/verify.py full --background` | Integration, ignored long tests, a release build and a replay check. |
| What ran and when? | `python scripts/verify.py status` | The last result, time, commit and log path for each group. A stale result is from a different commit. A dirty result included uncommitted changes. |

The script builds the test executables once, then runs them directly. Watch
their progress in the terminal and look in `target/verify/` for full logs.
Plain `cargo test` at the repo root skips Preview and Inspector; ask for those
crates by name or use the integration check.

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
| `inventory::tests::monthly_tool_transfers_and_wear_reconcile` (30 days for each of three seeds) | Pending isolated Validation | `inventory::tests::a_workplace_tool_handover_return_and_wear_reconcile` |
| `social::monthly_favors_reconcile_with_accepted_exchanges` (30 days with a midpoint restore) | Pending isolated Validation | `social::favors_reconcile_with_accepted_exchanges_across_restore` (five days with a midpoint restore) |

To run one by itself, with a 900 s limit:

```
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib errands::scenario::residents_go_on_errands_across_a_season_without_going_hungry -- --ignored --exact
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib invariants::tests::three_seeds_for_a_fortnight_break_no_invariant -- --ignored --exact
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib inventory::tests::monthly_tool_transfers_and_wear_reconcile -- --ignored --exact
perl -e 'alarm 900; exec @ARGV' cargo test -p sim_core --lib social::monthly_favors_reconcile_with_accepted_exchanges -- --ignored --exact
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

## When builds get slow

- Check whether the worktree is waiting for a shared build slot or actually
  compiling. Don't launch a second copy while the first is waiting.
- Separate the time to compile from the time to run the test. A fresh
  graphics build can take much longer than rerunning a warm test.
- Keep a worktree's build output separate from unrelated checkouts. Sharing a
  single target directory can cause Cargo to rebuild project crates as you
  switch between worktrees.
- For a useful comparison, use the same machine, profile and command before
  and after your change. Record whether the build was already warm. See
  [simulation performance](PERFORMANCE.md) if the game itself is slow.

## Tools

- `scripts/verify.py` as above. `scripts/bench-build.ps1 -Label x` repeats the edit-and-rebuild benchmark. `python scripts/timings-summary.py` summarizes the newest `cargo build --timings` report (`cargo test --no-run --timings`).
- Per-test times: `RUSTC_BOOTSTRAP=1 <test exe> -Z unstable-options --report-time` (the executable path is printed by `cargo test --no-run`).
