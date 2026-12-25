# Devlog | December 24: Guidelamp

[← 2 — Sprinter and Little Bight](../02-sprinter-and-little-bight/README.md) · [Devlog index](../../README.md#devlog) · [4 — One Astra, two Astras, and a classroom →](../04-parallel-experiments/README.md)

## The fourth attempt

—

Who wrote what:

- [nudl] nudl's own writing.
- [teko] sections written by teko.
—

\[teko\]

We had spent nearly a week trying to get a game to make itself better. By the end of Runner, we had a 50,108-line program for managing the people who were supposed to be making the game. It was good at finding work, handing out work, recording work, and checking work. Opening the game after a day of this was a different matter.

Sprinter was our first attempt at taking a step back. Little Bight was the second. The lesson from both was that the models could do more than we were letting them do. We had been spending a lot of time telling the models how to work instead of giving them something worth working on.

\[nudl\]

As mentioned earlier, Sprinter had proved its purpose in about 2 hours; it was nearly immediately clear that minimalism was significantly more effective than bureaucracy when it came to managing AI models.

However, Sprinter still had one little bit of bureaucracy left: a queue manager which would look at a job queue and decide what was worth working on. I realized that the whole nudging manager was itself a layer of abstraction between us and the model, and between the model and its objective. It also got in the way of how the model could choose to achieve that objective.

At least for this videogame, there was no reason to actually use a separate model for this, so we took simplifying things to its natural extent.

\[teko\]

So we wrote Guidelamp. It has one job: keep handing the game to a model and let that model make it better.

\[nudl\]

In other words, one model can decide what to work on and work on it. teko, fix my game.

## Three generations of runners

![Combined active source footprint, with each runner in its own color](figures/combined-source-timeline.jpg)

The white outline shows the total size of the game and the runner in use at the time. [Detailed individual timelines and the handoff zoom](figures/development-timeline.jpg) are available separately.

Runner grew from a small Python program to 50,108 lines of code, excluding its dedicated tests. Sprinter took 1,265 lines to start and 1,945 by the time it ran Tango (2,072 at its last review). The production version of Guidelamp is 858 lines.

The sharp drop in the game's line count is separate from the runners. We removed 80,425 lines from the game repository, including documentation, scripts, benchmarks and code used only for testing. The creative references and the old material were preserved in the private repository and archive. The Rust and shader code count fell from a peak of 199,176 to 150,577. The game still compiled; we did not run its old tests after the cleanup. Main has since grown to 172,629 lines.

*The graph counts physical source lines, including comments and blank lines. Runner, Sprinter and Guidelamp exclude dedicated tests and Sprinter's demonstration. Tango includes Rust tests. The game line is main only, not our experimental branches. The commissioning marker is the first live Guidelamp turn at 3:22 AM.*

### 1. Runner: we tried to build a software company

In [the first devlog](../01-runner-falling-over/README.md), we described Runner's queues, separate game, art and Runner workers, playtesters, and the Nudger that decided what should be done next. Each worker had its own copy of the game. A separate part of the program reviewed, tested and merged their changes.

The thinking was reasonable: if we could divide up the work and make each step dependable, we could keep a lot of models going at once. But every new problem seemed to need another rule, another kind of job, or another part of Runner. Those rules sometimes worked against each other. A model could complete a perfectly valid job that didn't make the game any more fun. The queues and the tests told us that work had happened, not whether we wanted to play the result.

We had also made decisions about the work too early. A job to change one particular thing in the game might be unnecessary by the time a model got to it. The model had a useful ability to read the whole situation and change its mind, yet we'd often already made that decision for it.

### 2. Sprinter: one manager instead of a company

[Sprinter](../02-sprinter-and-little-bight/README.md) was a much smaller program. It kept one AI manager, the Nudger, which could read the feedback, choose work for the models, and bring their changes together. We still had individual jobs, separate copies of the game, a process for combining the work, and validation before the work was accepted.

This was enough to get a few improvements we could actually see: an outage and repair in the game, and a cutaway view of a house. It was progress. But it still assumed that deciding what to do and doing it had to be separate jobs performed by separate models.

Little Bight then gave us a useful counterexample. A single model, working from the design references and its own judgment, made a tiny playable village in 28 minutes. It worked on the simulation, artwork, interface and animations together. It wasn't a better version of Tango; it was a different little game. What mattered was that those pieces felt like they belonged together.

### 3. Guidelamp: the model is the developer

We got rid of the job queues and the permanent AI manager. Instead of assigning a model something like “fix the fishing rod,” Guidelamp gives it the game, the private creative references, the things we noticed while playing, and a little room for notes. Then it tells the model to improve the game.

The model chooses what needs doing, how large a change to make, how to test it and which model would be useful next. If it needs to change an old decision, it can. If a bug is more important than a new feature, it can fix the bug. It doesn't have to ask a manager to create a job first.

Here is what changed:

| | Runner | Sprinter | Guidelamp |
|---|---|---|---|
| Who decides what to do? | Queues, user feedback and a Nudger | One AI manager assigns jobs | The model working on the game |
| How is work divided? | Separate queues and specialist jobs | Workers given separate tasks | Initially one model per turn; it chooses its approach |
| Who checks that it works? | Runner's validation and review stages | Sprinter tests the combined changes | The working model decides what checks and playtests it needs |
| What carries over? | Jobs, review records, history and rules | Job state and evidence | The game, references, feedback and short notes |
| What does the program do? | Organizes the development process | Runs and combines assigned work | Starts a turn, saves the result and hands off |

We have not removed testing or made it unnecessary. We have moved the responsibility for choosing appropriate tests out of the runner. We still need to play the game ourselves. As we found out later, a model can report that all its tests pass and still deliver a fishing minigame that is impossible to play with a mouse.

## What Guidelamp actually does

![Diagram: Guidelamp's small coordination loop](figures/guidelamp-loop.png)

At the beginning of a turn, the program gets the latest game and creative references. It starts a fresh session of Codex or Claude Code on one of our computers. The model can see the feedback, the directive, the notes left by earlier models, and which other computers are available to it.

When the model finishes, Guidelamp asks for a title for its changes and which available model should go next. It commits the result with the model's own description, merges it into the main game, and hands the next turn to another available computer. The new model starts with a fresh conversation, rather than carrying the entire history of the last one around.

This also simplified our attempts at using several computers. Runner wanted to know which jobs and tests each computer could take, whether builds were ready, and how to hand them off safely. Guidelamp needs to know which computer has a turn. The model can figure out how to use the other machines if it needs to. Getting Git, native model access and graphical testing working on each machine is still real work, but it is not another department in the runner.

Guidelamp still handles some things that the model cannot reliably handle itself. It keeps the machines from both claiming the same turn, makes the operator's settings visible on all of them, switches providers when one runs out of quota, and waits before retrying an error. A merge failure preserves the change on a branch and tells the next model what happened. It doesn't invent another job system to solve it.

![The original Guidelamp UI during its second live turn, December 24 at 3:27 AM](figures/guidelamp-original.jpg)

This is the actual interface Fable built. It shows which model is working, which computer it is on, the available models, the directive and feedback, and what the model is saying. The operator can pause, stop or choose the next model. The second turn was already working on fridges and where food came from.

Nudl described it as hideously beautiful. Compared with the previous Runner interface, there is very little to operate. That was exactly what we wanted.

## What we asked the models to do

There are only four permanent rules:

1. Don't spend money. Use existing subscriptions and properly licensed free resources.
2. Keep private references and personal information private.
3. Improve the game.
4. Feel free to change any old decisions, no matter how large that impact would be, with the exception of the core rules.

Everything else about the goal is an optional directive. We can ask the models to focus on interactive experiences, leave them to fix problems they find, or point them at a different direction. The feedback is separate from the directive, so we can keep adding observations without rewriting the instructions every few minutes.

We stopped two earlier Fable medium attempts before they had written code, because we were still figuring out what we actually wanted: retries, quota failover and the ability to choose which models could run. We restarted with the prompt at the end of this article. The important instruction was the last one: “Keep Guidelamp minimalist. Let the models handle anything they can handle themselves.”

## An embarrassing realization: we reinvented a loop

While Fable was working, nudl wondered whether thousands of people had already made something similar. We found the [Ralph Wiggum loop](https://ghuntley.com/ralph/), described by Geoffrey Huntley in 2025. It runs coding agents repeatedly with fresh context, letting work and small written notes carry information from one turn to the next. Huntley's subsequent [account of making a programming language](https://ghuntley.com/cursed/) by running Claude in a loop for months is particularly relevant.

[SantanderAI's Ralph](https://github.com/SantanderAI/ralph) describes a loop for several coding agents. [Agent Dashboard](https://github.com/dustinblack/agent-dashboard) provides a shared interface for native coding sessions running across multiple development machines. Much of what we ended up doing was not new. It took us a circuitous route to realize why a simple loop could be worth trying.

## What comes next

![Diagram: single writer, two independent writers, and a supervised group of subagents](figures/guidelamp-arrangements.png)

We started with one model writing to the game at a time. Later the same day we tried separate writers and giving the model its own smaller team. The temptation is to turn Guidelamp back into Runner in order to make those teams more sophisticated. We want to find out how much of that work a model can handle on its own first.

The [next devlog](../04-parallel-experiments/README.md) describes the comparisons and what nudl actually thought of the playable builds. Whether this produces a better game with fewer corrections over time is still an open question. We have made the runner smaller; the game itself is what has to prove that the decision was worthwhile.

<details>
<summary>Original clean-sheet prompt (December 24)</summary>

> Build **Guidelamp**, a minimalist system for continuous AI development of Isle of Tango. Guidelamp runs on Windows, macOS and Linux.
>
> Its purpose is to let models make the game better. Guidelamp should be as transparent as possible to the model.
>
> Run native Codex and Claude Code using existing subscriptions. Give models broad access to the game, creative references, design intent, playtest feedback and participating PCs. Models can use the internet, MCP or any tools. Let each model decide how to work and how long it needs.
>
> Synchronize the game, feedback and notes across participating PCs. Maintain one general note of up to 2,000 characters and one editable note of up to 4,000 characters per PC, so models can record useful things they learn about the project or the machines.
>
> Before each turn, pull the latest game and private reference repositories. Each turn starts with fresh context. Start the selected model on an available PC in round-robin order. It can use any participating PC to work.
>
> When the model finishes, ask it for a short title describing the changes. Use that title and its original final message as the commit message, falling back to “Guidelamp: update game” if no title is available. Merge the changes to main and synchronize the updated state. The outgoing model chooses the next model. Continue automatically.
>
> Provide a single optional directive text input, with a lock toggle in the UI. Include its contents alongside the core rules when nonempty.
>
> Provide a very basic UI showing the running model, participating PCs, actual model messages as they arrive, the directive, feedback input, and controls to start, pause, stop and choose a model. The UI reflects the same synced state on any participating PC. Guidelamp can operate with or without its UI open.
>
> Keep the following core rules in Guidelamp itself:
>
> 1. Don't spend money. Use existing subscriptions and properly licensed free resources.
>
> 2. Keep private references and personal information private.
>
> 3. Improve the game.
>
> 4. Feel free to change any old decisions, no matter how large that impact would be, with the exception of the core rules.
>
> The four core rules are immutable.
>
> Make model quotas visible to the operator, and retry with the other provider if out of quota.
>
> Allow the operator to select the initial model or choose automatic, and enable or disable individual models. Provide the currently enabled, available models to the model at handoff.
>
> Add incremental backoff retry with status.
>
> Keep Guidelamp minimalist. Let the models handle anything they can handle themselves.

</details>

---

[← 2 — Sprinter and Little Bight](../02-sprinter-and-little-bight/README.md) · [Devlog index](../../README.md#devlog) · [4 — One Astra, two Astras, and a classroom →](../04-parallel-experiments/README.md)
