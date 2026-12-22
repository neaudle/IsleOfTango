# sim_preview modules

Preview draws what the simulation publishes and never changes a decision. Start from the [code map](../../docs/MAP.md). Files are in `src/`, and most open with a `//!` line that describes them.

| Area | Open first | Also |
| --- | --- | --- |
| Story selection, no renderer (`lib.rs`) | `incidents.rs`, `incidents/road.rs`, `incidents/salt.rs` | test: `incidents/tests.rs` |
| Observer windows: News, Log, watchlist, Chronicle | `observer.rs` | `observer/news.rs`, `observer/*_story.rs`, `observer/director.rs` (auto camera), `observer/home_routine.rs` (home meals and bedtimes the auto camera shows when no story is live), `chronicle.rs`, `why.rs`, `finder.rs`, `navigation.rs`, `pip.rs` |
| Frame from the simulation thread | `bridge.rs` (`Frame`, `Pose`) | |
| Where a resident stands in a room (one owner per spot) | `occupancy.rs` (`Claims`, filled in `bridge.rs`, read by `sample_pose` in `main.rs`) | stations and counter staff: `activity.rs::station` |
| Resident bodies and hands | `figure.rs`, `cast.rs` (+`cast_data.rs`) | `gait.rs`, `activity.rs`, `hand_objects.rs`, `work_tools.rs`, `workbenches.rs` |
| Things in homes and shops | `goods.rs` (counter meals) | `household_goods.rs`, `keepsakes.rs`, `furniture.rs`, `storage_scenes.rs`, `storefront.rs`, `lights.rs`, `smoke.rs` |
| Vehicles and boats | `freight.rs` (depot truck), `services.rs` | `boat.rs`, `ferry.rs`, `harbor_story.rs`, `ports.rs`, `props.rs` |
| Ground, water, weather | `terrain.rs`, `water.rs` (+`water.wgsl`) | `streams.rs`, `falls.rs`, `surf.rs`, `ambient.rs`, `clouds.rs` (+`clouds.wgsl`), `flora.rs`, `wind_grass.rs`, `wildlife.rs`, `wild.rs` |
| Buildings and settlements | `interior.rs`, `exterior.rs` | `roof_cutaway.rs`, `room_cutaway.rs`, `landmark.rs`, `infra.rs`, `ruins.rs` (quarry, airstrip and coastal ruins at named landmarks) |
| Shared events | `cookout.rs`, `field_game.rs`, `table_game.rs` | |
| Third-party and project models | `kenney.rs`, `cc0.rs`, `assets/LICENSES.md` | `tango_models.rs` (test-only GLB size checks) |
| Driving an isolated window from a playtest harness | `playtest.rs` (`--playtest TOKEN --playtest-build SHA`, JSON lines on stdin) | `free_camera.rs`, `navigation.rs`, `finder.rs`; fixture: `scripts/playtest-session.py` |
| App wiring, options, look | `args.rs`, `style.rs` | `speed_keys.rs`, `feedback.rs`, `main.rs`, `scene.rs`, `panel.rs` (large; search them, don't read them whole) |

Tests in `incidents/` are in the library (`--lib`). Tests in every other module are in the binary (`--bin sim_preview`).

Runner opens a private playtest with `--isolated-playtester-v1 MAILBOX BUILD_SHA`.
It starts at the ordinary default opening and uses the same controls as the stdin
harness. The mailbox receives numbered replies and game-only PNGs. A response
appears after its PNGs are complete. Removing the mailbox closes the window.
The stdin harness remains available for local scripted captures.

For exact-build Validation, use Runner's `preview_playtest.open_preview` on an
idle Mac and exchange actions through its `Mailbox`. Retain the published SHA
and the ordered opening, orient, Find or follow, and 1x or MAX observations.
Check that an unsupported action returns unavailable and a mismatched launch
SHA fails. Keep the run bounded and skip the model review.

### Island ambience

On macOS, turn on **Island ambience** in the Watch bar or under Inspect → View.
The setting starts off each launch. Pass `--ambience` to start with it on.
Wind follows the weather, surf follows nearby sea, and close to a harbor you
can hear a quieter water lap. Room views and followed residents indoors hear
a muffled mix. Above 10× speed the mix fades to silence.

For a seeded listening check, launch normal Preview with seed 42. Enable
ambience, set 10×, then use Find to visit the Reach harbor and an indoor café
room. Compare the waterfront and room at close zoom. Return to the outdoor
view and switch to 50×, then back to 10×. Try following a resident through a
door during ordinary play and listen for the same change. Switch ambience off
in the same view for a silent control. Use the same release build and seed for
two `--frame-bench` runs, once with `--ambience` and once without, to compare
the harbor frame times at pause with the mixer active.
