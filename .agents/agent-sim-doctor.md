# Agent claim: behavioural evaluation and diagnostics harness

Agent id: `sim-doctor` (this session). Status: shipped.

## Task

Add a new leaf crate `crates/sim_doctor` that runs reproducible scenarios through the
public kernel API and reports measured behavioural metrics plus structured anomaly
findings: stalled residents, repeated failure loops, decision oscillation, activity
starvation, social isolation, idle share, per-activity minute budgets, throughput and
timing, cross-run and resume determinism checks. Motivation: roadmap 27 (automated
behavioural evaluation) and 23 (causal inspection) have no tooling today; the `--audit`
consumer reports shortages and stock, not inhabitant behaviour, and the kernel ring only
keeps 4,096 events so behaviour cannot be inspected over a month today.

## Files owned

- `crates/sim_doctor/**` (new crate: library, binary, integration test)
- `docs/DOCTOR.md` (usage and metric definitions)
- `.agents/cline/sim-doctor/**` (this agent's working memory)

## Deliberately untouched

`crates/sim_core/**` and `crates/sim_cli/**` are under active concurrent edits
(selective-recall work in flight, `--audit` work uncommitted). `HANDOFF.md`,
`PROGRESS.md`, `README.md`, `docs/ARCHITECTURE.md` and `benchmarks/audit.txt` stay with the
`observability` agent. This crate is a read-only consumer of the public kernel API and the
workspace glob `crates/*` picks it up, so no shared manifest is edited.

## Determinism note

The harness never mutates authoritative state beyond a documented scenario pack that
clones a fresh `Sim` and edits its content before the first advance. Anonymised samples
are stored by resident index, so scenario packs must not reorder `people`.
