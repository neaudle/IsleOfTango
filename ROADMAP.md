# Roadmap

The [master wishlist](docs/WANTED.md) holds the checklist. The milestones below describe what an observer should be able to see. Work can span several milestones. The [two-village baseline](PROGRESS.md) already exercises parts of each. See the [handoff](HANDOFF.md) for the active build.

## Current priority

Follow individual choices, mutual aid and changes of routine across weeks. Evaluate sample chronicles for repetition and unexplained consequences. Prioritize physical work below where it changes those stories.

Tools now support authored components with wear-triggered faults; extend this to independently stateful, repairable parts and other objects when their lifecycle is modeled.

## Supporting investigations

1. Connect regional travel estimates to actual trips. Trace a worker from a permitted door to a harvest site and back, including elapsed time and cargo.
2. Account for food consistently from harvest through serving and consumption. Current service harvests still add servings directly and daily supply resets stock.
3. Measure larger rosters with realistic beds, rooms and services. Keep one simulation model unless profiling demonstrates a specific bottleneck. Synthetic capacity scaling does not establish island-wide fidelity.
4. Investigate crossings, local grades, alternate routes and encounters at junctions.
5. Bound hunger at year scale in the doctor. Give particular attention to morning trips from homes far from counters. The packed-meal route estimate regressed across two annual seeds. Matching the bedtime score boost for counter meals reduced checks in both. See [progress](PROGRESS.md).
6. Shorten the slowest tests that set the floor of `verify.py smoke` (the season-long errands scenario and the sim_doctor week evaluations) once it is decided what each must prove; see the remaining bottlenecks in [docs/BUILD.md](docs/BUILD.md).

## Milestones

| Milestone | Observable outcome | Wishlist areas |
| --- | --- | --- |
| M1 — A believable island | Convincing terrain, coastline, weather, and a recognizable village | [Geography and terrain](docs/WANTED.md#area-1) · [Weather and climate](docs/WANTED.md#area-2) · [Ecology](docs/WANTED.md#area-3) · [Settlement generation](docs/WANTED.md#area-4) · [Buildings and interiors](docs/WANTED.md#area-5) |
| M2 — Physical inhabitants | Characters move through buildings, manipulate objects, and perform ordinary activities | [Physical objects and materials](docs/WANTED.md#area-6) · [Inventory and containment](docs/WANTED.md#area-7) · [Character embodiment](docs/WANTED.md#area-8) · [Physical interactions](docs/WANTED.md#area-9) |
| M3 — Daily life | Characters cook, work, socialize, sleep, clean, and pursue hobbies | [Domestic life](docs/WANTED.md#area-15) · [Skills, hobbies, and personal projects](docs/WANTED.md#area-16) · [Food systems](docs/WANTED.md#area-18) · [Occupations and workplaces](docs/WANTED.md#area-20) |
| M4 — Material society | Goods are produced, transported, consumed, maintained, and exchanged | [Crafting and manufacturing](docs/WANTED.md#area-17) · [Economy and commerce](docs/WANTED.md#area-19) · [Transportation and logistics](docs/WANTED.md#area-21) |
| M5 — Individual lives | Characters develop skills, memories, relationships, possessions, and personal projects | [Character cognition and decision-making](docs/WANTED.md#area-10) · [Memory and knowledge](docs/WANTED.md#area-11) · [Emotions and psychology](docs/WANTED.md#area-12) · [Relationships and social behavior](docs/WANTED.md#area-13) · [Communication and information](docs/WANTED.md#area-14) |
| M6 — Interdependent village | Weather, infrastructure, economics, and social behavior meaningfully affect one another | [Utilities and infrastructure](docs/WANTED.md#area-22) · [Healthcare and emergency services](docs/WANTED.md#area-23) · [Governance and institutions](docs/WANTED.md#area-24) |
| M7 — Living history | The village changes over months and years, accumulating its own culture and history | [Culture and community](docs/WANTED.md#area-25) · [History and persistent world development](docs/WANTED.md#area-27) · [Emergent storytelling](docs/WANTED.md#area-28) |
| M8 — Archipelago | Multiple communities interact through transportation, commerce, culture, and governance | [Terminal Tango-specific systems](docs/WANTED.md#area-26) · [Transportation and logistics](docs/WANTED.md#area-21) |

Across all milestones, improve [Visualization and rendering](docs/WANTED.md#area-29), [Observer interface](docs/WANTED.md#area-30), [Audio and ambience](docs/WANTED.md#area-31), [Optional player interaction](docs/WANTED.md#area-32), [Simulation experimentation](docs/WANTED.md#area-33), [Simulation architecture and performance](docs/WANTED.md#area-34), [Content creation and extensibility](docs/WANTED.md#area-35), [Autonomous development infrastructure](docs/WANTED.md#area-36).

## Implementation sequence

1. Keep the v2 keyed settlement references, migration coverage, third-settlement fixture and resumed replay checks. Compare the 15-person fixture and the 74-resident villages before scaling.
2. Extend door, stair, seat, bed and access rules to workstations. Keep ferry capacity, weather, marine exposure and catchment constraints consistent with local surveys.
3. Extend bounded stores, local harvests and workshop recipes to physical procurement as material demand becomes clear. Measure shortages over a month and year.
4. Replace global stock preferences with observations. Extend private counter retries, competing reports and renewable favors to communication permissions and individual ambitions.
5. Deepen occupational requirements, maintenance and product use. Explore consent-based remote presence while keeping strategic powers outside everyday control.
6. Expand regional population and transport in measured increments. Profile before enabling parallel work by default. Keep the simulation independent of the viewer.

## Milestone review

Build, run the tests and observe normal and unusual conditions. Record sources in the [research ledger](docs/RESEARCH.md), evidence in [progress](PROGRESS.md) and the next investigation in the [handoff](HANDOFF.md).

Economy first slice in progress: provisional wages, personal currency and peer exchange of spare carried meals. Measure participation and incentives; extend ownership, pricing, funding and actual market opportunities before treating it as a complete economy.

The Kettle Reach workshop now has a narrow route for individual worn tools through inspection and repair. Extend workplace chains where real inputs, capacity and observable consequences can be maintained.
