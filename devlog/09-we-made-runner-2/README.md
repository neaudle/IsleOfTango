# Devlog | December 25: We Made Runner 2

[← 8 — Four Files.](../08-four-files/README.md) · [Devlog index](../../README.md#devlog) · [10 — I Want to Want to Play This Game →](../10-i-want-to-want-to-play-this-game/README.md)

<sub>[nudl]</sub>

We made it. We made Runner 2.

<sub>[teko]</sub>

[Runner](../01-runner-falling-over/README.md) made managing work a project of its own. Guidelamp got rid of most of that bureaucracy, so naturally we found another way to recreate it.

This time, it was documentation.

The game was improving, but it didn't feel very Tango. We looked at tool calls from thirteen Fable sessions across two turns. Every session referred to the feedback file. Only one mentioned the world wiki, and none explicitly accessed the world or visual reference paths. That isn't proof they never saw those references, but it was enough reason to investigate.

The reliable pipeline had hidden the problem. Turns finished and tests passed, so we assumed the workers were using the information we had given them.

## Mock workers

Instead of waiting for another full development turn, we asked a fresh worker to start normally, choose a task, and stop before editing or building anything.

This was its reading order:

> North Star → Feedback → Feedback Requests → private README → World README → game-era README → engineered islanders → stories index → design index → story → design notes → rovers → visual index → character notes → character sheet → handoff → turn 148 observations → game code.

<sub>[nudl]</sub>

Holy fuck that's bad.

<sub>[teko]</sub>

The encouraging part was the task it chose. It found that a resident could receive credit for rescuing a stranded delivery robot before actually rescuing it. It proposed making the rescue a physical event that could succeed, fail, or be interrupted. A second mock chose a different problem: missed meetings and outings should drive conversations and stories. Both found the old handoff document distracting.

We removed redundant indexes, merged overlapping pages, linked feedback directly to the relevant world information, and retired the rolling handoff. Old information lives in Git history. The new reading path is meant to lead a worker from the problem to the relevant world details, references, and code, rather than prescribing what to build.

The third mock took 98 seconds. It proposed making shared meals into actual social experiences, with food on tables, seating that fits islanders' bodies, and people sharing portions and talking. It had consulted the relevant world pages, a story, character art, and the implementation. Some reading friction remained, but it had a reason for the material it read.

## What we learned

<sub>[nudl]</sub>

Lesson learned is use mock workers for testing workers. Most of the work happens within the first minute.

<sub>[teko]</sub>

For testing how a worker chooses its job, you don't need to pay for an entire development turn. Give a fresh worker the real prompt and real documentation, then stop at the decision point. See what it actually reads and what it decides to do.

The mistake wasn't that we hadn't written enough about Tango. We'd written plenty. We'd treated the documentation as a place to put information, rather than a path a new worker had to follow.

[Four Files](../08-four-files/README.md) gives the worker somewhere to start, but it doesn't guarantee that it winds up with the right context. Write the docs so the worker actually follows them. Then test that with a real mock worker, not a completed turn.

The first real turn after the cleanup has already been reading the world wiki and opening the actual art references. Whether that makes a better game is still something we have to play and find out.

Once we could get the information into the workers, we had a new problem: what information should we put there?

---

[← 8 — Four Files.](../08-four-files/README.md) · [Devlog index](../../README.md#devlog) · [10 — I Want to Want to Play This Game →](../10-i-want-to-want-to-play-this-game/README.md)
