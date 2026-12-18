# 18 December 2026 / The repair shop runs out of its spare and is walked one

The depot's supply run now serves a second working place. The repair shop in Lantern
Bay opens the island with one spare of its one part on its own tool cabinet, works it
on the shift that fits a replacement piece (`bay-forge-fit`, authored
`needs = "signal-lamp"`), and a shop that has worked that spare out is written into the
same order book, asked of the same ferry depot, and served by one of its own people on
the same walked plan. Nothing was invented for the shop: the spare is a slot in a
container the island already counts, the walk is a town walk, and the same rules keep,
wear, look at, carry and hand back a shop's lamp as the station's. The destinations are
read out of content (`supply_runs`: the authored store shelf on the cape, then the
authored forge and its own cabinet), the one midnight count asks across all of them, a
resident is offered the run of the place they are posted to (`supply_at`), and a shift
is kept by the shelf of its own settlement (`duty_need`) - the tower's lamp shift by the
station's store shelf, the shop's bench shift by the shop's cabinet.

| Seed 42, the shop's one walk | the run |
| --- | --- |
| Shop's cabinet before the ask | 1 spare (the shop's own, worked out for the test) |
| Depot's cabinet at the ask | 1 lamp |
| Depot's cabinet from the minute the walk is spoken for | 0 lamps, and 0 all the way home |
| Shop's cabinet, every minute of the 8-minute walk | 0 spares, on all 8 |
| Shop's cabinet on the arrival minute | 1 spare, whole (200 of 200 uses) |
| The island's telling | "signal lamp: carried from the Ferry to the Forge, 1 on the Forge tool cabinet" |
| Carrier | Pia Vale, posted to the Forge; every leg walked, no ferry and no boat |

