# Isle of Tango docs

New here? [Run the demo](../README.md) or [read about the island](WORLD.md).

| What are you looking for? | Start here |
| --- | --- |
| What already works, and what we want next | [Features](FEATURES.md) and [planning and Programs](../ROADMAP.md) |
| How residents make choices | [Simulation rules](SIMULATION.md), [social life](SOCIAL.md), [objects and chores](OBJECTS.md) |
| How the island is laid out | [Map and movement](SPATIAL_MODEL.md), [world data](../content/README.md) |
| How the island looks | [Visual guide](VISUAL.md), [art assets](ASSETS.md) |
| The kind of stories we want residents to make | [Design sketches](sketches/README.md) |
| How to build, test, or measure speed | [Testing guide](TESTING.md), [build commands](BUILD.md), [performance notes](PERFORMANCE.md), [simulation diagnostics](DOCTOR.md) |
| Which file to open for a code task, and which check to run | [Code map](MAP.md) |
| How the code fits together | [Architecture](ARCHITECTURE.md), [design decisions](decisions/) |
| Where to pick up work | [Handoff](../HANDOFF.md), [contributor instructions](../AGENTS.md) |
| How to write commit messages and docs | [Guidelines](../AGENTS.md#guidelines) |

The [original brief](BRIEF.md) is historical, not a checklist. For old test runs and investigations, start with [progress notes](../PROGRESS.md). If a guide disagrees with the code or tests, check the implementation before relying on it.

## Everyday commands

Run these from the repository root.

### Watch

See [preview controls](../README.md#take-the-island-for-a-spin) and the [visual guide](VISUAL.md).

- Preview seed 42 with `cargo run --release -p sim_preview -- 42` (change 42 to try another island).
- Pause or resume with **Space**, step one minute with **Right arrow**, or set speed with **1–6**.
- Click a resident and press **F** to follow them. Press **Esc** to stop.
- Save a screenshot to `target/` with **F12**.
- Capture a tour with `cargo run --release -p sim_preview -- 42 --capture`.
- Capture the road map with `cargo run --release -p sim_preview -- 42 --capture-roads`.
- Capture a close-up of resident 0 with `cargo run --release -p sim_preview -- 42 --capture-resident 0`.

### Read

See [Tango in the terminal](../README.md#tango-in-the-terminal). These examples use the default seed 42.

- Read a week of village stories with `cargo run -p sim_cli -- --days 7 --stories`.
- Read about voyages and harbor news with `cargo run -p sim_cli -- --days 30 --logbook`.
- Review friendships and disputes with `cargo run -p sim_cli -- --days 30 --social`.
- Find residents by name, index and home settlement with `cargo run -p sim_cli -- --list-residents`.
- Follow Ada for two days with `cargo run -p sim_cli -- --days 2 --follow "Ada Cho"`.
- Find weather events with `cargo run -p sim_cli -- --days 7 --search weather`.
- Trace the causes of event 1 with `cargo run -p sim_cli -- --days 7 --trace 1`.
- Stop at noon on day 2 with `cargo run -p sim_cli -- --until 2:12:00` (format `D:HH:MM`).

### Check

See [Diagnose a simulation run](DOCTOR.md).

- Check a week for problems with `cargo run -p sim_doctor -- --seed 42 --days 7 --check`.
- Inspect one resident by name with `cargo run -p sim_doctor -- --seed 42 --days 7 --resident "Ada Cho"`.
- Save a baseline with `cargo run -p sim_doctor -- --seed 42 --days 7 --json > earlier.json`.
- Compare a later build with `cargo run -p sim_doctor -- --seed 42 --days 7 --against earlier.json`.

### Verify

See the [build and test guide](BUILD.md#verification-tiers).

- Check formatting and compilation with `python3 scripts/verify.py check`.
- Run unit tests for changed crates with `python3 scripts/verify.py unit`.
- View progress and recent results with `python3 scripts/verify.py status`.

- [Preview feedback](FEEDBACK.md): send a private in-game note with a marked screenshot.
