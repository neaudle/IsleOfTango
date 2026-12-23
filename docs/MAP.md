# Code map

Pick the kind of change you're making. Open the first file listed, then run the smallest check that answers your question. If this guide disagrees with the code, fix the guide.

| Folder | What's in it |
| --- | --- |
| `crates/sim_core` | the simulation rules and the island's state |
| `crates/sim_preview` | the 3D view. It reads the island's state but doesn't change it. [Module index](../crates/sim_preview/README.md) |
| `crates/sim_cli`, `sim_doctor`, `sim_inspector` | reports, automated checks and a separate debug window |
| `content/` | island data, such as residents, places and items |

## 1. A resident's choice or the simulation state

- **Start:** open the one file under `sim_core/src/decide/` for the kind of choice. Providers offer things the resident could do; biases make an option more or less appealing. Change an existing one if it fits.
  - [`decide/company.rs`](../crates/sim_core/src/decide/company.rs): people. Favours returned, calling on a friend, who to talk to (a favour owed raises a partner's worth), and the `Bonds` and `Standing` biases. `NeighbourlyCall` sends a free Icon to the door of a household that is going without, to introduce a neighbour with a spare ([`neighbourly.rs`](../crates/sim_core/src/neighbourly.rs)).
  - [`decide/body.rs`](../crates/sim_core/src/decide/body.rs): sleep, meals at home or the counter, rest. [`decide/work.rs`](../crates/sim_core/src/decide/work.rs): shifts, hauling, mending a tool.
  - [`decide/leisure.rs`](../crates/sim_core/src/decide/leisure.rs): the hall, pastimes, games, the feast. [`decide/outings.rs`](../crates/sim_core/src/decide/outings.rs): errands. [`decide/housework.rs`](../crates/sim_core/src/decide/housework.rs): chores.
  - [`decide/weather.rs`](../crates/sim_core/src/decide/weather.rs), [`decide/wildlife.rs`](../crates/sim_core/src/decide/wildlife.rs), [`decide/wash.rs`](../crates/sim_core/src/decide/wash.rs): storms, wild stocks, the wash house.
  - [`decide/leanings.rs`](../crates/sim_core/src/decide/leanings.rs): biases from the resident themselves (urgency, temperament, memory, plans and intentions).
  - A new provider or bias goes in one of these files and is listed in `PROVIDERS` or `BIASES` in [`decide.rs`](../crates/sim_core/src/decide.rs), which also runs the decision itself. You rarely need to read the rest of it.
- **Then:** `actions.rs` starts and finishes the chosen act. `state.rs` holds saved records, and `persistence.rs` restores them. Other subsystems are listed under [where to change behavior](ARCHITECTURE.md#where-to-change-behavior).
- **Check:** `cargo test -p sim_core --lib decide::tests::every_option_explains_itself_and_an_intention_is_carried_on_or_dropped -- --exact`. Copy the setup from a nearby test in `decide/tests.rs`.
- **Watch:** `cargo run -p sim_cli -- --days 2 --follow "Ada Cho"` prints what one resident does. `Sim::why(i)` gives the reason for their last choice.

## 2. Something visible in Preview

Example: the News incident stories for the stalled truck and the missed salt load.

- **Decide what the story shows:** [`preview_story/src/incidents/road.rs`](../crates/preview_story/src/incidents/road.rs) and `incidents/salt.rs` read the simulation data and return the story's ID, what stage it's at, and where the camera should look. The shared types are in `incidents.rs`. You can test the story and its location without opening a window.
- **Show it in the window:** `observer.rs` (`show_incident_target`) moves the camera to a `Target`. News card wording is in `observer/road_story.rs` and `observer/salt_story.rs`.
- **Check:** `cargo test -p preview_story --lib incidents::tests::freight_incident_targets -- --exact`.
- **Watch:** `cargo run --release -p sim_preview -- 42`, then open News. More detail is in [Preview incident stories](PREVIEW-INCIDENTS.md).
- **Find and Back:** Start with [finder.rs](../crates/sim_preview/src/finder.rs) for search results and [navigation.rs](../crates/sim_preview/src/navigation.rs) for what Back restores. Search `main.rs`, `panel.rs`, or `scene.rs` for the button or system you need; don't start by reading them end to end.

## 3. Content, data or an asset

- **Data:** the [content table](../content/README.md) says which folder holds each kind of thing. `sim_core/src/layout/tree.rs` loads it and `layout.rs` checks the references.
- **Check:** `cargo test -p sim_core --lib layout::tree::tests::the_shipped_tree_assembles -- --exact`.
- **Model:** put the GLB under `crates/sim_preview/assets/models/tango/<group>/`. The [module index](../crates/sim_preview/README.md) lists which Preview module draws which group (for example, `goods.rs` draws counter meals). Record the source and license in [ASSETS.md](ASSETS.md) and the [model license list](../crates/sim_preview/assets/LICENSES.md).
- **Check:** `cargo test -p sim_preview --bin sim_preview tango_models::tango_models_food -- --exact`. Use the matching `tango_models_*` test for your group.

## 4. Compare a small change in the real simulation

- **Start:** write a scenario file like [`sim_doctor/scenarios/reach-counter-short.json`](../crates/sim_doctor/scenarios/reach-counter-short.json): schema 1, a seed, a resident to follow by exact name, a `D:HH:MM` window and one `stock`, `weather` or `social` condition. The format and its checks live in [`sim_doctor/src/scenario/spec.rs`](../crates/sim_doctor/src/scenario/spec.rs).
- **Run:** `cargo run --release -p sim_doctor -- --spec crates/sim_doctor/scenarios/reach-counter-short.json` runs the same setup twice, once with your change and once without it. It prints the first difference, which kinds of events changed, and what happened to the resident you followed.
- **Watch:** `cargo run --release -p sim_preview -- --scenario crates/sim_doctor/scenarios/reach-counter-short.json` opens the run with your change in Preview; add `--scenario-control` for the run without it. Both open where the window ends, following the resident, and the Log's Scenario section links each difference to its recorded event. [`sim_preview/src/scenario.rs`](../crates/sim_preview/src/scenario.rs) draws it; both tools build the run through `Plan::play`, so the event numbers match.
- **Check:** `cargo test -p sim_doctor --lib scenario::spec::tests::a_reversible_stock_condition_has_a_matched_control -- --exact`, and `scenario::spec::tests::an_arm_opened_at_the_window_end_holds_the_reported_events` for the Preview side.

To name one of these checks for Validation, see [the testing guide](TESTING.md#naming-a-validation-scenario).