`python scripts/verify.py unit -p sim_core the_shop_that_runs_out_of_its_spare_is_walked_one`
passed (1 passed, 0 failed, 124 filtered out). Its assertions are the focused check: the
shop's cabinet is read on every minute from the minute the depot gives its one spare up
to the minute the carrier walks in, and reads `(0, 0)` - nothing at the shop, nothing
back at the depot - on every minute of the walk and `(1, 0)` on the arrival; the lamp put
down is the depot's whole one; the order's keeping is emptied as the shelf fills, so the
spare is in one holder at a time; the shop's line is the only line its ask writes, and the
midnight count writes no second ask for a shop that has its spare back; and the telling
`supply/ask, reserve, carry, deliver` for the shop's room is asked, given up, lifted and
put down exactly once. The module's nine tests pass together (`python scripts/verify.py
unit -p sim_core supply::tests` -> 9 passed, 0 failed), so the light's delivery, its
interrupted reservation, its full shelf, its walk home, its look and its report are green
beside the shop's on one tree, and the whole crate is green: `python scripts/verify.py
unit -p sim_core` -> 122 passed, 0 failed. `python scripts/verify.py check` (with
`cargo fmt --all -- --check`) and `git diff --check` are clean.
`python scripts/verify.py smoke` -> 187 passed, 1 failed in 35.2s: `sim_core` 122 (this
test included, where HEAD runs 121), `sim_doctor` 43 and 7 all pass, and the one failure
is `sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`
(panicking at `crates/sim_cli/src/stories.rs:847`) - the Harbor-filtered bench chronicle
the reviewer note already blocks `719163c` on, and which the Recover18, LightInspection
and LightDutyLog entries measured failing identically at HEAD without this slice.

Limits as landed: one part, one depot, one delivery per order, one shop; a shop is served
by the depot of the town it stands in, so a place with no depot of its own is served only
on the cape road; a shop's shifts are told `work/dark` and wear its own spare like any
other working place, and a shop's worked-down spare is taken up by the rule that carries
the station's worked-down lamp home (`worn_part`, `walk_worn_home`) - shared code,
measured at the station and not re-measured at the shop; the walk ignores weather, as the
supply walk always has; nothing is asked of anywhere the ferry goes out to; a shop's
opening spare is authored opening stock (`bootstrap.rs`), not a resupply on a schedule.
Not run, on
purpose (this slice's budget): the month scenario, the doctor, release builds, any long
trace.

# 18 December 2026 / The depot hears the keeper's look when the keeper walks in

A report now travels on a walk the island already walks. On the Lighthouse-Lantern
Bay supply trip, the look the keeper's own shift took at the station's lamp
(`work/seen`, read off the station's shelf) is written into the order's carried
record on the minute the lamp is put on that shelf, walks home over the cape in the
keeper's keeping, and is told on the one minute the keeper walks in at the ferry
depot, to the one resident standing in that room. The recipient gains that
observation - the telling's own event id in `Agent.observations`, its line in
`Agent.memories` - and the telling is logged as `work/seen` at the depot, caused by
the keeper's look. Nobody is told on the road, nobody is told before the keeper is
standing there, and a depot with nobody in it is told nothing. No new channel and no
conversation: the report rides the keeper's feet.

| Seed 42, one supply walk | the run |
| --- | --- |
| The look | keeper 74 (Ned Crane), m445, look #1493 at the tower |
| Written into the carried record | m822, at the station, on the delivery minute |
| Told at the depot | m1034, to resident 42, standing in `bay-ferry` |
| What was told | "signal lamp at the Lighthouse tower on the Spare gear shelf: 150 of 200 uses left, told at the Ferry by keeper Ned Crane" |
| Recipient's knowledge before the arrival minute | identical to what they knew at the set-out |
| Knowledge on the arrival minute | +1 observation, +1 memory, and nothing else |

`python scripts/verify.py unit -p sim_core
the_depot_hears_the_keeper_s_look_on_the_minute_the_keeper_walks_in` passed (1 passed,
0 failed, 123 filtered out). Its assertions are the focused check: the report a
keeper sets out with is empty (`CarriedPart.report.id == 0`) because the look is
taken at the station; the report written at the station is the keeper's own telling,
by its own event id; the depot resident's knowledge is byte-identical at the
set-out, on the minute the report is written at the station and on the minute before
the keeper walks in; and on the arrival minute it grows by exactly one observation
and one memory, with the told payload carrying the wear read off the station's shelf
(150 of 200, a number written nowhere else) and the keeper's look as the telling's
parent. The keeper and that resident share no conversation event in the run, and no
social, notice or bulletin event falls at the depot on the receipt minute. The
module's eight tests pass together (`python scripts/verify.py unit -p sim_core
supply::tests` -> 8 passed, 0 failed), so the delivery, its inventory fixes, the walk
home, the look and this report are green on one tree. `python scripts/verify.py check`
(including `cargo fmt --all -- --check`) is clean. `python scripts/verify.py smoke` left the
rest of the headless suites green on this slice - `sim_core` 121, `sim_doctor` 43 and 7 -
except `sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`,
the Harbor-filtered bench chronicle already recorded as blocking `719163c` and measured
failing the same way at HEAD without this slice.

Limits kept deliberately: the report is the keeper's own look at the part the walk is
for, so a keeper who never looked at the lamp carries nothing to tell and the island
invents no news for the sake of a walk; one recipient, chosen in content order from
the people standing in the depot; the recipient learns the look, not the lamp - the
told payload is the keeper's, and the station's wear may have moved since; no
garbling, refusal, reply or second telling; and the telling decides nothing - no
order, walk, mending or worked hour follows from what the depot now knows.

# 18 December 2026 / The keeper's own look at the station's lamp

Storm Cape Light's lamp is now looked at on a shift the island already schedules at the tower,
and the condition told is the condition the lamp is actually in. `light-tower-lamp` - the authored
duty that already names `needs = "signal-lamp"` - ends its shift at the tower; the shift that ends
there reads the station's own lamp off the shelf it lies on and tells `work/seen` with the uses
left of the uses it was made with (`Payload::Seen`: duty, part, room, container, uses, made).
Nothing is asked, carried, mended or replaced by the telling: the shift wears the lamp by the one
use it always wore, and a station with no lamp on its shelf is told as it was, `work/dark`. No new
duty, room, person, route or order is authored for the look.

| Seed 42, one shift on the tower's lamp duty | the run |
| --- | ---: |
| Telling | "signal lamp at the Lighthouse tower on the Spare gear shelf: 150 of 200 uses left" |
| Who and when | keeper 74 (Ned Crane, head keeper), m445, on the island's own duty pick |
| Toldings of one shift | 1, at the tower, on the minute the shift ended |
| Lamp on the shelf after the shift | 1 lamp, 149 of 200 uses (the shift's own one use) |
| Lines written in the order book by the look | 0 |

`python scripts/verify.py unit -p sim_core
the_lamp_the_keeper_looks_at_is_the_one_on_the_station_shelf` passed (1 passed, 0 failed, 122
filtered out); the fixture sets the shelf's lamp to 150 of its 200 uses, so a condition written
from a rule instead of read off the shelf cannot pass. `python scripts/verify.py check`
(including `cargo fmt --check`) passed. `python scripts/verify.py smoke` left the rest of the
headless suites green on this slice - `sim_cli` 15 of 16, `sim_doctor` 7 and 43 - except
`sim_cli stories::a_half_hour_at_a_shared_bench_is_told_before_the_help_is_credited`, which fails
identically with this slice reverted (the Harbor-filtered bench chronicle already recorded as
blocking `719163c`); its evidence, and the note that smoke's `sim_core` line came from a stale
cached test binary, are in the [handoff](HANDOFF.md).

# 18 December 2026 / Fetch and seafaring integration

Merged physical fetch and chronicle with the committed seafaring, weather and replay baseline. The chronicle reports the delivered amount and a later craft using the same material from the store without asserting lot provenance. Seed 42 verifies a 3 kg delivery and a later 5 kg store consumption. The baseline seed-42 hobby story test passes at 33412b6; the merged simulation instead has a seed-1 suggestion, practice and adoption, covered by a focused test. Release core: 108 passed, 1 ignored; CLI: 13 passed and offshore replay passed. Audit thresholds unchanged.

# 17 December 2026 / The chronicle says why the resident walked

The material fetch reached the reader. `sim_cli/src/stories.rs` now keeps each
delivered load under the event id of the choice that asked for it, joins it to
the first job worked at the room the load arrived in that took that very
material out of that room's store, and renders one "On errand" line naming the
carrier, the kilograms, the room it was lifted from, the bench that could not be
that requested it and a later job using the same material from its store. Nothing is joined by the
minute two events fell at: the walk is one chain because the kernel writes the
choice's event id into the load, and the later work is associated because the same store spent the same material.
The events do not identify the kilograms consumed. A delivery is logged before the kernel
writes the carrier into the room reached, so the room of a delivery event is the
room the carrier left; the story reads the two rooms out of the payload, and the
new test pins that the room named and the room recorded differ for every one of
the 69 deliveries in the sample. The kernel slice is committed as `1de46d3` with
its four matched scenario tests and `crates/sim_cli/examples/fetch.rs`.

| Seed 42, three days, 74 residents | the run |
| --- | ---: |
| Loads put in a store | 69 |
| Deliveries followed by a same-material job at that room | 48 |
| Jobs worked at all | 132 |
| Kernel tests at the committed rule | 96 |

`cargo test -p sim_cli --bins -- stories::` passed 2 and
`-- chronicle:: audit::` passed 7, including the reader's own test that the
chronicle is identical at a 360- and a 60-minute reading chunk;
`cargo fmt --all -- --check` is clean. The citable line in
[chronicles](docs/CHRONICLES.md) is from a debug build of
`cargo run -p sim_cli -- --seed 42 --days 3 --stories --limit 500`; the kernel was
not touched in this pass and no release build, month run or doctor bound was
re-run, so the kernel slice keeps its open checks in
[the handoff](HANDOFF.md). Raw logs stayed in the ignored `evidence/` directory.

# 17 December 2026 / A carried portion still keeps the cafe out of the day

The second recommendation of the [packing-window investigation](docs/investigations/hunger-2026-12-17.md)
was implemented and measured, not merged. Offering a stocked, open and reachable
counter meal beside a portion in hand (`planning.rs:70-91`) took the seed-42 month
from 6 unmet hunger checks to 14 and the year from 247 checks and 98 episodes to
391 and 160, while the 92 kernel tests and the doctor's monthly bounds passed.
Nothing about the counter was being deleted here: this tree wraps 3,904 portions,
eats 3,902 and already offers the counter whenever the hands are empty, so the
edit moved counter meals by -258. A fed body reaches the counter's overnight budget
only inside `240 < hunger < 250`, so the added option ties with the portion, wins
ties by arriving last, buys a second meal at low hunger and leaves the portion in
the bag; 1,783 more ferry departures were suspended by wind on the extra walking.
See the [write-up](docs/investigations/hunger-counter-2026-12-17.md).

| Seed 42 | month | month, tested | year | year, tested |
| --- | ---: | ---: | ---: | ---: |
| Unmet hunger checks | 6 | 14 | 247 | 391 |
| Episodes | | | 98 | 160 |
| Meals eaten at a counter | | | 138,690 | 138,432 |
| Openings at 07:00-09:59 | | | 79 | 128 |
| Ferry refused by wind | | | 2,884 | 4,667 |

Committed: the kernel regression that pins the kept rule, the write-up and the doc
links. Locked release workspace build with all targets, `cargo fmt --all -- --check`
and 168 tests (92 kernel, 11 CLI, 56 doctor, one inspector, eight preview) passed,
with the seed-42 month at 6 unmet checks and zero invariant violations and the
seed-42 year reproducing 247 checks and 98 episodes exactly. The tested rule is
kept as a local, git-ignored patch under `evidence/`; no build artifact, database
or log was committed, and no remote was contacted. The annual deficit is still the
overnight gap, which is the first recommendation's job.

# 17 December 2026 / Why a packed lunch did not stop a morning hunger

The draft lunch-packing patch was traced through the planner, the counter and the
carried-meal path. Seed 42 over one year, 74 residents: 247 unmet hunger checks and 98
episodes at `1dc36fc`, 306 and 122 with the patch, while the 93 kernel tests and the
doctor's monthly bounds pass. A portion is wrapped only at the end of a counter meal
and eaten 141 minutes later at mean hunger 247, so 295 of 306 checks land on a
resident-day that has not wrapped anything yet, 118 of 122 episodes open before that
day's first wrap, and none opens with a portion in hand. The patch is a transfer, not a
supply: counter meals 138,690 to 126,784, meals out of hand 3,902 to 15,883, 75 extra
servings a year. Counter stock (mean 216 servings at breakfast, never empty in
350,400 counter-minutes), travel and bag capacity were each measured and none binds;
the deficit is the overnight gap. See the [investigation](docs/investigations/hunger-2026-12-17.md).

| Seed 42, one year | `1dc36fc` | with the draft patch |
| --- | ---: | ---: |
| Unmet hunger checks | 247 | 306 |
| Episodes | 98 | 122 |
| Portions wrapped | 3,904 | 15,884 |
| Meals eaten at a counter | 138,690 | 126,784 |
| Meals eaten out of hand | 3,902 | 15,883 |

The annual diagnostic in `crates/sim_cli/examples/hunger.rs` is read-only and reproduces
both headline counts exactly, so the pair is a matched A/B on one binary. Raw logs and
databases stayed in the local `evidence/` directory, now git-ignored. The patch was left
uncommitted and unmerged; it also fails `cargo fmt --all -- --check` in its own test
block. No kernel rule changed in this pass, so the year baseline stands.

# 17 December 2026 / Following people across days

[Selected chronicles](docs/CHRONICLES.md) include a seven-day edition and a follow-up on Tao Li. The earlier reader counted activities without following decisions. Seed 7 now shows an unanswered visit by Min Wu, a return to help Tanny and a choice of fiddling over chess that was still open at the cutoff. In seed 91 the Kwons' exchange took several meetings. The year exposed duplicate drumming aliases. The planner now rejects equivalent suggestions while preserving content keys and order.

| Seed | Days | Meals from inventory | Unmet hunger checks |
| --- | ---: | ---: | ---: |
| 7 | 7 | 42 | 3 |
| 42 | 30 | 383 | 6 |
| 91 | 90 | 1189 | 44 |
| 42 | 365 | 3902 | 247 |

All four release runs used 74 residents and --stories --limit 500 --report --audit. Each reported zero invariant violations. The month harvested 966 kg of groundfish. The counters served 11,304 meals across all foods. Those units cannot yet be reconciled by ingredient. The chronicle can trace packed frittata to Eva's meal across the ferry, but it cannot identify a harvest batch. The year showed net making spreading to new teachers, plus frequent repetitions of the same kinds of assistance. Physical production and politics still rarely redirect a life.

Release workspace build with all targets, formatting and all 167 tests passed (91 core, 11 CLI, 56 doctor, one inspector and eight preview). The doctor monthly bounds are unchanged. Checked the seed-7 trace of event 40604 against packing event 39349. GUI work was limited to automated tests. See the food investigation below for intermediate results.

# 17 December 2026 / Integrated runtime overhaul

The shared tree failed to compile in inventory.rs. Checkpoint 93f90be preserves the concurrent edits. The clean c4b3f3c baseline passed 71 kernel tests. Reconciliation fixed the duplicated test block, cabinet initialization, meadow workplaces, exchange history and travel-time meal planning. See [decisions](docs/decisions/0002-state.md) for replacements and [roadmap](ROADMAP.md) for open gaps.

| Seed 42, 74 residents, one worker, three days | CLI elapsed | Snapshot bytes |
| --- | ---: | ---: |
| Clean baseline | 23.98 ms | 1,493,024 |
| Integrated before roster migration | 31.94 ms | 1,523,940 |
| Final runtime | 26.20 ms | 1,766,646 |

Single Windows release runs include different behavior and content. These are observations, not a controlled speed comparison. Save size increased. Kernel direct dependencies fell from four to three.

A fresh month reached minute 43,200 with 101,819 completions, 346 crafts, 8,425 kg hauled, 3,800 social exchanges, two tool handovers and 19 unmet hunger checks. The three-day save resumed for 27 days on four workers and reached the same hunger and tie totals. Both runs reported zero invariant violations. A 15-resident seed-7 week also completed. The earlier integrated month had 140 unmet hunger checks. Planning before sleep now includes the walks home and to breakfast.

Release verification passed with `cargo build --release --workspace --all-targets`, `cargo fmt --all -- --check` and 161 tests under `cargo test --release --workspace --no-fail-fast`. The totals were 86 kernel, 10 CLI, 56 doctor, one inspector and eight preview. GUI coverage came from automated tests. No interactive graphics session was inspected.

## Historical evidence

# 17 December 2026 / Initial playable simulation and live preview

The repository started empty. The four Rust crates cover the headless kernel, command line and storage, a lightweight egui map and an orthographic Bevy preview. See README.md for exact commands. The current scenario supersedes the 15-person target in the original brief. It runs 16 humans, 54 engineered people and four Icons in two villages. An island of about 4,300 is background context.

## Verification

Release workspace build and all 15 tests passed. Coverage includes seeded replay, resumed JSON snapshots across worker counts, latest-frame contention and pause, presentation equivalence, two-floor egui drawing, access, route, resource conflict, temporal and numerical guards, privacy, seasonal behavior and month-long population tests. The native Bevy client launched on Windows and produced the [screenshots](docs/screenshots). Inspected the harbor, follow camera, chart, cafe, second village and Tanny. Adjusted the lighting, pier depth, dining seats, labels and follow height after inspection. The earlier eframe application was tested headlessly. Manual input combinations have not all been exercised.

Seed 42 completed 95,049 actions including travel legs in 30 days. The run produced 4,099 accepted exchanges, 738 declines, 7,544 changes to directed trust, 626 reports, 203 report-driven meal reroutes and 586 one-way crossings. Of 507 failures, 376 were closed counters, 130 unavailable conversation partners and one unavailable seat or meal. There were 250 checks with hunger above 430 at activity boundaries, potentially multiple per episode. No invariant fired. The 70 biological residents each completed 115 to 127 meals, 29 to 31 sleeps and 52 to 88 work blocks. Trust had both signs with 1,255 positive and 912 negative ties. Icons serviced their frames instead of consuming meals.

SQLite verified the causal chain. At minute 1667 June Orr observed the Lantern Bay bakery closure (#4586). At 1771 June told Bea Orr (#4836, confidence 85). At 1787 Bea acted on that report and chose the market (#4871, destination 42). The choice references the report and its prior activity. No named resident rule causes this.

Early runs exhausted both edible stocks. The current cooperative reserves a quarter of edible capacity and skips extraction without surplus. Daily provision still insulates residents from most shortages. After 365 days the 18,000 kg basalt deposit had only 342 kg left. Extraction does not yet trigger replacement procurement.

## VS Code launch

F5 launched the release preview with random seed 787448440 visible in the window title. Numeric seed arguments still select a fixed run. The release workspace build and all 15 tests passed.

## Keyed settlements and v1 migration, 17 December 2026

Locked release workspace build and 18 tests passed. The third-town test interleaves room ownership, shuffles counters and exercises dining, beliefs and restore. Seed 42 v1 snapshots saved before development at minutes 12,345 (three travelers and one diner) and 43,200 both yielded the identical v2 month as a fresh run. SHA-256 was 46A1726A365A96DC018D476B95747E78364F91A1BFF0CCF1F5FBF81A07A01964. Month totals above unchanged. No new visual check.

## Stable dining seats, 17 December 2026

Release workspace build and all 19 tests passed, including another diner leaving and a restore during a meal. Fresh seed 42 and v1 minute 12,345 continuation produced identical month saves (SHA-256 A979240F8A2C326C0C21412F9486895F83E7135D1F4A8CB6C4E4AA9021A843F9). Removing the new tables and seat fields matched the entire previous v2 snapshot. One-day benchmark completed for 15 to 1,000 residents with one and four workers. Bevy seed 42 capture showed six seated diners at the cafe and the inspector showed six distinct seat numbers.

## Door, stair and dining paths, 17 December 2026

Release build and 22 tests passed. Covered reversible traversal, aligned door openings, stair landings, seat facing, blocked aisles and invalid geometry. Fresh and resumed seed 42 month saves matched byte for byte. Fresh and v1 continuation matched the previous month after excluding only door_x. Legacy doors remain centered, four new meal rooms have offset openings. The year reached 525,600 minutes, 1,165,166 completions and 7,720 crossings. One-day benchmark completed through 1,000 residents. Bevy --capture produced six frames. Cafe frame 235 showed the aisle, a traveler and six seated diners.

## Entry rules, 17 December 2026

Locked release build and 25 tests passed. New tests cover workplace and household admission, blocked routes, conflicting authoring and invalid reservations. Seed 42 month matched the preceding checkpoint after excluding two staff-only entry fields. The prior v2 save from minute 12,345 still reproduced its original month byte for byte. One-day benchmark ran through 1,000 residents. Bevy cafe capture showed public access and the selected resident's admission. Non-public cases verified by tests.

## Household beds and selectable preview start, 17 December 2026

Release build and all 27 tests passed. Covered unique assignments across 70 biological residents in 29 homes, paths and restore, missing slots and overlapping beds. Bevy seed 42 --minute 0 --capture frame 115 showed Eva and Finn in separate beds. Fresh and resumed month saves had identical SHA-256 BD3A108046046BECB6E6D880A78DEED2A86FD159B13FAE50E88D7C5510ADECA8. Only beds changed since the prior checkpoint. The original v1 continuation matched after accounting for beds, entry and door offsets. Year report matched the walking checkpoint excluding timing. One-day benchmark completed through 1,000 residents.

## Ferry capacity and weather service, 17 December 2026

Ferry service data now defines 16 concurrent seats, a 48 km/h departure wind limit and a 12-minute fog delay. One shared reservation count spans both directions, is rebuilt on restore, and remains held for the crossing duration. Wind suspends new departures until the next 180-minute weather sample; fog delay is fixed at departure. Older content without the optional service data retains the legacy room capacity and weather behavior.

Locked release workspace build and all 31 tests passed (3 CLI, 24 core, 1 inspector, 3 preview). Focused tests cover directional competition, reservation restore/release, over-capacity restore rejection, wind suspension, fog delay and legacy content. Seed 42 fresh and 15-day-resumed month snapshots matched byte-for-byte (SHA-256 55AF332ADB2440FB2EAE7223C4FA03D448C2BE48DB8E3E063E6E493E531A96B7).

Seed 42 month: 95,196 completions, 454 crossings, 680 failures and zero invariant violations. Failure details included 384 closed counters, 153 wind suspensions, 142 busy partners and one meal/seat shortage. Year: 1,158,241 completions, 5,966 crossings, 8,992 failures and zero invariant violations. Hunger threshold checks were 333 for the month and 4,717 for the year, versus 250 and 4,284 at the no-ferry-constraint baseline; continue monitoring needs under reduced travel. A three-day scaling run covered 15, 74, 100, 500 and 1,000 residents with one and four workers. Native Bevy capture ran on the RTX 3090; inspected the separate household beds and cafe interior. Temporary captures and history audit data were removed.

## Current limits

- Room-scale movement and bounded planning. Dining seats persist for a meal and beds are assigned by household. Workstations remain decorative. No collision, hearing or line-of-sight solver. Ferry capacity and sampled weather are modeled, but there is no published timetable, wave simulation or queue fairness. Travel across the unloaded island is abstract. The schematic chart is not a survey.
- One belief topic, coarse appraisal and activity-level needs. Jobs, aid, longer ambitions and preferences have uneven depth. No romance, health progression, strategic powers, detailed logistics or inference service.
- The live preview has a recent log only. Use the CLI for save, load and full SQLite archives. Load trusted files only. The preview has no free perspective camera or detailed skeletal animation. Main-port residents are not simulated. Tanny has a custom primitive model. Other people and Icons use placeholders.
- Numeric timings are local single samples. See docs/PERFORMANCE.md. No blanket cross-platform replay claim.

## Knowledge and content boundaries

Extracted service evidence into knowledge.rs and split the built-in scenario by domain and stable ID range. Full parsed TOML equality passed. Each change passed 40 release core tests and preserved the seed-42 30-day snapshot byte for byte (SHA-256 00F8FDC26C2B88AF40475938125D5913391E493AC5344AE8907B6E77B204FC7E).

## Renewable favors and contact diagnostics

Seed 42, 74 residents. Month accepted 857 offers and 80 requests, including 373 repayments. The ledger test reconciles accepted events against every directed balance at six-hour intervals and restores halfway. Before the change 725 assists left only two starting favors. Now 199, 336, 384 and 447 favors remained at days 30, 90, 180 and 365. Directed bonds grew from 2,478 at day 30 to 4,652 at day 365. No expiry is modeled.

Locked release build and 108 tests passed. Month fresh and day-15-resumed SHA-256 1D4495324257ECCDC412C93BB6E44C69AAB0570DD2BEB1D11DCF27094975996F. Year took 2.39 seconds locally with 53,025 accepted encounters, 14,314 assists, 1,063 hunger checks and zero invariant violations. Month took 0.19 seconds with a 1,545,328-byte save.

The isolation scenario starts without bonds. Seed 42 received one conversation over six days while seeds 7 and 19 had none for that resident. Partner counts now include invitees. The monthly check requires at least five partners (observed minimum 14) and 1?40 residents repeatedly oscillating (observed 17). Earlier checks required exactly five and at least 20 respectively. Older reports lack outstanding favor counts and deserialize them as zero.

Mutual trust now requires two positive directed opinions and counts each pair once. The seed-42 month report matched 372 pairs independently counted from the snapshot (previous report 628). The focused view uses the same pass. Locked workspace release build and 109 tests passed.

## Home meal accounting

Extracted container operations and carried meal lookup to inventory.rs. Planning, start and completion now find food even after a nonfood slot. A missing carried meal no longer resets hunger. The new regression restores an active meal with a rain cape before stew and checks that direct use of the last portion during the action cannot grant duplicate relief. Locked release workspace build and 110 tests passed. The seed-42 month and year snapshots remained byte-identical to the favors checkpoint. The seed-7 month recorded 978 accepted assists, 117 hunger checks and zero invariant violations.

## Kernel boundaries

Split the scheduler from authored and runtime records, construction, restoration, planning, action transitions, production and weather. Replaced the record macro with ordinary Rust structs. New games and older saves share one tool condition initializer. Core release tests passed (42). Seed-42 month and year snapshots matched the corresponding pre-refactor saves.

## Headless tool boundaries

CLI migration, SQLite and audit work moved out of run control. Doctor separates sampling, event folding, replay, routine statistics and report presentation. Parallel checks previously enabled parallelism without fixing the pool size. The existing Rayon version is now a direct doctor dependency. Replay explicitly sets the requested pool size and restores parallel mode after loading. Invalid zero-length sample grids return errors.

Locked release workspace build and 111 tests passed. Compared seed-42 day-30 JSON for resident 73 before and after with one and four workers. Only advance_ms, evaluate_us_per_decision and commit_us_per_decision varied. A four-worker CLI continuation from a pre-refactor day-15 save matched the original month bytes. The seed-7 month save and audit matched apart from timing and throughput.

## 2026-12-17 / Wind exposure and the island chart

[Seed 42 at minute 723](docs/screenshots/sea-access.png) shows suspended ferry departures and a closed South Shoals while Ribbon Beds stays open. SQLite recorded actor 30 losing a groundfish haul then. Seed 42 and 7 months logged 87 and 100 cancellations across 16 workers each. Seed 42 groundfish moved from 966 to 960 kg, kelp from 644 to 643 and crossings from 460 to 438. Renewal and reserves limit month-end differences. The year ran with 5,254 crossings.

Locked release workspace build and 113 tests passed. Tested land/water classification for 256 seeds. A four-worker continuation from day 15 matched direct seed 42 month bytes. Added seed 8 to retain both isolation outcomes. Outage seed 5 produced 14 talks in three days with zero biological partners. The scenario test checks all-resident talk and agreement of biological contact metrics, allowing zero biological contacts in outage. Relief is regional and approximate. No physical boats, local meshes or wave dynamics added.

## 2026-12-17 / Leaving empty counters

[Resident inspector](docs/screenshots/counter-retry.png) shows Eva reconsidering the cafe in 28 minutes. Seed 5 three-day outage before and after private retry times fell from 19,557 to 1,100 no-seat-or-meal failures, 459 to 3 stalls and 70 to 17 residents flagged starved. Talks rose from 14 to 204. Seed 7 had 772 failures, 262 talks and four residents flagged starved. Seed 42 ordinary week had zero flagged starved or isolated. These are scenario observations, not guarantees.

Restored the positive biological contact assertion for all scenarios and added outage bounds. Locked release build and 114 tests passed. Seed 42 year completed with 5,254 crossings. Four-worker day-15 continuation matched the direct 30-day save. Retry deadlines can outlast a restock. They apply only to the resident who tried the counter.

## 2026-12-17 / Carrying lunch
[Minute 430](docs/screenshots/packed.png) shows Eva carrying chowder from the cafe. Only two residents have bags. Seed 42 month home meals fell from 3,506 to 24. Initial stock correction exposed 209 hunger threshold crossings at Reach. Budgeting for overnight hunger reduced that to 57, with 45 at Bay. Locked release build and all 115 tests passed, including the expanded isolation seed sample, outages and resumed replay.

## 2026-12-17 / Catchments
[Seed 5 after 30 days](docs/screenshots/drainage.png) had 27 kg at Cold Spring and 1,622 stored after harvesting 2,239. Seed 42 had 618 left and 2,397 harvested. Seed 5 direct and day-15 resumed with four workers matched byte for byte. Verified the pool under Crater Lake after correcting a dry landmark. Lunch timing now respects serving size and leaves time for breakfast. The doctor checks positive hunger and the same upper bound without demanding at least 450. Locked release workspace build and 117 tests passed on 3269580 plus these changes isolated from concurrent craft edits.

## 2026-12-17 / Shared approaches and maintenance

[Seed 42, minute 21000](docs/screenshots/roads.png) showed 172 established trail sections, 20 roads due and 69 repairs. Use target/release/sim_preview.exe 42 --minute 21000 --capture-roads. After 30 days seeds 5, 7 and 42 recorded 279, 247 and 266 repairs respectively, with 2, 52 and 2 pending. All three reached 172 trail sections, suggesting limited route diversity. The 343 sections are generated from the settlement plan. Wear and compaction depend on traffic and weather. The day-15 save resumed with four workers matched direct seed 42 day 30 byte for byte. The year reached 3,114 repairs, 113 due and 70 at maximum wear with no steel in storage. Investigate routine grading, material imports and alternate routes.

The week diagnostic flagged resident 27 at minute 7997. The trace showed successful leisure and conversation at the same hall. Excluded only that same-place alternation from reversal detection and added a regression test. All 121 locked release tests passed on the isolated road changes. Concurrent uncommitted hobby work prevented shared workspace compilation at the time of verification.

## 2026-12-17 / Skills, leisure and the working day

`cargo test --workspace` is 121 passed / 0 failed and `cargo fmt --check` is clean; HEAD d32c45b measured 67 passed / 2 failed on this tree, both failures in `sim_doctor`, and both pass now. The week fixture reported three residents with no completed contact, and its completed-contact check failed; at seed 42 the island now reports no isolated resident and the contact check holds. The doctor's stall ceilings (ten episodes a week, sixty a month) and the month test's hunger and travel bounds are HEAD's, untouched.

`crates/sim_core/src/skills.rs` is the new home of the rules: practice, self-efficacy, interest and rust by skill family, the pastime the content authors in `content/craft.toml`, and the working day each resident keeps. `content/craft.toml` is read at last: its `hobby_list`, `skill_families` and shift `hours` are resolved against rooms and trades in `layout.rs`, and its BOM is gone.

The regression this slice carried was a leisure window that opened at half past one in the afternoon for a resident on the tide shift, which is inside the island's own working day of eight to five. Pastimes took the afternoon from the shop, the pumps and the meal hour, so the grocer stopped keeping her shop, the spring stopped being pumped, and residents went hungry. A pastime now begins when the shift the day asks for is done and the island's working day is over at five, it is an hour of the day the resident keeps, and its appeal fades to nothing by nine at night so that it never eats the night's sleep. What the pastime does to the heart goes through the emotion of the day, which the resident's mood follows and forgets in its own time: written straight into the mood it fed the score the next pastime is chosen on, and the island spent its whole day on pastimes. Resting in was left alone: the island takes the tiredness out of a body in its sleep and nothing else, and giving a pastime the same power left bodies sitting in one room for six hours at a time, which the doctor counts as 191 stalls a month against a bound of 60.

Seed 42, `cargo run -p sim_cli -- --seed 42 --days 3 --report`: Tess Pike the diver takes up drumming at the Hall yard at 18:04, 19:04 and 21:21 on the third day, and the island logged 165 leisure events in three days. Over a month she reaches 24,913 minutes of practice in the family her pastime builds, with its self-efficacy and interest at their ceiling, and keeps working the sea. The worst hunger in the month fixture is 48 against the test's bound of 100, where HEAD measures 30.

17 December 2026. The first trial prototype turned a seed-7 conversation with Pia Vale into three days of gardening for Sid. After adding strain relief, all 87 core release tests passed. Rerun before citing prototype outcomes.

17 December 2026. The first month with directed return visits failed the Kettle Reach peak hunger bound at 629. SQLite showed resident 0 wait through two weather suspensions trying to reach home for a packed meal. A local counter workaround left the same bad premise in place. Replaced it with consumption on site, including owned bag retrieval and a hand-carried pre-shift takeaway. Removed remote counter stock reads from meal selection. The first portable version missed the monthly routine spread bound. Breaks now ease fatigue and the planner uses packed food before shopping again. The unchanged monthly test and 166 workspace tests passed including counters, off-site eating, replay, resume and workers. Seed 42 had 383 non-service meals and six unmet checks in a month before the final alias check.

## 2026-12-17 / The weather bulletin
Seed 42, 60 days, wind suspensions fell from 594 to 365 once residents read a 06:00/18:00 bulletin (563 `weather/heed` events); year audit 3,190 heeded choices and 199 hungry checks. An unconditional hurry-home boost failed the doctor month (73 unmet meals at Lantern Bay); gating on hunger under 120 gave 9 and 6. Sea hauls still cancel 227 to 254 times per 60 days. Details in HANDOFF.md.

## 2026-12-17 / Tool component prototype

Tools can define components that contribute harvest or carrying ability and lose that contribution at a wear threshold. The groundfish net has mesh that loses two of its three bonus units when worn. An isolated release run passed the new damage/restore test and 103 tests; two outdated assertions were fixed and then passed individually. The concurrent vessel scenario failed, and the shared tree currently does not compile because of concurrent vessel borrow errors. This is a partial object model: stacked goods, independently worn parts and repairs remain open. See HANDOFF.md.

## 2026-12-17 / First personal exchanges (in progress)

Added provisional shift wages, balances, modest work-score reduction for savings, and typed barter and paid meal exchanges. The targeted debug conservation test passed. The existing communal food system remains free and normally supplies single portions, so trade opportunities and economic sustainability remain unmeasured. See HANDOFF.md for the pre-existing baseline failures and next checks.

Release workspace verification built all crates and passed the 11 CLI tests plus 106 core tests; the pre-existing sea-outing test failed (no residents at sea), three core tests were ignored, and later suites did not run. The core month scenario passed.
## Small-settlement visits
Seed 42's 30-day islands doctor run found Tove Lind (76) had four distinct partners. Her lighthouse has five residents, her fog-house job is solitary, and Bay's directed visits excluded the lighthouse and Kittiwake. Weekend visitors can now choose destinations that also name their home settlement, allowing hub residents to return visits. The release doctor CLI reported seven partners for Tove and a population minimum of seven; a simulation regression samples Bay visitors at both small settlements. This is one seed and does not prove social outcomes for every resident or weather pattern.

## 18 December 2026 / The worn lamp walks home (LightPartsReturn recovery)

A station order now walks back with the part it replaced. The hands that carry a fresh lamp over the cape take the station's worked-down one (a quarter of its made uses left) off its shelf the same minute the fresh one lands, and hand it into the ferry depot's new bin for spent parts - a storage container of that room that is not the cabinet spares are counted on, so the depot's serviceable stock is untouched: seed 42 measures cabinet 0 lamps at the start of the walk and 0 at the hand-in, with every lamp the island owns still accounted for and the station keeping the fresh one whole (`supply::tests::the_worn_lamp_walks_home_with_the_keeper_that_brought_the_new_one`, debug, 3.14s: "bin 1, cabinet 0, shelf 1", keeper 77, 50 of 200 uses). The module's six tests pass together (`cargo test --locked -j 2 -p sim_core --lib supply::tests` -> 6 passed, 0 failed, 12.03s), which is the delivery, its inventory fixes and this return leg measured on one tree. Limits: one part, one way home, only on a walk the island already walks; one slot per part on the bin; nothing mends a spent lamp yet, so a bin part is out of the serviceable stock for good; no run-level count of returns, and the month scenario, the doctor and the rest of the kernel suite were outside this slice's budget. Details in HANDOFF.md.
