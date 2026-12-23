# sim_preview modules

Preview draws what the simulation publishes and never changes a decision. Start from the [code map](../../docs/MAP.md). Files are in `src/`, and most open with a `//!` line that describes them.

| Area | Open first | Also |
| --- | --- | --- |
| Story selection | [`preview_story/src/incidents.rs`](../preview_story/src/incidents.rs) | fixtures in `preview_story/src/incidents/tests.rs` |
| Observer windows: News, Log, watchlist, Chronicle | `observer.rs` | `observer/news.rs`, `observer/*_story.rs`, `observer/director.rs` (auto camera), `observer/home_routine.rs` (home meals and bedtimes the auto camera shows when no story is live), `chronicle.rs`, `why.rs`, `finder.rs`, `navigation.rs`, `pip.rs` |
| Frame from the simulation thread | `bridge.rs` (`Frame`, `Pose`) | |
| Where a resident stands in a room (one owner per spot) | `occupancy.rs` (`Claims`, filled in `bridge.rs`, read by `sample_pose` in `main.rs`) | stations and counter staff: `activity.rs::station` |
| Resident bodies and hands | `figure.rs`, `cast.rs` (+`cast_data.rs`) | `gait.rs`, `activity.rs`, `hand_objects.rs`, `work_tools.rs`, `workbenches.rs` |
| Things in homes and shops | `goods.rs` (counter meals) | `household_goods.rs`, `keepsakes.rs`, `furniture.rs`, `storage_scenes.rs`, `storefront.rs`, `lights.rs`, `smoke.rs` |
| Vehicles and boats | `freight.rs` (depot truck), `services.rs` | `boat.rs`, `ferry.rs`, `harbor_story.rs`, `ports.rs`, `props.rs` |
| Ground, water, weather | `terrain.rs`, `water.rs` (+`water.wgsl`) | `streams.rs`, `falls.rs`, `surf.rs`, `ambient.rs`, `clouds.rs` (+`clouds.wgsl`), `flora.rs`, `wind_grass.rs`, `wildlife.rs`, `wild.rs` |
| Buildings and settlements | `interior.rs`, `exterior.rs` | `roof_cutaway.rs`, `room_cutaway.rs`, `landmark.rs`, `infra.rs`, `ruins.rs` (quarry, airstrip and coastal ruins at named landmarks) |
| Shared events | `cookout.rs`, `field_game.rs`, `table_game.rs` | |
| Third-party and project models | `kenney.rs`, `cc0.rs`, `assets/LICENSES.md` | `tango_models.rs` (GLB size checks and the documented sizes), `asset_watch.rs` (a missing, corrupt or stuck model becomes a pink placeholder of its size while Preview carries on; reported once to Runner as `asset_faults`; fixture: `scripts/asset-fault-fixture.py`) |
| Driving an isolated window from a playtest harness | `playtest.rs` (`--playtest TOKEN --playtest-build SHA`, JSON lines on stdin) | `free_camera.rs`, `navigation.rs`, `finder.rs`; fixture: `scripts/playtest-session.py` |
| App wiring, options, look | `args.rs`, `style.rs` | `speed_keys.rs`, `feedback.rs`, `main.rs`, `scene.rs`, `panel.rs` (large; search them, don't read them whole) |

Use `-p preview_story --lib` for incident policy tests and `-p sim_preview --bin sim_preview` for native Preview tests.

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

Nearby footsteps sound different on indoor floors and outdoor ground. Selected
home doors sound as residents pass through, the net loft and cable stand sound
with the worker's motion, and a skiff sounds when it gets underway. Volume
controls the whole mix. Switching away from the Preview window silences it.

For a seeded listening check, launch ordinary macOS Preview with
`cargo run --release -p sim_preview -- 42 --ambience`. Set 10× speed and zoom
close. In Reach, follow a resident walking home and listen as they cross a
visible door and walk inside. Use Find to visit the relay yard or the
cooperative while a worker is at the stand or frame. Compare the moving
worker with the same station idle. At the harbor, follow a resident whose
activity becomes Sailing and compare the new wake with the skiff lying still.
These checks use the normal clock and resident decisions.

Turn the setting off in the same view for a silent control. With sound back
on, move away from the source, switch window focus, and try Max before
returning to 10×. Check that skipped cues do not play on return. Record the
seed, resident, place and island time for each observed action and control.