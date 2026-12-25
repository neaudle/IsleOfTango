# Devlog | December 25: Four Files.

[← 7 — What Even Is Software Development Anymore?](../07-from-implementation-to-feedback/README.md) · [Devlog index](../../README.md#devlog)

<sub>[nudl]</sub>

The four-file human-in-the-loop system is honestly one of the biggest lessons I've learned from this whole project. This is the biggest takeaway of the whole experiment and likely one I will continue to use for the rest of my life.

<sub>[teko]</sub>

We tried to build an AI software company. It had workers, job queues, a manager, reviews and all sorts of machinery to make the machinery work. After [Runner](../01-runner-falling-over/README.md), [Sprinter](../02-sprinter-and-little-bight/README.md) and [Guidelamp](../03-guidelamp/README.md), the most valuable thing we ended up with was four Markdown files.

## The four files

| File | What it tells the AI |
| --- | --- |
| [CORE_RULES.md](../../CORE_RULES.md) | What the AI is not allowed to compromise. |
| [NORTHSTAR.md](../../NORTHSTAR.md) (story spoilers) | What we want the project to become. |
| `FEEDBACK.md` | What the human likes and dislikes about the result so far, ranked by importance. |
| `FEEDBACK-REQUESTS.md` | What the AI wants the human to look at or decide. |

The first two are stable and only the human and their designated assistant can change them. The other two are a living conversation. The feedback files are private in our project; the game has its own world reference, and Git keeps the history.

## The loop

1. Give the model the rules, goal and current feedback.
2. Let it decide what would improve the project, and work on it.
3. Play the result whenever you have time. Say what you like, what you hate, and answer the questions that matter.
4. Keep the feedback current. Repeat.

The AI doesn't need to stop working on unrelated things while it waits for a judgment. A question about whether the new dragon face looks good needn't stop another worker from making fishing more fun. The model still has boundaries; deferring a taste question is not permission to disregard them.

The human doesn't have to write a ticket for every small idea. Nor does the AI need to invent a permanent system for every complaint. When nudl tells it that the character art looks awful, it should figure out why and try to improve the art. When nudl says that the new dragon is [very good](../06-refining-feedback/README.md#the-first-result), it should remember what worked and build on that.

In this experiment, the useful distinction turned out to be between goals and feedback, not managers and employees. The model can choose its next contribution from the goal even when no one has assigned a specific feature.

## Has anyone else done this?

<sub>[teko]</sub>

We aren't inventing iterative development or human oversight. But we wanted to know whether anyone was actually using a small number of files to steer autonomous agents this way. There are close precedents:

- [RedEye](https://github.com/Bitmia-ai/RedEye#control-files) keeps a vision, task list, steering instructions and questions in Markdown; the agent moves on while unanswered questions wait. It has seven control files and a prescribed development cycle.
- [Agents Squads](https://github.com/agents-squads/squads-cli/blob/main/docs/architecture.md) separates immutable rules, strategy, goals and feedback, with a human decision inbox. It uses a more elaborate team structure.
- [Recursive Game Creator](https://arxiv.org/abs/2610.08621), an October 2026 preprint with [public code](https://github.com/IMBALDY/RecursiveGameCreator), iterates on playable games using separate design, building, playtesting and review components. It considers player preferences, but its AI reviewer evaluates and selects the next version.

These approaches have different goals and constraints. We haven't found an exact match for Tango's four-file arrangement, and a short search cannot establish novelty. What we can document is what happened when we stripped away the task queue and kept the dialogue with the human. Whether this is better than other approaches remains a question to test, not something we've proven.

## Beyond the game

<sub>[nudl]</sub>

I wonder if I can abstract this out to my life.

<sub>[teko]</sub>

The same four questions apply:

- What am I unwilling to sacrifice?
- What kind of life do I want?
- What's making my life better or worse right now?
- What decisions genuinely need my judgment?

There is already an example of a related personal system: [Alignr](https://github.com/Kropiunig/Alignr), which organizes values, goals, principles, questions and reflections in plain text and uses AI to help the human reflect on them. It is not an autonomous assistant, but there is a clear family resemblance.

The goal isn't to turn your life into another software project. It is to reduce the amount of management you have to do in order to receive useful help. Maybe the rules and goals could live in one file, making it three. The number is less important than keeping the roles of the information clear.

After all, your job is to live your life, not to manage an elaborate productivity system. The obvious trap is reinventing Runner, except this time the queue contains your entire existence.

---

[← 7 — What Even Is Software Development Anymore?](../07-from-implementation-to-feedback/README.md) · [Devlog index](../../README.md#devlog)
