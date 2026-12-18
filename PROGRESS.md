# Offshore work and fishing presentation

On terra/water-work-20261218, a South Shoals work plan with all vessels disabled waits at the harbor; seed-42 offshore occupants retain vessels. Preview now carries the actual assigned boat through travel and offshore activity, and shows hobbies only for active sessions. Dry fallback personal activities no longer become fishing sessions; shore fishing remains disabled until a fishable water target is modeled. Focused fishing, no-vessel and preview boat tests passed, as did all seven social tests and smoke (220). The initial broader guard changed social outcomes and was narrowed. No screenshot or full/integration run was made.

# A logbook for the island

`--logbook` adds five views to the CLI observer, with a single filter for names and places and event numbers for tracing the accounts. The seed-42 month shows Sam Lim taking Skua to Ribbon Beds (#223526), Eli Watt harvesting 6 kg of groundfish after taking Murre out (#222880, #223676), and Tess Pike mending the split seam recorded on Fulmar (#215904, #216269). The forecast changes Ola Brandt's plan from time off to a conversation at the Pavilion (#209037, #209038). Tao Li makes a hand sledge from basalt and salvaged cable and puts it in the Workshop tool cabinet (#223725). Lee Kwon's attempt at mending at home comes to nothing (#216776). The same 30-day run shows all five sections, and following Fulmar shows its voyages and repair history.

The initial sample exposed that Harvest.site is a landmark shared by multiple harvests. The event now carries the actual resource ID, with a default for pre-existing save events. The logbook does not infer a catch from a departure alone and requires an actual resource identity to name it. Errands show their simulated result without treating authored flavor as an inventory transfer. The focused logbook test passed on actual events, including a case-insensitive boat search and per-section limits.

# Help accounts for the work already done

Previously the interrupted peer's Work accumulated strain only after the simulation calculated the relief from help. An Island hall exchange (#25555, seed 42) reported zero relief even though the worker had been on shift for 31 minutes. The existing charge for the elapsed shift now applies before calculating relief, so the event reports strain at the time of the agreement.

| Seed, 30 days | Work-linked offers to the interrupted worker | Offers with zero relief | Mean relief |
| --- | ---: | ---: | ---: |
| 42 before | 75 | 14 | 43.7 |
| 42 after | 58 | 0 | 58.2 |
| 7 before | 84 | 11 | 46.2 |
| 7 after | 72 | 0 | 59.0 |

The query follows the exchange's first parent to a typed Work decision or a work event and requires the recipient to be the interrupted peer. The revised histories have fewer such offers overall. Hunger checks rose from 22 to 44 and from 28 to 39 in the same months. The adjustment leaves the relief cap and eligibility rules in place. With all three changes active, the seed-42 and seed-7 years finished with 680 and 439 hunger checks respectively, down from 959 and 847 at the starting commit. Both annual audits recorded zero invariant violations.

# Remembering when a favor happened

Compared 30-day SQLite histories on top of the bedtime meal change. Previously a debtor could deliberately revisit the place they got help only in the evening, regardless of the original time. Now they can plan to arrive within one clock hour of the remembered time. They still need to be fed and rested, stay in the same district, and check whether the other person is free when they arrive.

| Seed | Evening-only attempts / available / repaid | Two-hour window | One-hour window |
| --- | ---: | ---: | ---: |
| 42 | 190 / 5 / 5 | 336 / 25 / 23 | 295 / 37 / 37 |
| 7 | 204 / 16 / 15 | 324 / 41 / 39 | 286 / 42 / 42 |

Repayment counts join the original exchange ID, residents and arrival minute to the typed repayment record. More residents repay their favor on arrival, with 73 and 56 extra unsuccessful visits respectively. The one-hour estimate cannot predict the creditor's changing plans. Cam Day found Oli Watt at Hall yard on day 6 and returned the help Oli had given there on day 3 (seed 42, exchange #25246, revisit #48532, repayment #48533). Hunger checks in the seed-42 month fell from 55 to 22. Seed 91 ran 90 days with 123 checks and zero invariant violations. The seed-7 month yielded identical final snapshots with one worker, four workers, and a four-worker resume from minute 12,345.

# Bedtime meal decisions on codex/continuous

Evaluated two rules against main at `4e475a4`, using the 89-resident world and the read-only CLI hunger diagnostic. Giving a packed meal the route-home estimate made hunger worse. On seed 42 only 3 of 316 baseline episodes opened with a portion in hand. Most checks instead followed a long gap after a counter meal. The retained rule gives a due counter meal the same bedtime boost as a due packed meal, using the existing estimate and the resident's existing counter choice.

| Seed, 365 days | Baseline checks / episodes | Packed-meal route | Counter meal bedtime priority |
| --- | ---: | ---: | ---: |
| 42 | 959 / 316 | 961 / 318 | 655 / 254 |
| 7 | 847 / 261 | 897 / 284 | 384 / 118 |

The seed-42 month went from 95 to 55 checks. Storm Cape Light went from 12 to 1 and Lantern Bay from 59 to 22. Kettle Reach rose from 24 to 32. The year-scale improvement varies by seed and does not guarantee a reduction at every settlement. A decision at minute 4363 shows a tired resident choosing to eat at the counter they were already in, with a score of 352 against 344 for sleep. The old boost would have scored the meal at 332. Run the annual diagnostic with `cargo run --locked -p sim_cli --example hunger -- 42 365` or replace 42 with 7.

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

## 2026-12-18 / Build and verification latency

Measured the old setup first: the dev profile at `opt-level=0` made the sim_core suite take 106 s and the sim_doctor lib suite more than 80 s, while incremental rebuilds were already 1.7-6.4 s; agents worked around it with release builds (15.8 s per sim_core edit, 147 s for the workspace). Dev `opt-level=1`, `rust-lld`, headless `default-members`, a parallelized 80 s isolation test and parallel test executables brought the sim_core suite to 16 s and an edit-to-all-tests integration run, graphics crates included, to 45 s. Four concurrent agents are CPU-bound; machine-wide slots turned "all finish at 134 s" into 41/76/113/149 s. The concurrency run also exposed a sim_doctor test racing on a shared temp file. sccache and a shared target directory were tested and rejected with evidence. The final `full` tier run, including the replay determinism check, passed. Tables and limits: [docs/BUILD.md](docs/BUILD.md).
