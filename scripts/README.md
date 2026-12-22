# Script quick reference

For routine verification, start with the [build and verification guide](../docs/BUILD.md). The scripts below check replay, trace an archived event, or measure scaling.

## Name a test for Validation

`python scripts/test-path.py FUNCTION_NAME` prints the exact
`Validation: {"scenario":[...]}` line for a Rust test: crate, target and full
module path. It reads the source, so nothing is built. `--check` followed by
a written line, or by CRATE TARGET TEST, says whether Validation will find it. See
[Naming a Validation scenario](../docs/TESTING.md#naming-a-validation-scenario).
`python -m unittest test_test_path`, run from `scripts/`, checks the resolver.

## Preview frame benchmark

`python3 scripts/frame-bench.py` runs a release Preview twice on the same
executable, once with the curated village and once with the full island, and
prints matched frame-time, sim-thread and handoff rows. Build first with
`cargo build --release -p sim_preview`. Add `--matrix` for every view; that
longer run belongs in Validation. See
[Preview frame time](../docs/PERFORMANCE.md#preview-frame-time).

## Replay check (Windows)

From the repository root, build the headless runner and then run:

```powershell
cargo build --release --locked -p sim_cli
powershell -NoProfile -File scripts/check-replay.ps1
```

The script checks that three runs save the same bytes at the same minute:
one run with a single worker, one with several workers, and one that starts
with a single worker then resumes from a save with several. It uses seed 42
and compares one and four workers by default. Use `-Seed`, `-EndMinute`,
`-SplitMinute`, and `-Workers` to change the setup.
Use `-CliPath` to check an existing executable without running another build.

A fresh results directory under `target/replay-checks` keeps the logs and
saves for investigation. The script fails on a CLI error, missing save,
or mismatch. Identical saves cover this scenario and executable only;
this is not a blanket cross-platform or multi-seed determinism guarantee.

## Trace causes in an archived run

From the repository root, create a SQLite archive, then give the tracer an event ID from that run. Replace `1787` with the event you want.

```powershell
cargo run -p sim_cli -- --seed 42 --days 7 --history run.sqlite
python scripts/trace-event.py run.sqlite 1787 --depth 6 --limit 100
```

This prints the event and works backward through what caused it, without
changing the database. It prints each cause once. If a cause is missing,
the archive may have left it out, dropped it, or started after it happened.
Use a full archive without `--brief` or `--retain` for the most context.

## Measure population scaling

```powershell
powershell -NoProfile -File scripts/check-scaling.ps1 -CliPath ./target/release/sim_cli.exe
```

This runs five trials of the CLI’s synthetic population benchmark by default, with 30 simulated days per case and one and four workers and saves complete output, measured rows and medians
under `target/scaling-checks`. The executable hash identifies exactly what ran.
Use `-Days`, `-Trials`, `-Workers`, and `-Seed` to vary the experiment. A panic or
partial run leaves raw logs, not a misleading summary. These are five synthetic
sizes in a fixed world, not evidence for the maximum scale or for realistic social
behavior at those sizes. Benchmark away from other builds if comparing timings.
