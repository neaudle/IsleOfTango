# Isle of Tango

Welcome to the Isle of Tango, a fictional Aleutian community in 2410. Watch the residents of Kettle Reach and Lantern Bay go to work, go fishing, and revise their plans when the weather cuts in.

This is an intentional monstrosity of AI agent scope creep, built just to see if I could.

## Take the island for a spin

You'll need stable Rust and Cargo. On Windows, you'll also need the MSVC C++ build tools. Open a terminal in the repository root and run:

```powershell
cargo run --release -p sim_preview -- 42
```

The first build takes a while. When the window opens, press **Space** to start or pause the island, and click a resident to see what they're up to. Change `42` to try another seed. Choose **Watch** to keep the clock, speed, subject and one headline, then **Inspect** to restore the full controls. Switching layouts does not release a camera lock or change the time or speed. Hover over **?** in the top bar to see these controls in the preview:

| Key | What it does |
| --- | --- |
| **Space** | Pause or resume the island |
| **Right arrow** | Step one minute |
| **1** to **6** | Set the speed (1×, 5×, 10×, 50×, 100×, max) |
| **F** | Follow and inspect the selected resident |
| **Escape** | Stop following and close the inspector |
| **WASD** | Pan the camera |
| **Middle-drag** | Pan the camera with the mouse |
| **Q** / **E** | Orbit the camera |
| **Up** / **Down arrows** | Tilt the camera |
| **Mouse wheel** | Zoom in and out |
| **Left click** | Select a resident |
| **R** | Reset the camera |
| **F12** | Save a screenshot to `target/` |
| **F9** | Switch the ground to the photo texture and back |

The keys do nothing while you're typing in a text box.

In VS Code, select **Isle of Tango** in Run and Debug and press **F5** for a random seed. The **Run Island** build task uses seed 42.

<a id="read-the-island"></a>

## Tango in the terminal

Run `cargo run -p sim_cli -- --help` to see all options and defaults.

Run a week and read the village stories:

```powershell
cargo run -p sim_cli -- --seed 42 --days 7 --stories
```

For a month of voyages, repairs, and other matters of harbor gossip, open the logbook:

```powershell
cargo run -p sim_cli -- --seed 42 --days 30 --logbook
```

Add `--follow "Fulmar"` to keep tabs on one skiff. Everybody needs a dance partner, even a boat with a split seam.

For who fell out, who heard about it and who made it up, read the social ledger (rules and limits in [docs/SOCIAL.md](docs/SOCIAL.md)):

```powershell
cargo run -p sim_cli -- --seed 42 --days 30 --social --limit 3
```

## What's under the hood (and how to watch it)

Each system lives in one module of `crates/sim_core/src/`. Every command below runs from the repository root with seed 42, so you can compare runs.

| Module | What it does | Watch it |
| --- | --- | --- |
| `decide.rs` (decision core) | Every choice comes from one pipeline: providers make offers, named biases nudge them, and illness or wind has the last word. Each plan carries its `Reason`. | `cargo run -p sim_cli -- --seed 42 --days 2 --follow "Ada Cho"` (each beat shows the need and what counted for or against it) |
| `invariants.rs` (invariants audit) | `Sim::audit` lists every broken world invariant (references, placement, occupancy, stock, claims, save/resume). `Sim::check` panics on the first one. | `cargo run -p sim_doctor -- --seed 42 --days 7 --check` (prints `invariants N violated` and fails if anything is wrong) |
| `narrative.rs` (narrative / follow) | Builds one resident's day from the event stream: where they went, why, who they met and what went wrong. | `cargo run -p sim_cli -- --seed 42 --days 3 --follow "Ada Cho"` |
| `storms.rs` (storms and cold snaps) | Seeded spells, forecast a day ahead. People prepare, roads get damaged, people caught outside fall ill and neighbours take people in. | `cargo run -p sim_cli -- --seed 42 --days 30 --search weather --limit 20` (or `cargo run -p sim_doctor -- --scenario storm`) |
| `history.rs` (island history) | Turns significant events into moments that stick to places and people. Places earn a standing and a nickname, which the `history` bias reads. | `cargo run -p sim_cli -- --seed 42 --days 30 --chronicle` (the island chronicle is printed above the day-by-day summary) |
| `fabric.rs` (social fabric) | Each resident privately tracks trust, respect, rivalry and debts toward everyone else. Gossip carries these opinions, feuds open and later mend. | `cargo run -p sim_cli -- --seed 42 --days 30 --social --limit 3` |
| `ecology.rs` (ecology) | Seabirds, seals, shoals and shellfish change each day with the season, storms and harvests. Notable days are logged, harvests depend on how much is out there, and the `Wildwatch` provider sends people out to look. | `cargo run -p sim_cli -- --seed 42 --days 30 --search nature --limit 20` |

Add `--trace <event id>` to any of these to follow an event back through its causes.

## More island

- [The world of Tango](docs/WORLD.md)
- [What works today](docs/FEATURES.md)
- [How planned work is organized](ROADMAP.md)
- [Project documentation](docs/README.md)
