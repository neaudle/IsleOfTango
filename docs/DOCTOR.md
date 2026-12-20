# Diagnose a simulation run

From the repository root, run the doctor to see what residents did over one simulated week:

```powershell
cargo run --release -p sim_doctor -- --seed 42 --days 7
```

The doctor starts a separate simulation and reports what happened. It doesn't change a running Preview or its save. Use `--list` to see scenario names. To run a storm and treat findings as failures:

```powershell
cargo run --release -p sim_doctor -- --list
cargo run --release -p sim_doctor -- --scenario storm --seed 7 --check
```

Defaults are seed 42, the full fixture, seven days, a 15-minute sample grid, and one worker. `--people`, `--days`, `--minutes`, `--chunk`, and `--workers` control the run. `--stall-minutes`, `--failure-loop`, and `--reversals` control detectors. `--check` exits 1 if there are findings or a hunger bound fails. Exit 3 means a determinism check failed or the event reader dropped events.

## Inspecting one life

Use `--resident ID` to see where someone lives and works, what they did that
day, and any problems the report found for them. The `explain` section shows
the options the simulation considered, their scores, and why the resident
did what they did. Read that before assuming they simply got stuck.

```sh
cargo run --release -p sim_doctor -- --days 7 --resident 52
cargo run --release -p sim_doctor -- --days 1 --watch 12 --every 15
```

Use `--watch ID` to add a timeline of their actions, locations and needs.
`--every` sets the sample interval in simulated minutes (60 by default).
The report can use a larger interval to keep the timeline under 512 rows;
it tells you the interval it used.

Needs update when the resident finishes an activity. Hunger may stay flat
through a nap in the report; that alone doesn't mean the simulation stalled.
Icons don't get hungry. Watching a resident doesn't change the run; the
`one_life_can_be_inspected_without_changing_the_world` test checks that.

## Comparing two runs

Use the same scenario, seed and duration on both builds. Save the first
report with `--json`, then give that file to the second build with `--against`.

```sh
cargo run --release -p sim_doctor -- --scenario storm --seed 42 --days 7 --json > earlier.json
cargo run --release -p sim_doctor -- --scenario storm --seed 42 --days 7 --against earlier.json
```

The first line tells you whether the final saved states match. Then look at:

- **Behaviour:** Which totals changed. Add `--timings` for time spent on
  the computer; those numbers aren't part of how the island behaves.
- **Findings:** Which residents the problems happened to. A stall moving
  from one person to another won't change the island-wide total. If the
  report hit its 40-finding limit, it might not show every change.
- **Life:** What changed for one resident. Use `--watch` with the same
  resident in both runs to see the first time their recorded lives differ.

Scripts can compare the reports directly through `Report::metrics`,
`Report::diff`, `Report::diff_wall`, `Report::diff_findings` and
`Report::diff_life`.

## Measurements

- **budget** minutes per activity across the whole roster. Activity minutes are
  exact: every inhabitant is sampled on the sample grid, and each sample owns the
  interval to the next one.
- **routine** per settlement and hour of day: minutes asleep, working and
  travelling, and minutes in the resident's own home and workplace. The text report
  renders it as a 24-glyph day shape, where `S`, `W` and `T` mark the hours in which
  most of the settlement is asleep, working or travelling. A sample is attributed to
  the activity in progress when it started, so the totals add up exactly.
- **bonds** the shape of the bond network at the end of the window: directed bonds,
  mutual bonds, mean and peak trust, residents with no bond at all, and the mean
  number of distinct conversation partners per biological resident.
- **rumour** how far the closure belief spread. A resident who carries the belief
  and names themselves as its source read the sign; a resident who names somebody
  else heard it from them. The report gives the count that ever carried it, the peak
  carried at once, the peak of those that had it second-hand, and the first minute
  anybody heard it. `curve` samples the spread at most once every three simulated
  hours and stops at 64 points. The kernel never drops a belief, so `holders` only
  ever grows; `same_day` is the count the kernel actually acts on, because the kernel
  only avoids a district when the belief is dated today.
