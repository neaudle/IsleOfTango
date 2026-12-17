# 17 December 2026 / A portion in hand keeps the cafe out of the day

Seed 42, 74 residents, one worker, on top of `36815ad`. The [packing-window
note](hunger-2026-12-17.md) recommended three edits. This is the second one,
measured: *offer the counter option alongside a carried portion, not instead of
it* (`planning.rs:70-91`). The first (the pre-shift wrapping window) was already
rejected at 247 checks to 306 and is not in this checkout. The rule as it stands
is an if/else - `if let Some(item) = packed { … } else if !waiting(service) { … }`
- so a resident with a portion in hand is never offered a counter meal.

The tested edit removed the `else`: the counter branch is scored beside the
carried portion, gated on a permitted route to its room. It keeps the thresholds
(430), the hunger rates, the counter's real stock and minutes, the walking and
ferry times, the on-site eating of a carried portion, and the monthly bounds. The
counter is reached through the knowledge the resident already has - the thin
shelf in front of them, the private retry deadline, the belief that the cafe is
shut - and no distant stock is read, so
`distant_stock_does_not_change_a_private_meal_decision` still holds.

| Seed 42 | one month | | one year | |
| --- | ---: | ---: | ---: | ---: |
| | `36815ad` | with the edit | `36815ad` | with the edit |
| Unmet hunger checks | 6 | **14** | 247 | **391** |
| Episodes | | | 98 | **160** |
| Residents with checks | | | 41 | 40 |
| Peak hunger | 237 / 240 | 223 / 291 | 479 | 471 |
| Portions wrapped | | | 3,904 | 3,942 |
| Meals eaten out of hand | | | 3,902 | 3,942 |
| Meals eaten at a counter | | | 138,690 | 138,432 |
| Openings at 07:00-09:59 | | | 79 | 128 |
| Ferry departures refused by wind | | | 2,884 | 4,667 |
| Ferry at capacity | | | 60 | 179 |
| "counter closed" failures | | | 7,086 | 6,712 |
| "no seat or meal" failures | | | 352 | 324 |

It costs 144 checks, 62 episodes and 8 monthly checks, and all 167 workspace
tests and the doctor's monthly bounds pass with it on disk. The counter shelf
was never the limit: a mean of 219 servings over 06:00-10:00, empty in 0 of
350,400 counter-minutes, both runs.

## Why it does not help

**There are no deleted counter meals to recover here.** The ~12,000 counter
meals the earlier note blames on packing belong to that patch: it wraps 15,884
portions. This checkout wraps 3,904 and eats 3,902, and the counter branch is
already reachable whenever `carried_meal(i)` finds nothing - a portion sleeping
in an owned bag does not close the branch. Opening the branch to fed hands
changed counter meals by -258, not by +12,000: the cafe was not being skipped,
and the island's 142,592 meals a year stayed where they were.

**The added option is close to dead weight.** It outscores the portion in hand
only when the night is already owed (`hunger + body.sleep / 3 + counter.minutes
> 430`) while the portion is not due (`hunger < items[meal].hunger`). The
largest portion the counters cook relieves 250, the common body sleeps 465
minutes (155 of them counted) and the bakery's hour is 35 minutes: the band is
`240 < hunger < 250`. For the chowder at 220 it is empty. Everywhere else the
counter is scored at `a.hunger / 2` against the portion's `a.hunger / 2 + 270`,
and loses.

**So what moves is the tie.** A resident standing in the counter's own room pays
no travel, the two options score the same, and `max_by_key` keeps the last
maximum - the counter, added second. That is the whole effect: an extra sit-down
of `objects[k].minutes` at low hunger, with the wrapped portion left in the bag.
Those minutes shift every later decision of the day, and the island's crossings
land in wind-suspended ferry windows: 1,783 more refusals, 119 more at capacity.
The morning openings the edit was meant to cure rose from 79 to 128.

**The portion still never reaches the morning it is meant to cover.** Eaten at
mean hunger 238 (236 before) with a mean relief of 205, below the line in 3,937
of 3,942 eatings; 391 of 391 checks land on a resident-day that has wrapped
nothing that day, as 247 of 247 did before. The deficit is the overnight gap, and
the overnight gap is the first recommendation's job, not this one.

## Decision

Not merged. `crates/sim_core/src/planning.rs` keeps the if/else, and
`a_portion_in_hand_is_the_only_meal_its_carrier_is_offered` pins it: an evening
that owes a breakfast offers a fed resident exactly one meal, the one in hand,
while the same resident with empty hands is offered exactly one, the counter.
The tested rule is kept as a local, uncommitted patch -
`evidence/cline-hunger/counter-alongside-planning.patch`, in the git-ignored
`evidence/` - and the regression fails when it is applied.

## Reproducing

```
cargo run --release -p sim_cli --example hunger -- 42 365
cargo run --release -p sim_cli -- --seed 42 --days 30 --report --audit
cargo test --release -p sim_core a_portion_in_hand
git apply evidence/cline-hunger/counter-alongside-planning.patch
cargo test --release -p sim_core a_portion_in_hand    # fails: sent to the cafe
cargo run --release -p sim_cli --example hunger -- 42 365
git checkout -- crates/sim_core/src/planning.rs
```

The annual diagnostic is a read-only observer; both year runs used one binary and
reproduce the recorded counts exactly (247 checks, 98 episodes). Logs are in the
same local directory: `base-year-42.txt`, `counter-alongside-year-42.txt`,
`base-month-42.txt`, `counter-alongside-month-42.txt`,
`focused-test-with-change.txt`, `final-tests.txt`. One caveat: the diagnostic
names the most recent failed plan within four hours as an episode's "cause", so
the failure counts above are correlations, and the month figures are the two
settlements' `hungry_checks` from `--audit`.
