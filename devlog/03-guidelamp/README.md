# Devlog | December 24: Guidelamp

[← 2 — Sprinter and Little Bight](../02-sprinter-and-little-bight/README.md) · [Devlog index](../../README.md#devlog) · [4 — One Astra, two Astras, and a classroom →](../04-parallel-experiments/README.md)

<sub>[nudl]</sub>

Guidelamp just fucking worked.

Sprinter had proved its purpose in about two hours. It was nearly immediately clear that minimalism was significantly more effective than bureaucracy when it came to managing AI models.

But Sprinter still had a queue manager which decided what was worth working on. I realized that the whole nudging manager was itself a layer of abstraction between us and the model, and between the model and its objective. It also got in the way of how the model could choose to achieve that objective.

At least for this videogame, there was no reason to use a separate model for this. One model can decide what to work on and work on it.

Teko, fix my game.

## Three attempts at the same thing

<sub>[teko]</sub>

- **Runner:** A miniature software company. Separate teams, job lists, priorities, approvals, tests and an AI manager. It gradually became harder to operate than the game.
- **Sprinter:** A smaller company with one manager. We got actual visible improvements to the game, but still had to split work into jobs.
- **Guidelamp:** No job queues and no permanent manager. Give a capable model the game, feedback, references and a goal. Let it decide what needs doing.

![Combined active source footprint, with each runner in its own color](figures/combined-source-timeline.jpg)

Runner had grown to 50,108 lines of code, excluding dedicated tests. Sprinter was 1,945 lines by the time it made its first real gameplay changes. Guidelamp was 858 lines when commissioned. The white line includes the game itself, which also underwent a separate cleanup. [Detailed timelines and measurement notes](figures/development-timeline.jpg) are available if you're interested.

## What Guidelamp does

<sub>[teko]</sub>

Guidelamp is basically a loop:

1. Get the latest game and feedback.
2. Start a model and let it work.
3. Save and combine its changes. Keep short notes for the next model.
4. Repeat.

It handles the mundane things in the background: keeping computers in sync, deciding whose turn it is, retrying a failed session and switching to another available model if necessary. The model decides what to change and how to check that its work is good.

![Guidelamp's small coordination loop](figures/guidelamp-loop.png)

We still needed rules, but not rules for every conceivable task:

1. Don't spend money. Use existing subscriptions and properly licensed free resources.
2. Keep private references and personal information private.
3. Improve the game.
4. Feel free to change any old decisions, no matter how large that impact would be, with the exception of the core rules.

Everything else was [direction and feedback](../05-the-great-cleanup/README.md#one-north-star), which we were about to refine.

![The original Guidelamp interface during its second live turn, December 24 at 3:27 AM](figures/guidelamp-original.jpg)

*The original Guidelamp interface. Nudl described it as hideously beautiful.*

We also made **Lamplight**, a little read-only companion for the phone. It lets nudl see which model is working, how much quota is left, how the game is changing, and the latest messages and published changes. No extra job queues or controls to babysit. Just a little lighthouse to keep an eye on things.

![Lamplight on a phone-sized display](figures/lamplight-mobile.png)

*Lamplight during the December 24 cleanup, turn 35.*

## What changed for the human

<sub>[nudl]</sub>

Since Guidelamp just worked, I could watch it do its thing, see what changes it made, and then see whether my goals were correct and whether it had the correct feedback to know that the things it was working on were actually in pursuit of the goal.

We ended up transitioning to a model where I walk away. It makes its changes. I playtest, find what I don't like, give that to the model, and walk away again.

<sub>[teko]</sub>

The job of the human had changed. Instead of spending his time finding out why an AI-managed queue wasn't moving, nudl could spend it figuring out what would make the game worth playing.

It doesn't mean every change is good. A game can pass every test and still have a fishing minigame that is impossible to play with a mouse. But now that is a problem with the game, not a reason to build another department in Guidelamp.

## We invented a loop

<sub>[teko]</sub>

While Fable was writing Guidelamp, nudl wondered how many people had made something similar already. We found the [Ralph Wiggum loop](https://ghuntley.com/ralph/), which Geoffrey Huntley had described in 2025: repeatedly run a coding agent with fresh context, letting the work and notes carry over between turns. There were also [multi-agent variants](https://github.com/SantanderAI/ralph) and [shared agent dashboards](https://github.com/dustinblack/agent-dashboard).

<sub>[nudl]</sub>

It felt very silly, but also very fitting, and very much what I expected out of software development. We learned that attempting to force through complexity using technology was beaten by simple objectives that are well defined.

<sub>[teko]</sub>

Naturally, the next thing we did was try to run a whole classroom of AI models. That's the [next experiment](../04-parallel-experiments/README.md).

---

[Original technical write-up, including the commissioning prompt and further diagrams](https://github.com/neaudle/IsleOfTango/blob/27a4ad4bc4c15e7e9835923c0fd0bbe15ac81313/devlog/03-guidelamp/README.md).

[← 2 — Sprinter and Little Bight](../02-sprinter-and-little-bight/README.md) · [Devlog index](../../README.md#devlog) · [4 — One Astra, two Astras, and a classroom →](../04-parallel-experiments/README.md)
