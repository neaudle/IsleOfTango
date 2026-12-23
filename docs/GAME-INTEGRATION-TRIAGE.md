# Game integration triage

## Four recurring rows at `b698fb82`

The seed-42 simulation is deterministic here. The errand week printed
identical counts at `e5f39173` and `b698fb82`. All four rows passed at
`4ff7bde6` except the ridge fortnight. All four failed at `e5f39173`, whose
`sim_core` change restored the wake-up wash and moved freshness washes into
the home rest choice. Across the batches since 22 December, the cart, home-meal
and ridge rows have passed and failed as unrelated changes reshaped the same
seed-42 world. The errand row has failed in five batches.

- Preview home meals (`observer/home_routine.rs`), **fixed in the test**.
  The behavior is sound; the fixture chose its control meal wrongly twice.
  First it picked resident 1's 16:14 meal of saltrise pantry loaf, which is
  counter stock carried home, so emptying the larder could not remove it.
  The repair at `29a5ff1b` then kept only meals whose dish was in the larder
  at 15:00. That matched nothing and failed at the `expect`: at 15:00 on
  this evening the only cooked portion in any larder is one in Cloud, eaten
  at 15:08, inside the 30-minute margin. Every later larder supper is cooked
  after work from the larder's staples (Sid Vale starts at 18:03 and Loft
  serves rye flatbread at 18:38), and Tao Li's 17:52 groundfish cakes were
  packed at a counter at 17:15, which a 15:00 snapshot cannot see either.
  The control now picks the earliest meal whose portion the run records as
  taken from that home's larder at the minute the meal starts (the `take`
  event). That is Sid Vale's 18:38 supper. With Loft's larder emptied at
  15:00 nothing is cooked or served there. He waits at home, then walks out
  at about 18:50 and is eating at a counter by 19:10. The earlier assertions are unchanged
  and the control also checks that nothing is taken from the emptied larder.
  The exact pass is pending in Validation.
- Reach cart (`cart_assembly.rs`), **open**. The wheelset leaves by road,
  but no basalt haul is recorded by day seven. A trace without the test's
  final save and restore after the wheelset left finished in under four
  seconds, which suggests that the cart hauled. The next step is to trace
  the same scene with and without that restore and compare the fitter's
  and driver's plans.
- Errand week (`errands.rs`), **open**. With errands, residents who took
  none still recorded 26 hungry checks, against 3 without errands. Find
  which non-goers went hungry and compare their meals across both arms.
- Ridge fortnight (`exercise.rs`), **open**. A buddy skip is recorded, but
  no solo third ridge run. The test runs for about 118 seconds, beyond the
  Game probe limit, so it needs a Validation trace.

## Headless smoke at `1221f51c`, `dffbe46f` and `b11bfb00`

The drying-rack and hand-wash model landings both built successfully.
Both smoke runs recorded the same two assertion failures before four
executables reached the 180-second limit. At `dffbe46f`, those executables
were sim_core, sim_cli and two sim_doctor targets. The last progress
update showed sim_core at 179 of 533 tests, so the run left much of the
suite unverified.

The `b11bfb00` build also succeeded. Isolated reruns reproduced both
assertion failures below. The sim_cli and preview_story targets passed.
The sim_core target and both sim_doctor targets reached the 180-second
limit, leaving their remaining tests unverified.

- Both cottage keepers slept but missed all three morning checkpoints.
  `acdcb251` restored the wake-up wash route in `home_rooms.rs`. Keep
  the ordinary-schedule test's bathroom entry, wash and exit checks together.
- The temperament replay had only two completed unmediated reconciliations
  among lower-community pairs. `70af94af` extended the measurement to
  quarrels still open at the end of the month, retaining the minimum sample
  and the comparison between groups. The original smoke result predates
  that change.

Both exact tests passed on `55091478`. The only change between that
snapshot and `692c6a81` was this triage document. The scheduled Validation
batch owns the unfinished smoke rows. If the deadlines recur, compare
per-target progress and test-thread settings before attributing the
timeouts to a simulation regression.

## Headless smoke at `11fccc63`

The headless build succeeded. Four test executables reached their 180-second
limits. Before those limits, smoke recorded three assertion failures:

- The temperament test had too few reconciled pairs. `70af94af` now counts
  quarrels still open at the end of the observation period and retains the
  minimum sample size and temperament comparison. Replay on current main.
- The Reach freight commission put the wheelset on the road but recorded no
  basalt haul by day seven. It failed again at `d6078088` and passed at
  `4ff7bde6`. The exact probe at `b28c29b9` reproduced the day-seven
  failure. Compare the first missing freight or work event with the
  passing run using the ordered trace under the smoke check at
  `699376aa8bab`.
- Doctor's fixture week recorded five of 93 residents with almost nobody
  to talk to, exceeding the existing five percent bound. The row failed
  again at `d6078088` and passed at `4ff7bde6`. If it recurs after the
  routine changes in `acdcb251`, compare completed contacts for the
  affected residents.

The two passing rows establish a later working snapshot. The interval
includes the freshness and bathhouse changes `2b82c5b` and `be637a4b`
and narrative processing changes in `4ff7bde6`. The batch results cannot
attribute either recovery to an individual change.

The basin asset landing changed Preview assets and their catalog, outside
the build and simulation exercised by headless smoke. Keep the existing
assertions and use the scheduled validation batch for the incomplete rows.

## Integration at `4ff7bde6`

The batch reported 41 failed rows (25 core, 13 Preview, two CLI and one
Doctor). The last green reference, `23b8341b`, ran a smaller suite. The
nearer `d6078088` batch already shows 27 of these failures. It passed the
core month and cottage checks, while Doctor's month already failed.
The comparison below records the first failed condition when the underlying
cause still needs a trace.

`2b82c5b` directly removed the cottage wake-up wash and inserted freshness
ahead of scored decisions. At low freshness, even a closed or absent
bathroom could replace a resident's next choice with a wait. This candidate
restores the wake-up wash and makes additional washes a local rest choice.
The source comparison identifies the cottage regression. Attribution for
other changed runs still needs a replay. `be637a4b` separately changed soak
eligibility and arrival cutoff.

| Owner | Rows and first failure to check |
| --- | --- |
| Home routines (`home_rooms.rs`) | Cottage keepers lost the morning route. Verify washing and the move back out of the bathroom. |
| Meals and daily routines (`decide/body.rs`) | Core month exceeded a resident hunger bound; island roster missed its combined meal and sleep minimum; Doctor month exceeded Reach's hunger bound. Compare completed meals, stock and sleep by resident. |
| Wash house (`wash_house.rs`) | Hot-copper run missed the soak; third bather recorded two waits; wastewater control could not offer a bath even with the room open. Compare offer, arrival and bench release in order. |
| Resident leisure (`exercise.rs`, `stories.rs`) | Ridge run had a missed plan but no practice; hobby trial failed to enter the told stories. Trace practice first, then story selection. |
| Resident relationships (`social.rs`, `affairs.rs`, `neighbourly.rs`, `welcome.rs`) | Favours had no scored checkpoint; temperament lacked enough reconciled pairs; Icons made no call; elders shared no supper. `70af94a` changed reconciliation behavior, pending replay. |
| Crossings (`crossings.rs`, `walk/open_ground.rs`) | No mounted bridge crossing and no surveyed tidal shortcut on a commute. Compare vehicle pickup and route selection separately. |
| Growers and power (`greenhouse/tests.rs`) | Long outage never reached dispatch, short outage missed its yield assertion, and the household garden run lacked a meal record. Trace production and consumption separately. |
| Groundwater (`geography/drainage.rs`) | Recharge failed the pumping bound. `70af94a` changes elapsed sampling; replay before reopening. |
| Freight (`supply/stack.rs`, `supply/tests.rs`, `supply/freight.rs`) | No stack helper; truck load mismatch; freight supper restore rejected a displaced air passenger; Cape lamp run lacked a dark interval. |
| Emergency services (`surge/meeting.rs`) | Ordinary double-outage meeting missed power restoration. |
| Harbour help (`thanks/tests.rs`, CLI `boat_assist`, Preview `observer.rs` and `harbor_story.rs`) | Wrong thanks recipient; Tess travelled when expected to wait; News framed a different breakdown site; no listener-led repair story qualified. |
| Ferry visitors (`tourists.rs`) | No visitor occasions, so repeat listening and reload proof did not run. |
| Lost objects (CLI `lost_and_found`, Preview `panel.rs`) | Neither run saw the witnessed return within its window. Trace find, witness and return in order. |
| Chronicle (`chronicle/logbook/tests.rs`) | Sampling fell behind retained physical events. Compare event volume and the ring interval. |
| Preview framing (`feedback.rs`, `landmark.rs`, `main.rs`) | Tour framed too widely; lighthouse bearing differed; street view clipped a corner. `70af94a` changes tour framing only. |
| Preview harbour props (`kenney.rs`) | Paddle rack lookup sees zero skiffs in the old Reach room. The fleet moved to Crosswind Landing in `d66afc19`; the lookup still uses `reach-harbor`. Keep with the harbour fleet repair. |
| Preview fishing News (`observer/news.rs`) | Rough-seas copy no longer satisfies the stopped-trip caption. |
| Preview director (`observer/director.rs`) | No qualifying live stint past 90 minutes. Trace the actions admitted to the director. |
| Preview shoreline (`surf.rs`) | Cape rock fails its open-sea check and Bay exposure is too close to Cape exposure. Compare the coastline sampling and normals. |
| Preview inspector (`why.rs`) | Counter fallback checkpoint was absent. Trace the fallback choice before changing the explanation. |

Keep the scheduled batch as the verification owner. Check both month rows
on the pushed candidate, then use the full batch to confirm any recurrence.
For a historical replay, compare the parent of `2b82c5b`, that commit,
`be637a4b`, and `70af94a` using the existing assertions. The asset-only
`11fccc6` adds no resident decision change, the rack stays with `c8b88d8`,
and `f9ae1392` separately addresses the laundry remark proof for
`f73c214`.

## Seed-42 connected social developments at `f9a0f4c5`

The original batch marked `affairs::tests::a_month_has_connected_social_developments`
failed. Its retained summary lacks the assertion output. A later failure at
`1bfb31f9` recorded nine quarrels that were discussed and mended, with zero
peacemakers, and panicked at `assertion failed: urged >= 1`. The same test
passed at `8d53106a` and `7541e457` with the original thresholds.

`9b39913` introduced the ordinary Workshop feeder outage and changed which
duties residents can do while power is out. It also added a relay whose empty
`functions` list fails equipment validation. `3658f6e` supplied that missing
field in the same commit as family inheritance. An unmodified run at
`9b39913` therefore cannot isolate the effect of the outage on the month.
For historical attribution, compare the parent of `9b39913`, `9b39913`
with only the relay metadata correction, and `3658f6e`, using the same
test and recording both counts.

The exact probe on `be637a4b` deferred during compilation. Current-main
verification and historical attribution remain pending. The test and
simulation rules are unchanged.

## Four social and errand rows at `8d53106a`: not the free-morning change

The question was whether the free-morning exercise bonus (`a5908b0c`) or
overnight rest caused these four rows. It did not. All four already failed in
batch `1bfb31f9`, which does not contain `a5908b0c`. `d914c471` has since
reverted the bonus. The batch at `5357b476`, which looks clean for these rows,
is not a pass: nearly every sim there panicked on the stale `VILLAGE` count
(95) after Needle Cove (`ddbcfed6`) added Iona Reed and Milo Float.

| Row | First real failing batch | Cause |
| --- | --- | --- |
| `sim_doctor` lib `tests::isolation_tracks_completed_contact_instead_of_initial_bonds` | `1bfb31f9` (passed at `ca446f14`) | The isolation pack isolated the *last* village resident. Needle Cove appended Milo Float (index 96), so he replaced Gil Tan (73). Milo works the Bay bakery counter. After `bff7c8f6` routed the Needle Cove road past his house (the likely trigger in that window), every one of the 21 seeds found him in conversation within the week, so no seed showed an isolated resident. **Fixed here.** The pack now names Gil Tan (`scenario::outsider`), so appending residents can't change whose life it follows. Pending Validation. |
| `sim_core` lib `affairs::tests::temperament_shapes_who_tells_and_who_forgives` | `ca446f14` (chronic before) | Sample size, not temperament. The seed-42 month gave only 2 unmediated reconciliations between stubborn pairs (community < 55), and the test needs 3. The direction holds (4.7 days against 9.0). Across logged runs the stubborn count is usually 2, and the means have flipped either way (11.0 against 6.7). `cooling` separates the groups by only one or two days, which is less than the scatter in when the pair next meet. Stubborn quarrels still open at month end are also dropped, so the slowest cases never count. No change here. A fix needs either a larger effect in `cooling` or an estimate that counts still-open quarrels at their open time. Either one has to be run first. |
| `sim_core` lib `errands::scenario::errand_boundary_a_week_of_real_errands_against_a_week_without` | `1bfb31f9` (chronic before) | Errand-goers miss more meals than the same people in the no-errand week: 38 hungry checks against 16 (51 against 30 for the island). That breaks the 1.5x + 5 bound by one. The single-seed week ranged from 26/18 to 137/24 in earlier logs. The test's own season proof says "one seed swings by tens either way". The recurring goer excess points to a real return-to-meal gap. It still needs a trace of which meal each goer missed after settling. The window also contains `e2b4c6dd` (salad without stove power), which changes home meals in both arms. |
| `sim_core` lib `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | `ca446f14` (chronic since `60c583e8` and earlier) | Same stop as the open row below ("cart never hauled basalt" after the wheelset leaves by road). It predates Needle Cove and the exercise change. The ordered trace under "Integration at `699376aa8bab`" is still the next step. |

The Game probe could not start a cold `sim_core` test build within its launch
limit, so none of these rows was run in this pass.

## Smoke check of `a740bf18` (shutter model): three seed-42 rows, diagnostics added

`a740bf18` only added a model. The four rows in its run were already failing
on earlier commits. The cart assembly row has since gone from main. The other
three still fail on main:

| Row | State on main | Lead |
| --- | --- | --- |
| `sim_core` lib `economy::tests::a_week_of_household_cash_and_stores` | fails at `abd537e1`: 0 cash-tight swaps in a week | passed at `daef4add`, fails from `d466ec2c` |
| `sim_core` lib `chores::barter::tests::cash_tight_households_swap_more_in_an_ordinary_run` | fails at `5357b476` | `3c995d04` (barter repair) landed without being run and did not fix it; don't count it as resolved |
| `sim_doctor` lib `tests::a_week_of_the_fixture_needs_no_operator` | fails at `5357b476`: Storm Cape Light's busiest work hour is 09:00 | same window as the economy row |

The only commit in the `daef4add`..`d466ec2c` window that changes behaviour
is `d66afc19`. It moved the six Reach boats to Crosswind Landing and added a
headland cone under the Storm Cape tower. That is a lead, not a confirmed
cause. The rows were already failing on and off from seed-42 drift.

The Game probe could not rebuild `sim_core` within its launch limit, so this
pass changes no behaviour. It only makes the three failures explain
themselves:

- Both swap rows now count, for each cash-tight resident (every hour in the
  barter row, every quarter-day in the economy row), which `swap_for` gate
  held the swap back: away from home, hands full, no trusted neighbour in the
  district, kitchen short of nothing kept, no spare at home to give, no
  friend's kitchen that fits both ways, or no route. The counts are in the
  panic text.
- The doctor row's routine failure now appends every Storm Cape Light
  resident's activity and room on the hour from 19:00 to 03:00 over the
  first two nights.

Next: read these messages from Validation on the pushed commit, then fix the
gate or night-shift cause they name. Don't revert the headland or the boat
moves on a guess. All thresholds stay unchanged.

## Chronic Preview rows at `60c583e83ca1`

Four of the five Preview rows named in the chronic-failure job pass in the
`60c583e8` batch: `bridge::max_can_pause_after_consumer_stall`,
`hand_objects::the_same_drill_moves_between_cabinet_and_its_holders_grip`,
`lights::night_capture_has_working_lights_near_town_centre` and
`panel::seed_42_lost_caption_follows_the_spectacles_from_finder_to_owner`.
`observer::island_life::tests::island_life_overview` passes too, and it again
asserts that Back reopens Island life on the section it was left on.

- **Ferry Atlas label.** The scan stopped at minute 3851, the first minute
  after Ana Li's departure. The launch waits at the gangway for that minute
  (`Sailing::new`'s dwell), so "Boarding ferry" was correct. The test now
  starts sampling one minute later, inside the crossing. The assertions are
  unchanged.
- **Night porches.** This test passes now. If it fails again, the failure
  message lists each public porch in frame, whether it is visible, and whether
  the Workshop feeder is isolated.

## Integration at `699376aa8bab`

The batch reported 29 failures. Twenty were already open at `dadc4cf35836`
and stay with the owners in the section below. Nine failures were new:

| Crate / target | Exact test | Cause and state |
| --- | --- | --- |
| sim_preview / bin:sim_preview | `args::tests::preview_args_help_names_every_flag_the_sources_read` | The overview gait capture added `--sequence-overview` and `--sequence-resident` without `--help` lines. Both are now listed. |
| sim_core / lib | `surge::tests::jetty_surveys_the_hinge_and_the_crew_reopens_the_crossing_sooner`, `surge::tests::spindle_lifts_the_ramp_or_the_fitter_uses_the_shore_jack` | Restore rejected `invalid crowd wait for resident 45`. Stop-by-stop walks cleared the plan after a leg that began by giving way to a rider, leaving a saved crowd wait with no plan. Personal bikes and ATVs made these yields common. `end_walk_leg` now keeps the plan only for that yielded leg (surge, room move, potluck, range mount). Pending exact-commit replay. |
| sim_core / lib | `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | Cart never hauled basalt within seven days. Not yet traced. |
| sim_core / lib | `greenhouse::tests::hydroponic_bed_to_meal` | Greens credited 0 times, expected 2. Not yet traced. |
| sim_core / lib | `production::tests::bay_specialty_shops_ordinary_week` | No bakery meal for Lin. The Market sale and forge repair still happen. Not yet traced. |
| sim_core / lib | `supply::tests::freight_supper_scene_runs_each_arm_to_its_own_dish` | Salt reached Sill House at m8044 but nothing was cooked. Not yet traced. |
| sim_preview / bin:sim_preview | `hydroponics::bed_to_dinner_presets_read_live_stock` | Salad stage not reached. Likely shares the greenhouse cause. |
| sim_preview / bin:sim_preview | `panel::seed_42_lost_caption_follows_the_spectacles_from_finder_to_owner` | No witnessed return by day 60, matching the CLI spectacles row below. |

