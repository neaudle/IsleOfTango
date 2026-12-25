# Isle of Tango

**WARNING: The [TANGO’S NORTH STAR](NORTHSTAR.md) document contains major story and ending spoilers.** It defines the immutable end goals of the game. This README explains how to build and play. The [immutable core rules](CORE_RULES.md) apply to development.

## Build and play

Install Rust with Cargo and the normal native build prerequisites for your OS. Run these commands from the game repository root.

```sh
cargo build --locked -p sim_preview
cargo run --locked -p sim_preview -- 42
```

Use T to pause/resume, WASD to move, mouse wheel to zoom, C to switch between the free camera and the overhead map, Ctrl/Command+F to find a resident or place, and F12 to save a screenshot to `target/`. In the free camera Space rises and Ctrl sinks, holding the right mouse button looks around (L keeps the mouse looking without it), and Space never pauses. Escape lets go of whatever is followed or inspected; with nothing to let go of (and always in the free camera) it pauses and opens the quick menu, which also lists every control. For all controls and capture flags:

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

Open the resulting `target/harbor.png` and look at it. The program prints a `Windowless capture:` JSON line with the build, camera, minute, viewport and GPU adapter. For other stills, replace `--capture-harbor` with `--capture-town X Z SPAN` or `--capture-pose` (see `--help`). Keep the seed and minute the same when comparing changes. The full SHA must match the compiled checkout; rebuild after switching commits. For an uncommitted change, record that the tree was dirty.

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

Continue with `request-2.json`, `request-3.json`, etc. Each gets a matching `response-N.json`. Useful actions: `{"action":"still"}`, `{"action":"find","query":"NAME"}`, `{"action":"follow","target":"resident:INDEX"}`, `{"action":"watch-now"}`, and `{"action":"observe","speed":"1x","seconds":5}`. The mailbox currently supports observation at `1x` or `MAX`, not 2x/4x. A response marked `unavailable` is not successful evidence. Use `kill "$preview_pid"` to stop your own session when finished. On Windows use the same arguments with `sim_preview.exe` and a fresh absolute mailbox directory; create the numbered JSON request files and stop your own Preview process.

## Simulation without graphics

```sh
cargo run --locked -p sim_cli -- --seed 42 --days 1 --report
cargo run --locked -p sim_cli -- --seed 42 --days 3 --stories
```

These are useful for following residents and checking behavior, but are not substitutes for looking at the game. For visual changes, open actual screenshots or play the preview. Put generated captures and scratch files under the ignored `target/` directory.

## Devlog

A journal of developing Tango with AI, including mistakes and lessons learned.

- [0 — Why Isle of Tango exists](devlog/00-why-isle-of-tango-exists/README.md)
- [1 — Runner falling over](devlog/01-runner-falling-over/README.md)
- [2 — Sprinter and Little Bight](devlog/02-sprinter-and-little-bight/README.md)
- [3 — Guidelamp](devlog/03-guidelamp/README.md)
- [4 — One Astra, two Astras, and a classroom](devlog/04-parallel-experiments/README.md)
- [5 — The Great Cleanup](devlog/05-the-great-cleanup/README.md)

[All entries](devlog/README.md).
