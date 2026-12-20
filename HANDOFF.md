# Pick up work on the Game

Open the Runner for live status. This file doesn't keep a second list of jobs,
bugs or test results.

| If you need to… | Start here |
| --- | --- |
| See what we're trying to finish | Open **Programs**. A program says what should work and what evidence is still missing. |
| See who is working on it | Open **Game Queue** for the job and its current attempt. |
| Check a landed change | Open **Validation Queue** and match the result to the exact commit. A landing alone is not a pass. |
| Find the right source file | Use the [code map](docs/MAP.md). It names a starting file and a focused check for each area. |
| See what a player can find in the game | Use the [feature guide](docs/FEATURES.md). For a visual bug, take a new capture with the [visual guide](docs/VISUAL.md). |

## Before you edit

- Read the [contributor guide](AGENTS.md) and work in your own Git worktree.
  Don't edit a branch the Runner is using.
- Look for an existing job before starting a fix. A draft branch can help,
  but check it against current main before reusing it.
- Start with the smallest useful check in the [testing guide](docs/TESTING.md).
  Leave longer game checks to Validation after the push. If a test fails, find
  out why before changing its expected result.

The [roadmap](ROADMAP.md) explains where plans live. The
[docs index](docs/README.md) points to the guides for specific systems.
