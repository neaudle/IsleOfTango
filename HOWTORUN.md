# How to run Isle of Tango

## Build and play

Install Rust with Cargo and the normal native build prerequisites for your OS. Run these commands from the game repository root.

```sh
cargo build --locked -p sim_preview
cargo run --locked -p sim_preview -- 42
```

The game opens on Tango TV. **Change story** picks another live story. Open **TV guide** to stay with the person on screen or return to someone you watched earlier.

- **Recent & pinned** shows what people are doing now. It remembers the six most recent live subjects during this session, plus pinned residents. Choose **Catch up** to watch the latest available film with new events since you saw them, or **Live** to follow them now.
- **Replays** lists films featuring the current resident first, then stories from around the island. The island waits during a replay. Choose **Live** with a resident’s name to follow them in the present, or **Back** to return to your previous view.

**Quick save** with F6 during live play, including while driving. Keep playing while “Saving…” is visible. Once verified, the new save replaces the separate Quick save across all islands. An immediate F9 waits for verification. Press F9 to check its date and seed, then F9 again to reload or Esc to keep playing. F9 can restore a quick save from an earlier session in the current window when the seed and island content match. Reloading discards unsaved changes.

**Save and load** with F5 in live play, including at the wheel, or choose **Save / Load** in the Escape menu. Pick one of three slots. After confirmation, loading discards unsaved changes. Like F9, this loads saves from the current session and compatible earlier sessions in place. Switching to a different seed or island layout reopens the game. Start normally and use F5 to return to a save from another session. When you skip to a season or advance by 90 days or more, the game first replaces a separate **Before skip** save.

Local saves live in `~/.isle-of-tango/saves` under your home folder. They include island history, discoveries, the rover and its cargo. The replay film and temporary interface state are session-only. Use saves from the same game version.

Click Explore or tap and release WASD or an arrow key to reveal the controls. Use T to pause/resume, WASD to move, mouse wheel to zoom, C to switch between the free camera and the overhead map, Ctrl/Command+F to find a resident or place, and F12 to save a screenshot to `target/`. In the free camera Space rises and Ctrl sinks, holding the right mouse button looks around (L keeps the mouse looking without it), and Space never pauses. Escape lets go of whatever is followed or inspected; with nothing to let go of (and always in the free camera) it pauses and opens the quick menu, which also lists every control. For all controls and capture flags:

```sh
cargo run --locked -p sim_preview -- --help
```

## Headless visual capture

"Windowless" means no desktop window, not no GPU. The renderer still needs a working Metal, Vulkan or other compatible graphics adapter. Build the checked-out commit and pass its full SHA. No capture script is needed.

macOS/Linux (shell):

```sh
cargo build --locked -p sim_preview
sha=$(git rev-parse HEAD)
export BEVY_ASSET_ROOT="$PWD/crates/sim_preview"
target/debug/sim_preview 42 --minute 5060 --capture-harbor --windowless-capture "$sha"
```

Windows (PowerShell):

```powershell
cargo build --locked -p sim_preview
$sha = git rev-parse HEAD
$env:BEVY_ASSET_ROOT = "$PWD/crates/sim_preview"
.\target\debug\sim_preview.exe 42 --minute 5060 --capture-harbor --windowless-capture $sha
```

For a full-resolution still, add the viewport size before the final flag, e.g. 4K:

```sh
target/debug/sim_preview 42 --minute 5060 --capture-harbor --window-size 3840 2160 --windowless-capture "$sha"
```

The same flags work on the Windows executable. Window sizes from 640×480 through 4096×4096 are accepted; 1440×900 is faster for iteration. The mailbox playtest currently uses a fixed 1440×900 viewport.

Open the resulting `target/harbor.png` and look at it. The program prints a `Windowless capture:` JSON line with the build, camera, minute, viewport and GPU adapter. For other stills, replace `--capture-harbor` with `--capture-town X Z SPAN` or `--capture-pose` (see `--help`). A SPAN of 90000 or more renders the island map (the Map view with its key) instead of a town. A SPAN of 90000 + S, with S under 10000, renders that map S metres across at X,Z, to check it zoomed in. Keep the seed and minute the same when comparing changes. The full SHA must match the compiled checkout; rebuild after switching commits. For an uncommitted change, record that the tree was dirty.

