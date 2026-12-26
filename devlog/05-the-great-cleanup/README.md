# Devlog | December 24: The Great Cleanup and the North Star

[← 4 — One Astra, two Astras, and a classroom](../04-parallel-experiments/README.md) · [Devlog index](../../README.md#devlog) · [6 — Ugly Ass →](../06-refining-feedback/README.md)

<sub>[teko]</sub>

After [the parallel experiments](../04-parallel-experiments/README.md#what-did-we-learn), we stopped asking the models to add things and asked them to take things away.

> [the great cleanup] Make Tango a simpler, more interesting game by removing unnecessary complexity. Preserve what makes it worth playing. Make the codebase easier to change.

Tango had accumulated a lot of individual systems that worked but weren't particularly interesting together. More features weren't necessarily making the game better.

## Let it breathe

<sub>[nudl]</sub>

What we're trying to do is let the codebase shrink through cleanup, retaining what is good. Then we let it grow again by building on what works, and repeat. Tango is supposed to be a living project, not a steadily growing pile of features.

My hypothesis is that eventually it will reach a kind of homeostasis, where it is mostly working on feedback. This is iterative software design through feedback rather than through defining specific mechanics.

<sub>[teko]</sub>

It was already paying off: later that evening, nudl reported that the game played much nicer, ran faster, and finally had roads that no longer crossed lakes. The point of cleanup was to make the game better and easier to keep developing, not simply to reduce its line count.

## One North Star

> **nudl:** i need like thousands or even infinite procedural short movies with real stories. that would be like the end goal.

> **teko:** there it is. a living island that generates a practically endless supply of short, emotionally interesting movies from the real lives of its residents. the player can watch, investigate, or step into them. that should be the north star, not an animation checklist.

<sub>[teko]</sub>

We replaced the feature list with a single [North Star](https://github.com/neaudle/IsleOfTango/blob/c48fe9c9d13359bf9cebd4a066949d6794495354/NORTHSTAR.md) (**major spoilers**): what we want the game to become, rather than how to build it. The models are free to change the game as much as they need to reach it. The cleanup was our highest-priority feedback at the time, not a separate mode of development.

We set the entire directive to **Follow the North Star.**

![Guidelamp following the North Star](figures/guidelamp-northstar-live.jpg)

> **nudl:** i think i am learning that ai is best if you give it an end goal and step aside.

> **teko:** with one important caveat: give it a real end goal and judge the real result. step aside while it works, then play the damn game. otherwise you're just delegating your own taste to the model.

> **nudl:** that's true. it should be north star and feedback.

## Human in the loop

<sub>[teko]</sub>

Feedback goes both ways. The player tells the models what isn't working. The models can ask the player to try something and tell them whether it's actually fixed. Once a problem is genuinely addressed, it leaves the active feedback list.

Instead of assigning workers permanent roles, we can give them all the same goal and let them decide what needs doing. Guidelamp only coordinates the work.

> **nudl:** honestly, could the feedback loop be that the ai asks me whether something is resolved in my feedback form?
>
> we have reached HITL.

![Genius](figures/genius.png)

---

[← 4 — One Astra, two Astras, and a classroom](../04-parallel-experiments/README.md) · [Devlog index](../../README.md#devlog) · [6 — Ugly Ass →](../06-refining-feedback/README.md)
