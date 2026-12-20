# Testing changes

This guide is editable. [CORE_RULES.md](../CORE_RULES.md) sets when checks run; this page explains how to choose a useful check.

> Prove the behavior you changed with the smallest reliable check that can catch it breaking. For simulation changes, use a reproducible setup and assert an observable outcome; for visual changes, inspect the actual scene in a running game. Never weaken a check just to make it pass. Say what you verified and what you didn’t.

## Prove what someone can observe

- **Simulation:** Reuse an existing fixture or builder. Set the seed and starting time, drive the changed behavior, and check the outcome. For a bug, include a control that shouldn’t change. For example: when a spare part is in stock, the courier delivers it and the depot loses one part; without a spare, the courier waits. Check the result, not which helper ran.
- **Visuals:** Inspect the real preview at normal play zoom. Record the seed, simulation time, and camera so someone else can see it. Match those settings in a before-and-after pair. A successful build or standalone asset render doesn’t show how the result looks in the game.

## Push first, verify next

The Game queue pushes routine changes to main, then verifies the exact pushed
commit in the background. A push is not a pass. If the check finds a real
failure, the runner files a priority repair job against current main. The
repair should confirm the problem still exists before editing. Runner and
asset jobs and explicit Direct work keep their usual pre-landing checks. Game changes still go through
the privacy, protected-file and licensing safeguards before push.

Open Runner’s **Validation** tab to see the exact commit being checked,
recent results, and the evidence folder. The queue also checks combined
Game main after six published landings or two hours with changes waiting.

## Choose one check worth running

- Use the smallest check that can catch the bug; don't add tests just to
  satisfy a process. A static check catches formatting and compile errors,
  not behavior. For a named regression, run
  `python3 scripts/verify.py unit -p sim_core FILTER` and confirm a test ran.
- Keep fixture setup and runtime proportionate to what you're proving, not
  to an arbitrary stopwatch. Use long simulations when time is part of the
  behavior, and run them at the right milestone. Give builds, test runs and
  slot waits finite limits. Don't repeatedly retry a timed-out or failed test
  on identical inputs.
- Reuse passing evidence for an unchanged commit. Check combined main after
  six landings, or two hours if changes are waiting. Do not run `full` per
  commit. See [verification tiers](BUILD.md#verification-tiers) and
  [integration batching](BUILD.md#integration-batching).

## Naming a Validation scenario

A `Validation: {"scenario":[CRATE, TARGET, TEST]}` line becomes exactly
`cargo test -p CRATE <TARGET selector> TEST -- --exact` on the pushed commit.
Fill all three fields from the test itself, not from a template:

- **CRATE** is the package that owns the test file. A test under
  `crates/sim_preview/src/` is `sim_preview`, not `sim_cli`.
- **TARGET** is `lib` for tests in a library, `bin:NAME` for tests compiled
  into a binary, or the file stem of an integration test under `tests/`.
  In `sim_preview`, tests under `src/incidents/` are `lib`; all its other
  unit tests are `bin:sim_preview`.
- **TEST** is the full path that cargo prints, including modules, such as
  `terrain::tests::catchment_reach_burn_valley_and_spur_read_apart`. With
  `--exact`, a bare function name inside a module matches nothing, and
  "0 passed" is not proof.

To verify the resident life story against the CLI account, use this scenario:

```text
Validation: {"scenario":["sim_preview","bin:sim_preview","chronicle::stories::tests::resident_life_story_preview_matches_the_cli_follow_and_links_real_ids"]}
```

In the Game queue, use the named probe when local build artifacts are available.
The probe or exact-commit Validation must show `1 passed`. If the probe exits
75, hand off the same scenario as pending.

In the handoff, name the check or scene and say whether it passed, failed,
or is still pending.

## Native Preview check for navigation and parcel rounds

Use the standard island with seed 42 on the published commit under review.
Record the commit and simulation time for each observation.

- Open an Inspect panel and toggle Watch for a resident or place. Check the
  Watch list for that subject, then use Find to inspect a different subject
  and use View Back. Check that the camera and prior panel return while the
  simulation clock stays at its current time. Unwatch the original subject
  and check that it disappears from the Watch list.
- Let ordinary play reach a salt parcel round. Follow the courier at normal
  zoom and capture the box at pickup, in transit and at the destination
  doorstep. Use the delivery caption to identify the parcel in transit. The core regression
  `supply::parcels::tests::ordinary_round_keeps_parcel_custody_through_resume_and_a_blocked_door`
  reaches a multi-parcel round by day four in seed 42 and checks custody
  across save/resume and a blocked doorstep.

Use the [navigation regression](../crates/sim_preview/src/navigation.rs) to
check restoration independently of the window. Record focused test results
and native observations separately. If the round is missed, record the
observed time window and leave native parcel visibility pending.
