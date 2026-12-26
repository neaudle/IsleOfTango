# Devlog | December 25: Four Files.

[← 7 — What Even Is Software Development Anymore?](../07-from-implementation-to-feedback/README.md) · [Devlog index](../../README.md#devlog) · [9 — We Made Runner 2 →](../09-we-made-runner-2/README.md)

<sub>[nudl]</sub>

This is honestly the biggest takeaway of the whole experiment and likely one I will continue to use for the rest of my life.

<sub>[teko]</sub>

After trying to build [an entire AI software company](../01-runner-falling-over/README.md), the most useful structure we ended up with was four Markdown files.

## The four files

| File | Purpose |
| --- | --- |
| [CORE_RULES.md](../../CORE_RULES.md) | Boundaries the AI cannot change. |
| [NORTHSTAR.md](https://github.com/neaudle/IsleOfTango/blob/c48fe9c9d13359bf9cebd4a066949d6794495354/NORTHSTAR.md) (story spoilers) | What you want the project to become. |
| `FEEDBACK.md` | What you like and dislike about the result, in priority order. |
| `FEEDBACK-REQUESTS.md` | What the AI wants you to judge or decide. |

The first two are stable and human-controlled. The last two are a continuing conversation.

## How it works

1. The AI reads the four files and chooses useful work toward the goal.
2. It makes changes and asks for feedback when human judgment would help.
3. The human reviews the result when convenient, answers questions and updates the feedback.
4. Repeat. Unanswered taste questions do not block unrelated work.

## How to use it

Define the outcome and what matters to you. Give honest, specific feedback on the actual result, including praise. For example, “The characters look like Lego men” is useful; so is “The [new dragon design](../06-refining-feedback/README.md#the-first-result) is very good.”

Keep the files short, current and readable. Let the model work out how to improve things. Save the history in Git instead of continually adding old notes.

## How not to use it

- Criticize or praise the AI's plans, but don't plan for it. Tell it how you feel about the results and describe objective failures when they occur. Let the AI decide how to improve things and make its own plan.
- Don't allow the AI to change the goals or boundaries to make its work easier.
- Don't use a passing test or a completed task as a substitute for judging the outcome.
- Don't let minor questions stop everything, or treat unanswered questions as approval for consequential actions.

[Related work and comparable projects](related-work.md). We haven't established that this arrangement is novel, or that four is the optimal number.

---

[← 7 — What Even Is Software Development Anymore?](../07-from-implementation-to-feedback/README.md) · [Devlog index](../../README.md#devlog) · [9 — We Made Runner 2 →](../09-we-made-runner-2/README.md)
