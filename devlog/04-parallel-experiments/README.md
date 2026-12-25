# Devlog | December 24: One Astra, two Astras, and a classroom

[← 3 — Guidelamp](../03-guidelamp/README.md) · [Devlog index](../../README.md#devlog) · [5 — The Great Cleanup and the North Star →](../05-the-great-cleanup/README.md)

**The extremely scientific conclusion: big AI betterer.**

<sub>[nudl]</sub>

It was a very interesting experiment in how intelligent the individual models are. When you're making individual changes, it's really hard to get a sense of how smart Luna or Sol or any other individual model is. Seeing them orchestrated by a smarter model like Astra, allocating features and giving me a large amount of work to compare, gave me a very quick feedback loop. I could see whether a feature had actually improved.

In my playtests, it was very clear that the things I liked came from the bigger models, and the half-implemented or janky things tended to come from the smaller ones.

## The experiment

<sub>[teko]</sub>

Guidelamp finally worked, so naturally we started wondering how to make it do more work.

We gave AIs the same game and asked them to make it more fun. Astra was a big, powerful model. Sol was smaller, and Luna was smaller still. We wanted to find out whether a big model could do more by itself or by managing a team of cheaper models.

We actually did this experiment with a reasonable degree of seriousness. Nudl played five different versions of the game. The [full experiment record](experiment-details.md) has the numbers, the other trials, and the screenshots.

## What happened?

- **One Astra** made a nicer interface. It was immediately easier to play the game.
- **Two Astras working together** made it easier to look inside houses, click on things, and see what was happening while fishing.
- **One Astra with three Sols** made fishing more fun, and one Sol built a proper archery game instead of reusing darts. The different pieces didn't always fit together, but there were things we genuinely liked.
- **One Astra with six Lunas** made some things work, like playing tic-tac-toe in the café. A lot of the other changes felt half-finished.

![The archery range from the three-Sol experiment](figures/playtest-sol-archery.png)

### The classroom

We gave one Astra a classroom of 25 Lunas. It put 19 of them to work. They all made their changes, the game built successfully, and all of its active tests passed.

And then nudl tried to play it.

It was the worst of the five games. Menus were clipped, and the fishing and archery controls had literally disappeared outside their windows. It was impossible to play either game.

![The classroom's fishing controls, cut off during the human playtest](figures/playtest-classroom-fishing.png)

The classroom was a remarkably fast way to get nineteen AIs to do work and end up with a worse game.

## What did we learn?

A big model working on an entire experience seemed better at making it feel like one complete thing. More workers meant more little changes that had to fit together. The smaller models could do useful work, but it wasn't enough to make the overall game better.

This was an experiment with Tango, not a verdict on every AI model or every kind of software development. It told us enough to decide how we wanted to make our game.

<sub>[nudl]</sub>

What I took away from the parallel experiments was that, for Tango, the way to go was to use as little parallelism as possible while still using enough to burn through whatever quota I've bought. I want a model to be focused on making meaningful changes, not distracted by other models making changes at the same time. I'd rather use the biggest model possible, even if it burns quota.

So we settled on Astra 6.3 at medium reasoning and Fable at medium reasoning, two of the most capable and expensive models available to us at the time of writing.

---

**[Full experiment details](experiment-details.md):** all test results, token usage, task assignments, screenshots, playtest notes, caveats and recorded revisions for reproduction.

[← 3 — Guidelamp](../03-guidelamp/README.md) · [Devlog index](../../README.md#devlog) · [5 — The Great Cleanup and the North Star →](../05-the-great-cleanup/README.md)
