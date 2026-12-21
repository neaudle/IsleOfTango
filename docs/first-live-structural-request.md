# First live Game structural request

The saved prompt for Game job `playtest-pottering-visible-at-home`, attempt 2,
contains the revised structural feedback example. Its worker report filed
“Make seed-timed sim tests set up their own premise.” The Game queue's
`structural-filed:playtest-pottering-visible-at-home:2` record points to
`game/structural-10b73a9351d78e5dfa3acac9`.

The request lists **game queue operator** as the triage owner and
**Simulation** as the proposed implementation owner. Its linked job is
`structural-10b73a9351d78e5dfa3acac9`, distinct from the origin job. Both the
request and linked job are proposed. The request records one origin, so live
duplicate merging is unverified. There is no recorded landing for the linked job.

## Delivery gate

The first slice changes `after_the_season` in
`crates/sim_core/src/second_trade.rs` to store the grapnel and wait for the
dormant dawn. The filing requires both `sim_core` library tests to pass on
the base and the delivery branch:

- `second_trade::tests::a_bare_patch_opens_no_trade_until_the_host_has_worn_gear`
- `second_trade::tests::an_occupied_bench_or_mended_gear_gets_no_second_hand`

The origin report records a failure on the base, so the base portion of the
gate needs explicit evidence during triage. Record the base SHA and both test
results, then have Validation record both results for the exact pushed
delivery SHA. Carry the gate into any existing job chosen during triage and
keep the trade-opening and bench-occupancy assertions. Retirement of the
fixed-day setup remains gated on that evidence.
