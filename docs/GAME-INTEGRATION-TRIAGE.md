# Game integration triage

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

## Latest failures and where to reproduce them

- **Preview event retention.** `bridge::max_can_pause_after_consumer_stall`
  previously exceeded 384 feed rows. The bridge now removes the oldest tail
  rows to make room for retained context. The latest full Preview run did
  not reproduce the overflow. Leave the cap and the linked story rows intact.
- **Workshop storage and News (two).** Run
  `workshop_handoff_survives_a_save_between_shifts` and
  `observer::news::tests::news_shows_the_handoff_and_remembers_the_delivery`
  together. The CLI observed `Stored(24)` in place of `Stored(2)` in two
  batches. The refit can fall back from its tool cabinet to the workshop
  spare-parts shelf. Preview found the same delivery after the recent log
  rolled over and then failed on the expected cabinet name. Sample the
  preferred cabinet's load at delivery before deciding how to restore the
  return destination.
- **Preview lighting and Cape lamp (two).** The night test saw three street
  lights and one public porch, below the two-porch assertion. Reproduce at
  seed 42, day 3 at 22:00 in `lights::night_capture_has_working_lights_near_town_centre`
  and trace each in-frame porch's classification, power and visibility.
  In `panel::seed_42_supply_caption_follows_one_lamp_from_demand_to_handoff`,
  the request now reaches the story but has no reserved carrier by day 3.
  Trace order selection before changing caption or event retention code.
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
- **Hunger and food production (three).** Reproduce the two month tests at
  their existing seeds and thresholds. The latest doctor report shows
  Kettle Reach at peak hunger 537 with 95 unmet meals, and
  `sim_core::tests::month` reports resident 2 hungry at 104. Start meal
  tracing with the affected residents. `hydroponic_bed_to_meal` separately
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
