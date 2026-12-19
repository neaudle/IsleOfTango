# Runner and cross-queue work

[Requested feature index](README.md) · Program IDs below match the live Runner.

## Gather useful references while the game grows

Program: `gather-private-references`. Small source-backed packs reach the private Refs checkout without exposing its contents.

- Give reference-gathering jobs a safe handoff into private Refs (`refs-open-research-handoff`).
- Gather useful real island-life and infrastructure references (`refs-research-island-life`); depends on `refs-open-research-handoff`.
- Gather visual references for one live game or asset program (`refs-research-visual-world`); depends on `refs-open-research-handoff`.

## Prioritize work that unlocks other work

Program: `runner-prioritize-enabling-work`. Real foundations move earlier and worker-raised structural requests stay tracked through delivery.

- Schedule structural work by the jobs it unlocks (`priority-choose-what-actually-unblocks`); depends on `programs-overview-editable-tab`.
- Make priority and critical-path reasons visible and editable (`priority-programs-show-and-edit-order`); depends on `priority-choose-what-actually-unblocks`.
- Close out every implementation with structural feedback and follow-up (`priority-workers-file-structural-requests`); depends on `programs-overview-editable-tab`.

## Give agents less text and better starting points

Program: `runner-smaller-useful-context`. Smaller task context measurably lowers cost and navigation without causing rework or hiding important constraints.

- Send lean starting context and fetch detail only when needed (`context-runner-compact-layered-job-packets`); depends on `audit-lean-worker-start`, `audit-short-review-handoff`.
- Check that smaller context actually improves first-pass work (`context-runner-compare-job-context-cost`); depends on `context-runner-compact-layered-job-packets`.

## Standalone requested work

- Add an editable Programs overview across all queues (`programs-overview-editable-tab`).
- Share model quota fairly across asset creation, integration, gameplay and Runner work (`quota-aware-workload-balance`).
