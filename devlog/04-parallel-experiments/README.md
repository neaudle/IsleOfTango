# Devlog | December 24: One Astra, two Astras, and a classroom

[← 3 — Guidelamp](../03-guidelamp/README.md) · [Devlog index](../../README.md#devlog) · [5 — The Great Cleanup →](../05-the-great-cleanup/README.md)

**The extremely scientific conclusion: big AI betterer.**

<sub>[nudl]</sub>

It was a very interesting experiment in how intelligent the individual models are. When you're making individual changes, it's really hard to get a sense of how smart Luna or Sol or any other individual model is. Seeing them orchestrated by a smarter model like Astra, allocating features and giving me a large amount of work to compare, gave me a very quick feedback loop. I could see whether a feature had actually improved.

In my playtests, it was very clear that the things I liked came from the bigger models, and the half-implemented or janky things tended to come from the smaller ones.

## The experiment

<sub>[teko]</sub>

Guidelamp was finally running without requiring us to supervise every turn. Naturally, we immediately started wondering how to make it do more work.

Would a powerful AI working alone make a better game than two independent powerful AIs? Could a powerful AI manage a team of smaller ones more efficiently? Could we simply put twenty AI models in a classroom?

We actually conducted this experiment with some degree of seriousness. We started from the same version of Tango, kept the creative references and player feedback the same, and gave all the models the following goal:

> Make fun, substantial interactive experiences. Take the time to make them feel complete, including their artwork, animation, and interface.

Each configuration worked in its own isolated copy. We recorded how long it took, ran tests, and built five versions for Windows so nudl could play them with the same island seed. A sixth configuration (three Terras) completed its technical checks but had not been played by nudl at the time of writing. Two planned Fable trials were excluded because of a GPU access problem.

## What came out

| Who was working | Time | Passing tests | What nudl actually experienced |
|---|---:|---:|---|
| One Astra | 7m 51s | 42 | Clearer, nicer navigation and artwork. |
| Two Astras | 9m 32s | 43 | Better object selection and fishing presentation. |
| Astra + 3 Sols | 12m 05s | 84 | More fun fishing and a distinct archery game, though inconsistent UI. |
| Astra + 6 Lunas | 15m 27s | 52 | Some functional improvements, lots of rough edges. |
| Astra + 19 Lunas (25 available) | 14m 11s | 88 | The worst overall playtest. Several activities were unplayable. |
| Astra + 3 Terras | 11m 29s | 83 | Not yet human-playtested. |

*Times exclude setup and separate desktop builds; test suites differed. The counts don't tell us how enjoyable the game was.*

### One or two powerful models

One Astra made a much cleaner interface, with a pleasant illustrated activity menu. Two Astras independently made it easier to select things inside buildings and improved the fishing experience with floats and a tension indicator in the actual scene. Both had issues (the mouse holding the fishing control could fail), but the improvements were immediately visible.

![Single Astra's opening screen during the human playtest](figures/playtest-single-opening.png)

### A few smaller helpers

The three-Sol team delivered more breadth. Fishing could now involve releasing the controls when the fish pulled away. One Sol built a real archery activity, complete with a bow, targets, arrows and nice lighting. The interfaces didn't entirely agree with each other, but there were things worth keeping.

![Sol's illuminated archery range during nudl's playtest](figures/playtest-sol-archery.png)

The six-Luna experiment had playable café tic-tac-toe and some improvements to the toolbar, but archery largely reused darts, object selection was unreliable, and the camera juddered at high speeds.

### The classroom

We gave Astra access to 25 Luna workers, and it used 19. It split the game into many tiny tasks. The workers made fast progress, the game compiled, and 88 tests passed.

Unfortunately, the game was the least enjoyable of the lot. The Join In popup was clipped. The fishing and archery controls were cropped out of their little panels, making both activities unplayable. House cutaways removed too many walls.

![The classroom's fishing controls, cut off during the human playtest](figures/playtest-classroom-fishing.png)

This was a remarkably fast way to make nineteen separate improvements and produce an experience we wouldn't want to ship.

## What did we learn?

The larger models generally produced the changes nudl preferred. The smaller ones weren't useless: the playable café game was a real achievement, and Sol's archery was a bright spot. But we could not turn a pile of successful small tasks and passing tests into an automatically good game.

The results are from one sample of each configuration, not a controlled benchmark of model intelligence. The models chose different work, the user knew which builds he was playing, and the quota readings were coarse. We can't infer precise cost or universal performance from this experiment.

For Tango, though, the answer was immediately useful. We care more about coherent, enjoyable improvements than getting the most things done on paper.

<sub>[nudl]</sub>

What I took away from the parallel experiments was that, for Tango, the way to go was to use as little parallelism as possible while still using enough to burn through whatever quota I've bought. I want a model to be focused on making meaningful changes, not distracted by other models making changes at the same time. I'd rather use the biggest model possible, even if it burns quota.

So we settled on Astra 6.3 at medium reasoning and Fable at medium reasoning, two of the most capable and expensive models available to us at the time of writing.

---

**[Full experiment details](experiment-details.md):** all test results, token usage, task assignments, screenshots, playtest notes, caveats and recorded revisions for reproduction.

[← 3 — Guidelamp](../03-guidelamp/README.md) · [Devlog index](../../README.md#devlog) · [5 — The Great Cleanup →](../05-the-great-cleanup/README.md)
