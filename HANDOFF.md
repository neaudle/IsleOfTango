# Development handoff

## 17 December 2026 / Done: a favor that sends somebody walking

Objective on this branch (task TrailAid, one slice, this checkout only): trace an
accepted favor into a later decision taken at another location, joined by the
kernel's own event ids and not by proximity. The reader already tells a favor that
was repaid and a return visit that found nobody in; what it cannot yet tell is the
choice to set out - the evening decision, written at the room the resident is
standing in, to walk back to the room the help was done in. Plan: have the kernel
name the accepted exchange's id as the cause of that decision
(`knowledge.rs:reason`, the same way `planning.rs:156-177` scores the option and
`actions.rs:398-418` logs the arrival), let `sim_cli/src/stories.rs` join the
decision to the favor by that id, and tell the pair as one story. Cap builds and
tests at `-j 2`; one short focused test per side; no release build, no year rerun,
no push, no second worktree.

Status: done and verified in this pass; the slice is committed on this branch.

The kernel now names the accepted exchange's own id as the reason of the evening
choice that sends the owed resident back to the room the help was done in
(`knowledge.rs:reason`), which is what `planning.rs:156-177` scores and
`actions.rs:398-418` later logs an arrival against; `sim_cli/src/stories.rs` keeps
each unrepaid accepted help under its own id, joins a `Personal` decision to the
help only when that id is among the decision's parents, and tells the pair as one
"A favor that sent them walking" story naming both rooms and both ids.

Evidence, all at this tree with `-j 2`:
`social::a_favor_that_sends_somebody_walking_names_the_favor_it_stands_on` passed
(63 choices walked back to a favor in 15 days at seed 7; it asserts the chooser is
the owed resident, the peer is the helper, the chosen room is the room the help was
done in, the room the choice is written in differs from it, and the choice is a day
or more after the help). `stories::a_walk_sent_by_a_favor_is_told_only_where_the_favor_is_named`
passed, and the join was shown to bind, not to be vacuous: replacing the
cause-id lookup in `stories.rs` with a guess from the favor that resident most
recently owed makes that test fail at its own assertion `no cause written, no walk
joined` (`stories.rs:1672`), and the edit was reverted - `git diff --stat` returns
to the pre-mutation counts, so `stories.rs` is byte-identical to the verified draft.
The whole kernel suite passes at the new rule (97 tests, run in four chunks to keep
each command short), all 16 `sim_cli` binary tests pass, and
`cargo fmt --all -- --check` is clean. Two debug runs of
`cargo run -j 2 -q -p sim_cli -- --seed 7 --days 7 --stories --limit 500` printed the
one story line quoted in [docs/CHRONICLES.md](docs/CHRONICLES.md) byte for byte,
identically, and `--trace 36412` on the same command ends at #17953, the accepted
offer of help three days earlier, with the chosen option listed at
`Personal, to: 8, peer: Some(23), score: 105` against the plain evening out at 104.
Logs stayed in the git-ignored `evidence/` directory.

Limitations: the chronicle tells the choice and the later arrival as two stories
built from one chain, and cannot say the walk was taken for the favor alone. The
kernel slice changes event causality only, so no snapshot hash, month bound, year
baseline or doctor bound was re-measured here and their recorded values are not
reconfirmed by this pass. No release build, month, year, doctor run, push, second
worktree or main change was made.

Next, in order: (1) a release-built chronicle sample, if one is wanted, since the
quoted line is from the debug profile; (2) the month snapshot hashes and doctor
bounds if the kernel slice is landed; (3) leave meal, routing, haul and preview work
alone.

## 17 December 2026 / Done: the no-handoff half of the bench story

Objective on this branch (task BenchCheckpoint, one slice, this checkout only): the
bench story draft in `crates/sim_cli/src/stories.rs` is already committed as
`be92f2b` and the tree is clean, so per the task the job is not to finish the
tool-handoff regression but to verify its paired no-handoff case -
`stories::a_typed_handover_names_the_tool_and_the_help_without_one_names_none`.
Verification is a focused run of that test plus a mutation check that the
no-handoff assertions actually bind (a reader that names a tool with no typed
handover must fail it). Builds and tests capped at `-j 2`; no background jobs, no
release builds, no pushes.