The untraced rows first appear after the personal-vehicle landing
(`eb4e5490`). That landing changed seed-42 rider timing, road yields and
refuelling stops. Replay each row on its parent `6bbed4ec`, then compare
the first differing meal, cook or haul event (minute, actor, room, item)
before changing any assertion.

### Smoke check at `699376aa8bab`

The smoke run on the same commit stopped on three sim_core rows. The other
rows were time-budget stops under load, not assertion failures.

- `freshness::tests::cooked_food_spoils_staples_keep_and_a_resident_clears_it_out`
  first failed at `57d44d70`. The fungus bundle (`03f13cc2`) renamed the
  `fish-porridge` dish to "smoked-fish and rye porridge", and the test still
  looked for the old words. It now checks for "1 portion of" plus the dish's
  current name, which also confirms the count. This needs a replay on the
  exact commit.
- `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls`
  is the open row above. The wheelset now leaves by road, so the stop comes
  after that. In order, find the first of these that does not happen:
  "deliver" (the cart goes into the Workshop cabinet), basalt `gathered`
  reaching `take * HAUL_AT` at the cut, a Workshop shift where
  `basalt_cart_ready` is true, then `haul` picking that cart through
  `best_tool`. Rui Lane and Paz Moss, who now own vehicles, work at the
  Relay Yard and not at the Workshop. That makes delayed Workshop commutes
  the likelier cause.
- `crossings::tests::seed_42_walkers_and_riders_use_the_corridor_bridges`
  ("nobody rode over a corridor bridge") also failed at `dadc4cf35836`. It
  stays with the corridor-crossing owner below.

## Validation handoff for the fixture repairs at `831b0bf77baf`

The scheduled integration ledger had no result for this candidate when
reviewed. Its latest entry, `cc1b31ee43a1`, stopped at the Preview
`map_labels::visit` compile error. Use the next scheduled batch on a pushed
revision containing `831b0bf77baf` and record its exact SHA and each row's
result. The replay targets below come from the completed `dadc4cf35836`
test logs. Their first stops describe that revision only.

| Crate / target | Exact test | First stop at `dadc4cf35836` and what to compare if it recurs |
| --- | --- | --- |
| sim_cli / lost_and_found | `a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back` | No witnessed return by day 40. Compare find, witness identification and owner-only handoff in order. The companion Preview caption test passed in this batch. |
| sim_core / lib | `crossings::tests::seed_42_walkers_and_riders_use_the_corridor_bridges` | No rider crossed a corridor bridge. Compare vehicle availability, pickup and the first mounted route against the walking route. |
| sim_core / lib | `neighbourly::tests::icons_call_on_households_in_an_ordinary_run` | No Icon called at a door in five days. Compare unmet household needs, the call offer and the first doorstep action. |
| sim_core / lib | `supply::tests::a_truck_with_room_takes_the_waiting_shed_order_on_by_the_depot` | Market load had 11 units against 12 at dispatch. Compare opening stock and reservations through the first truck load before tracing the shed leg. |
| sim_core / lib | `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | No on-time counter shift between delivery at minute 1968 and retry at 3795. Compare Market salt availability, duty offer and shift completion in that interval. |
| sim_core / lib | `chores::shopping::tests::nessa_walks_to_bay_for_salt` | Nessa never bought salt. Compare shopping intent, walk, Market purchase and delivery to Sill House. |
| sim_core / lib | `greenhouse::tests::ordinary_home_gardens_use_household_stock_and_resume` | Missing map entry at `greenhouse/tests.rs:412`. Check for the first missing household meal event after harvest and cooking, then retain the reload check. |
| sim_core / lib | `wash_house::tests::a_hot_copper_sends_jory_to_the_wash_house_and_a_cold_one_sends_him_home`, `wash_house::tests::a_third_bather_waits_once_on_the_bench` | The first missed the soaked checkpoint. The second counted two waits where it expected one. Compare Jory's wash choice and bath state in both arms, and the third bather's bench entry and queue release in the separate case. |
| sim_core / lib | `tourists::tests::ordinary_ferry_story_following_survives_reload` | Zero visitor occasions in 28 days. Compare first sailing, visitor arrival and conversation before repeat listening and reload. |
| sim_core / lib | `walk::open_ground::tests::ordinary_tidal_crossing_has_passage_and_detours` | No surveyed tidal shortcut on a commute. Compare corridor selection before looking for passage and high-tide detour events. |
| sim_core / lib | `tests::island_roster`, `tests::month` | Roster missed the combined Eat/Sleep bound. The reduced month fixture stopped during bag initialization. Check meals and sleep per resident after successful startup. |
| sim_doctor / evaluation | `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | 67 stall episodes against the limit of 60. Compare the first newly counted episode, its resident, task and start/end minutes. |
| sim_preview / bin:sim_preview | `feedback::tests::story_tour_keeps_the_shown_subject_in_private_feedback`, `tests::streetzoom_keeps_ground_and_buildings_in_view` | Person framing failed in the tour. A street corner point was outside the frustum at span 166. Compare selected target and camera transform at each checkpoint. |
| sim_preview / bin:sim_preview | `observer::home_routine::tests::two_households_eat_and_turn_in_and_an_empty_larder_changes_the_meal` | Home meal appeared in the empty-larder arm. Compare the first stock or meal change after the control starts. |
| sim_preview / bin:sim_preview | `panel::atlas_lists_real_ferry_passengers_with_their_destination` | Expected under way and saw boarding at minute 3860. Compare boarding and departure against the caption's input at capture time. |
| sim_preview / bin:sim_preview | `observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on`, `harbor_story::ordinary_harbor_news_reaches_the_observer_after_a_listener_mends` | Zero qualifying live stints and no qualifying Harbor News story, respectively. Trace the underlying action or report/repair chain before inspecting Preview's selection. |

The same first stops for the tidal shortcut and missing home-garden entry
already occur at `e488b8fb`. Its ferry-story run reached one visitor
occasion and reloaded, then failed the repeat-listener requirement. At
`a67b9a1c`, street framing, live stints and Harbor News already failed with
the same messages, while corridor crossings, Icon calls and the CLI
spectacles check passed. These older results bound the investigation. The
first differing event between revisions still needs a replay.

For a recurrence, keep the seed, duration and behavioral assertions and
compare the first failed assertion and earliest relevant differing event
for `16abf239` → `cb32aed3` and `2dd72373` → `03f13cc2`. Record
event minute, actor, place or item, and the preceding state that differed.
Both carrying snapshots' retained checks stopped at the same
`decide/leisure.rs:351` crowd type error. If it also blocks the exact
target in Validation, record that result and label any replay with a
shared minimal compile repair as patched. The retained fungus-parent
leisure check and fungus-child feast-story check exercise other rows.
Keep recurrences with the existing repair owners, including the ordinary
home-garden, ferry-story, tidal, street framing, director and Doctor work.

## Seed-42 failures after the pocket and furniture repair

Validation on `5f286a6312b1` stopped at the CLI Preview test compile error.
`4060db4f07ab` passed its focused roof test. The next batch at
`cc1b31ee43a1` stopped at a Preview panel compile error, addressed by
`37ea4c82f2a3`. These records give no new behavior results for this group.

A source comparison found several independent changes. Carrying at
`cb32aed3c04d` added the backpack and pockets. `b5c1fa69594f` fixes
the resulting reduced-roster startup panic by removing bags whose owners
are absent. `5f286a6312b1` addresses the orphaned empty pocket and café
chair clearance. Keep their regressions in the next batch. The carrying
commit's retained check stopped at compilation. The fungus commit
`03f13cc27cee` passed its generated-hobby test. Neither retained result
locates the onset of the remaining ordinary-run failures.

| Pending on the candidate | Cause and check |
| --- | --- |
| Lamp delivery and fog | The empty-depot test and capture used to delete lamps between minutes. A build and a reservation can occur in a single minute, leaving an order pointing at a deleted serial. Start the control without the depot's lamp or its replenishment recipe. Keep the stocked run and require the same fog minute, an unfilled request and the full delay in the control. |
| Plate, potluck and Preview favorite caption | `03f13cc27cee` changed the displayed dish names. Check the current item names while retaining the named favorite, invitation order, and the distinction between the favorite and the food actually eaten. |
| Sledge return and basalt road patch | `09319338a0e2` started pooling cut basalt for the cart. In the failed sledge trace the tool was refitted, used and returned, with the cut left for the cart. The hand-load scenarios now start without a cart where they require a direct pickup. Keep the wear, weight, storage, and repair assertions. |
| Installed-bed harvest | `379ed90cc5c5` still reported two greens harvested and zero in the larder at the checkpoint. Account for the greens drawn by a chore begun after the harvest at that checkpoint. Keep the two-unit total and the unfed control. The ordinary two-household supper still needs its own replay. |
| Preview counter fallback | The resident scan set hunger on Tanny, a machine, and failed before reaching the caption checks. Scan residents who can eat and keep the same choice and wording checks. |

Run the next scheduled integration batch on the pushed candidate. Recheck
the spectacles witness and return, corridor bridges, Icon visits, both
salt freight cases, ordinary home-garden suppers, the wash-house cases,
ferry visitor stories, tidal detours, roster meals and sleep, the Doctor
month bounds and the remaining Preview rows from `dadc4cf35836`. The
bridge case has a later vehicle placement change at `cc1b31ee43a1` and
expanded vehicle selection at `eb4e5490`. The Doctor's exact run at
`3d6c168c17a1` still counted 67 stalls against a limit of 60. Its trace
includes repeated six-hour Work and Personal episodes for machines.
For failures that recur, replay each on the parent and child of
`cb32aed3c04d` and `03f13cc27cee` in Validation. Use the first failed
assertion and the first divergent event to narrow the cause.

## Batch `abda60b35118` after the mutual-trust repair

The batch ran to completion with 834 passes and 34 failures. Exact-commit
Validation on `df75efcc2a4e` ran
`sim_doctor / evaluation / mutual_trust_requires_two_positive_opinions`
and passed (1 test, 11.23 s). The report and independent count now use the
same Doctor baseline. That Validation result covers one of the 34 rows.

The remaining 33 rows are below. Evidence is current through main
`1dfa26a14a0e`. The newer integration run at `09319338a0e2` stopped at
compilation because Preview lacked the hand-sledge lookup. Main has the
lookup repair, and its focused Validation is queued. A source change or
an older passing run still needs a result on the current exact commit.

| Rows | Observed cause or next check |
| --- | --- |
| **1** · Preview `hydroponics::bed_to_dinner_presets_read_live_stock` | The old test treated two portions cooked as two portions still in the larder. The staged checkpoint now uses the cook's completed chore, and the test accounts for both portions through live larder stock and recorded withdrawals. It still checks the harvest, a stocked salad shot, and the keeper eating at home. Candidate, pending. |
| **5** · `greenhouse::tests::greenhouse_backed_and_unbacked_diverge_during_outage`, `greenhouse_long_outage_reduces_yield_and_links_to_power`, `greenhouse_outage_resume_preserves_seed_crop_and_nutrient_lots`, `greenhouse_short_outage_preserves_full_yield`, `paid_greenhouse_delivers_after_restore` | The co-op checks counted home windowsill beds as co-op benches. `cfb913b1d0db` scopes the fixtures to the co-op benches. Its exact short-outage check passed. Recheck all five on current main. The separate `ordinary_home_gardens_use_household_stock_and_resume` case below needs both household and ordinary-play evidence. |
| **8** · `supply::tests::a_keeper_turned_aside_gives_the_depot_lamp_back`, `a_station_shelf_that_is_full_keeps_the_lamp_in_hand`, `a_truck_with_room_takes_the_waiting_shed_order_on_by_the_depot`, `bay_truck_delivers_the_depot_load_and_returns_empty`, `depot_shop_restock_walks_salt_from_the_depot_to_the_market`, `missed_market_load_changes_a_shift_and_reopens_from_the_same_order`, `two_shops_send_the_truck_and_the_cart_out_on_their_own_roads`, `worn_depot_truck_keeps_its_load_until_roadside_repair` | Later logs confirmed order-book contamination by Kittiwake's new supply and a recipe left pointed at a removed shelf. The lamp checks now select the station's own order. `37462c884d42` repaired the shared Bay freight fixture and passed the exact depot-restock scenario. The earlier truck probe at `52e6d0ad28ef` failed before that repair. Recheck both fixtures' callers on integrated main. |
| **1** · `storm_damage::tests::a_storm_remnant_strips_exposed_roofs_until_a_crew_reroofs_them` | The scenario skipped the months that would stock the timber store. `e488b8fbea7b` supplies that opening stock in the fixture and passed the exact test. Integration at `a67b9a1c` also passed this row. |
| **2** · `cart_assembly::cart_commission_uses_both_parts_and_survives_resume`, `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | Both reached the cart but lacked a basalt haul. `09319338` keeps the cart at work and lets the crew pool cut basalt for dispatch. This landed repair is awaiting a behavioral result. |
| **1** · `power::tests::outage_cookout_draws_cold_stock_only_when_power_fails` | The fixture woke participants before fuel ran out, allowing them to start other activities. `09319338` aligns the fixture with the fuel cutoff. Recheck both arms. |
| **4** · CLI `lost_and_found / a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back`, Preview `panel::seed_42_lost_caption_follows_the_spectacles_from_finder_to_owner`, `harbor_news::rowed_in_skiff_reports_lead_to_repair_choices_in_an_ordinary_month`, Doctor `tests::isolation_tracks_completed_contact_instead_of_initial_bonds` | `a04081ab` re-anchors the outcome checks or improves their traces after changes to ordinary commute routing. Doctor now uses the scenario's own resident selector. The spectacles checks share the missing witness beat in the original batch. Current outcomes and any remaining causes are pending. |
| **2** · `chores::barter::tests::cash_tight_households_swap_more_in_an_ordinary_run`, `economy::tests::a_week_of_household_cash_and_stores` | Both failed on zero cash-tight swaps. Both passed at `e488b8fb`. If they recur, trace the first failing condition shared by the two checks (eligible stores, a trusted neighbour, or a resident available at the door). No current root cause is confirmed. |
| **2** · `production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand`, `production::tests::bay_specialty_shops_ordinary_week` | The Bay production chain has separate bench and shop assertions. The newer basalt dispatch repair changes bench supply, but there is no exact result connecting it to either assertion. Keep both in the rerun. |
| **1** · `supply::tests::freight_supper_scene_runs_each_arm_to_its_own_dish` | This uses its own Preview freight-supper setup. The batch kept no panic for this row. Replay both arms with the existing Market-to-household timeline before attributing it to the shared Bay fixture. |
| **1** · `greenhouse::tests::ordinary_home_gardens_use_household_stock_and_resume` | The co-op scoping repair cannot establish whether households cut, cook and eat their own greens. Read the exact replay before changing the ordinary-run assertions. |
| **1** · Doctor `evaluation / a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | The batch panicked on 75 stall episodes. The counter-meal fix in `466d1d09` addresses one hunger mechanism. Recheck the original stall and needs bounds before attributing this failure to hunger. |
| **2** · Preview `tests::streetzoom_keeps_ground_and_buildings_in_view`, `observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on` | The camera test had a point outside the frustum at span 166. The overhead camera changed in `52e55651`, but its hill-clearance check exercises a different condition. The director test found no qualifying stints beyond 90 minutes. The cause may be the ordinary run or the director's live test. Both need current evidence. |
| **2** · `walk::open_ground::tests::ordinary_tidal_crossing_has_passage_and_detours`, `tourists::tests::ordinary_ferry_story_following_survives_reload` | The retained batch only names the failures. The crossing needs matched trips in both tidal states, and the ferry story needs a second occasion, a repeat listener and a reload. Read the first failed condition on current main. |

