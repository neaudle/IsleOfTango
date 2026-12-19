# Testing changes

This guide is editable. [CORE_RULES.md](../CORE_RULES.md) holds the limits on routine testing; this page explains how to choose a useful check.

> Prove the behavior you changed with the smallest reliable check that can catch it breaking. For simulation changes, use a reproducible setup and assert an observable outcome; for visual changes, inspect the actual scene in a running game. Never weaken a check just to make it pass. Say what you verified and what you didn’t.

## Prove what someone can observe

- **Simulation:** Reuse an existing fixture or builder. Set the seed and starting time, drive the changed behavior, and check the outcome. For a bug, include a control that shouldn’t change. For example: when a spare part is in stock, the courier delivers it and the depot loses one part; without a spare, the courier waits. Check the result, not which helper ran.
- **Visuals:** Inspect the real preview at normal play zoom. Record the seed, simulation time, and camera so someone else can see it. Match those settings in a before-and-after pair. A successful build or standalone asset render doesn’t show how the result looks in the game.

## Keep the checks focused

- Use one focused gate per unchanged candidate; reuse valid results at review. A static check catches formatting and compile errors, not behavior. For a named regression, run `python3 scripts/verify.py unit -p sim_core FILTER` and confirm it actually ran a test.
- If a test fails, narrow the case or change a relevant input to isolate the cause, then verify the fix. Repeat identical inputs only once to confirm a documented transient failure. Report a flaky result as flaky. Aim for a ten-second routine unit test and stay below thirty seconds on a warm build. Give features that genuinely depend on long periods or restructuring a separate proof with an explicit time limit; run it at the milestone, not after every edit; don’t add a recurring full-season test when a short boundary check catches the regression.
- Run routine integration on the combined main snapshot after six landings, or after two hours if there is a partial batch. Don’t run `full` as a per-job or per-landing check. For a concrete shared-contract or release risk the focused gate cannot cover, state the exception and run the smallest targeted check that answers it. See [verification tiers](BUILD.md#verification-tiers) and [integration batching](BUILD.md#integration-batching).

A focused check compiles only its selected package. A build or machine-wide slot wait that hits its limit is a reported failure, not a reason to immediately run the same command again.

In the handoff, name the check or scene, its result, and what you didn’t verify.
