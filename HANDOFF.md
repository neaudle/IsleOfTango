# Current handoff

## Coordination (December 18, 2026)

**No new Cline work.** SharedCarry is the last authorized run. Let it exit and preserve its result or draft; the queue then pauses. Do not restart it, refill work for it, or depend on it for reviews unless nudl asks. Check the active checkout before editing files SharedCarry still owns. Sol's postcard run is done. The stopped Sonnet feature drafts remain separate; do not bulk-merge them or revive jobs automatically.

## Current baseline and loose ends

- Local main includes the quay, boat visibility and valid fishing sessions, two-station tool repair, teacher-specific apprentice requests, and a physical postcard on the existing lighthouse supply trip. [FEATURES.md](docs/FEATURES.md) records behavior and limits. Postcard arrival and absent-recipient retention passed a focused `Sim::advance` regression; no broad replay pass yet.
- The desktop demo is the earlier `7bff1e2` build, not a rolling copy of main. It ran standalone on the Windows desktop.
- Preview: zoom stutter was reproduced while paused as well as running (21/141 sampled frames above 100 ms during repeated road-mesh rebuilds). No performance fix was verified. Bay Quay house clipping and the rectangular water seam remain; the experimental foundation blend is unmerged. See [VISUAL.md](docs/VISUAL.md) and the [quay comparison](docs/visual/preview-shore/harbor-after.png).
- Use the queued batch integration for the landed snapshot; avoid duplicate broad tests. See [BUILD.md](docs/BUILD.md) for the gate, [ROADMAP.md](ROADMAP.md) for priorities, and [docs/README.md](docs/README.md) for subsystem references.

Earlier handoff details are preserved in Git: `git show c6bfd4b:HANDOFF.md`.