Run the next scheduled integration batch on the exact pushed commit. Use
the existing repair owners for rows that still fail. For the greenhouse
candidate, the focused Preview check covers a staged snapshot. In ordinary
Preview, the observable outcome is a resident cutting greens, preparing a
salad and taking a portion at home, with the inspector reading the larder's
remaining stock. This pass adds no ordinary-play evidence.

## Batch `e488b8fb`: seven supply tests broken by their own helper

Compared with batch `d2d07b25`, the storm rebuild row and
`a_keeper_turned_aside_gives_the_depot_lamp_back` now pass. Seven
`supply::tests` bay freight cases (all callers of `fixed_salt_depot` and
`two_shops_short`, including the newly listed
`depot_shop_restock_from_an_empty_depot_brings_nothing_and_says_why`) panic
at the test helper `bay_freight_only` (`supply/tests.rs:876`) with
`invalid recipe definition for smoked-fish-kitt`. `52e6d0ad` renamed the
island store pantry so that it is no longer indexed as a shelf, then pointed
the Kittiwake smoked-fish recipe at the new key. `Data::resolve` accepts a
batch recipe only into a `-pantry`/`-stand` shelf, so the island could not
resolve. The helper now takes that island-only recipe off the map along with
the shelf, on the fresh sim before any recipe id is held.
`a_station_shelf_that_is_full_keeps_the_lamp_in_hand` failed at
`one ask, one line` (3 orders against 1) because the island store and
smokehouse bin write lines into the same book. The test now requires
exactly one line for the light's own station and part, at index 0. The
other rows in this batch are unchanged from `d2d07b25` and keep their
existing owners. **Pending in Validation**: the named probe for
`depot_shop_restock_walks_salt_from_the_depot_to_the_market` was deferred
while compiling.

## Ordinary-run drift around the greenhouse and storm changes

The strip-crew call-out passed its exact Linux Validation scenario at
`97140dd8`. The check covered the natural accident and clinic handoff.
The ordinary-run checks need their own evidence.

| Parent → change | Retained evidence for that pair |
| --- | --- |
| `7eaf27bc` → `c9c2dba5` | The parent has a completed integration batch. The greenhouse commit's named check passed `greenhouse::tests::paid_greenhouse_delivers_after_restore`. |
| `c9c2dba5` → `56ebbdbe` | The new rebuild assertion requires a timber reserve, but the fixture jumps straight to storm season with the opening store still empty. There is no retained adjacent run of the requested rows. |
| `21b19dce` → `4fc4ddde` | The named checks passed the home-plate test and `duties::tests::every_workplace_has_a_variety_of_duties` respectively. Neither ran the requested rows. |

The table below gives the earliest failure visible in retained integration
logs. That is a tested snapshot. The precise first failing commit for each
intermittent row still needs an adjacent replay. The Game worker can read
the historical revisions and run named probes at its assigned revision.
Historical builds and the full matrix belong to Validation.

| Exact test | First observed failure | Evidence around this batch and current status |
| --- | --- | --- |
| `sim_core / lib / tests::basalt_cut_is_worked_most_weeks` | `bc7c6e56` | Introduced at `9ebe86c6` after the greenhouse and storm changes. `fbacbd71` completed without this failure. Replay `21b19dce` → `4fc4ddde` to test the greenhouse-duty hypothesis. Passed at `e488b8fb`. |
| `sim_doctor / lib / tests::a_week_of_the_fixture_needs_no_operator` | `4cc46dfc` | Already intermittent before the greenhouse changes. At `bc7c6e56` Kittiwake spent too little time at home. At `a67b9a1c` the Cape's peak work hour was 14:00. Trace these assertions separately. |
| `sim_preview / bin:sim_preview / observer::news::tests::news_shows_the_handoff_and_remembers_the_delivery` | `69e252b5` | At `bc7c6e56` a newer workshop beat displaced the delivery in News. The test passed again at `a67b9a1c`. This candidate retains the delivery for the existing three-day window and still shows a newer workshop update. The named probe deferred before compilation (exit 75). |
| `chores::barter::tests::cash_tight_households_swap_more_in_an_ordinary_run` | `35135691` | Recurred at `fbacbd71`. Passed at `e488b8fb`. |
| `economy::tests::a_week_of_household_cash_and_stores` | `35135691` | Recurred at `fbacbd71`. Passed at `e488b8fb`. |
| `errands::scenario::errand_boundary_a_week_of_real_errands_against_a_week_without` | `25453d6d` | Recurred at `fbacbd71`. Passed at `e488b8fb`. |
| `production::tests::a_stocked_store_keeps_the_smith_at_the_bench` | `5ee42ca1` | Recurred at `fbacbd71`. Passed at `e488b8fb`. |
| `stories::stories_survive_ring_eviction_and_ignore_sampling_frequency` | `69e12715` | Recurred at `fbacbd71`. Passed at `e488b8fb`. |
| `storm_damage::tests::a_storm_remnant_strips_exposed_roofs_until_a_crew_reroofs_them` | `4e26e743` for an earlier version. `56ebbdbe` introduced the empty-store assertion failure in the rebuild version. | The timber fixture repair passed in integration at `e488b8fb` and `a67b9a1c`. |
| `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | `5627444d` | Recurred at `fbacbd71`. The latest completed failure in this record was the shared freight fixture at `e488b8fb`. `37462c88` repaired that fixture. |
| `chores::shopping::tests::nessa_walks_to_bay_for_salt` | `8a418c4a` | Predates this batch. Still failed at `a67b9a1c`. The salt-trip repair keeps its existing owner. |
| `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | `5ee42ca1` | Predates this batch. Still failed at `a67b9a1c`. The cart repair keeps its existing owner. |

The nine unprefixed rows are `sim_core / lib`. For the recurrence in
`fbacbd71`, compare the three unique snapshots `7eaf27bc`,
`c9c2dba5` and `56ebbdbe`. If the new failure first appears after the
latter, extend through `9ebe86c6` and `fbacbd71`. Compare
`21b19dce` and `4fc4ddde` for the `bc7c6e56` recurrences, then include
`bc7c6e56` if both sides pass. Basalt has no test to run before
`9ebe86c6`. For each already intermittent test, match the assertion
and first divergent event before attributing it to a change.

## Bisecting the nine pending `sim_core` rows of batch `fbacbd7186ad`