- **shapes** the three residents with the flattest window, each with a 24-glyph day
  shape of their own, the activity that owns the most of their minutes, and an
  `entropy` of their activity mix: 0 is one activity the whole time, 1 is a perfectly
  even spread. This is how a routine that has gone flat is visible per inhabitant
  rather than only as a settlement average.
- **variety** the spread of routine variety and conversation over the whole village,
  not only its flattest members: activity entropy as mean, median, minimum and maximum,
  how many inhabitants spend the window on one activity, how many activities each
  inhabitant uses, and the same shape for conversation partners, including how many
  inhabitants have one partner or none. A mean alone hides a village where a tenth of
  the people are isolated, so the tails are published too.
- **memory** how full the kernel's bounded personal memory is. The kernel keeps 32
  memories and 12 observations per resident and drops the oldest, so the report gives
  the mean occupancy, the peak number of residents pinned at the memory cap in one
  sample, and the share of resident-samples that are full. A high share means the
  kernel is dropping old memories continuously, which is the point at which FIFO
  eviction starts to cost the world its history.
- **needs** peak and mean hunger, peak fatigue, strain and cold, minutes above the
  kernel's hunger threshold and unfulfilled meal checks, per settlement.
- **hunger** per-resident hunger and morning episodes, judged against bounds. See
  [Hunger at year scale](#hunger-at-year-scale).
- **travel** completed legs from kernel events, plus sampled leg minutes. Leg
  minutes are only exact on a one minute grid, so the report names its grid.
- **social** talks, assists, declines, interruptions, trust changes, shared reports
  and report-driven meal reroutes.
- **failures** completed-plan failures grouped by the kernel's own reason.
- **kernel** wall milliseconds, resident minutes, actions per thousand resident
  minutes, and the kernel's own evaluate and commit timing per decision.
- **checks** three determinism probes: the same seed replayed, one worker against
  four, and a save plus restore at the midpoint. Each compares a hash of the full
  serialised state, so a state field that stops persisting breaks the run.

## Hunger at year scale

The `hunger` block of the report (`HungerReport`, text section `hunger`) bounds hunger
over a long run, with particular attention to mornings in homes far from a counter.
Icons have no appetite and are left out; every other resident is listed by content
ordinal.

- **threshold** the kernel's own hunger line: a sample is hungry when hunger is above
  430, the value at which the kernel counts an unmet meal check (`actions.rs`). The
  per-settlement `hunger minutes` use the same line.
- **per resident** (`residents`) peak hunger, samples, `hungry_samples` above the
  threshold, `mornings`, `hungry_mornings`, the sampled minutes spent hungry in them
  and the peak hunger in a morning.
- **morning** a morning starts at the first sample after a sleep sample that is not
  sleep, and ends at the first meal or the next sleep. The kernel only ever lowers
  hunger when someone eats, so a sample lower than the one before marks the meal. A
  morning is hungry when a sample inside it is above the threshold. A morning still
  open when the window ends had no meal and counts as hungry if it was. Needs update
  when an activity completes, so a long block shows the hunger of its start until it
  ends; on a coarse grid a waking and a meal in one interval read as a fed morning.
- **distance** each home is attributed to the kernel's own walk estimate
  (`Sim::walk_estimate`, the same route and pace sum the kernel uses for travel) to
  the nearest serving counter, read once before the first advance, so the weather of
  the window cannot move a home between buckets. A home the kernel finds no route
  from counts as far, with no minutes. The cut-offs are the village's own thirds:
  `near` is at or under `near_max_minutes`, `middle` at or under `middle_max_minutes`,
  and the rest `far`. Ties stay together, so a bucket can be smaller than a third.
  `Config::walk_cuts` sets the cut-offs explicitly. Each bucket (`buckets`, always
  near, middle and far) gives its residents, walk range, mornings, hungry mornings and
  share, and peak hunger.
- **bounds** (`Config::hunger_bounds`, echoed as `bounds`) and `checks`, one per
  bound with its limit, measured value and `pass`:

  | bound | default | flag |
  | --- | --- | --- |
  | peak hunger of any resident | 900 | `--peak-hunger` |
  | share of all mornings hungry | 10% | `--hungry-mornings` (whole percent) |
  | share of far-bucket mornings hungry | 15% | `--far-hungry-mornings` (whole percent) |

  `pass` is true only when every bound holds. `--check` exits 1 when a bound fails,
  as it does for findings. The defaults are a first yardstick, set wide of the
  threshold, not tuned to any run; tighten them once a few annual seeds are on record.

Everything here is read from the kernel's public state on the sample grid. Same seed
and config give an identical block, and observing changes nothing: the
`morning_hunger` tests in `crates/sim_doctor/src/metrics/hunger.rs` run two days at
a 15-minute grid on seed 42 and check this.

Run it at year scale on a coarse grid. An hour keeps a year cheap, and the event
ring still has to keep up, so watch `dropped events` (exit 3) and lower `--chunk` if
it moves:

```powershell
cargo run --release -p sim_doctor -- --seed 42 --days 365 --chunk 60 --check
cargo run --release -p sim_doctor -- --seed 7 --days 365 --chunk 60 --json > year-7.json
cargo run --release -p sim_doctor -- --seed 42 --days 365 --chunk 60 --far-hungry-mornings 10
```

A coarser grid misses short hungry spells, so compare runs at the same `--chunk`.
`--against` lists `hungry samples`, `hungry mornings`, `hungry morning share` and
`far hungry morning share` among the behaviour metrics.

## Social fabric and ecology per day

The `fabric` block (`FabricReport`, text section `fabric`) takes one reading at the end
of every simulated day (and at the end of a window that stops mid-day):

- **ties** directed bonds with positive trust between two biological residents, split
  by trust into weak (1 to 13), steady (14 to 26) and strong (27 to 40), with the mean.
- **isolated** biological residents with no tie to or from anybody.
- **wildlife** head counts of seabirds, seals, fish shoals and shellfish
  (`Sim::state().ecology.counts`).
- **flags** any value outside `FabricBounds`, named in the day's row. Defaults: fewer
  than 0.5 ties per resident is collapsed, more than 90% of all possible directed pairs
  is runaway, more than 25% of residents isolated, a species under 20 head has
  collapsed (the kernel floors it at 10) and over 1250 has run away (its cap). Counts
  all zero are the world before its first ecology day and are not flagged.

`--check` exits 1 when any day is flagged. The thresholds are tested in
`crates/sim_doctor/src/metrics/fabric.rs`.

## Findings

Anomalies are diagnostics, not proof that the world is broken. Each finding names
the resident index, settlement and minute.

- **stalled** a resident held one activity and destination for `--stall-minutes`.
  Sleep, icon service and the opening wake block are excluded.
- **failure loop** `--failure-loop` consecutive plan failures by one resident.
- **oscillating** a resident reversed between the same two plans
  `--reversals` times.
- **starved activity** a biological resident never attempted an expected activity.
  Reported only for windows of two days or more, because a weekly cycle needs two
  days to appear.
- **isolated** a biological resident completed no conversation in the window, also
  gated on the window length. Icons are excluded: they converse by design.

The kernel keeps the last 4,096 events. The harness folds the ring after every
sample and reports `dropped events`, which is the count it had to skip. A non-zero
count means the sample grid is too coarse for the roster: lower `--chunk`.

## Scenarios

`--list` prints the packs. `baseline` is the authored fixture. `newcomer` relocates
one resident to an unfamiliar settlement. `storm` keeps wind above the ferry
departure limit. `outage` starts every meal service empty. `isolation` strips one
resident of every bond. A pack prepares a fresh simulation before its first
advance, so a run stays reproducible from its seed. Packs name residents by content
ordinal and never reorder them, so findings stay anonymised.
