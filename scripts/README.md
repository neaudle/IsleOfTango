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
