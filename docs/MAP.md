# Code map

Use this page to go from a short task to the first file to open and the one check to run. Open the files named here, then search; don't read whole guides first. If this page disagrees with the code, trust the code and fix the page.

| Crate | Owns |
| --- | --- |
| `crates/sim_core` | every rule and all world state; the only writer |
| `crates/sim_preview` | the Bevy view; read-only. [Module index](../crates/sim_preview/README.md) |
| `crates/sim_cli`, `sim_doctor`, `sim_inspector` | reports, checks and a debug UI over the same core |
| `content/` | authored island data, one TOML per thing |

## 1. A resident's choice or the simulation state

- **Start:** [`sim_core/src/decide.rs`](../crates/sim_core/src/decide.rs). Providers in `PROVIDERS` offer options and biases in `BIASES` nudge them. To add behavior, add a provider or a bias and list it there.
- **Then:** `actions.rs` starts and finishes the chosen act. `state.rs` holds saved records, and `persistence.rs` restores them. Other subsystems are listed under [where to change behavior](ARCHITECTURE.md#where-to-change-behavior).
- **Check:** `cargo test -p sim_core --lib decide::tests::every_option_explains_itself_and_an_intention_is_carried_on_or_dropped -- --exact`. Copy the setup from a nearby test in the same `mod tests`.
- **Watch:** `cargo run -p sim_cli -- --days 2 --follow "Ada Cho"` prints what one resident does. `Sim::why(i)` gives the reason for their last choice.

## 2. Something visible in Preview

Example: the News incident stories for the stalled truck and the missed salt load.

- **Feature-owned view:** [`sim_preview/src/incidents/road.rs`](../crates/sim_preview/src/incidents/road.rs) and `incidents/salt.rs` read the simulation data and return a story ID, a status and a camera target. The shared types are in `incidents.rs`. This is a library module, so its tests run without a window.
- **Generic consumers:** `observer.rs` (`show_incident_target`) moves the camera to a `Target`. News card wording is in `observer/road_story.rs` and `observer/salt_story.rs`.
- **Check:** `cargo test -p sim_preview --lib incidents::tests::freight_incident_targets -- --exact`.
- **Watch:** `cargo run --release -p sim_preview -- 42`, then open News. More detail is in [Preview incident stories](PREVIEW-INCIDENTS.md).
- **Avoid reading** `main.rs` (110 KB), `panel.rs` (140 KB) or `scene.rs` (96 KB) whole. Search them for the system or label you need.

## 3. Content, data or an asset

- **Data:** the [content table](../content/README.md) says which folder holds each kind of thing. `sim_core/src/layout/tree.rs` loads it and `layout.rs` checks the references.
- **Check:** `cargo test -p sim_core --lib layout::tree::tests::the_shipped_tree_assembles -- --exact`.
- **Model:** put the GLB under `crates/sim_preview/assets/models/tango/<group>/`. The [module index](../crates/sim_preview/README.md) lists which Preview module draws which group (for example, `goods.rs` draws counter meals). Add a provenance row to [ASSETS.md](ASSETS.md).
- **Check:** `cargo test -p sim_preview --bin sim_preview tango_models::tango_models_food -- --exact`. Use the matching `tango_models_*` test for your group.

## 4. Compare a small change in the real simulation

- **Start:** write a scenario file like [`sim_doctor/scenarios/reach-counter-short.json`](../crates/sim_doctor/scenarios/reach-counter-short.json): schema 1, a seed, a resident to follow by exact name, a `D:HH:MM` window and one `stock`, `weather` or `social` condition. The format and its checks live in [`sim_doctor/src/scenario/spec.rs`](../crates/sim_doctor/src/scenario/spec.rs).
- **Run:** `cargo run --release -p sim_doctor -- --spec crates/sim_doctor/scenarios/reach-counter-short.json` runs a matched control and the intervention, then prints the first divergence, the event kinds that moved and the followed resident's events by event ID.
- **Check:** `cargo test -p sim_doctor --lib scenario::spec::tests::a_reversible_stock_condition_has_a_matched_control -- --exact`.

To name one of these checks for Validation, see [the testing guide](TESTING.md#naming-a-validation-scenario).
