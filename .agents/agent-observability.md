# Agent claim: run audit and shortage observability

Agent id: `observability` (this session).
Status: in progress.

## Task

Add a deterministic full-run audit report to `sim_cli` (`--audit`) that folds every
kernel event during a run and reports shortages, failure reasons, service stock
minima, harvest flows and per-settlement needs. Motivation: `PROGRESS.md` records an
ad-hoc "failure audit showed 153 wind suspensions" and asks to keep monitoring needs
under reduced travel; the kernel ring buffer only keeps 4,096 events, so post-run
inspection of a month run is not possible today. This gives roadmap step 3
(household logistics) a measurable shortage and needs baseline.

## Files owned

- `crates/sim_cli/src/main.rs` (audit consumer, tests)
- `README.md`, `docs/ARCHITECTURE.md` (one line each)
- `benchmarks/audit.txt` (seed 42 month audit evidence)
- `HANDOFF.md`, `PROGRESS.md` (progress notes)

## Deliberately untouched

`crates/sim_core/**` (roadmap step 3 household logistics work belongs to the mainline
agent per `HANDOFF.md`), `content/village.toml`, preview and inspector crates.

## Notes

No kernel change was needed: `State`, `Stats`, `Event` and `Sim::get` are already public.
The audit reads the event ring after each advance, so a chunk must stay inside the
4,096-event window; `--audit` therefore shrinks the CLI advance chunk with roster size,
which is behaviour-neutral (the `continuation_and_workers` test already proves chunk
boundaries do not change the snapshot).
