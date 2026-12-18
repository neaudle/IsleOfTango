# Current handoff

## Coordination (December 18, 2026)

**Cline is paused after SharedCarry, the last authorized run.** That attempt ended unfinished and its draft was preserved. No Cline worker is active. Cline must stay paused unless nudl explicitly resumes it; do not launch, restart, or assign it new work. Continue your own work independently of Cline reviews.

Sol’s postcard run is complete. The stopped Sonnet feature drafts remain separate. Leave them there unless a draft is explicitly selected for integration.

## Baseline and open checks

- Local main includes the quay, boat visibility and valid fishing sessions, two-station tool repair, teacher-specific apprentice requests, and a physical postcard on the existing lighthouse supply trip. [FEATURES.md](docs/FEATURES.md) records behavior and limits. Postcard arrival and absent-recipient retention passed a focused `Sim::advance` regression; no broad replay pass yet.
- The desktop demo is the earlier `7bff1e2` build, not a rolling copy of main. It ran standalone on the Windows desktop.
- **Preview.** The recorded check reproduced zoom stutter while paused and while running. During repeated road-mesh rebuilds, 21 of 141 sampled frames took more than 100 ms. A performance fix remains unverified. Bay Quay house clipping and the rectangular water seam are still tracked here. The experimental foundation blend is unmerged. See the [visual guide](docs/VISUAL.md) and [quay comparison](docs/visual/preview-shore/harbor-after.png).
- Use the queued batch integration for the landed snapshot; avoid duplicate broad tests. See [BUILD.md](docs/BUILD.md) for the gate, [ROADMAP.md](ROADMAP.md) for priorities, and [docs/README.md](docs/README.md) for subsystem references.

Earlier handoff details are preserved in Git: `git show c6bfd4b:HANDOFF.md`.
