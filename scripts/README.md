# Replay check (Windows)

From the repository root, build the headless runner and then run:

```powershell
cargo build --release --locked -p sim_cli
pwsh -NoProfile -File scripts/check-replay.ps1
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

# Trace causes in an archived run

Create a SQLite archive with the headless CLI's `--history` flag, then pass
an event ID from the archive or inspector to the tracer:

```powershell
python scripts/trace-event.py run.sqlite 1787 --depth 6 --limit 100
```

This prints the event and follows its causal parents recursively without
modifying the database. A missing parent can mean the event was filtered,
pruned, or belongs to an earlier invocation; use a full archive without
`--brief` or `--retain` for the most context. Repeated parents print once.

# Measure the population scaling limit

```powershell
pwsh -NoProfile -File scripts/check-scaling.ps1 -CliPath ./target/release/sim_cli.exe
```

This repeats the CLI's synthetic population benchmark (five sizes, one and
four workers by default) and saves complete output, measured rows and medians
under `target/scaling-checks`. The executable hash identifies exactly what ran.
Use `-Days`, `-Trials`, `-Workers`, and `-Seed` to vary the experiment. A panic or
partial run leaves raw logs, not a misleading summary. These are five synthetic
sizes in a fixed world, not evidence for the maximum scale or for realistic social
behavior at those sizes. Benchmark away from other builds if comparing timings.
