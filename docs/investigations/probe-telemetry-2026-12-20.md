# Named-probe telemetry review, 2026-12-20

Question: do live Game named probes give matched warm and cold Preview
outcomes that Validation can measure?

Answer: not yet. The runner keeps only deferral lines, so the review is
pending until it records every probe invocation.

## What the runner keeps today

`game_probe.py` appends one line to `game-probe-deferrals.log` in each attempt
folder, and only when a probe is deferred. A completed probe leaves no record.

Across all 127 retained attempt logs:

| Deferral reason | Lines |
| --- | --- |
| Probe reached the 30-second limit (plus two shorter budget remainders) | 106 |
| Cold Preview, no local Bevy render artifacts | 29 |
| Cargo suite or build via worker PATH | 17 |
| Another probe active, or malformed scenario | 2 |

## Acceptance items

- Sample sizes: cold 29 (three-request threshold met). Warm completions: 0
  recorded, so the three-probe threshold is not met. Timeouts have unknown cache state.
- Assertion reach: 0 for cold deferrals, since no test started. Unknown for
  warm runs and timeouts: no record.
- Elapsed and dependency-build seconds: not recorded per probe. The only
  figure is a 43.05 s Validation pass, which is not Game probe time.
- Exact-SHA handoffs: the cold handoff scenario is written, but only
  `54d9e3373315d6a17a4b6deaa9b782f27fdec9be` is matched to a passing
  Validation result. The other 28 cold handoffs and all timeouts are unmatched.
- Cargo builds on the live Game lane: none started by the cold path.
- Exact named workloads: the deferral lines do not name crate, target or test,
  so workloads cannot be matched.

## What would close it

A runner-owned JSON line per probe: SHA, crate, target, test, cache state,
outcome, elapsed seconds, compile seconds, tests passed. That change is in the
runner's `game_probe.py`, outside this repository. Once it has three warm
and three cold records, repeat this review from that log.

## Repeat review, 2026-12-20 (blocked: no telemetry yet)

The precondition is not met, so no table was refreshed. `game_probe.py` (last
change `37979ac`) still only appends deferral lines. No per-probe JSON log
exists anywhere under the runner state, so there are 0 warm and 0 cold
telemetry records. Sample sizes, assertion reach, elapsed seconds,
dependency-build seconds and exact-SHA matches are all unrecorded and stay
marked pending above. The retained deferral logs are still 127 files. Repeat
this review once the runner-owned JSON line lands and holds three warm and
three cold records.
