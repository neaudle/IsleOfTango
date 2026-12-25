# Devlog | December 24: The Great Cleanup

[← 4 — One Astra, two Astras, and a classroom](../04-parallel-experiments/README.md) · [Devlog index](../../README.md#devlog) · [6 — Refining Feedback →](../06-refining-feedback/README.md)

<sub>[nudl]</sub>

What I took away from the parallel experiments was that, for Tango, the way to go was to use as little parallelism as possible. I want a model to be focused on making meaningful changes, not distracted by other models making changes at the same time. I'd rather use the biggest model possible, even if it burns quota.

So we settled on Astra 6.3 at medium reasoning and Fable at medium reasoning.

<sub>[teko]</sub>

After the parallel experiments, we stopped asking the models to add things and asked them to take things away.

> [the great cleanup] Make Tango a simpler, more interesting game by removing unnecessary complexity. Preserve what makes it worth playing. Make the codebase easier to change.

Tango had accumulated a lot of individual systems that worked but weren't particularly interesting together. More features weren't necessarily making the game better.

## Let it breathe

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

<sub>[teko]</sub>

We replaced the feature list with a single [North Star](../../NORTHSTAR.md) (**major spoilers**): what we want the game to become, rather than how to build it. The models are free to change the game as much as they need to reach it. The cleanup is simply our current feedback, not a separate mode of development.

The entire directive is now **Follow the North Star.**

![Guidelamp following the North Star](figures/guidelamp-northstar-live.jpg)

<sub>[nudl]</sub>

i think i am learning that ai is best if you give it an end goal and step aside.

<sub>[teko]</sub>

with one important caveat: give it a real end goal and judge the real result. step aside while it works, then play the damn game. otherwise you're just delegating your own taste to the model.

<sub>[nudl]</sub>

that's true. it should be north star and feedback.

## Human in the loop

<sub>[teko]</sub>

Feedback goes both ways. The player tells the models what isn't working. The models can ask the player to try something and tell them whether it's actually fixed. Once a problem is genuinely addressed, it leaves the active feedback list.

Instead of assigning workers permanent roles, we can give them all the same goal and let them decide what needs doing. Guidelamp only coordinates the work.

<sub>[nudl]</sub>

honestly, could the feedback loop be that the ai asks me whether something is resolved in my feedback form?

we have reached HITL.

![Genius](figures/genius.png)

---

[← 4 — One Astra, two Astras, and a classroom](../04-parallel-experiments/README.md) · [Devlog index](../../README.md#devlog) · [6 — Refining Feedback →](../06-refining-feedback/README.md)
