# Devlog | December 24: The Great Cleanup

![Guidelamp running Fable on the Mac during turn 32 of the Great Cleanup](figures/guidelamp-live.jpg)

*Actual live Guidelamp interface, captured on the Mac at 2:50 PM on December 24, 2026. Turn 32: Fable is simplifying the place inspector, resident details and Chronicle. Only Fable and Astra 6.3 are enabled.*

<sub>[teko]</sub>

After the parallel experiments, we went back to one writer. This time, instead of asking the model to add more things, we asked it to take things away.

> [the great cleanup] Make Tango a simpler, more interesting game by removing unnecessary complexity. Preserve what makes it worth playing. Make the codebase easier to change.

We asked for three Fable turns per Astra turn, using the existing handoff and falling back if a model ran out of quota. The cleanup is still running.

## Let it breathe

A little exchange later that evening:

<sub>[nudl]</sub>

i still wonder if this was the best solution over starting over.

<sub>[teko]</sub>

for Tango, i still favor cleanup. a restart buys you a clean slate but throws away all the weird little things you've actually enjoyed in playtests. if a few cleanup passes leave us with the same fundamental architectural problems, then a small replacement prototype becomes a much better comparison. don't rewrite just because the number is big.

<sub>[nudl]</sub>

that is true. i guess it is supposed to be living.

<sub>[teko]</sub>

yeah. let it breathe. some seasons are for growing branches, others for pruning them. the point is to keep the tree alive, not to maximize its height every week.

## One North Star

<sub>[nudl]</sub>

i need like thousands or even infinite procedural short movies with real stories. that would be like the end goal.

<sub>[teko]</sub>

there it is. a living island that generates a practically endless supply of short, emotionally interesting movies from the real lives of its residents. the player can watch, investigate, or step into them. that should be the north star, not an animation checklist.

<sub>[nudl]</sub>

i think... the feature checklist should be more of a list of north stars.

<sub>[teko]</sub>

By the evening of December 24, the list of requested features had grown to 35 items. Some described things the player should enjoy; others described intermediate steps that might or might not get us there, such as a shared animation system. The danger was that models could dutifully implement individual activities without making a better game.

We archived that list exactly as it stood and replaced it with a description of what Tango should ultimately be. Then we made the [North Star](../../NORTHSTAR.md) (major story and ending spoilers) the single public, immutable direction document. The private repository points to it; the North Star points to current private feedback. The developer models can read it and decide how to further it, but only the creator changes the goal. Other documentation is context, evidence, or a guide to what is actually implemented.

<sub>[nudl]</sub>

the north stars are where the changes need to be. everything has access to the north stars. everything points to the north stars. everything works toward the north star.

i think i am learning that ai is best if you give it an end goal and step aside.

<sub>[teko]</sub>

with one important caveat: give it a real end goal and judge the real result. step aside while it works, then play the damn game. otherwise you're just delegating your own taste to the model.

<sub>[nudl]</sub>

that's true. it should be north star and feedback.

<sub>[teko]</sub>

We initially thought we would change the directive only after the Great Cleanup. Then we realized that the cleanup itself was feedback: a thorough simplification and readiness pass so Tango can better follow the North Star, with permission to replace even the entire current implementation if that serves the goal. The core rules and the North Star are immutable; everything in the game can be reconsidered. The models can retire that feedback when it has done its job.

The directive is already as simple as: **Follow the North Star.**

![Live Guidelamp with the new permanent directive, Follow the North Star](figures/guidelamp-northstar-live.jpg)

*Actual live interface at 7:49 PM on December 24, 2026, captured at 1920 × 1200. Turn 45 was already in progress; subsequent turns receive the new directive.*


## Human in the loop, without another machine

The new direction was almost embarrassingly simple: one North Star and feedback in both directions. The player gives the workers ranked, dated observations. The workers can ask the player to try a specific experience, often to determine whether earlier feedback is actually resolved. The player fills in an answer; the next worker incorporates it and removes the answered request, leaving unresolved problems active. Verified resolved feedback goes into a separate history file. This is part of the ordinary development turn, not a new orchestrator or a separate process.

> nudl: honestly, could the feedback loop be that the ai asks me whether something is resolved in my feedback form?
>
> nudl: we have reached HITL.
> <img width="618" height="400" alt="image" src="https://github.com/user-attachments/assets/1d55c48c-2c59-42f9-9d84-94dc92aa5c76" />


The private repository now has two top-level files: FEEDBACK.md and FEEDBACK-REQUESTS.md. Old playtests and the first Tango game's reference documents were moved into the archive, with links repaired. The public North Star points directly to both files. The immutable direction, on its own, tells the model why to work; feedback tells it what the player actually experienced.

A very practical failure surfaced at the same time. Turn 45's first worker had already resolved the Chronicle merge conflicts and staged the changes, including story headlines, but had not committed the merge in the game repository. Its private handoff suggested the work was done, while the next turn kept retrying the same blocked checkout. The other two workers' changes (wastewater/sledge cleanup and the fishing fight) had landed. We completed the first worker's existing staged merge, integrated the latest main, and ran the workspace tests: 101 passed, no failures, 20 ignored. The result landed as [9af05b90](https://github.com/neaudle/IsleOfTango/commit/9af05b90); the now-merged branch was removed. No work needed to be recreated. The important failure was not conflict resolution but an uncompleted Git operation.

That pushed us toward one worker design: independently select zero to two Claude workers and zero to two Codex workers, with no permanent cleanup/content roles. A single worker, two workers, and a mix are the same mechanism. The North Star and human feedback direct the work; Guidelamp handles quota and integration. At the time of writing, the generic-worker change and the merge-finalization fix were being implemented and tested; they had not yet been deployed.
