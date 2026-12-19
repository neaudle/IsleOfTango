# Enabling architecture and performance

[Requested feature index](README.md) · Program IDs below match the live Runner.

## One causal history for Game and Preview

Program: `game-shared-cause-history`. A real event chain survives save/load and can be followed from any view.

- Unify causal event links and history lookup (`foundation-causal-links-one-history`).
- Prove a shared cause chain in the main Preview (`foundation-cause-outage-slice`); depends on `foundation-causal-links-one-history`.

## Stable identities and custody

Program: `game-stable-resident-object-identities`. People and equipment remain themselves across transfers, changes and save/load.

- Make resident IDs survive roster changes (`foundation-identity-resident-lifecycle`).
- Make portable identity and custody one source of truth (`foundation-identity-object-custody`).

## Shared reservations and handoffs

Program: `game-resource-reservations-and-handoffs`. One actor holds a scarce resource at a time and claims release predictably.

- Make reservations and handoffs a shared Game primitive (`foundation-shared-reserve-transfer-release`); depends on `foundation-identity-object-custody`.
- Give place and service availability a shared honest reason (`foundation-shared-service-availability`); depends on `foundation-one-world-access-query`.

## Shared access and RTS-style movement

Program: `game-one-access-and-rts-movement`. People route freely over usable space, pass crowds and recover honestly from closure.

- Make one access answer for a resident, route and Preview (`foundation-one-world-access-query`).
- Make long-route planning fast and cheap to replan (`movement-rts-route-cache-and-budgets`); depends on `foundation-one-world-access-query`.
- Let crowds yield, go around and recover without getting stuck (`movement-rts-local-avoidance-recovery`); depends on `foundation-one-world-access-query`.

## Scenarios people can repeat and compare

Program: `game-reusable-scenario-fixtures`. Use the real simulation to compare a small intervention without rewriting a bespoke test.

- Define one small reusable Game scenario format (`foundation-scenarios-versioned-small-controls`).
- Open a paired scenario from Preview or CLI (`scenario-preview-open-and-compare`); depends on `foundation-scenarios-versioned-small-controls`.

## Maintainable Game source and smaller reading scope

Program: `game-friendly-source-boundaries`. Real module boundaries and useful local entrypoints reduce the code humans and agents have to read.

- Restructure a tangled feature boundary, not just the files (`maintain-one-vertical-feature-boundary`).
- Make the Game source navigable from a short task brief (`context-game-local-maps-and-examples`); depends on `maintain-one-vertical-feature-boundary`.

## Smooth Preview and scalable simulation

Program: `performance-measured-preview-and-sim`. Fewer frame spikes and better proven throughput without changing the simulation.

- Measure real Preview frame time and stutters (`perf-preview-repeatable-frame-baseline`).
- Remove the worst measured Preview stutters (`perf-preview-fix-the-worst-frame-spikes`); depends on `perf-preview-repeatable-frame-baseline`.
- Tune multithreading only where it speeds up the sim (`perf-sim-measured-safe-parallelism`).
