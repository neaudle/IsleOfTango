# Testing changes

[CORE_RULES.md](../CORE_RULES.md) sets when checks run. This guide helps you pick a check and tell someone else exactly what to run.

> Prove the behavior you changed with the smallest reliable check that can catch it breaking. For simulation changes, use a reproducible setup and assert an observable outcome; for visual changes, inspect the actual scene in a running game. Never weaken a check just to make it pass. Say what you verified and what you didn’t.

## Prove what someone can observe

- **Simulation:** Start from an existing test setup. Set the seed and time, then check the result a player would care about. If a spare part is in stock, the courier delivers it and the depot loses one part. Try again without the part and check that the courier waits. Which helper ran is not the result.
- **Visuals:** Inspect the real preview at normal play zoom. Record the seed, simulation time, and camera so someone else can see it. Match those settings in a before-and-after pair. A successful build or standalone asset render doesn’t show how the result looks in the game.

## Push first, verify next

The Game queue pushes routine changes to main and checks that exact commit
in the background. The check is pending until Validation passes. If it finds
a real failure, the Runner files a priority repair. The repair first checks
whether the problem still exists on main.

Before pushing, still check privacy, protected files and licenses. Runner,
Assets and explicit Direct work keep their checks before landing.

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
- When you add a field to a public `sim_core` struct, search every crate for
  places that build it field by field, for example
  `rg -n 'Upkeep \{|Event \{' crates`. Tests in `sim_preview` build
  `sim_core::Event` and `Upkeep` this way. A `sim_core` check does not
  compile them, and a cold `sim_preview` test build takes minutes, so
  without the search the missing field first shows up as a failed landed
  commit. Prefer `..Default::default()` where the type has a default.
  Otherwise add the new field to each place the search finds.