Status: done. The five `stories::` tests pass at the committed draft, and the
paired no-handoff case was verified as binding, not vacuous: replacing the
handover-only tool sentence in `bench_help` with a guess from the room's first
tool makes
`stories::a_typed_handover_names_the_tool_and_the_help_without_one_names_none`
fail at its own no-handoff assertion (`stories.rs:1320`, "no handover, no tool
named"), and the mutation was reverted - `git status` shows only these docs
changed, so `crates/sim_cli/src/stories.rs` is byte-identical to `be92f2b`. All 15
`sim_cli` binary tests pass and `cargo fmt --all -- --check` is clean. A real
debug run at the committed rule,
`cargo run -j 2 -q -p sim_cli -- --seed 42 --days 3 --stories --limit 500`
(18,872 events, `evidence/bench-month.log`, git-ignored), prints one bench story
and zero tool sentences: the joined chain `#16349, #16554, #16560` tells Spindle
helping Eva Holt at the Harbor for 30 minutes with no tool named, which is the
no-handoff case in print. No kernel rule changed, so the kernel suite, the month
and year baselines and the doctor bounds stand untouched from the previous entry.

Not done, deliberately: no kernel, meal, routing or release-build work, no push,
no second worktree. Follow-ups belong to the bench draft itself: a second told
help at one bench in a real run (the year sample has the pair the synthetic test
builds), and a release-built chronicle sample.

## 17 December 2026 / Done: the chronicle says why the resident walked

Objective on this branch: let the chronicle tell the reason a resident went
somewhere, on top of the committed material fetch (`1de46d3`). One small,
readable account of the choice that asked for a material, the load lifted, the
load put in a store and the job worked with it, joined by the request event id
the kernel writes into the load and by the resident who carried it - not by time
adjacency, not an invented story, not a table of metrics.

Done. `crates/sim_cli/src/stories.rs` keeps each delivered load under the event
id of the choice that asked for it, joins it to the first craft at the room the
load arrived in that spent that very material (oldest load first, one craft per
load, one load per craft) and renders an "On errand" story. A delivery is logged
before `actions.rs` writes the carrier into the room reached, so the room of a
delivery event is the room the carrier left; the story reads the source and the
destination out of the payload (`Payload::Fetch::from`, `Payload::Deliver::to`),
and the new test pins that the two differ for every delivery in the sample. Only
`crates/sim_cli` changed in this pass. The kernel slice is committed as `1de46d3`
with its four matched scenario tests and `crates/sim_cli/examples/fetch.rs`; the
trace test that produced `evidence/f-trace.log` is not in the tree and was not
re-added.

Verification: `cargo test -p sim_cli --bins -- stories::` (2 passed, including
the ring-eviction test that pins the reader against chunk size),
`cargo test -p sim_cli --bins -- chronicle:: audit::` (7 passed) and
`cargo fmt --all -- --check` clean. The citable line in
[docs/CHRONICLES.md](docs/CHRONICLES.md) is from
`cargo run -p sim_cli -- --seed 42 --days 3 --stories --limit 500` at the debug
profile; no release build was made in this pass. The kernel suite was not
re-run: it was measured at 96 passed and the matched pair at 7 kg lifted at the
Market, delivered and spent on the tongs, before `1de46d3`.

Not done, deliberately: no meal, preview, kernel, regional route or Basalt Cut
work, no push and no second worktree touched.

Next, in order: (1) a release run if a release-built chronicle sample is wanted;
(2) leave haul thresholds, routing and preview alone; (3) a second material per
job and a release-scale chronicle sample are follow-ups, not this slice.

## 17 December 2026 / Committed: a demand that sends somebody for the material

Objective on this branch: one bounded demand-to-delivery slice on top of `00ffc73`. A
workshop recipe whose material lies in another room is worked by nobody until a resident
who is allowed to make it asks for the missing material by name, walks to the room that
holds it, carries a finite hand-load back and puts it in the store, so the deferred job can
be worked. Existing rooms, existing hand-haul limits, existing recipes; no regional paths,
no meal rules, no player interface, no new UI.

Design as implemented: the request is read from live state only (`production.rs`:
`deferred_job`, `material_request`), the choice is one more option in `planning.rs` worth
the work it unblocks, the load rides in `Agent.fetch` (one record, not a second inventory),
and `Act::Fetch` walks the permitted route out and back. `Sim::lift` moves kilograms from
`gathered` at the source room, `Sim::deliver` puts them into `stored` at the bench's room,
and the craft itself happens at the next completed work block like any other craft.

Verification status: committed as `1de46d3` on `00ffc73`. The 96 kernel tests
passed before the commit (`evidence/f-testcore.log`) and the matched scenario
test `production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand`
re-ran green after it: 7 kg lifted at the Market, 7 kg in the forge's store, the
tongs worked with 5 kg of that steel. The print-only trace test behind
`evidence/f-trace.log` is not in the tree and was not re-added, so its line
counts are not reproduced by any test. The seed-42 month, the release workspace
build, `cargo fmt --all -- --check` for the kernel and the unchanged monthly
doctor bounds were not re-run in these two passes and stay open;
[PROGRESS.md](PROGRESS.md) records only what was measured.

Next, in order: (1) the seed-42 month, the release workspace build and the
doctor bounds for this rule; (2) leave haul thresholds, routing and preview
alone; (3) any second material is a follow-up, not this slice.

## 17 December 2026 / Hunger follow-up: the cafe beside a carried portion

Done. The second recommendation of the [packing-window note](docs/investigations/hunger-2026-12-17.md)
was implemented and measured, and is deliberately left unmerged: letting a resident
with a portion in hand consider a stocked, open and reachable counter meal
(`planning.rs:70-91`) costs hunger, not saves it. Seed 42: the month goes from 6
unmet checks to 14, the year from 247 checks and 98 episodes to 391 and 160, with
1,783 more ferry departures suspended by wind, while all 167 workspace tests and
the doctor's monthly bounds pass. The premise does not survive the checkout - the
~12,000 counter meals the note blames on packing belong to the rejected
window patch; this tree wraps 3,904 portions, eats 3,902 and the counter branch is
already open whenever `carried_meal` finds nothing, so the edit moved counter meals
by -258. The added option is nearly dead: a fed body only crosses the counter's
overnight budget inside `240 < hunger < 250`, so the option mostly ties with the
portion and wins the tie by arriving last, buying a second meal at low hunger and
leaving the portion in the bag. The portion is still spent at hunger 238 against a
line of 430, and 391 of 391 checks still land on a day with no portion wrapped yet.
Full write-up with reproduction commands:
[docs/investigations/hunger-counter-2026-12-17.md](docs/investigations/hunger-counter-2026-12-17.md).

Committed on this branch on top of `36815ad`: the new kernel regression
`planning::tests::a_portion_in_hand_is_the_only_meal_its_carrier_is_offered`, the
write-up and the doc links; no rule under `crates/sim_core/src` changed. The
regression passes on the committed rule and fails with the tested patch applied
(`evidence/cline-hunger/counter-alongside-planning.patch`, uncommitted like the
rest of `evidence/`). Locked release build with all targets,
`cargo fmt --all -- --check`, 168 workspace tests, the seed-42 month (6 checks,
peak 237 and 240, 0 invariant violations) and the seed-42 year (247 checks, 98
episodes, 3,904 portions, 138,690 counter meals) all pass on the committed tree,
byte-for-byte the recorded baseline. A second seed was skipped: the task asked
for one only if the year improved, and it did not.

Next, in order: (1) the first recommendation, the overnight budget for a carried
portion at `planning.rs:66-68`, which is where the morning deficit lives; (2) the
year-scale hunger bound for the doctor, since the month bounds and every kernel
test pass with both rejected patches; (3) keep the on-site meal tests and the
monthly doctor bounds.

## 17 December 2026 / Hunger follow-up: why packed lunches do not stop hunger

Done. The draft lunch-packing patch in `crates/sim_core/src/{actions,planning}.rs` is
diagnosed and deliberately left uncommitted and unmerged: it is not a hunger fix. Seed
42 over 365 days it raises unmet hunger checks from 247 to 306 and episodes from 98 to
122, while the 93 kernel tests and the doctor's monthly bounds pass. The causal reason:
a portion is wrapped only at the end of a counter meal (mean 07:00) and eaten at mean
hunger 247, so 295 of 306 checks are counted on a resident-day that has not wrapped
anything yet, 118 of 122 episodes open before the day's first wrap and none with a
portion in hand. The patch adds no food: counter meals fall 138,690 to 126,784 while
meals eaten out of hand rise 3,902 to 15,883. Counter stock, travel and bag capacity
were each measured and none of them binds; the deficit is the overnight gap (last meal
10 to 12 h before the episode opens). Full write-up with reproduction commands:
[docs/investigations/hunger-2026-12-17.md](docs/investigations/hunger-2026-12-17.md).

Verification is recorded there; the read-only annual diagnostic is
`cargo run --release -p sim_cli --example hunger -- 42 365` and reproduces both headline
counts exactly, and three patched year runs came out byte-identical. Committed on this
branch in one commit on top of `1dc36fc`: the diagnostic, the write-up and the doc links,
nothing under `crates/sim_core`. Release workspace all-targets build, 93 kernel tests,
11 CLI tests and the doctor's monthly bounds all pass with the draft patch on disk;
`cargo fmt --all -- --check` does not, because of that patch's own test block. Raw logs,
databases and the year database stay in the now-ignored `evidence/` directory and were
never added to git.

Next, in order: (1) give the carried portion the overnight budget the counter branch
already has, at `planning.rs:75`, then re-run the seed-42 year and require fewer than
247 checks; (2) offer the counter option alongside a carried portion at
`planning.rs:72-100`, which today deletes about 12,000 counter meals a year; (3) add a
year-scale hunger bound to the doctor, since the month bounds and every kernel test
pass with this patch. Keep the on-site meal tests and the monthly doctor bounds.

## 17 December 2026 / Living history on main

Objective completed for this iteration. Read [sample chronicles](docs/CHRONICLES.md), [verification](PROGRESS.md) and [architecture](docs/ARCHITECTURE.md). The user wants autonomous work on observable lives and a continuing audit for implausible rules, especially food and travel. Prefer stories and consequences to adding detail for its own sake.

b0ef5dc introduced changing pastimes and aid. 6b907e8 added public return visits, limited counter knowledge, recovery during breaks and portable meals. The reader lives in sim_cli/src/stories.rs with CLI flags in main.rs and chronicle.rs. Follow --seed 7 --days 15 --follow "Tao Li" or --seed 42 --days 365 --follow "net making". Different hobby keys with the same name no longer start a trial. The reader only observes the current run. A save keeps ongoing obligations, trial progress and the active meal. Use fresh v3 runs for comparisons.

All 167 tests, release workspace all-targets build, formatting, 7/30/90/365 day audits and a packed meal trace passed. No interactive GUI inspection. The annual run still had 247 unmet hunger checks. Existing settlement service resets, abstracted assistance, holder-based tools and limited leisure for Icons remain. Finn owns the legacy bea-tote key and its display name now matches the owner.

## Next investigations

1. Trace a late hunger case through planning.rs, actions.rs and knowledge.rs. Compare authored workday openings against the common weekday work score. Check overnight opportunities and ferry suspensions. Keep the on-site meal tests and monthly doctor bounds.
2. In production.rs and actions.rs follow a shortage into a counter and a particular dish. Harvest kilograms, replenished servings and recipe ingredients still have separate accounting. Show what alternatives real residents take with their own information.
3. Follow the pump exchanged in the year sample. Establish identity before asserting it is the same copy. Let a concrete request for a tool affect work. Compare fresh histories for repeated favors and give rare developments priority. Leave the broader wishlist open.

Keep roster and TOML order stable. Use detached scenarios before Sim::restore, one live writer and complete typed events. Do not infer forgiveness or task completion from acceptance of help.
