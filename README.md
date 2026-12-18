# Isle of Tango

A fictional Aleutian community around 2410. There is no player objective. Watch the villages, inspect decisions or run a year in the terminal.

Use stable Rust and Cargo from the repository root. Windows builds use the MSVC C++ build tools, including for bundled SQLite. The preview needs a graphics driver supported by Bevy. No inference server, database daemon or downloaded art is needed.

**VS Code** — Open the repository folder and press **F5** or choose **Isle of Tango** in Run and Debug. Each launch builds the release preview and picks a random seed. Press **Space** to start the paused simulation. To replay a run, replace `random` in [.vscode/launch.json](.vscode/launch.json) with the seed shown in the window title or terminal.

```powershell
cargo build --workspace --release
cargo run --release -p sim_cli -- --scenario village --seed 42 --days 30 --report
cargo run --release -p sim_preview -- 42
cargo run --release -p sim_inspector
cargo test --workspace --release
cargo run --release -p sim_cli -- --bench --days 3 --workers 4
```

Build just the headless executable with `cargo build --release -p sim_cli`. The CLI defaults to seed 42, one day and one worker. Use --original for the 15-person regression population. The current geography and rules still apply. --until is an absolute minute and overrides --days. Worker count affects evaluation only.

See the [architecture guide](docs/ARCHITECTURE.md) for state ownership and execution order. Run `cargo run --release -p sim_doctor -- --seed 42 --days 7` for a behavior report.

## Read the island

Start with the [sample chronicles](docs/CHRONICLES.md). A week begins on day zero. The headings date the latest development in a thread. Unresolved entries reflect the end of the requested interval.

```powershell
cargo run --release -p sim_cli -- --seed 7 --days 7 --stories
cargo run --release -p sim_cli -- --seed 7 --days 15 --follow "Tao Li"
cargo run --release -p sim_cli -- --seed 42 --days 365 --follow "net making"
cargo run --release -p sim_cli -- --seed 7 --days 7 --trace 40604
```

`--stories` selects one entry per category per week. `--follow` searches accounts and their locations without that weekly cap. Both show the latest 30 matches by default. Increase `--limit` for a longer retrospective. `--chronicle` gives aggregate diagnostics. Use `--search` for ordinary events including both participants and the room or town. IDs refer to the exact run. The reader sees only the interval simulated by this command. Running from the same seed for longer includes earlier evidence.

### Island logbook

`--logbook` groups observed events into five sections.

- **At sea** follows named skiffs from their departure to an observed catch on the same outing.
- **Alongside for repairs** connects a recorded breakdown to work on that fault on the same skiff.
- **When the weather turned** shows which forecast made a resident choose a different plan and where they decided to go.
- **Island goods** names completed crafts, materials, storage destinations and items exchanged between residents.
- **Off the clock** follows named errands and records whether they went well.

```powershell
cargo run -p sim_cli -- --seed 42 --days 30 --logbook
cargo run -p sim_cli -- --seed 42 --days 30 --logbook --follow "Fulmar" --limit 3
```

The logbook shows the latest five entries per matching section by default. Follow a resident, boat, item, place or section by name. An event number opens the underlying record with `--trace` when you use the same seed and run interval. Trips without a recorded catch can still appear as departures.

## Saving and inspecting

Use trusted local v3 saves. Earlier development snapshots are incompatible. Start a fresh simulation from a seed to use the current content.

```powershell
cargo run --release -p sim_cli -- --days 30 --save march.save --history run.sqlite --report
cargo run --release -p sim_cli -- --load march.save --days 335 --report
cargo run --release -p sim_cli -- --seed 7 --until 720 --history short.sqlite --retain 10000 --brief
```

Choose fresh file names. Saves contain content and active state. Each archive covers one invocation. --retain limits the event ID window and --brief excludes choices. Omit both for full history. To follow a report, start with the share event and look up its parent IDs.

```sql
SELECT id, minute, actor, peer, room, json_extract(json,'$.parents'), json_extract(json,'$.detail')
FROM history WHERE kind='share' ORDER BY id LIMIT 20;
```

## Bevy controls

The preview opens paused at minute 5,060. To inspect the initial household layout, run `cargo run --release -p sim_preview -- 42 --minute 0`. Any nonnegative whole minute starts a seeded run and advances it to that point before opening the window. Add `--capture` for automated screenshots.

Starts paused at 12:20 on day four after simulating from midnight January 1. Space pauses or starts at 10x. Right arrow advances one minute. The bar offers real time through 100x and uncapped execution. At 1x a clock minute takes 60 seconds. The measured rate uses simulation seconds per wall second.

- Pan with WASD or the middle button. Zoom with the wheel, orbit with Q/E, tilt with up/down and reset with R.
- Use a village button to frame a settlement. Island opens a schematic overview. Top and Iso change projection angle.
- Click a marker or choose a resident from Inspector. Locate frames them, Follow tracks them. Click a room to see its occupants, inbound reservations and any meal counter there.
- Ground hides upper floors. Upper includes the ground floor. Toggle roofs, cutaway and individual overlays. The camera hides roofs when inspecting or close up.
- Events filters the most recent 384 records by name, room, type and earliest minute. Select an event to follow its actor or parents. Use SQLite for longer investigations.
- F12 writes an image under target. Run `cargo run --release -p sim_preview -- 42 --capture` for an automated overview, follow and chart capture followed by exit.

Resume development with the [handoff](HANDOFF.md) and [agent instructions](AGENTS.md). See [world](docs/WORLD.md), [architecture](docs/ARCHITECTURE.md), [progress](PROGRESS.md) and [roadmap](ROADMAP.md).

[Harbor](docs/screenshots/harbor.png) | [Follow](docs/screenshots/follow.png) | [Chart](docs/screenshots/chart.png) | [Cafe](docs/screenshots/cafe.png) | [Lantern Bay](docs/screenshots/lantern.png) | [Tanny](docs/screenshots/tanny.png)