- Reuse passing evidence for an unchanged commit. Check combined main after
  six landings, or two hours if changes are waiting. Do not run `full` per
  commit. See [verification tiers](BUILD.md#verification-tiers) and
  [integration batching](BUILD.md#integration-batching).

## Naming a Validation scenario

A `Validation: {"scenario":[CRATE, TARGET, TEST]}` line becomes exactly
`cargo test -p CRATE <TARGET selector> TEST -- --exact` on the pushed commit.
Generate the line rather than typing it. This reads the source and does not
build anything:

```text
python scripts/test-path.py FUNCTION_NAME
```

It prints one ready-to-paste line for each target that compiles the test. If
it prints nothing, Validation will not find the test either. A test such as
`watch_layout_leaves_the_subject_camera_story_and_full_panel_options_unchanged`
sits directly in `panel.rs`, outside `mod tests`, so its path is
`panel::watch_layout_…`. Neither the bare name nor `panel::tests::…` matches.
To check a line you already have, pass it to `--check`. It exits 0 only
when crate, target and full test path all match the source, and otherwise
prints the line Validation would accept:

```text
python scripts/test-path.py --check 'Validation: {"scenario":["sim_preview","lib","observer::director::tests::ongoing_stints_stay_live_until_the_resident_moves_on"]}'
```

If you fill the fields by hand, take each one from the test itself:

- **CRATE** is the package that owns the test file. A test under
  `crates/sim_preview/src/` is `sim_preview`, not `sim_cli`.
- **TARGET** is `lib` for tests in a library, `bin:NAME` for tests compiled
  into a binary, or the file stem of an integration test under `tests/`.
  Incident policy tests use `preview_story` with `lib`. Storefront rule tests
  in `storefront_rules.rs` use `sim_preview` with `lib`. Other Preview unit
  tests use `sim_preview` with `bin:sim_preview`.
- **TEST** is the full path that cargo prints, including modules, such as
  `terrain::tests::catchment_reach_burn_valley_and_spur_read_apart`. With
  `--exact`, a bare function name inside a module matches nothing, and
  "0 passed" is not proof.

To verify the resident life story against the CLI account, use this scenario:

```text
Validation: {"scenario":["sim_preview","bin:sim_preview","chronicle::stories::tests::resident_life_story_preview_matches_the_cli_follow_and_links_real_ids"]}
```

If the Game worker already has what it needs to run this test quickly, it
can try the named check locally. Look for `1 passed`. If it stops with exit
code 75, the Runner deferred the check. Send the same test to Validation
and report it as pending, not as a failed assertion.

In the handoff, name the check or scene and say whether it passed, failed,
or is still pending.

## Playtest an isolated Preview window

`python scripts/playtest-session.py` builds Preview with `ISLE_BUILD_COMMIT` set to the checked-out commit, opens its own window with `--playtest TOKEN --playtest-build SHA`, and drives it with JSON commands on standard input: find a place, follow a resident, change the speed, compare an ordinary and a scripted frame, fly the player's free camera down to eye level at the place and save a photo, return, then leave. It also checks that a wrong session, a wrong build and an unknown command are refused. The commands and routines are listed at the top of `crates/sim_preview/src/playtest.rs`.

The window only takes commands that carry its own token and the exact build it was compiled from. A normal Preview never reads them. A session refuses scene and capture flags and has no command that changes the simulation, so the residents' behaviour is always their own. Each reply marks a step `ordinary` (a viewer could do the same), `staged` (a scripted free-camera frame) or `observe`. Captures, `session.jsonl` and `proof.json` stay under the ignored `target/playtest/TOKEN/`.

A session can also use the Feedback window the way a viewer does: `feedback` opens the `new-note` or `sent-notes` tab (or `closed`), `feedback-note` types the note, `feedback-capture` presses Capture current view and waits for the picture, `feedback-mark` clicks the picture at 0..1 coordinates, and `feedback-submit` presses Submit. Only Submit writes anything, and only into the private `ISLE_FEEDBACK_DIR` folder. `python scripts/feedback-round-trip.py --feedback-dir DIR --runner RUNNER --state SCRATCH/State/runner` sends one fixture note through Preview and Runner `feedback-sync` and saves the Sent notes tab as `.pipeline-evidence/screenshot-feedback-sent-notes.png`. Add `--restart` to read Sent notes in a fresh window.

Free camera photos (P in Preview, or the session's `photo` command) are saved to the ignored `target/free-camera/` as `sSEED-mMINUTE.png` with a `.json` pose record beside it. The record's `replay` field is the exact command that redraws the frame without the interface (`--capture-pose EX EY EZ at TX TY TZ FOV --game-only`), so a reviewer can save a useful angle once and replay it before and after a fix. Keep that matched replay separate from the look-around itself: the look-around is exploration, the replay is the comparison.

## Windowless mailbox playtest (locked but awake Mac)

The isolated mailbox session (`sim_preview --isolated-playtester-v1 MAILBOX BUILD_SHA`) can run with no window by adding `--windowless` as its last argument. Preview then starts without Winit or a primary window and a paced 60 Hz loop ticks it, following Bevy's headless renderer pattern. The ordinary main camera, the picture-in-picture camera and the primary egui UI draw into one 1440×900 image, and every mailbox screenshot reads that image. World, camera, UI, actions and replies are the same code as the windowed session. Normal desktop Preview and the windowed mailbox are unchanged. The session keeps seed 42 at minute 5060, binds to the exact build commit and never touches bookmarks or saves.

Startup and actions have separate deadlines. The opening observation waits until a GPU adapter exists, the main camera has its image, island models have loaded and the UI has drawn, all for 30 frames in a row. That wait can take minutes on a cold shader cache and fails after 900 s with a `cold startup` reply and exit code 3. After that, each action's frames must arrive within 10 s. Preview refuses a frame that is blank or the wrong size, and only counts frames this process captured. Each reply carries a `presentation` object with mode, logical viewport, seed, minute, clock, speed, camera, the followed resident and frame sizes.

To smoke-test it on an awake host (locked or not) without any model, from a clean checkout of the commit under test:

```sh
python scripts/windowless-smoke.py            # builds release with ISLE_BUILD_COMMIT=HEAD
python scripts/windowless-smoke.py --no-build --exe target/release/sim_preview
python scripts/windowless-smoke.py --compare-window   # also opens the windowed session; needs an unlocked desktop
```

It checks the opening frame, orient, find, follow of the resident Find returned, MAX then 1x speed with the clock advancing, Back, and a clean exit once the mailbox folder is removed. It writes frames, `preview.log` and `proof.json` under the ignored `target/playtest/windowless-ID/`. Exit status: 0 passed, 1 a check failed, 3 a deadline passed, 4 no GPU adapter. `--compare-window` compares the windowed and windowless openings by seed, viewport, camera and minute, not pixels, because a Retina window draws at twice the windowless image's scale. Native mouse and keyboard checks and frame-time benchmarks stay with the windowed Preview.

## Replay an exact still on SMIC

Use a clean, detached checkout of the published commit and the existing
qualified Linux NVIDIA Vulkan host. From the Game repo root on that host:

```sh
sha=$(git rev-parse HEAD)
ISLE_BUILD_COMMIT="$sha" cargo build --frozen --release -p sim_preview
BEVY_ASSET_ROOT="$PWD/crates/sim_preview" python3 scripts/capture-visual.py \
  --windowless "$sha" --exe "${CARGO_TARGET_DIR:-target}/release/sim_preview" \
  --out target/windowless-bay-shore bay-shore
```

The same command accepts ordinary still presets using `--capture-town`,
`--capture-harbor` or `--capture-pose`, such as `street`, `harbor` and
`bay-street-ground`. The script also accepts its existing `--camera` and
`--pose` arguments. Scripted simulation setups and timed sequences use their
existing native capture commands. Windowless player controls have their own
`windowless-smoke.py` check.

For `bay-shore`, the expected view is seed 42 at minute 5100, centered on
(20030, 620) with a 200 m span and a 1440×900 viewport. Compare the shoreline,
roads and buildings with the desktop preset at the same zoom. The script
checks the compiled checkout SHA, seed, rendered minute, camera, adapter and
PNG dimensions. It uses the same central world crop as the desktop capture
to reject frames where only the interface drew. It keeps the normal
`bay-shore.png` and `bay-shore.camera.json` outputs and adds the full
`bay-shore.native.png` with a `bay-shore.native.json` record of the viewport,
camera, adapter and full PNG's SHA-256.

For Runner's reviewed import, copy the verified full PNG to
`screenshot.png` in a private bundle and check its SHA-256 against the native
record. Put the existing receipt fields in `capture.json`. Use the job ID and
full published `sha`, the requested `preset` (for example,
`{"kind":"scene","scene":"bay-shore"}`), the `camera` object from the
`.camera.json` file, `platform` set to `Linux`, `backend` set to `Vulkan`,
and the operator's `review` note. From the Runner Game queue, run
`python3 pipeline.py validation-import-capture JOB FULL_SHA LOCAL_BUNDLE_DIR`
for an eligible capture-needed row. Keep the native record with the reviewed
files. This attaches supplemental still evidence. Required before-and-after
views, timed sequences and Mac/Metal or Windows obligations retain their
existing Validation paths.

## Native Preview check for navigation and parcel rounds

Use the standard island with seed 42 on the published commit under review.
Record the commit and simulation time for each observation. Have the fresh
observer do the parcel check before the navigation check below.

- Open an Inspect panel and toggle Watch for a resident or place. Check the
  Watch list for that subject, then use Find to inspect a different subject
  and use View Back. Check that the camera and prior panel return while the
  simulation clock stays at its current time. Unwatch the original subject
  and check that it disappears from the Watch list.

### Fresh observer parcel check

Start in the normal Preview view. Ask a fresh observer to find and follow an
ordinary parcel delivery and describe where it ends. Keep the courier, timing
and destination out of the briefing. Let real orders drive the round.

- At normal zoom, record the first physical action the observer notices
  before opening a panel or reading a delivery caption. Follow the box from
  pickup through travel to the correct doorstep. Ask what made it readable
  and worth following. If they need Find or Watch, record that and which
  physical action they could see afterward.
- After the visual observation, use the caption and simulation events to
  match the parcel serial across pickup, doorstep drop and household receipt.
  If a step was missed, record the exact gap, camera location and time watched.
- Check another eligible day or stop. Record how many eligible orders
  dispatched, how many rounds the observer could see, and when and where they
  saw them. If dispatch stalls, check depot stock, on-shift carrier availability
  and door access. If dispatch works but the round is hard to find, record
  where discovery breaks down.

Run the core regression
`supply::parcels::tests::ordinary_round_keeps_parcel_custody_through_resume_and_a_blocked_door`
on the same commit. It checks a multi-parcel round, save/resume, a blocked
doorstep and delivery across days. Record the test result separately from
native observations. A missed or unavailable native run leaves ordinary
visibility pending. Use the
[navigation regression](../crates/sim_preview/src/navigation.rs) to check
view restoration independently of the window.
