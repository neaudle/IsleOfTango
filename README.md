# Isle of Tango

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

### Join in

"Join in" on the top bar (also in the quick menu) lists things residents do in their own time: fishing, a round at the target range, cooking for the table, a board game, a game on the field, a run. When someone is at one, a button goes straight to them, and for fishing, the range and cooking it puts their rod, their throws or their spoon in your hands at once. When nobody is, "Skip ahead to the next one" runs the island flat out until a resident starts it of their own accord (up to three days), then goes to them. Any speed command cancels the search.

### Cooking for the table

Every dish a kitchen hand cooks for a communal table is stood over twice: it is seasoned a few minutes after it goes on, and later the heat has to be minded (a pot held at a simmer, a tray in a steady oven, a pan hot without burning). Each cook has a hand of their own that grows surer with every dish they see through. A dish that catches loses servings the table was counting on and comes late, too much salt is tasted by everyone who eats it, and one that goes exactly right is praised at the table; the diner who notices says so to the cook. Select a cook with something on to see the card on their panel, or use "Join in". "Take the spoon" before anything is seasoned first asks what to make, from that kitchen's real menu, with what speaks for each dish (whose catch is waiting for it, whose favourite it is). Then the clock stops by itself at each step: hold to pour the salt and stop inside the green (what is in cannot be taken out), then hold and release to keep the heat in the green while the draught pushes it about. How it comes out is the cook's and the table's, for better or worse.

### The target range

Two residents of the Reach take turns at the boards on the hill path: three throws a turn, three turns each. The bull scores 3, the red square 2, the rest of the board 1. Each resident has an arm of their own that steadies with every throw they have ever made, and the wind across the range widens everyone's. Select a player to see the card on their panel: "Take the throws" stops the clock when their turn comes, and you throw by letting go when the wandering ring is over the bull. The score, the win or the loss and the practice are theirs. The last three throws show on the middle board in the world.

### Fishing

Residents of the Reach fish from the shore beside the harbor with a rod, mostly in the evening by lantern and on days off. News lists who is on the bank under "Coming up". Select an angler to see the Fishing card on their panel: "Take the rod" puts the strike and the reeling in your hands (the clock stops by itself when the float goes under; "Skip to the bite" runs on to that moment), and "Give the rod back" returns it. Whatever is landed goes into that resident's creel and up to the Cafe kitchen like any catch. Selecting a Reach resident who is free also offers "Put the thought of fishing in their head".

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
