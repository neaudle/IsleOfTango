# Current handoff

This file lists what is open right now. Read it first. It assumes you know Rust, but not this codebase.

## Coordination (December 18, 2026)

- Cline is retired. Do not restart it.
- Some experiments were never merged. They are kept on `draft/*` branches. The topics include interiors, hydroponics, shop shipments, road routing, preview shore, workshop tools, offshore vessels and errand gifts, among others. To list them, run `git branch --list "draft/*"`.
- Leave the `draft/*` branches alone unless someone picks one to bring into main. Most were written against an older main. They need rebasing and review first.
- Runner jobs live on `pipeline/*` branches. Those branches belong to the runner.

## Baseline and open checks

### What local main contains

- Local main has these features: the quay, boat visibility, valid fishing sessions, two-station tool repair, apprentice requests that name a specific teacher, and a physical postcard on the existing lighthouse supply trip.
- [docs/FEATURES.md](docs/FEATURES.md) records what each one does and where it stops.
- The postcard passed one targeted test. That test (a "focused `Sim::advance` regression") steps the simulation forward with `Sim::advance` and checks one behaviour. It checked that the postcard arrives and that it is kept when the recipient is away.
- No broad replay of the whole simulation has passed yet.

### The desktop demo

- The desktop demo is an older build, not a copy that follows main.
- That build is commit `7bff1e2`.

### Preview

- **Zoom stutter.** The recorded check reproduced stutter when zooming. It happens while the game is paused and while it runs.
- **Slow frames.** The road mesh was rebuilt many times in a row. During that, 21 of 141 sampled frames took more than 100 ms.
- **Unverified fix.** A performance fix exists, but nobody has verified it.
- **Bay Quay.** Houses still clip into the quay. This is still tracked here.
- **Water seam.** A rectangular seam shows in the water. This is also still tracked here.
- **Foundation blend.** The experimental foundation blend is not merged.
- **More reading.** See the [visual guide](docs/VISUAL.md) and the [quay comparison](docs/visual/preview-shore/harbor-after.png).

### Suspected ecology bug (unverified, found by reading the code, Dec 18)

Nobody has run this. It needs a run to confirm.

**What seems to be wrong.** Fish and shellfish look too scarce all winter. That makes harvests small and makes residents less keen on outdoor work.

**Why it seems to happen.**

1. `Ecology::abundance` (`crates/sim_core/src/ecology.rs:44`) measures how full the sea and shore are. It divides the fish and shellfish count by 1400.
2. The real winter carrying capacity (the most the island holds in that season) is 300+400, not 1400.
3. On the first day, the stocks are seeded at 3/4 of that capacity.
4. So abundance comes out at about 37%. The code clamps it up to 40.
5. That holds from day 1 until spring.
6. It also stays under 70 for roughly half the year.

**What follows from it.**

- Every edible harvest yields only 40–50% of its normal amount. The pointer is `crates/sim_core/src/production.rs:642`.
- The `Restraint` bias (`crates/sim_core/src/decide.rs:1470`) makes outdoor work less attractive when stocks are low. At the 40 floor it applies its full −14 to outdoor work, all winter.
- This could break the hunger limits checked in the seed-42 `month` and `island_roster` tests.

**Warning: do not re-baseline around it.** To "re-baseline" a test is to change its expected values so that it passes with the new results. Do not update the expected values in the seed-42 `month` and `island_roster` tests to match the lower numbers this suspected bug causes. Confirm the bug first.

## Testing and planning

- Avoid duplicate broad tests. Run `integration` once over several landings, not after each one.
- [docs/BUILD.md](docs/BUILD.md) describes the checks a change must pass.
- Use the Runner’s Programs tab for live priorities. See [planning and Programs](ROADMAP.md) for the distinction between live work and historical ideas.
- [docs/README.md](docs/README.md) links to the reference for each subsystem.

## Older handoff notes

An earlier HANDOFF.md is kept in Git, at commit `c6bfd4b`. To read it, run `git show c6bfd4b:HANDOFF.md`.
