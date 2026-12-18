# Current handoff

## Coordination (December 18, 2026)

Cline is retired; do not restart it. Unmerged experiments are preserved as `draft/*` branches (interiors, hydroponics, shop shipments, road routing, preview shore, workshop tools, offshore vessels, errand gifts, and others; `git branch --list "draft/*"`). Leave them alone unless one is selected for integration; most were written against an older main and need rebasing and review. Runner jobs live on `pipeline/*` branches and belong to the runner.

## Baseline and open checks

- Local main includes the quay, boat visibility and valid fishing sessions, two-station tool repair, teacher-specific apprentice requests, and a physical postcard on the existing lighthouse supply trip. [FEATURES.md](docs/FEATURES.md) records behavior and limits. Postcard arrival and absent-recipient retention passed a focused `Sim::advance` regression; no broad replay pass yet.
- The desktop demo is the earlier `7bff1e2` build, not a rolling copy of main.
- **Preview.** The recorded check reproduced zoom stutter while paused and while running. During repeated road-mesh rebuilds, 21 of 141 sampled frames took more than 100 ms. A performance fix remains unverified. Bay Quay house clipping and the rectangular water seam are still tracked here. The experimental foundation blend is unmerged. See the [visual guide](docs/VISUAL.md) and [quay comparison](docs/visual/preview-shore/harbor-after.png).
- **Suspected ecology regression (unverified, found by reading, Dec 18).** `Ecology::abundance` (`crates/sim_core/src/ecology.rs:44`) divides fish+shellfish by 1400, but the winter carrying capacity is 300+400 and the first day seeds 3/4 of that. The result is about 37%, clamped to 40, from day 1 until spring, and it stays under 70 for roughly half the year. So every edible harvest yields 40–50% (`production.rs:642`) and the `Restraint` bias (`decide.rs:1470`) applies its full −14 to outdoor work all winter. This threatens the hunger bounds in the seed-42 `month` and `island_roster` tests. It needs a run to confirm. Do not re-baseline around it.
- Avoid duplicate broad tests; batch `integration` over several landings. See [BUILD.md](docs/BUILD.md) for the gate, [ROADMAP.md](ROADMAP.md) for priorities, and [docs/README.md](docs/README.md) for subsystem references.

Earlier handoff details are preserved in Git: `git show c6bfd4b:HANDOFF.md`.