The [fbacbd7 section](#batch-fbacbd7186ad-12-new-failures-across-five-commits)
asked for these rows to be run at `c9c2dba`, `56ebbdb` and `9ebe86c`. That
was not possible in a Game attempt: the worktree can't check out other
commits, and each exact probe gets one cold `sim_core` build, which is
deferred (exit 75). The post-land checks of the three commits each ran only
their own one test. So this bisect reads the code and the 101 recorded
batch logs instead. Five rows already pass on main. Four still fail in
batch `d2d07b25` (the newest one that ran `sim_core`):

| Exact test (`sim_core` / lib) | On main (batch `d2d07b25`) | First failing commit and panic | Status |
| --- | --- | --- | --- |
| `chores::barter::tests::cash_tight_households_swap_more_in_an_ordinary_run` | ok (12.1 s) | seed-42 drift in the batch (`no cash-tight household swapped in four days`, `barter.rs:395`) | passing; nothing to fix |
| `economy::tests::a_week_of_household_cash_and_stores` | ok (17.6 s) | seed-42 drift in the batch | passing |
| `errands::scenario::errand_boundary_a_week_of_real_errands_against_a_week_without` | ok (32.9 s) | seed-42 drift in the batch | passing |
| `production::tests::a_stocked_store_keeps_the_smith_at_the_bench` | ok (1.2 s) | seed-42 drift in the batch | passing |
| `stories::stories_survive_ring_eviction_and_ignore_sampling_frequency` | ok (13.3 s) | seed-42 drift in the batch | passing |
| `storm_damage::tests::a_storm_remnant_strips_exposed_roofs_until_a_crew_reroofs_them` | FAILED | **`56ebbdb`**, which wrote the rebuild half of this test. `storm_damage.rs:407` (`:409` on main): `assertion failed: stock >= RAFTER_KG + sim.s.data.resources[wood].daily_use`. It continued to fail through `d2d07b25`. | **Fixed at `e488b8fb`.** `1e94545d` (an ancestor of `56ebbdb`) opens every resource store at 0 kg. Driftwood reaches the store only through ferry-crew hauls. The test goes straight from `Sim::new` to the day-213+ remnant without simulating those months, so the store is still empty. The rebuild code is correct (it is what correctly logs "waiting on driftwood"). The test now sets up its own premise: right after `Sim::new` it puts two rafter loads above the day's own use (`2 × RAFTER_KG + daily_use`) in the store, as those hauls would have. All assertions are unchanged. Integration passed at `e488b8fb` and `a67b9a1c`. |
| `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | FAILED | At `fbacbd7` the panic wasn't in the log excerpt. In the next batches it was `tests.rs:1240` (no on-time counter shift between delivery at 1989 and retry at 3767). In `d2d07b25` it is now `tests.rs:1318`: `stats.restocked` 13, expected 12. That last count includes the Kittiwake island store's salt from the bay depot (`island_store_run`, added later by `34ef3d5a`). | Fixed on main by `52e6d0ad` (`bay_freight_only` takes the island store off the bay's books); **pending in Validation** on a pushed commit. |
| `chores::shopping::tests::nessa_walks_to_bay_for_salt` | FAILED | not new in `fbacbd7`. Earlier batches already failed with `the salt did not reach Sill House` and `Nessa never bought salt`. The salt trip is planned at m660, and the `shop` chore is dropped at m1110 without a walk, before the Market closes. | chronic; owned by `follow-1a5075dedf8a`. Not changed here. |
| `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | FAILED | not new in `fbacbd7`: `cart never hauled basalt` already appears in batches `90b5c9a` and `3513569` and has been in almost every batch since. It skipped batch `7eaf27b`. | chronic and intermittent; owned by `follow-64b0dda1826aa8c9c1d66e8e`. Not changed here. |

The specific timber-stock assertion first appears at `56ebbdb`. The other rows
need the adjacent replay above to identify the cause of their recurrence.

## Smoke check of `8565fd1b` (tide staff model): nothing new

`8565fd1b` added only the tide staff model, its Blender source and a row in
`sim_preview`'s model table. `git diff d2d07b25 8565fd1b` touches no
`sim_core`, `sim_doctor`, `sim_cli` or content file. The smoke run's seven
failures are the same tests that failed, with the same panic lines, in
integration batch `d2d07b25` (identical sim source):

| Exact test | Panic in batch `d2d07b25` | Owner |
| --- | --- | --- |
| `cart_assembly::cart_commission_uses_both_parts_and_survives_resume`, `…reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | `cart_assembly.rs:1385`, `:1552` | `follow-64b0dda1826aa8c9c1d66e8e` |
| `greenhouse::tests::keeper_chooses_to_tend_installed_bed` | `greenhouse/tests.rs:48`, the keeper's awaited bed event never came within 48 hours | the greenhouse owners in the `235d98dd08bd` table below |
| `affairs::tests::a_quarrel_keeps_two_apart_until_it_is_made_up`, `chores::acceptance::a_village_lives_on_its_objects` | `affairs.rs:784`, `acceptance.rs:44` (seed-42 relationship drift) | `follow-418ec35f0d3204afa49dcf22` |
| `chores::shopping::tests::nessa_walks_to_bay_for_salt` | `shopping.rs:665`, salt never leaves the shelf | `follow-1a5075dedf8a` |
| `sim_doctor` lib `tests::a_week_of_the_fixture_needs_no_operator` | `lib.rs:149`, Storm Cape Light busiest at 14 | `follow-73c5386a3bad` |

The two `TIME` rows are the 180-second smoke cap, not failures. Three test
executables shared the machine, so `sim_core` reached 214 of its 503 tests and
`sim_doctor` was still on its slow week-long fixtures. `52e6d0ad` (the
`d2d07b25` batch repair) changed only the supply tests, so it clears none of
these rows. No code changed here. The owners above should read the next
integration batch on main.

## Batch `235d98dd08bd`: 32 failures, 30 the same as `3fb55f8`

869 passed and 32 failed. Compared with batch `3fb55f8`, 30 rows fail with the
same panic line and message, and two Preview rows now pass (`--help` lists
`--seed`, and the seed-42 trade caption). Two rows are back: `harbor_news::rowed_in_skiff_…`
(intermittent, 28 of 100 batches) and `sim_doctor` `isolation_tracks_completed_contact_instead_of_initial_bonds`
(intermittent, 20 of 100 batches). The isolation test panics on a rayon thread, so
its message was not kept in the log.

| Rows | Confirmed cause | Owner |
| --- | --- | --- |
| `sim_doctor` lib `a_newcomer_still_lives_a_full_life` and probably `isolation_tracks_completed_contact_instead_of_initial_bonds` | `invalid household parcel order 4: … carrier Some(56), wrapper place Some(Room(43)) …, returning false`. A depot worker took a parcel round, and something else sent them out of the depot before they picked up the boxes. The order still named them as carrier while the box sat on the depot floor. A restore then failed the validator. The isolation test checks the same restore on 21 seeds. **Fixed here** without changing `validate_parcels`: when the walk ends, a depot worker who left with boxes still on the depot floor is no longer their carrier (`leave_unlifted_parcels`). The boxes wait there, and the next round retries them first. **Pending in Validation**: the named probe was deferred while compiling (exit 75). | `follow-ea3f7d3077c71efe836ed69b` (its scope is this fix; it only needs to read Validation) |
| `production::…a_shortage_at_the_bench_…` | cabinet count 0 at `tests.rs:718` | Fixed on main by `3a3275d9`; pending in Validation |
| `streetzoom_keeps_ground_and_buildings_in_view` | perspective lens, same ndc −1.005 | `follow-2eb6e556efeac417436ede0f` |
| `ongoing_stints_stay_live_until_the_resident_moves_on` | same panic | `follow-511e086e389116154915f677` |
| `harbor_story::ordinary_harbor_news_…`, `harbor_news::rowed_in_skiff_…` | seed drift, same messages | `follow-24df58d7370a` (parked), `follow-adf5e6a00aa4` |
| month evaluation (Kettle Reach peak hunger 853, the same numbers as `3fb55f8`) | not traced | `follow-aa10dda4b71274a73e0c304b`, `follow-3b7a551f87da3aa919cf7f83` |
| `a_week_of_the_fixture_needs_no_operator` (Storm Cape Light working at 14) | same vector as `3fb55f8` | `follow-73c5386a3bad` |
| cart assembly ×2, `supply::…` ×8, `power::outage_cookout_…`, `storm_damage::…`, greenhouse ×2 | same panics | `follow-64b0dda1826aa8c9c1d66e8e`, `follow-680d1d4295f5a5c36e1ec694`, `follow-d1ee708a0cdc9956374f7d8e` |
| quarrel, favour contrast, cross-settlement visits, `a_village_lives_on_its_objects`, workplace tool handover, `bay_specialty_shops_ordinary_week` | seed-42 relationship drift | `follow-418ec35f0d3204afa49dcf22`; visits also `follow-a0b83d0c9bca047b4b9a7aa2` |
| `nessa_walks_to_bay_for_salt` | salt never reaches Sill House | `follow-1a5075dedf8a` |
| tidal crossing, ferry-story reload | same panics | `follow-855ae1b1ab7d7140a59e8e2b`, `follow-0897b6143f01c4b53bdcdec7` |

No row is proposed for retirement: none has comparable passing evidence that settles its scope.

## Recurring forge, neighbourly and Reach month failures (through `3fb55f8`)

This section uses the integration batches from `23b8341` (the last fully green batch) to
`3fb55f8`. It reads only failure names and panic lines. A batch counts here only if
its `sim_core` or `sim_doctor` executable actually ran.

| Exact test | Last pass → first fail | Since then | Finding |
| --- | --- | --- | --- |
| `sim_core` lib `production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand` | `cc84971` → `72ce51f` | Failed in almost every batch, but passed again at `fcd06f0` and `dcb8658`. Panic: `tests.rs:693`, "the forge must finish the requested tongs by the end of the next workday". | It flips between batches, so no single commit caused it. The 7 kg the smith carries back is in one shared steel store, and two things could spend it before the tongs: **(1)** the fixture's `clear_stored_tools` empties every shelf on the island. About 40 steel recipes at other benches (the ferry yard, Market, radio, infirmary, council, meadow and kelp shed) then become ready together, and whichever of those shifts ended first took the steel. **(2)** At the forge, `maintain` runs before `craft_at`, and reclaimed steel is the forge's road-patch material. A worn Bay road could take 2 kg and leave the tongs short. Either way, the midnight daily use then left the store short for good. The earlier explanation for `72ce51f` (snow at home) doesn't fit, because the cold snap starts on day 5 and this scenario ends by day 2. Fixed: the fixture now drops other benches' recipes that use the tongs' inputs. In the sim, `maintain` skips a store-paid patch when it would leave a ready tool short (`patch_would_starve_bench`). An ordinary store of hundreds of kilograms never meets that condition. No assertion changed. At `235d98d` the tongs were then made, and the test failed at its last line instead (cabinet count 0). The shift that makes them ends with `borrow_tool` in `actions.rs`, which takes the room's tool from the cabinet into the maker's hands, so the new pair had been taken into use, not lost. The test now finds the one pair, owned by the forge, either in the cabinet or in the hands of the worker named by the craft event. **Pending in Validation**: the named probe was deferred before launch (exit 75). |
| `sim_core` lib `neighbourly::tests::icons_call_on_households_in_an_ordinary_run` | never passed before → first run `3513569` | Failed through `b51785d`/`fcd06f0` (and the broken `5955035` build), then passed in every full batch from `bc7c6e5` onward except those. It passed at `3fb55f8`. | No change made. Panic was `neighbourly.rs:482`, "no Icon called at a door in five days". This follows seed-42 drift. Validation should confirm it on the pushed commit. |
| `sim_doctor` evaluation `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | chronic since before `1d019a1` | Kettle Reach at `3fb55f8`: peak hunger 853, 178 unmet meals, mean hunger 147. | Not traced here, because month runs can't fit in a Game attempt. Continue from [Locating the later increase](#locating-the-later-increase) with `crates/sim_doctor/examples/reach_hunger_trace.rs` on the exact pushed commit. |

## Missed salt load verification

Validation passed `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order`
(`sim_core` library) on the pushed event-ring repair
`79045531d2aa86e211a2461f4d69db075e24862d`. The focused run passed its one
test in 6.58 seconds. It confirmed that the on-time Market completed a
salt-counter shift after delivery and that the delayed Market resumed
service after the original order was retried.

## Batch `65d6884b0ef9`: two new rows since `f4efe68555e1`

The batch ran 21 executables: 819 passed and 23 failed. Twenty-one rows match
`f4efe68555e1` exactly (see below), so `db5e7d9` (housemate favourite weight)
cleared none of them. Two rows are new.

| Crate / target | Exact test | Panic or status | Cause |
| --- | --- | --- | --- |
| sim_core / lib | `flash_flood::tests::a_heavy_rain_gale_cuts_one_crossing_until_it_drains_and_is_patched` | `tests.rs:87`, `flooded` events counted 0, expected 1 (post-land check of `7ea385f`) | First run of the test added in `34c0c7a`. The flood rose, and the walker was turned back, so the sim worked. The test then counted the `flooded` event in the 4096-entry rolling event ring about 17 hours later, after the event had already rolled out. The later lookup of the road patch had the same flaw. Fixed: the test now captures flood and road-repair events as they are logged (as `air_service` does) and requires exactly the incident's own `flooded` event. No assertion was removed. Pending in Validation: the named probe was deferred while compiling (exit 75). |
| sim_core / lib | `geography::drainage::recharge_tracks_elapsed_rain_and_limits_pumping` | not in the log excerpt | Not the flood: seed 5 has no gale in its first 30 days, so no flood can rise. Candidates in the window are the changes to ordinary runs in `8b537e8` (shared favourites at potlucks), `db5e7d9` (cook choice), `8a92a76` (thank-you bonfires) and `65d6884` (inquiry, lost-and-found hold). Pending: read the panic line from Validation before changing anything. |

## Batch `f4efe68555e1`: the first run of the meal-tracing sim change and the perspective lens

The batch ran the same 20 executables: 809 passed and 21 failed. The previous
batch, `3b2206404dcf`, stopped while building (fixed by `029752d`), so this is
the first test run since `626c9f3b2717`. Eight rows from that batch now pass,
including the three intermittent month rows and two furniture rows, and 12
rows are new. In this window only `3b22064` (clicking a meal) changes
ordinary seeded runs: a pot left on the stove browns or burns, a burnt pot
sours the meal and is passed over, and a cook now weighs a housemate's
favourite. `0912e59` (perspective overhead lens) and `f4efe68` (raising the
lens over hills) change only the Preview camera.

| Crate / target | Exact test | Panic or status | Cause |
| --- | --- | --- | --- |
| sim_core / lib | `supply::tests::depot_shop_restock_walks_salt_from_the_depot_to_the_market` | not in the log excerpt | New with `3b22064`, which gave a housemate's favourite a cooking weight of 45, above the 40 for the pot a household keeps to. Alder Sill House could then cook a housemate's favourite instead of its kelp pottage, and that pottage is what sends the household to the Market for salt. Fixed here: a housemate's favourite now weighs 35, still above an ordinary pot and below both the cook's own favourite and the household's pot. Whether this clears the row is pending in Validation (the named probe was deferred, exit 75). |
| sim_core / lib | `affairs::…temperament_shapes_who_tells_and_who_forgives`, `chores::barter::…cash_tight_households_swap_more_in_an_ordinary_run`, `economy::…a_week_of_household_cash_and_stores`, `harbor_news::…rowed_in_skiff_reports_lead_to_repair_choices_in_an_ordinary_month`, `neighbourly::…icons_call_on_households_in_an_ordinary_run`, `supply::…freight_supper_scene_runs_each_arm_to_its_own_dish`, `surge::meeting::…an_ordinary_double_outage_calls_the_meeting` | calm and stubborn residents make up equally fast; no cash-tight swap in four days or a week; the others are not in the log excerpt | Seed-42 drift from `3b22064` (meal mood, passed-over pots, cooking choice). Pending: read the rerun after the fix above before changing anything else. |
| sim_cli / lost_and_found, sim_preview / bin:sim_preview | `a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back`, `panel::seed_42_lost_caption_follows_the_spectacles_from_finder_to_owner` | the witness never names the owner | Same seed-42 drift; pending with the row above. |
| sim_preview / bin:sim_preview | `observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on` | only one stint is under way past 90 minutes | Same drift; pending. |
| sim_preview / bin:sim_preview | `tests::streetzoom_keeps_ground_and_buildings_in_view` | below span 167, a point 132 m left of the focus lands at x −1.005 | New with `0912e59`. The 30-degree perspective lens keeps the subject's size, but the near side of the frame now shows about 25% less ground than the old orthographic lens did, so the reach-red house leaves the frame. The test was not changed. Pending as its own follow-up: change the lens or the street framing so the house stays in view. |

Nine rows failed in `626c9f3b2717` too: cart assembly (two rows), the power
cookout, the bench shortage, storm damage, the lamp over the cape, the
missed market load, the hydroponics presets and the month evaluation. They
are not new here, but they will also move with the drift above.

## Batch `a671d99fcaa2`: one new failure, already fixed by `3113e1d`

The batch ran the same 20 executables: 794 passed and 18 failed. The batch
landed `4f30db5` (lending), `fd05a37` (Preview terrain only), `525178f`
(cookout yard the morning after), `b17a8aa` (free-camera screenshots, Preview
only) and `a671d99` (docs and a `lib.rs` comment). Compared with batch
`b236f279a786`, five rows now pass, including `lost_and_found` and its
Preview caption, and four rows are new:

| Crate / target | Exact test | Panic or status | Cause |
| --- | --- | --- | --- |
| sim_core / lib | `potluck::tests::feast_host_follows_up_next_day_and_the_co_op_opens_short_but_not_after_a_wet_feast` | `potluck.rs:2458`, `cleared.actor` 0 against host 2: a guest cleared the yard | New in `525178f`. The host could clear only until noon, so a host who was busy all morning lost the chore to a guest. Fixed on main by `3113e1d`, which gives the host until the end of their calling hours. Its exact pass is pending in Validation, because the named probe here was deferred (exit 75). |
| sim_core / lib | `tests::island_roster` | no panic text in the log | intermittent: 18 of 82 batches. Earlier panics were in the reserve, harvested and meal-count asserts. Pending. |
| sim_core / lib | `geography::drainage::recharge_tracks_elapsed_rain_and_limits_pumping` | `source < r.renew` after 30 days at seed 5 | intermittent: 8 of 82 batches. Pending. |
| sim_core / lib | `history::tests::a_seeded_month_gives_places_different_standings` | only `ordinary` 105 and `well-liked` 21 after 30 days | intermittent: 5 of 82 batches, including `13cbb230`. Pending. |

In this batch, only `525178f` and `4f30db5` change ordinary seeded runs. The
three intermittent month rows move whenever a month at seeds 42 and 5
changes. Their thresholds stay as they are. The other 14 rows match
`b236f279a786` with the same panics and are covered under "Latest failures"
below.

## Landed `d67ef1d` (Max News live stories): wrong test target again, test never ran

The check on the exact commit stopped before building, as with `72e3ea1`
below: the landing report named
`sim_preview / lib / observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on`,
but `observer` is compiled into the Preview binary. The director code and its
test are unchanged on current main. The right scenario is
`sim_preview / bin:sim_preview / observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on`.
The repair's named probe was deferred (exit 75), so the pass is pending in
Validation. The guidance alone did not stop a second hand-typed `lib`, so
`scripts/test-path.py --check` now checks a written line and prints the
accepted one.

## Landed `72e3ea1` (central junction): wrong test target, test never ran

The check on the exact commit stopped before building: the landing report
named `sim_preview / lib / scene::road_tests::busy_town_centre_gets_one_junction_square`,
but `scene` is compiled into the Preview binary, so the library target has
no such test. Nothing in the road code failed. The test is unchanged on
current main. `python scripts/test-path.py busy_town_centre_gets_one_junction_square`
gives the right scenario,
`sim_preview / bin:sim_preview / scene::road_tests::busy_town_centre_gets_one_junction_square`.
The repair's named probe was deferred (exit 75), so the pass is pending in
Validation. To stop hand-typed targets, `AGENTS.md` now asks for the
resolver and `sim_preview/src/lib.rs` says which tests live in `lib`.

## Batch `bc7c6e56f7a3`: four new failures, one fixed here

The batch ran the same 20 executables: 768 passed and 20 failed. Sixteen
rows match batch `fbacbd7186ad` below with the same panics. Six of its rows
now pass, including the duties and home-plate rows fixed by `4fc4ddd` and
`21b19dc`. The batch landed `21b19dc` (plate fix), `4fc4ddd` (three
greenhouse duties), `7c3d597` and `75b34da` (smokehouse model, Preview only)
and `bc7c6e5` (air incident test on natural seeds).

| Crate / target | Exact test | Panic or status | Cause |
| --- | --- | --- | --- |
| sim_core / lib | `air_service::tests::a_natural_accident_hands_its_passengers_to_the_strip_crew_and_clinic` | seed 29508: Kim Yoo booked, boarded and was stranded, then `unaided` | `bc7c6e5` replaced the staged seed with natural seeds. The strip crew only took up the response when their current activity ended, so a long shift could outlast the passenger's 180-minute wait. Fixed here: the incident now calls the crew at once (`call_strip_crew`). Someone working, resting or on their own business breaks off and answers on the next minute. Someone asleep, ill, walking, seated at a meal, at the bench or crewing a run still answers when that ends. Pass pending in Validation. |
| sim_core / lib | `tests::basalt_cut_is_worked_most_weeks` | not in the log excerpt | first failure in 78 batches; pending |
| sim_doctor / lib | `tests::a_week_of_the_fixture_needs_no_operator` | Kittiwake Island spends under six hours a day at home | intermittent (14 of 78 batches); pending |
| sim_preview / bin:sim_preview | `observer::news::tests::news_shows_the_handoff_and_remembers_the_delivery` | workshop news event 15953, expected the delivery 12399 | intermittent (8 of 78 batches); pending |

`4fc4ddd` gives Nell Bell three open greenhouse duties. The adjacent
replay above can test whether those duties moved the ordinary runs. The
Doctor and News tests had recorded failures before these duties landed.

## Batch `fbacbd7186ad`: 12 new failures across five commits

The batch ran the same 20 executables: 764 passed and 22 failed. Ten of the
22 match the chronic rows of batch `7eaf27bc4a56` below with the same panics.
Two chronic rows now pass: `chores::acceptance::a_village_lives_on_its_objects`
and `harbor_news::rowed_in_skiff_reports_lead_to_repair_choices_in_an_ordinary_month`.
The batch landed `c9c2dba` (greenhouse profession), `56ebbdb` (storm
repair or rebuild), `32e66ff` (docs only), `9ebe86c` (Basalt Cut lesson
gate), `f5a7e6d` (home meal plates) and `fbacbd7` (feast cookout).

| Crate / target | Exact test | Panic or status | Cause |
| --- | --- | --- | --- |
| sim_preview / bin:sim_preview | `goods::home_cooked_meals_have_a_plate_that_fits_the_table` | end plates at z = ±0.48 overhang the 1.44 m table | `f5a7e6d`. Fixed on main by `21b19dc` (±0.46; 0.46 + 0.25 ≤ 0.72). |
| sim_core / lib | `duties::tests::every_workplace_has_a_variety_of_duties` | not in the log excerpt | `c9c2dba` made Nell Bell's job `reach-greenhouse` and gave it one duty. The test needs ≥ 4 duties, ≥ 3 stances and an open duty at every hour. Fixed here with three open duties (`0172`–`0174`: bench, carry and desk). |
| sim_core / lib | `chores::barter::tests::cash_tight_households_swap_more_in_an_ordinary_run` | 0 cash-tight swaps in four days | pending; see below |
| sim_core / lib | `chores::shopping::tests::nessa_walks_to_bay_for_salt` | salt trip planned at m660, shop chore dropped at m1110 without walking | pending |
| sim_core / lib | `economy::tests::a_week_of_household_cash_and_stores` | not in the log excerpt | pending |
| sim_core / lib | `errands::scenario::errand_boundary_a_week_of_real_errands_against_a_week_without` | not in the log excerpt | pending |
| sim_core / lib | `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | cart never hauled basalt | pending (the sibling `cart_commission_…` row is chronic) |
| sim_core / lib | `production::tests::a_stocked_store_keeps_the_smith_at_the_bench` | not in the log excerpt | pending |
| sim_core / lib | `stories::stories_survive_ring_eviction_and_ignore_sampling_frequency` | not in the log excerpt | pending |
| sim_core / lib | `storm_damage::tests::a_storm_remnant_strips_exposed_roofs_until_a_crew_reroofs_them` | not in the log excerpt | `56ebbdb` rewrote this test with the rebuild path. The build also warns that `reroof_house` is unused outside tests. |
| sim_core / lib | `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | not in the log excerpt | pending; `c9c2dba` added a third run (greenhouse basil) to the order book |
| sim_doctor / evaluation | `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | now `stalls grew: 94`, Lantern Bay peak hunger 4881 and fatigue 8387, Storm Cape Light fatigue 8340 | was chronic on Kettle Reach hunger; the new stall panic is new in this batch |

The checkout's per-executable logs were removed with the batch, so the
excerpt above holds the only panic text. A named probe of the duties test
timed out compiling sim_core cold, so its pass is pending.

Most of the nine pending sim_core rows run an ordinary seeded week. Two
commits change every ordinary run from `Sim::new`. `c9c2dba` moves Nell Bell
from the Reach co-op shop to the greenhouse. It also installs two basil beds
at start, adds a basil delivery run to `supply_runs`, and adds basil to every
Reach household's shopping list while the pantry holds some. `56ebbdb` adds
three storm chores, and each one ranks at need 320, above meals. `9ebe86c`
only changes when a pupil is held for a tool lesson. The next step is a
single-change control: run the nine rows at `c9c2dba` (just before `56ebbdb`),
at `56ebbdb` and at `9ebe86c`. That shows which commit each row first fails on, before anyone
edits behaviour. Weakening any of these assertions is out of bounds
(rule 8).

## Batch `7eaf27bc4a56`: no new failures

The batch ran 20 executables. 770 tests passed and 13 failed. The previous
batch, `a51acb74a17a`, had 769 passed and 14 failed. All 13 failures at
`7eaf27b` were among those 14 and have the same panics. The 14th,
`args::tests::preview_args_help_names_every_flag_the_sources_read`, passes
at `7eaf27b`. `7eaf27b` only adds 12 lines of Preview freight drawing to
`crates/sim_preview/src/freight.rs`, and none of the failing tests reaches
that code. So `7eaf27b` caused no regression. It has nothing to revert and
nothing to bisect.

| Crate / target | Exact test | Panic at `7eaf27b` | Section below |
| --- | --- | --- | --- |
| sim_preview / bin:sim_preview | `furniture::tests::interior_cafe_range_behind_counter_and_seats_for_full_room` | `find(Range).y > counter.y` | Physical layout and café fixture |
| sim_preview / bin:sim_preview | `furniture::tests::interior_pieces_clear_walls_doors_stairs_and_each_other` | Reach beer hall shelf at (12.65, 10.0) overlaps | Physical layout and café fixture |
| sim_preview / bin:sim_preview | `hydroponics::bed_to_dinner_presets_read_live_stock` | `salad` portions 1, expected 2 | Hunger and food production (`hydroponic_bed_to_meal`) |
| sim_doctor / evaluation | `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | Kettle Reach: peak hunger 664, 171 unmet meals | Hunger and food production |
| sim_core / lib | `cart_assembly::cart_commission_uses_both_parts_and_survives_resume` | assembled cart never hauled basalt | Original failures to verify |
| sim_core / lib | `chores::acceptance::a_village_lives_on_its_objects` | no lend/return events | Other simulation stories |
| sim_core / lib | `neighbourly::tests::icons_call_on_households_in_an_ordinary_run` | no Icon called at a door in five days | Other simulation stories |
| sim_core / lib | `power::tests::outage_cookout_draws_cold_stock_only_when_power_fails` | 0 cold stock drawn, expected 2 | Other simulation stories |
| sim_core / lib | `production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand` | forge never finished the tongs | Other simulation stories (chisel/forge chain) |
| sim_core / lib | `production::tests::bay_specialty_shops_ordinary_week` | forge repair `None` | Other simulation stories |
| sim_core / lib | `supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape` | light kept dark while its shelf was out | Cape lamp |
| sim_core / lib | `tests::island_roster` | `Eat > 60 && Sleep > 20` | Hunger and food production |
| sim_core / lib | `harbor_news::rowed_in_skiff_reports_lead_to_repair_choices_in_an_ordinary_month` | no sailor's friend chose to mend the skiff on seeds 1–16 | Other simulation stories |

Every row is a chronic failure, and the owners in "Latest failures and
where to reproduce them" keep it. Rule 8 forbids weakening any assertion,
seed or deadline. The commit after this batch, `c9c2dba` (greenhouse
profession), rewrote much of `sim_preview/src/hydroponics.rs` and left the
`bed_to_dinner_presets_read_live_stock` expectations unchanged. Validation's
next scheduled batch will show whether the salad count changed. A named
probe of that test at `c9c2dba` timed out while compiling, so its result is
still pending.

## Inn guests may sleep in their booked room (batch `96ef5b4`)

The `96ef5b4` batch failed 15 core tests. Three of them stop at the same
point: Marit Quill (resident 83) is asleep in the Inn shared room at day 7
00:00. This failure has looked the same since `7f0f6da`.

- `invariants::tests::a_week_of_the_island_breaks_no_invariant`:
  "is in Inn shared room bound for Inn shared room".
- `supply::tests::a_light_that_runs_out_again_is_asked_for_again`: the
  same Occupancy finding when the world is saved.
- `second_trade::tests::an_occupied_bench_or_mended_gear_gets_no_second_hand`:
  the save check rejects "Sleep from 112 to 112".

The behaviour is correct. `inn.rs` checks a visiting resident in after a
Bay visit and starts `Sleep` in the booked guest room. The rule was out of
date: `lodging_location_ok` allowed sleep only at home or in a storm-lodging
bed. It now also takes the booked inn room from `State::inn_sleep_room`, so
it still rejects sleep in an unbooked or someone else's guest room. The test
`inn::tests::a_booked_guest_may_sleep_only_in_the_booked_room` covers this.
Validation owns the rerun. The other failures in that batch (Preview
furniture, the ferry atlas, lost-and-found, carts, hunger and errands) have
different panics and are left as they were.

## Matched controls are built in (after `96ef5b4`)

The `929beaf` Validation batch recorded 356 core passes and 21 failures.
The later completed batch at `96ef5b4` recorded 364 passes and 15
failures. Eleven of the original failures recur there. The retained
`3513569` batch built the core library and started its tests. Its
per-target log shows the quarrel and temperament tests passing, and
the Reach freight commission and Nessa's salt errand failing. The
partial log has no final core summary. That commit predates the full
set of matched controls from `ce82ffa`.

The three controls in the table below are now switches in the test build,
so they can run without temporary source edits.
`crates/sim_core/src/controls.rs` has an `Arm`, which is read once when a
sim is built:

- `OliCafe` puts Oli back on the café's day shifts as a cook. The edit
  happens right after parsing, before opening bonds are drawn.
- `HomeSleep` makes `home_sleep_room` return the home room.
- `NoTourists` skips only the midnight `plan_tourists` call.

Three quick tests run the unchanged sim and one arm side by side with
seed 42. Each one prints the first event where the two runs differ, the
four events after it on each side, and every resident whose eat, sleep
or work counts changed:

- `controls::oli_cafe_arm_names_its_first_divergent_step`
- `controls::home_sleep_arm_names_its_first_divergent_step`
- `controls::no_tourists_arm_names_its_first_divergent_step`

### First divergence evidence

At `2e70a40`, the retained named Validation log reports the Oli café
test passed. Libtest captured the successful test's output, so the log
has only the result line. The combined three-arm probe in the
`ce82ffa` attempt deferred during compilation. No log with the three
event traces was available for this comparison.

| Arm | First divergence |
| --- | --- |
| Oli café | Pending. Validation retained the pass without the event trace. |
| Home room sleep | Pending. No retained event trace. |
| No scheduled tourists | Pending. No retained event trace. |

The named `sim_core / lib / controls::three_arms_report_first_divergences`
scenario writes all three traces directly to stdout so Validation saves
the events even when the test succeeds. Record the minute, actor, room,
and event on each side from that exact-commit log.

### Compare the original assertions

The published Driftbank repair is `7a4a561e5b7846e67222e18e85b44bbf06b4c28e`.
As of this pass, its complete core log, 38 ignored-control results, and
three-arm trace were all missing from retained Validation evidence.
The previous handoff named the trace test alone. The integration batch
at `90b5c9a` uses a later commit.

The ignored wrappers cover the roster, weekly invariants, visitors,
three supply failures, bench shortage, second trade, broken tool, both
surge failures, and both affairs failures from `929beaf`. The quarrel and
temperament tests cache their month separately for each arm.
The visitor test runs only with the two arms that still book visitors.

Use one published commit for the Validation comparison. Run the core
library batch first, reusing its result if Validation already has the
complete log for that commit. Run the ignored controls even if the
baseline has assertion failures. These are the commands for the three
logs, in run order.

```sh
cargo test -p sim_core --lib
cargo test -p sim_core --lib controls:: -- --ignored --nocapture
cargo test -p sim_core --lib controls::three_arms_report_first_divergences -- --exact
```

The core batch should report a result for every original test in the
table. The ignored command selects 38 wrappers. The named command
selects one test and should print three traces. Keep the full logs with
the commit and exit statuses in Validation's retained evidence. The
standard scenario handoff runs one `--exact` test on the newly landed
commit. It can collect the trace on that commit. The full library batch
and ignored wrappers need a Validation run that executes the commands
above on the pinned Driftbank commit. Run the ignored wrappers even if
the core batch reports assertion failures.

For a changed assertion, record the original test and arm, the first
changed decision in that fixture, and the resulting assertion on each
side. The village trace shows when an arm first changes the island. It
can differ earlier than the action that changes a particular test.
For example, at `96ef5b4` the bench-shortage fixture passed the
assertions for the smith's seven-kilogram steel delivery and an empty
tongs cabinet. It then failed to find the expected craft event by
the end of the next workday. If an arm flips that result, compare the
first forge work decision after delivery, then follow the request
through assignment and production to find the first step that differs.

Keep `controls.rs` until the fixture comparisons agree and Validation
confirms all original assertions pass on the repaired commit.

### Driftbank strand

In the completed `96ef5b4` batch, `geography::exposed_water_and_shelter`
passed both fetch checks and first failed when comparing the sign of
the Driftbank strand's relief with its authored elevation. The room's
foundation gives the strand dry ground in the settlement, but the
seeded regional coast can recede behind its landmark at (21740, 1220).
The relief now preserves a low shelf across the surveyed strand and
blends it into the surrounding coast. An isolated run of the relief and
fetch functions with the shipped landmarks reproduced the original
failure at seed 131, where the strand pin was at −4.39 m against a
surveyed 3 m. With the shelf, all 18 landmark signs agreed across 256
seeds and the eight seed-42 South Shoals fetch distances were unchanged.
The original fixture still needs its exact published-commit Validation
result. Reuse the core library batch above for that result and retain
the ignored controls and trace logs from the same commit for the
behavioral repairs.

This failure occurs in a terrain query before the sim advances. The
three controls change posting, sleep and tourist scheduling. The
Driftbank result is independent of their fixture comparisons.

### Original failures to verify

These are the exact 21 tests listed in the retained `929beaf` log.
The result column is historical. Every row still needs a result from
the comparison commit.

| Original core test | At `96ef5b4` |
| --- | --- |
| `affairs::tests::a_quarrel_keeps_two_apart_until_it_is_made_up` | Passed |
| `affairs::tests::temperament_shapes_who_tells_and_who_forgives` | Failed |
| `air_service::tests::a_natural_accident_hands_its_passengers_to_the_strip_crew_and_clinic` | Passed |
| `cart_assembly::cart_commission_uses_both_parts_and_survives_resume` | Failed |
| `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls` | Failed |
| `chores::shopping::tests::nessa_walks_to_bay_for_salt` | Passed |
| `duties::tests::every_workplace_has_a_variety_of_duties` | Passed |
| `geography::drainage::recharge_tracks_elapsed_rain_and_limits_pumping` | Passed |
| `geography::exposed_water_and_shelter` | Failed |
| `invariants::tests::a_week_of_the_island_breaks_no_invariant` | Failed |
| `inventory::tests::authored_meals_and_carried_items_persist_and_restore` | Passed |
| `production::tests::a_shortage_at_the_bench_is_asked_for_by_name_and_carried_back_by_hand` | Failed |
| `second_trade::tests::an_occupied_bench_or_mended_gear_gets_no_second_hand` | Failed |
| `supply::tests::a_light_that_runs_out_again_is_asked_for_again` | Failed |
| `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | Passed |
| `supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape` | Failed |
| `surge::tests::jetty_surveys_the_hinge_and_the_crew_reopens_the_crossing_sooner` | Passed |
| `surge::tests::spindle_lifts_the_ramp_or_the_fitter_uses_the_shore_jack` | Passed |
| `tests::island_roster` | Failed |
| `tourists::tests::residents_notice_visitors_in_an_ordinary_run` | Passed |
| `workshop::tests::broken_tool_asks_a_repairer` | Failed |

## Behavioural results at `929beaf`

The completed batch reported 356 core passes, 21 failures and 7 ignored.
The doctor evaluation passed five tests and failed its month, and the
doctor library passed 56 and failed its week. The retained core summary
cuts off during Nessa's trace and resumes at the failure-name list. The
full log it points to was inside the removed Validation checkout.

- The air test failed at the room-occupancy assertion on travel. Its
  staged passenger started in Jetty's authored workplace,
  `reach-airstrip`, while the flight waits at `outpost-old-airstrip`,
  where the freight shelf is. Finishing that wait changed the passenger's
  room without moving the occupancy entry. The test now takes the arrival
  room from the flight service. The named probe deferred in compilation.
- The new settlements arrived with one or two duties per workplace and
  one dish at each reserve counter. The beer hall had no overnight duty.
  This pass restores the duty and menu coverage required by the tests.
  The doctor week now expects seven settlements, including Driftbank and
  Switchback. Its behavioural assertions still need to run.
- The quarrel test saw a shared-supper exchange before amends. The
  beer hall now looks for company without an open rift, and a diner can
  still take the meal when no such companion is seated.
- The visitor test now retains arrivals, turnaways, welcomes and
  departures through the end of the existing 12-day window. The named
  resident memory still has to appear in the simulation. Read the trace
  to distinguish a missed arrival from a missed introduction.
- The doctor month reached the hunger bound with 629 peak hunger and
  122 unmet meals in Reach. Bay peaked at 621 and Kittiwake at 867.
  Keep the month bounds and use the matched-roster hunger trace below.

### Single-change controls for the remaining failures

Retain the complete per-target logs outside the disposable checkouts
before cleanup. Run the unchanged assertions on the pushed candidate
first. In each arm start from that same candidate, preserve the seed,
roster and deadlines, and change only the indicated input.

| Control | Temporary change | First step to compare |
| --- | --- | --- |
| Oli's café posting | Restore only `content/people/reach/0028-oli-watt.toml` from `ca698bc^`. | Compare café staffing and serving stock before the first changed work or haul decision. |
| Old sleeping destination | In `home_sleep_room` in `storm_lodging.rs`, return the resident's home room. Both the sleep offer and execution use this helper. | Compare the first bedtime route, wake room and first offer lost after waking. |
| No scheduled tourists | In `Sim::advance`, omit the midnight call to `plan_tourists`. Keep visitor rooms and all other daily work. | Compare the first resident decision after a party lands, including counter queues and inn staffing. |

Use the supply tests, bench shortage, occupied second-trade bench,
broken-tool request and the two surge tests for the remaining core
controls. The harbor-news month passed at `929beaf`, so repeat it only
if the pushed candidate fails it. When an arm flips an assertion,
trace the first missing order, shift, repair or crossing before
changing a score or deadline. These comparative runs remain pending.

## Behavioural checks after the beer hall and tourists

The newest available integration batch when this repair began was
`7f0f6da5db05`. The changes through the repair's base `86e020b` touch
Preview and documentation. Use the pushed repair's batch to verify
`sim_core` and all `sim_doctor` targets with their existing bounds.

- Both cart commissions failed at `4d93c3e`, before the beer hall,
  bedroom and tourist changes. Both reached the point where a finished
  cart should haul basalt. Field scheduling and production urgency used
  the gross cut pile to decide that hauling was ready, even when the
  cutter had a claim to the whole pile. They now use the same available
  load as the haul itself. The pile threshold and both seven-day
  deadlines are unchanged. Verify
  `cart_assembly::cart_commission_uses_both_parts_and_survives_resume`
  and `cart_assembly::reach_freight_commission_tracks_one_wheelset_until_the_cart_hauls`
  in `sim_core / lib` before attributing their deadline failures to the
  availability mismatch. The first named probe deferred during compilation.
- The air test reported no passenger aboard in eight attempts at
  `1604a20d28da` and failed again at `7f0f6da5db05`. Only a returning
  passenger can be aboard on approach. The fixture now opens with a
  passenger due to return on seed 206's known natural accident. The
  accident draw, strip response and clinic run through the simulation.
  The named probe deferred during compilation.
- Nessa's salt errand, lend and return, spring recharge, word-of-mouth
  spread and doctor isolation passed in the `7f0f6da5db05` batch. Keep
  those fixtures and assertions in the next run.
- Read the completed core log for the three supply tests, the broken-tool
  request, the bench shortage, the occupied second-trade bench, the two
  surge tests and ordinary-month harbor news. Use each failing test's
  first missing step to choose a control. Compare Oli's old café posting,
  the old sleeping destination, and disabled tourist arrivals one at a
  time. Keep the rest of each fixture fixed and measure the existing
  assertion before changing production behavior.
- The doctor month at `7f0f6da5db05` reached the settlement meal bounds
  and reported Reach peak hunger 564 and 162 unmet meals. Its save/resume
  assertion passed. Compare against the same roster in the hunger trace
  below. The doctor week stopped at its settlement count. Driftbank and
  Switchback brought the authored total from five to seven in `6bd2b00`.
  That assertion currently masks the week's behavioural checks.

## Month checks after `fe2f7f7`

No batch has measured hunger since `4d93c3e` (Reach peak hunger 578, 179
unmet meals; resident 2 had 146 hungry completions in `tests::month`).

- At `45a7706`, `tests::month` passed. The doctor month stopped earlier,
  at the stall bound (96 episodes against at most 60), so its hunger was
  never read. The week fixture failed the same way (25 against 20). The
  first findings were one Reach resident, "Wait in room 118 for 360
  minutes", repeating every 360 minutes for two days.
- That pattern comes from the scheduled flights in `34651df`, the only
  change between the green-stall `4d93c3e` and `45a7706` that holds a
  resident in one Wait. A traveler away on the mainland is kept as a
  series of four-hour Waits at Old Airstrip (`air_away_turn`). The
  doctor's sample does not change between those Waits, so each day away
  counted as about four stalls. The doctor now skips stall counting while
  `air_trip(i)` is `TripStage::Away`, because that resident is off the
  island. Every bound is unchanged.
- At `4e26e74`, every doctor test stopped in bootstrap with "unassigned
  meal service" (the beer hall). `c21b865` fixed this before the current
  head.
- The doctor month now prints `report.needs` and `report.anomalies`
  before its first assertion. Any failure therefore still reports both
  Reach hunger figures.

Pending on the pushed commit: the doctor week and month and
`tests::month`. If Reach hunger is still above the bounds, run
`cargo run --release -p sim_cli --example hunger -- 42 30 15` and again with `42 30 91`
(the village roster). Compare the first long episodes with `45a7706`,
where `tests::month` was green.

## Remaining checks after `4d93c3e83c17`

The completed integration batch at `4d93c3e83c17` cleared night porch
lighting, net wear, the ridge run, the favor contrast and both sledge
tests. The month still found 179 unmet meals in Reach at peak hunger
578. In the 15-resident run, resident 2 finished 146 activities above the
hunger threshold.

The bedtime meal forecast already includes the walk to bed and the next
morning's walk to a counter. A long walk can make the meal due while the
resident's current hunger is still too low for the meal to outscore sleep.
The candidate raises the best meal's base priority above bedtime sleep
when the forecast crosses the existing hunger threshold. A portion already
in hand gets the same priority when sleeping through would make it due.
Weather, access and counter availability still apply. This corrects the
scoring mismatch. Its contribution to the month totals still needs measuring.

Use the scheduled integration batch on the pushed candidate for these
exact checks. The assertions and deadlines are unchanged.

| Crate | Target | Exact test |
| --- | --- | --- |
| sim_doctor | evaluation | `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` |
| sim_core | lib | `tests::month` |
| sim_preview | bin:sim_preview | `lights::night_capture_has_working_lights_near_town_centre` |
| sim_core | lib | `inventory::tests::a_workplace_tool_handover_return_and_wear_reconcile` |
| sim_core | lib | `exercise::tests::residents_choose_runs_and_workouts_in_an_ordinary_week` |
| sim_core | lib | `social::favor_contrast_changes_the_residents_choice` |
| sim_cli | sledge_to_the_cut | `refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet` |

If either month stays red, run the existing `sim_cli` hunger example on
that exact commit with the failing test's roster. Compare which activity
first opens each long episode, which meal was offered afterward and which
stock or route prevented it. Use the historical comparison below if the
trace points back to the road or sea-room change.

## Batch `8e3ec3f82dff` (11 failures, all present at `72ce51f`)

Seven tests passed at `cc84971` and failed in every batch from `72ce51f`
on: Alder Cut salt, both cart commissions, the bench tongs shortage, the
missed Market load, the ordinary-month skiff news and the spectacles witness
story (`sim_cli` and the Preview caption). The salt, cart and tongs tests
finish within seven days of a 91-resident or scene fixture. In that window,
everything that `72ce51f` (births) changed is inert. No romance is old
enough to become a family plan, and the fifth bed exists only in
island-size homes. The remaining change is `0c3e526`, which removed the
snow-at-home bonus from every home errand. Seed 42 has a force-2 cold snap
from day 5.2 to 6.6, so that bias is live in all of these runs.

`0c3e526` was meant for `lost_found::tests::witnessed_return_changes_a_later_walk_without_creating_a_debt`.
That test makes a staged choice during the snow, while the owner is in a
room near the café. The repair puts the bonus back for home errands only
for someone who is already at home. That test's staged choice is
unchanged, and the dynamics at home are back to their `cc84971` behavior.
None of this has been run yet. Validation owns the exact results.
`tests::month` and the doctor month failed before both commits. Births can
also affect these month runs, so they remain a separate hunger
investigation.

## Batch `72ce51fec40f` after `09e3394d0e7d`

The grounded-skiff choice and its Preview News scene, the night lights,
the Cape lamp caption, roadside truck recovery, net handover and wear,
and the durable tool recipe all passed at `72ce51f`.

- The missed Market load now reaches the save after the empty counter
  shift. Restoring that save fails with “invalid activity or belief
  reference.” The restore error now identifies the resident and the
  rejected part of their state. Keep the two saves, causal links and
  order assertions in `supply::tests::missed_market_load_changes_a_shift_and_reopens_from_the_same_order`.
- The ordinary Bay week records Lin's bakery meal and a Market sale, with
  no completed forge repair. A customer with an outstanding request
  previously required one specific forge worker to be staffing the
  counter. The candidate lets an available forge worker take the request
  and keeps that worker responsible through return. Validate
  `workshop::tests::bay_repair_counter_uses_steel_and_returns_the_same_knife`
  and `production::tests::bay_specialty_shops_ordinary_week`.
- The doctor month measured Reach peak hunger 509 and 175 unmet meals,
  above the 80-meal settlement bound. The smaller month found 130 unmet
  checks for resident 2, above the limit of fewer than 100. Use the
  `sim_cli` hunger example with `42 30 15` for the smaller month and
  the village roster for Reach. Compare the first long episodes against
  the last green run and keep both month assertions.
- The ordinary-month harbor proof also failed in this batch. The later
  `e27f888` candidate captures repair decisions and their parent reports
  before the event ring can drop them. Validate
  `harbor_news::rowed_in_skiff_reports_lead_to_repair_choices_in_an_ordinary_month`
  with that change included.

## Reach road and hunger follow-up

At `4fe339b`, the doctor month still reported peak hunger 738 and 494
unmet meals in Reach. In the 15-resident month, resident 0 ended 224
activities above the hunger threshold. The layout change removes Tern
Lane and turns Tern's doorway toward the existing harbor road. A geometry
probe estimates 18.0 m from Tern to the road and 14.7 m from Buoy. The
Rust layout probe reached its time limit during compilation.

Run these exact tests in Validation on the pushed layout:

| Crate | Target | Test |
| --- | --- | --- |
| sim_core | lib | `layout::tests::homes_line_streets` |
| sim_doctor | evaluation | `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` |
| sim_core | lib | `tests::month` |

The exact check at `0976ace` stopped at E0502 in `actions.rs` before the
month ran. The follow-up check at `74f8b88` reached the month with the
same Tern layout and failed with Reach peak hunger **826** and **475**
unmet meals. The `55085ca` integration batch independently reported the
same pair and found 144 hungry activity completions for resident 3 in
the 15-resident month.

The focused road check at `dc41500e96fa` passed with Tern Lane connected
to the harbor branch. The lane was still present. The later doctor
month at `e0d6cb6c73b1`, with the lane removed, measured Reach peak
hunger **820**, **205** Reach unmet meals and **278** island-wide unmet
meals before failing save/resume parity. Both checks predate this
comparison.

### Validation comparison

Use `1d019a1`, the first known failing integration batch, with the two
Tern content changes from `0976ace` as the common control. This keeps
all three original changes available for comparison. The
`74f8b88` numbers establish that hunger persisted after the layout fix.
Use a fresh measurement for the historical control because other
simulation changes landed between these commits.

In a disposable Validation checkout at `1d019a1`, apply the layout:

```sh
git diff 1d019a1 0976ace -- content/rooms/reach/0013-reach-tern.toml \
  content/rooms/reach/10007-reach-tern-lane.toml | git apply
```

Measure that control, then start each of the following three runs with
the same control files and apply only the listed patch. Each patch was
checked against the historical control without compiling.

| Variant | Reverse diff to pipe to `git apply` | Reach peak hunger | Reach unmet meals | Island unmet meals | Month result | Road result |
| --- | --- | --- | --- | --- | --- | --- |
| Historical control | None | 489 | 53 | 86 | Passed | Passed |
| Without queued-turn replacement | `git diff 248ea1c '248ea1c^' -- crates/sim_core/src/actions.rs crates/sim_core/src/chores.rs` | 489 | 53 | 86 | Passed | Passed |
| Without the sea-room channel | `git diff 248ea1c '248ea1c^' -- crates/sim_core/src/outposts.rs` | 543 | 93 | 103 | Failed (Reach unmet meals) | Passed |
| Without the harbor listener activity filter | `git diff 248ea1c '248ea1c^' -- crates/sim_core/src/harbor_news.rs` | 489 | 53 | 86 | Passed | Passed |

Use the original doctor month on every arm with `--exact --nocapture`.
In each disposable checkout add `eprintln!("{:?}", report.needs);` after
the `evaluate` call in that test, so early assertions cannot hide the
metrics. Keep all assertions. Record both Reach values, the island
total, and any failed assertion or runtime error. Run
`layout::tests::homes_line_streets` on the control and each arm to verify
that homes remain within 25 m of a road and that the other layout
assertions hold.

Use these commands in each disposable arm and retain the two logs
independently, so a month failure still leaves a road result.

```sh
cargo test --locked -p sim_doctor --test evaluation \
  a_month_of_autonomous_simulation_stays_inside_its_measured_bounds -- --exact --nocapture
cargo test --locked -p sim_core --lib layout::tests::homes_line_streets -- --exact
```

### What the comparison found

The original Validation batch on `1d019a1` had Tern Lane in place. Both
checks failed and the doctor measured 553 peak hunger and 98 unmet
meals in Reach. Changing only the two Tern content files brought Reach
to 489 and 53 and cleared both checks. This isolates the original failure
to the Tern layout. Removing queued-turn replacement or the harbor
listener filter reproduced the control's full needs report. Removing
the sea-room channel raised Reach to 93 unmet meals and failed the
80-meal settlement bound. The road test passed in all four arms.
The individual month and road logs are in the job evidence.

The exact integration batch for `1604a20d28da86bbd8c6c93724cb72d69b26b0f3`
used the same lane-removed content and measured 820 peak hunger and 205
unmet meals in Reach, with 278 island-wide. The doctor stopped at
save/resume parity after reporting the needs. None of the three
historical reversals improved the lane-removed control, so there is
no improving reversal to reproduce on current code. Trace the later
hunger regression with the lane removed, starting from the measured
historical control and the failing doctor month at `74f8b88`.

### Locating the later increase

For the `e5553798` baseline, read the month's printed needs totals even
if an earlier assertion fails. Compare Reach against the existing
bounds of 600 peak hunger and 80 unmet meals. If either bound is
exceeded, use the evaluation's shipped roster and run
`cargo run --release --locked -p sim_doctor --example reach_hunger_trace`
on the exact pushed commit. The `worst` rows give every resident tied
at Reach's peak and the first minute each reaches it. Each
`first_sustained` row gives the start and recovery samples for the
resident's first stretch above 430 that spans at least 60 minutes on
the sample grid. A recovery of `ongoing` means the sampling window
ended before hunger returned to 430 or below.

Confirm the trace totals match the month's Reach totals before using
the trace to attribute the failure. Rerun with the shipped roster size,
an end minute one sample after
recovery (or 43,200 if ongoing), the quoted resident name, and the
reported `replay_from` minute. Read the meal events, weighed options,
and counter availability together to identify the first missed
opportunity. Keep the resident and window fixed for the repaired trace
so it can show what food they actually ate. If the pushed commit
predates the new trace output, copy only the diagnostic example into
a disposable Validation checkout of that commit.

The historical comparison below uses the older 91-resident roster.

The matched endpoints are `1d019a1` with the lane removed (489 peak,
53 Reach missed meals) and `74f8b88` (826 peak, 475 Reach missed meals).
The earlier `292fe2d` batch already measured 556 peak and 160 missed
meals, but still had Tern Lane. It is a checkpoint to remeasure with
the lane removed. In first-parent order, `5202395` only changes a boat
assistance test. `772114b` is the first intervening change to ordinary
simulation or content. It adds the parcel round and Bay doorstep rooms.
Start with `772114b` and its immediate parent, `8d7dbc9`. Between
`1d019a1` and `8d7dbc9`, the only change in content, sim_core or sim_doctor
is to a staged boat-assistance scene outside the doctor baseline.

In Validation, copy
[`reach_hunger_trace.rs`](../crates/sim_doctor/examples/reach_hunger_trace.rs)
from this pass into each disposable checkout. Apply the two Tern files
as above wherever the lane is still present. Use the same seed, 91
residents and 43,200 minutes for every historical arm.

| Revision | Role | Tern layout |
| --- | --- | --- |
| `1d019a1` | Earlier endpoint, expect 489 peak and 53 missed meals | Apply the two-file patch |
| `8d7dbc9` | Immediate parent of `772114b` | Apply the two-file patch |
| `772114b` | First runtime or content change to measure | Apply the two-file patch |
| `74f8b88` | Later endpoint, expect 826 peak and 475 missed meals | Already matches |

The patch applies to the first three revisions and leaves the same Tern
file as `74f8b88`, with Tern Lane absent. Keep one full stdout log per arm.
Record the full revision hash, whether the patch was applied, and any
build or runtime error. The Game worker defers example runs. The runner's
named Validation scenario runs a test on one pushed commit, so the
historical arms need a separate Validation session with disposable
checkouts.

```sh
cargo run --release --locked -p sim_doctor --example reach_hunger_trace -- 91 43200
```

The example uses the doctor's baseline scenario and 15-minute sampling
grid. It logs increases in each Reach resident's kernel missed-meal
counter, then prints Reach peak hunger and the Reach and island missed
meal totals. Reproduce the two endpoint totals before trusting the
sweep. Compare successive first-parent runtime or content changes
until the first increase. Use the existing batch values to prioritize
checkpoints. The totals can rise and fall between those checkpoints.
Keep the adjacent pair and each arm's exact commit and layout.

For each resident, sum the miss-row increments from zero in each arm
and carry that total through samples with no row. Apply all rows from
both arms for a sample before comparing the totals by resident name.
Keep the earliest sample where a resident has a higher total in the
changed arm and retain all tied names. Use the event times to resolve
ties within that sample when the trace has enough detail.

Rerun both arms with the selected resident's quoted name and a start
minute before their last meal. Replace `43200` with an end minute just
after the divergent sample. The focused output
includes recent events, activity, destination, the last weighed meal
offers and Reach counter stock. A miss row gives the sample boundary.
Use the event times and the preceding focus rows to see what happened
within that window.

If the first pair shows an increase, check when the Bay ferry worker
starts or resumes the parcel round, when coarse salt moves out of the
depot, and whether a relevant route changes at one of the Bay
doorsteps. Those changes can alter when work or deliveries happen.
Use the focused trace to establish which change, if any, reaches the
resident's meal decision before trying a correction.

Use the first changed food, work or travel decision to propose a
correction. Compare unmodified current code with that correction using
the same roster on both arms. Current `VILLAGE` is 95, so run a matched
91-resident trace when checking the historical mechanism and the original
tests with their own fixtures for acceptance.

Verify any repair on its exact pushed commit with the three tests
above. The unchanged doctor bounds require positive peak hunger at
most 600, at most 80 unmet meals per settlement, and at most 120
island-wide. The 15-resident month requires fewer than 100 hungry
activity completions per resident. Keep the full month and road
assertions as the landing evidence.

## Batch `55085cafe25c` (main after the ATVs and the Tern move)

The batch failed 17 tests. Night lighting and the Cape lamp caption pass
now. So do every other item on the `627b793` "still separate" list except
lost-and-found, Alder Cut salt and the forge week. Most of the new failures
first appear between `4fe339b` (13 failed) and `55085ca`. Two sim changes
landed in that window: shared ATVs and motorcycles (`368f583`) and the Tern
move off Tern Lane onto the Market Walk (`0976ace`).

Fixed in this pass because the Tern move caused them (still pending a run
on the pushed commit):

- `access::tests::blocked_intermediate_room_rejected_before_scheduling`.
  The first resident with a separate doorway room is now a Tern resident,
  and that room is the Market Walk, which is Reach's own public place.
  Closing it trips `invalid local destinations for reach` before the route
  check runs. The fixture now skips a town's centre, gathering place, trail,
  shore and meal-service rooms. The assertions are unchanged.
- `walk::roads::tests::trail_becoming_well_trodden_is_logged_once` and
  `trail_abandoned_fades_and_summary_tells_it_from_a_used_one`. Both used
  roster slot 0 (Eva Holt, at Tern). Her doorway approach now includes road
  sections, which never tread. Both tests now use the first home whose
  approach is all trail.

### Seven seeded checks

All seven passed at `4fe339b` and failed at `55085ca`. The completed
`4d93c3e` test executables cleared five while both the ATVs and the Tern
move were in place. Salt and the forge were still red. The later
`45a7706` log records failures for temperament and both spectacles tests
again. A pass on one commit therefore cannot settle the cause of the
original regression.

The `1604a20d28da` integration batch passed six of the seven and failed
on the Market purchase. The later `d9b7829` batch also failed on the
purchase. Between those results, the focused check at `6f6be4e` passed
the purchase, delivery and closing-hour assertions after the galley
layout repair. The focused exact-commit replay at `5e72f54` also passed
all those assertions. At `7f0f6da`, five of the seven seeded checks
passed and both spectacles checks failed. The reason the salt purchase
failed on earlier commits is still open.

| Crate | Target | Exact test | First failure at `55085ca` and evidence since |
| --- | --- | --- | --- |
| sim_core | lib | `affairs::tests::temperament_shapes_who_tells_and_who_forgives` | Storytelling passed. The mean was 7.6 days for community-minded pairs and 6.1 for the other pairs. The listener could accept before cooling down. Requiring both residents to be ready repaired that rule, but the mean failed again at `45a7706`. Compare cooling deadlines with the first meeting after both were ready. |
| sim_core | lib | `chores::shopping::tests::nessa_walks_to_bay_for_salt` | At `55085ca`, Nessa bought salt and none reached Sill House by day seven. Purchase puts salt in her inventory for a separate Store chore. At `1604a20d28da` and `d9b7829` the purchase itself was missing. At `7e1d1b7`, the blocked aisle in Driftbank's galley stopped bootstrap before any offers could be recorded. The layout repair at `6f6be4e` cleared bootstrap and the focused salt test passed. The historical purchase and Store failures still need the controls below. |
| sim_core | lib | `tests::basalt_is_cut_at_the_cut` | Zero shift samples at the Cut despite 644 kg harvested. The bench fallback harvested a resource with a separate field without requiring a worker at that field. The field requirement added in `d630a1b` was in place when the test passed at `4d93c3e`. |
| sim_core | lib | `production::tests::bay_specialty_shops_ordinary_week` | Lin ate at the bakery and the Market recorded a sale, but there was no forge repair. `6c31f02` removed a restriction on which worker could accept a request. The week still failed at `4d93c3e`. Trace whether a worn tool prompted a request, who accepted it and whether it came back. |
| sim_core | lib | `supply::tests::default_island_roadside_recovery` | The Market asked for salt at minute 5760, exactly at the deadline. The empty-shelf fixture starts that order at the first count. The test subsequently passed at `72ce51f` and `4d93c3e`. |
| sim_cli | lost_and_found | `a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back` | No witnessed return closed by day 40. On timeout the test now prints the lost-and-found stages it observed, so a missing find, identification or return can be distinguished. |
| sim_preview | bin:sim_preview | `panel::seed_42_lost_caption_follows_the_spectacles_from_finder_to_owner` | A witness never named the owner to the finder, so the caption assertion was never reached. Compare the finder and witness's first opportunities to talk with the CLI stage trace. |

### Validation comparison

| Run | Measured result | Evidence available |
| --- | --- | --- |
| `55085ca`, unmodified | Salt purchase passed, delivery failed by day seven | The test reached the Sill House stock assertion. This revision already offered Store while carrying salt away from home. The log has no Store choice or completion trace. |
| `55085ca`, no road rides | Named salt probe deferred | Compilation reached the 30-second limit before any assertion. |
| `55085ca`, old Tern layout | Named temperament probe deferred | Compilation reached the 30-second limit before any assertion. |
| `afac8b4`, unmodified | Exact salt test passed the purchase assertion and failed delivery in 1.51 seconds | The full scenario output ends at the Sill House stock assertion. It has no samples or decision trace. |
| `5e72f54`, unmodified | Exact salt test passed in 2.44 seconds | The full scenario output reports one passing test. The test printed its trace only on failure at this revision. |
| `929beaf`, unmodified | Salt test reported failed during integration in 25.029 seconds | The core executable's full log, `sim_core-sim_core-e395083b.log`, had the failure status while still running. Read the captured stdout block once the executable finishes for the half-hour samples and first failed assertion. |

Both historical probe edits were restored. The exact-commit post-land
check on `a856e2f` passed compilation only. The available logs contain
no completed historical control results or paired decisions. A later
search of the retained runner state also found no salt trace or
`55085ca` control output. No production repair is justified until a run
shows the first diverging choice.

The salt test detects the purchase by the `sale` Trade event, which
names the Market proprietor as seller and Nessa as buyer. It does not
use an Item event on the shelf. The Game probe of the traced test after
`e38e7e7` deferred during compilation, so its result is pending
Validation.

In a manual Validation session, retain the full output with
`ISLE_TRACE_SALT=1 cargo test -p sim_core --lib chores::shopping::tests::nessa_walks_to_bay_for_salt -- --exact --show-output`.
The named post-land scenario captures the trace on failure. The manual
command also displays it on a pass.
The test records the actual decision minutes and scores from the event
log, the purchase and shop and Store stages, and half-hour samples of
trip eligibility, chore offers, the active plan, and salt on the shelf,
in Nessa's inventory and at home. Print the trace even on a pass so the
first changed choice can be compared with the same diagnostics applied
in the disposable historical checkouts. Keep the seven-day deadline
and purchase, delivery and closing-hour assertions.

Run the seven exact tests in the table on the pushed commit with its
unmodified code and content. For historical attribution, use separate
disposable Validation checkouts of `55085ca`, with one change in each:

1. Return `None` from `choose_road_ride` in
   `crates/sim_core/src/road_rides.rs`. Keep the fleet and Tern layout.
2. Restore only `content/rooms/reach/0013-reach-tern.toml` and
   `content/rooms/reach/10007-reach-tern-lane.toml` from `0976ace^`. Keep
   rides enabled.

Run all seven exact tests on each arm with the same seeds, deadlines and
assertions. Run the salt trace on unmodified `55085ca` too. Compare the
first change that affects the errand by minute, destination key and chore
kind. Record whether the Market offer was eligible and chosen, whether the
purchase completed, and, if it did, whether Store was offered, chosen and
completed. Record the first missing step as well as the result. If
neither arm restores a test, check the repairs between `4fe339b` and
`55085ca` before concluding that the two changes interact. Use the
pushed results to choose which failures still need a production repair.

Freight follow-up: in this batch the Cape lamp test and the missed Market
load test pass. Only `default_island_roadside_recovery` is red. Seed 26's
truck starts at wear 48 (`draw(26, 0, 451) % 49`), so its first loaded
outbound leg stalls. Since `4fe339b` the truck takes every Market order.
The only failure is timing. The Market salt shelf now runs out at the fourth
midnight count (minute 5760), which is the test's last minute. The test now
starts with that shelf empty, so the first count asks for salt. The 4-day
deadline and every assertion stay the same. This is pending a run on the
pushed commit.

Still red from before the window: `sledge_to_the_cut`, the two month
tests, `a_workplace_tool_handover_return_and_wear_reconcile` (net 180) and
`favor_contrast_changes_the_residents_choice`.

## Batch `1e70e05371a5` (exact-commit rerun after the 59bc8ba repairs)

702 passed and 13 failed. `room_move` and `lost_and_found` passed again.
The first of these failed at `59bc8ba` because Joy Lim's new poncho became
the first belonging both the test and the move pick. The rerun shows it
passes with the raincoat seeding, so it was left alone.

Fixed in this pass (still pending a run on the pushed commit):

- `refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet` failed on
  `carried > 0`. Ash cut 6 kg at Basalt Cut, then a hand-cart haul took the
  whole gathered pile (14 kg, "0 kg still at the source") before Ash came
  back, so the return carried nothing. It passes or fails depending on
  whether a cart run happens first, which is why some earlier batches passed.
  `haul_available` now leaves each open checkout's own cut (up to `HAND_KG`)
  at the site for the resident who carries it back in `check_in`.
- `objects::tests::borrowed_tool_keeps_one_serial_through_bag_and_save`
  failed because Eva's backpack now holds her umbrella (`c61ec83`), and
  `container_load` counts stored things. The fixture fills the bag to its
  capacity around what is already packed. The assertions are unchanged.

Fixed after that trace (pending a run on the pushed commit):

- `harbor_news::hearing_about_the_grounded_skiff_changes_the_listeners_choice`
  (and the Preview `harbor_story` scene built on it). At minute 4870 Ira
  scored MendBoat 146 over Work 142, but her hunger was 256, so Eat won at
  372. After the meal she was away from the Harbor, and Work with its plan
  bonus (157) beat MendBoat (140). The scene set Tess's hunger to 0 at the
  07:18 departure but left Ira at the seed's opening hunger. Her staged
  watch is broken off, so that wait never added any hunger. Ira now
  breakfasts like Tess. The test and its deadline are unchanged.

Traced but not fixed:

| Test | What the evidence shows | Next step |
| --- | --- | --- |
| `swimming::tests::reach_harbor_swim_has_a_dry_exit` | `swimming::venue` returns `None`, so no ordinary swim can start. It needs Uma Bell at Reach Clinic and a dry bank 24–40 m east of the Reach Harbor centre with water within 400 m south. The ground comes from rooms and streets, which the layout repairs moved. | Print the height profile along the three x offsets at the current layout, then pick the site from the real shore. Don't loosen the depth or slope checks. |
| `inventory::tests::a_workplace_tool_handover_return_and_wear_reconcile` | The net stays at 180. `harvest` uses the net only when the bonus actually raises the catch (`kg > base_kg`). An ecology clamp, full storage, a sea closure, or a lower-serial net that `best_tool` prefers would each leave it unworn. | Print the harvest event at `complete_work`. It names the tool used, or shows that no catch was taken. |
| `supply::tests::the_light_asks_the_bay_for_a_lamp_and_carries_it_over_the_cape` | The Bay cabinet fell from 3 to 1 in the reservation hour. A second lamp left the same hour. | Find the other event that took a lamp from the cabinet between m3360 and m3420. |
| `supply::tests::default_island_roadside_recovery` | Seed 26's salt went by utility cart, and no truck ran within 5 days. | Check freight vehicle choice for the intended truck order. |
| `tests::month`, `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | The Reach peak hunger was 738, with 516 unmet meals. Owned by job `follow-bf63e274661e-trace-the-15-resident-month`. | Use the hunger diagnostic `42 30 15`. |
| `social::favor_contrast_changes_the_residents_choice` | With and without the favor, Hal Rice scores Talk at 137. The favor no longer changes the result. | Compare the Personal offer's score with the favor applied. |
| `lights::night_capture_has_working_lights_near_town_centre` | 4 street lights and 1 public porch were in frame. | Check which porches the camera sees and which feeders power them. |
| `panel::seed_42_supply_caption_follows_one_lamp_from_demand_to_handoff` | Mabel Sorn carried the lamp instead of Rafe Oyelaran. | Trace carrier availability at the reservation minute before changing the caption test. |

Later result: the night lights, the lamp caption and roadside recovery
have all passed in both full integration batches since then (`cc84971`
and `72ce51f`). Each was fixed by a different commit:

- **Night lights** (`55085ca`). The capture camera was fixed at
  (640, 380). After the layout moves, that point no longer looked at the
  town centre, so only one public porch was in frame. The camera now
  centres on the `reach-market-walk` room. The counts and the noon
  shutoff assertion are unchanged. The porches and their feeders were
  fine. The camera was aimed at the wrong place.
- **Lamp carrier** (`fc53b25`). The Cape lamp run (`Sim::supply_run` in
  `supply.rs`) has `crew: None`. `offered_run` therefore offers it to
  anyone whose job is in the Storm Cape Light district, not only to the
  storekeeper. Mabel Sorn, the Light's cook, is posted there and is
  often free first. That is legitimate dispatch, not a bug. The test
  still follows the assigned carrier through reservation, pickup with
  that carrier as the actor, travel and handoff. It no longer requires
  that carrier to be Rafe. To make Rafe the only carrier, give the run
  `crew: Some(station)`. That would be a design change for the
  simulation supply owner, not a repair.
- **Roadside recovery** (`91b33b6`). Since `4fe339b` the truck takes
  every Market order, so the utility-cart choice no longer applies.
  The test was still failing only because seed 26's Market salt ran out
  at the last minute of the test. The fixture now starts with that shelf
  empty, and the 4-day deadline is unchanged.

## Batch `4a34048ecc31`

Validation finished with 17 failures. The run stayed red after that, and later
main got worse. At `8b44a1c4f336`, the `sim_core` lib tests did not compile:
`harvest_is_routed_to_service_or_material_inventory` held two lines that
belonged to `workplace_tools_boost_harvest_wear_and_restore` (`worker`,
`harbor`, `base` and `bonus`). The repair moves them back so the tool test
docks its catch and checks `base + bonus` again.

`homes_line_streets` failed because `269f126` deepened the Hall yard from 24 m
to 58 m around the same centre. That made it overlap the Pine cottage. The yard
is now 47 m deep, centred at y = 435.5. Its back edge stays at y = 459, and its
front edge clears Pine by 1.75 m. The preview's shelter now stands 9 m in from
the back edge instead of a fixed 20 m from the centre, so it stays in the same
place.

### Six failures after `d4f0e59a5b75`

The exact `5ec83563ac4e` Validation log stopped before running tests.
The Preview News match for landed catch and failed launch used a
three-element pattern against a pair. That pattern is already fixed in
this checkout. The later integration batch at `55085cafe25c` completed
both the Preview binary and core library tests. Four of the six tests
below passed there. Forgiveness and the sledge trip still failed.

| Test | First missing step and repair |
| --- | --- |
| `atlas_lists_real_ferry_passengers_with_their_destination` | At `4a34048`, the four-day scan never found a resident on the Bay crossing, so it never reached the Atlas checks. The unchanged crossing check passed at `55085ca`. Which itinerary first missed boarding at `4a34048` remains unknown. |
| `a_delivered_lamp_halves_the_ferry_fog_delay_and_a_missing_one_does_not` | At `4a34048`, the lamp order filled and the delivery event existed. The later hourly scan never sampled fog while a lamp was still on the shelf before the six-day deadline. The test passed at `55085ca`. The failure now reports delivery time and shelf stock. |
| `seed_42_ferry_status_shows_the_delivered_lamp_halving_the_fog_delay` | At `4a34048`, the chart showed clear and dark-fog status but had no lit-fog frame in six days. The test passed at `55085ca`. Its before-delivery guard now reads Storm Cape Light's lamp order from the shared order book. |
| `chronicle_search_matches_names_places_and_wording` | At `4a34048`, the resident query returned a Sleep row whose search text lacked the full name. Search accepted each name fragment independently anywhere in the event. At `55085ca` the seeded fixture passed. A query for an authored full name now requires the phrase to occur together. |
| `temperament_shapes_who_tells_and_who_forgives` | At `55085ca`, storytelling passed and both groups had seven unmediated reconciliations. Mean days were 7.6 for community-minded pairs and 6.1 for the other group. A ready speaker could close the rift on a 6% roll before the listener had cooled down, letting a single fast forgiver bypass the other resident's temperament. Acceptance now requires the listener to be ready. The contribution of early acceptance to those particular means still needs a replay if the test stays red. |
| `refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet` | At `55085ca`, the sledge was refitted, but no checkout returned after cutting. The companion quarry test logged zero shifts at the Cut while the work ledger recorded 644 kg harvested. The bench fallback called harvest even when the resource had a separate field, creating stone and haul work without a quarry shift. Harvest now requires presence at the field. The timeout prints the first sledge milestones so a remaining failure can distinguish checkout, cutting and return. |

Run these on the pushed candidate. Assertions and deadlines are unchanged.

| Crate | Target | Exact test |
| --- | --- | --- |
| sim_preview | bin:sim_preview | `panel::atlas_lists_real_ferry_passengers_with_their_destination` |
| sim_preview | bin:sim_preview | `panel::seed_42_ferry_status_shows_the_delivered_lamp_halving_the_fog_delay` |
| sim_preview | bin:sim_preview | `chronicle::search::tests::chronicle_search_matches_names_places_and_wording` |
| sim_core | lib | `supply::tests::a_delivered_lamp_halves_the_ferry_fog_delay_and_a_missing_one_does_not` |
| sim_core | lib | `affairs::tests::temperament_shapes_who_tells_and_who_forgives` |
| sim_cli | sledge_to_the_cut | `refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet` |
| sim_core | lib | `tests::basalt_is_cut_at_the_cut` |
| sim_core | lib | `tool_checkout::tests::makers_chisel_cuts_basalt_and_returns_with_wear` |

The Game probe for the chisel timed out during compilation. Its result
is pending along with the other checks on the candidate.

## Batch `d4f0e59a5b75`

Validation finished with 693 passed and 13 failed. The sledge refit, quarry
trip and return passed in `refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet`.
The later focused check at `dc41500e96fa` passed `homes_line_streets` after
Tern Lane moved onto the harbor branch. The batch had reported Buoy at
43.9 m from the road. The two month tests still need a run with that layout.

| Test | First failure at `d4f0e59a5b75` | Where to continue |
| --- | --- | --- |
| `friends_share_an_errand` | The two friends had different travel targets immediately after agreeing on the outing. | Validate the shared door departure. Ferry boarding, opposing traffic and capacity still use the usual passage checks. |
| `makers_chisel_cuts_basalt_and_returns_with_wear` | Checkout selected serial 29 instead of the newly made 317. | Validate the fixture with the older chisels removed from both floor and cabinets. Keep the same made, cut and return assertions. |
| `hydroponic_bed_to_meal` | One salad portion remained after the second cook attempt, where the test expected two. | Validate the second cook's missing-greens failure and count any portions eaten by the household. |
| `a_month_of_autonomous_simulation_stays_inside_its_measured_bounds` | Reach peak hunger hit 676, with 580 unmet meals. | Retest after the harbor route change. If red, trace actual stock and meal offers for the most hungry Reach residents. |
| `tests::month` | Resident 3 finished hungry at 106. | Trace that resident's meals on the same seed and compare with the Reach measurements. |
| `residents_choose_runs_and_workouts_in_an_ordinary_week` | The week showed a workout but no ridge run. | Trace the offer, route and winning choice for the regular runners. |
| `bay_specialty_shops_ordinary_week` | The bakery meal and market sale happened, but no forge repair finished. | Trace wear, repair offers and counter access for tools due for repair. |
| `a_witness_names_the_owner_and_only_the_owner_gets_the_spectacles_back` | No witnessed story closed by day 40. | Follow the find, identification and return events to the first missing step. |
| `night_capture_has_working_lights_near_town_centre` | The frame held four street lights and one lit public porch. | Check which porches the camera sees and which feeders power them at the capture minute. |
| `seed_42_supply_caption_follows_one_lamp_from_demand_to_handoff` | The request existed, but its carrier was still absent at minute 4320. | Trace availability and carrier shifts before changing any caption code. |
| `missed_market_load_changes_a_shift_and_reopens_from_the_same_order` | The order filled without a missed-load event. | Trace dispatch, arrival and the downstream shift's intake window. |
| `default_island_roadside_recovery` | A utility cart delivered the salt, and no truck recovery happened within five days. | Check freight vehicle selection against the intended truck incident. |

## Batch `627b7932ff98` (main after the b7e349 repairs)

The batch built and every executable finished: 688 passed, 18 failed.
Core took 248.2 seconds, inside its budget, so there is no core timeout
to fix at this commit. The green baseline `23b8341b085c` is a day older
and about 150 commits behind, so compare against the narrow windows below
instead of against it.

Shared causes found so far:

- **Full tool cabinet (two failures, fixed in this pass).** The workshop
  bench has no stock limit on tools, so it makes tools until the Reach tool
  cabinet is full. When the loose sledge leaves for its refit, the bench
  refills that slot. Since `109affb` far-site tools also stay on their hooks
  instead of in hands, so nothing frees a slot before the sledge returns.
  The finished sledge then goes to the Workshop spare-parts shelf
  (container 24, one place, kept for the feeder relay). That fails
  `workshop_handoff_survives_a_save_between_shifts` (`Stored(24)`) and the
  News handoff test (no "Workshop tool cabinet"). In ordinary play it also
  blocks the relay restock, so a power repair waits with an empty shelf.
  `Sim::refit_away` in `workshop.rs` now keeps one cabinet slot for each
  refit piece that is out, and lets only that piece use it.
- **Kettle Reach starvation and Buoy off the road (same window).** Both
  first failed in `1d019a1`; `5df7e68` passed both. Only `248ea1c` in that
  window changes the sim's ground. It added Tern Lane, an outdoor public
  room under the Market Walk, because the harbor move in `d56d324` left the
  Tern house 46 m from a road. Roads are built from civic rooms in order of
  distance, and the market-to-harbor road now joins Tern Lane, so Buoy
  lost its road (43.9 m). The same commit also changed outpost channels,
  harbor news listeners and queued-turn replacement. Next step: run
  `sim_doctor / evaluation / a_month_of_autonomous_simulation_stays_inside_its_measured_bounds`
  and `sim_core / lib / layout::tests::homes_line_streets` with Tern Lane
  removed and Tern placed beside the harbor road. If Reach still starves,
  revert the other `248ea1c` sim changes one at a time.
  `tests::month` (resident 0 hungry 107) is likely the same hunger.
- **Item ids shifted (fixed in this pass).** `ab42c9b` added
  `0181-wash-outflow-insert` beside `0181-fresh-basil`. Items share one
  sequence across folders, so ripe tomatoes moved from id 182 to 183. The
  insert is now `0183`, and `new_item_numbers_are_unique_across_folders`
  stops new clashes.

Still separate until evidence links them: Preview roof rise
(`exterior::street_entrances_follow_the_walk_and_ridges_clear_the_eaves`,
new), the night lighting count (4 street lights, 1 porch), the Cape lamp
(depot stock never falls; no carrier), lost-and-found closing by day 40,
Alder Cut salt (`nessa_walks_to_bay_for_salt`), the two freight tests,
`friends_share_an_errand`, `hydroponic_bed_to_meal`, the forge repair
week and the chisel tool chain.

This record uses the exact commits in Validation. The latest completed batch
reviewed here is `9c375cf50381`. The checkout base, `ab42c9b`, passed its
four focused wastewater tests. Those tests cover a different feature.

| Batch | Passed | Failed | What changed |
| --- | ---: | ---: | --- |
| `23b8341b085c` | 514 | 0 | Green baseline across 17 test executables. |
| `3021bd8b6188` | 333 | 16 | Preview help, CLI audit and Preview event retention failed. The core executable hit the batch deadline. |
| `292fe2d1745d` | 356 | 9 | Help and audit were no longer reported failing after `bcc9f0837a82`. The 384-event cap still failed. The core executable again hit the batch deadline. |
| `e0e058b45540` | 674 | 17 | Preview began fitting retained story context inside the 384-event cap. The cap failure dropped out. |
| `edf890776b66` | 666 | 26 | The cap stayed clear. Night lighting, month hunger and trail timing still failed. |
| `4e7458f14abb` | 659 | 35 | Workshop save and News delivery failed together. The Cape lamp caption failed again. |
| `9c375cf50381` | 677 | 20 | All 20 executables finished. The Preview binary's failures were furniture clearance, night lighting, workshop News and the Cape lamp caption. |

The two deadline rows include a timeout. Test counts also changed as new
features added coverage. Use the named failures to compare batches.

## What survived the Preview help repair

`bcc9f0837a82` added the missing `--capture-exercise` help entry.
`292fe2d1745d` contains that repair and its Validation log records a passing
Preview help executable. The Preview binary still failed the feed bound, the
drill custody assertion, the night lighting count and the Cape lamp story.
The passing `23b8341b085c` snapshot ran 163 Preview binary tests and 224
core tests. It already included the feed bound, night lighting, Cape lamp
story and core month checks.

- **Feed bound.** In the baseline, the frame took only the newest 384 events.
  At `292fe2d1745d` it took those 384 and appended older story events when
  available. The stalled-consumer test reached the event-count assertion
  after successfully advancing and pausing. `e0e058b45540` made retained
  context share the 384 slots with the recent tail. The unchanged regression
  test passed in that batch and remained clear through `9c375cf50381`.
  The focused check is `sim_preview / bin:sim_preview /
  bridge::max_can_pause_after_consumer_stall`.
- **Core deadline.** The baseline core executable took 218.9 seconds.
  At 358 seconds, the post-help batch had reported 239 of 327 core results
  and it still reported a new result before the 360-second kill. The
  summary's zero passes for that executable is a consequence of the missing
  final libtest summary. `scripts/verify.py` starts the executables together
  and gives each its own deadline. Workload growth and contention are
  plausible contributors to the longer run. The log establishes a deadline
  kill while tests were progressing, without isolating a per-test slowdown.
  Runner commit `8ac7de4` gives integration batches a 720-second executable
  budget by default. Core finished in 235.7 seconds at `e0e058b45540` and
  250.3 seconds at `9c375cf50381`, both within the old budget. Validation
  owns the next normally scheduled integration check. If the deadline
  recurs, compare core's completion progress and the slowest common tests
  under the same test-thread settings before changing the budget again.

## Latest failures and where to reproduce them

- **Workshop storage and News (two).** Run
  `workshop_handoff_survives_a_save_between_shifts` and
  `observer::news::tests::news_shows_the_handoff_and_remembers_the_delivery`
  together. The CLI observed `Stored(24)` in place of `Stored(2)` in two
  batches. The refit can fall back from its tool cabinet to the workshop
  spare-parts shelf. Preview found the same delivery after the recent log
  rolled over and then failed on the expected cabinet name. Sample the
  preferred cabinet's load at delivery before deciding how to restore the
  return destination.
- **Preview night lighting (Preview lighting owner).** The night check
  reported three street lights and one public porch in both
  `292fe2d1745d` and `9c375cf50381`. The test treated every unparented
  spotlight as a street light. The covered Co-op shop's beam is deliberately
  unparented so it survives the room cutaway. The candidate uses
  `infra::StreetLight` for road counts and `Glow::PublicEntry` for porch
  counts, with the appropriate position for each. Validation owns the exact
  `sim_preview / bin:sim_preview /
  lights::night_capture_has_working_lights_near_town_centre` result. If it
  still fails, record the in-frame public porches and their feeder and
  visibility states at seed 42, day 3 at 22:00. Keep the night counts and
  noon shutoff assertion.
- **Cape lamp (simulation supply owner).** The post-help batch failed before
  the trip because the Preview test expected the lamp to be order 1.
  `ea9e648` found the line by its part after the parcel round began sharing
  the order book. At `9c375cf50381` Preview already found the lamp's request
  event and failed at the carrier lookup. The fixture never saw a carrier
  by minute 4320. In `sim_core/src/supply.rs`, trace the order's availability
  and Rafe's eligibility in `offered_run`, then in
  `sim_core/src/decide/work.rs` trace the shift and hunger gates in
  `Haulage` and the chosen action when the offer is present. The focus is
  `sim_preview / bin:sim_preview /
  panel::seed_42_supply_caption_follows_one_lamp_from_demand_to_handoff`.
  The core month-long supply test can establish whether the trip happens
  later. Preserve the Preview test's deadline and the full handoff.
- **Physical layout and café fixture (three).** `homes_line_streets` places
  Buoy 43.9 m from a road against a 25 m limit. Reproduce with the shipped
  Reach street graph. The crowded-counter test indexed resident 22 in an
  18-resident fixture. The exact `441111841f91` check passed that test after
  the fixture repair. Kittiwake cottage beds collided with the room clearance
  bounds. Main committed a bed-position repair in `af2e82294f5d`; it was
  beyond this checkout's base and needs its own Validation result.
- **Trail timing (one).** `passage_speeds_a_trail_and_abandonment_erases_it`
  used the first resident's home approach, which depends on the roster and
  street layout. Walk times are rounded to whole minutes, and road wear
  does not decay like trail tread. The candidate uses the long authored Cape
  path and retains both timing assertions. The named probe timed out during
  compilation, so the result is pending in Validation.
- **Hunger and food production (simulation meals owner).** Reproduce the two month tests at
  their existing seeds and thresholds. The latest doctor report shows
  Kettle Reach at peak hunger 537 with 95 unmet meals, and
  `sim_core / lib / tests::month` reports resident 2 hungry at 104 after
  30 days at seed 42 with the 15-resident fixture. Compare that resident's
  meal offers, stock and completed meals with the baseline before changing
  any need scores. Keep the existing bound of less than 100.
  `hydroponic_bed_to_meal` separately
  reports a count mismatch of `(0, 1)` versus `(0, 2)` at its fixture
  checkpoint. Reproduce it before attributing it to the same cause.
- **Freight (two).** Start with the `supply::tests` targets for missed
  market loads and default island roadside recovery. The first produced
  a filled order but no missed-market event. The second delivered by
  utility cart and never exercised a recovered truck within five days.
  Trace the chosen vehicle, dispatch time and stock state for each case.
- **Other simulation stories (seven).** Keep these as separate reproductions
  until there is evidence of a shared cause. In `sim_core`, rerun
  `a_village_lives_on_its_objects` for missing lend/return events,
  `friends_share_an_errand` for the wrong partner,
  `hearing_about_the_grounded_skiff_changes_the_listeners_choice` for the
  missing mend choice, `bay_specialty_shops_ordinary_week` for the absent
  forge repair, and `makers_chisel_cuts_basalt_and_returns_with_wear` for
  the tool chain. Check the newer `wild_places_are_walked_out_to` and
  `kittiwake_welcome_changes_the_next_day_only_if_the_ferry_sails` failures
  in isolation. The batch log lists those targets without their panic
  details.

## Integration at 4db30589

The last green batch, `23b8341b`, passed 514 tests. Compared with the
nearer failed batch at `3c69a1c8`, two test names newly failed.

- `affairs::tests::temperament_shapes_who_tells_and_who_forgives` stopped
  at the minimum sample assertion. Four higher-community pairs and two
  lower-community pairs made amends without a mediator. Both means were
  six days. The focused probe on `b79588de` deferred during compilation.
- `missing_things_are_reported_and_only_related_reports_open_an_inquiry`
  completed its 90-day replay with zero missing reports and failed at the
  ordinary trigger. It took 214 seconds on the published snapshot, beyond
  the Game probe budget.

Run both exact tests on current main in Validation first. If either
still fails, use `3c69a1c8` as the comparison point for that test and
narrow the range through `4db30589`. The final commit only changes
Preview terrain and wildlife rendering, so checking its parent alone
would miss earlier simulation changes. Preserve the existing seed,
duration and assertions.

## Integration at `e5f39173`

The last fully green batch, `23b8341b`, passed a smaller suite. Later
evidence is more useful for rows that recur. The exact salt probe reproduced
the published failure on main at `7eb1cbb3`.

| Scenario | First failed condition and next comparison |
| --- | --- |
| Reach cart commission | The wheelset went out by road and the commissioned cart never hauled basalt by day seven. Compare delivery, Workshop assignment, basalt ready for loading and cart selection against the passing `4ff7bde6` run. |
| Errand boundary | The errand week hit 58 hungry checks against 24 in the control. Compare the same residents' first missed meals with the passing `e488b8fb` run, starting with the meal choice when the errand ends. |
| Ridge practice | A pair missed their run because of weather, but no recovery event showed time saved through practice. Trace completed runs per resident before investigating the recovery event. |
| Missed salt load | The original order delivered and the on-time branch staffed the counter. The delayed branch never recorded a staffed reopening. The candidate prioritizes the stocked counter at an eligible shift after the retry. Recheck both branches and the delivery parent on the pushed commit. `79045531` is a known exact pass. |
| Preview home routine | The control showed the watched resident eating at home after the larder was emptied. Trace whether the serving came from a replenished larder or carried food before changing the assertion. Preview's meal pose can reflect either source. |

The existing integration batch owns the exact replays. Only the salt row
has a repair candidate here. The other four rows still need current-main
results and causal traces if they recur.
