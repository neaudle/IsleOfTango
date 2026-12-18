# Script quick reference

For routine verification, start with the [build and verification guide](../docs/BUILD.md). The scripts below check replay, trace an archived event, or measure scaling.

## Replay check (Windows)

From the repository root, build the headless runner and then run:

```powershell
cargo build --release --locked -p sim_cli
powershell -NoProfile -File scripts/check-replay.ps1
```

The check compares SHA-256 hashes of three saves at the same absolute minute:
a fresh single-worker run, a fresh multi-worker run, and a run resumed with
multiple workers from a single-worker checkpoint. By default it uses seed 42,
ends at minute 43200, resumes from minute 12345, and compares one and four
workers. Override these with `-Seed`, `-EndMinute`, `-SplitMinute`, and `-Workers`.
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

This prints the event and follows its causal parents recursively without
modifying the database. A missing parent can mean the event was filtered,
pruned, or belongs to an earlier invocation; use a full archive without
`--brief` or `--retain` for the most context. Repeated parents print once.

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