To repeat a close-up, replace `--capture-harbor` with `--capture-pose EX EY EZ at TX TY TZ FOV`. Supply the camera position first, then the point it looks at, in metres. Y is height. Use a field of view of 10–120 degrees. The preview prints the resolved pose and saves `target/pose.png`. Add `--game-only` immediately before `--windowless-capture` to hide the interface.

If Bevy says **Unable to find a GPU**, try the same command in a normal GPU-capable local session or use another available GPU host. A working Mac can render these without a window, even when a restricted agent process cannot access graphics. If assets appear as pink placeholders, check `BEVY_ASSET_ROOT`: it points at `crates/sim_preview`, **not** its `assets` subdirectory. Avoid treating an unsuccessful or placeholder-filled render as visual validation.

## Windowless playtest (observe the actual game)

Use the same build, SHA, and asset root above. In a shell from the repository root, start a private mailbox session:

```sh
mailbox=$(mktemp -d "$PWD/target/playtest-XXXXXXXX")
target/debug/sim_preview --isolated-playtester-v1 "$mailbox" "$sha" --windowless &
preview_pid=$!
```

The initial `response-0.json` contains the opening screenshot filename. Inspect each response and image before submitting the next numbered request. For example:

```sh
cat "$mailbox/response-0.json"
printf '%s\n' '{"action":"observe","speed":"MAX","seconds":5}' > "$mailbox/.request-1.tmp"
mv "$mailbox/.request-1.tmp" "$mailbox/request-1.json"
# Wait for response-1.json, then open its listed PNG(s).
```

Continue with `request-2.json`, `request-3.json`, etc. Each gets a matching `response-N.json`. Useful actions: `{"action":"still"}`, `{"action":"find","query":"NAME"}`, `{"action":"follow","target":"resident:INDEX"}`, `{"action":"watch-now"}` (opens Tango TV, then acts like Switch on subsequent requests), and `{"action":"observe","speed":"1x","seconds":5}`. The mailbox currently supports observation at `1x` or `MAX`, not 2x/4x. A response marked `unavailable` is not successful evidence. Use `kill "$preview_pid"` to stop your own session when finished. On Windows use the same arguments with `sim_preview.exe` and a fresh absolute mailbox directory; create the numbered JSON request files and stop your own Preview process.

### Repeating a map and Chronicle visit

In the ordinary camera, send each line below as a separate numbered request. Wait for each response and check its PNG before continuing.

```jsonl
{"action":"map"}
{"action":"visit-town","town":"Alder Cut"}
{"action":"chronicle","open":true}
{"action":"observe","speed":"1x","seconds":10}
{"action":"chronicle","open":false}
{"action":"back"}
```

The town name must match a town on the map, ignoring case. The jump uses the same camera and history as choosing its pin. Check that the map gives way to the town, the book opens over that view, and Back returns to the map. The response includes `presentation.panels.chart` and `presentation.panels.chronicle`. Repeat with another town such as Kittiwake Island and return to Alder Cut to exercise changes in visibility while time runs.

## Simulation without graphics

```sh
cargo run --locked -p sim_cli -- --seed 42 --days 1 --report
cargo run --locked -p sim_cli -- --seed 42 --days 1 --search harvest --limit 10
```

To compare resident behavior across builds, save a baseline before changing the simulation. Run the second command after the change with the same seed and duration.

```sh
mkdir -p target
cargo run --locked --release -p sim_doctor -- --seed 42 --days 7 --json > target/baseline.json
cargo run --locked --release -p sim_doctor -- --seed 42 --days 7 --against target/baseline.json
```

These are useful for following residents and checking behavior, but are not substitutes for looking at the game. For visual changes, open actual screenshots or play the preview. Put generated captures and scratch files under the ignored `target/` directory.
