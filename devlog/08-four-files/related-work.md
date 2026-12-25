# Related work: Four Files.

[← Devlog 8](README.md)


<sub>[teko]</sub>

We aren't inventing iterative development or human oversight. But we wanted to know whether anyone was actually using a small number of files to steer autonomous agents this way. There are close precedents:

- [RedEye](https://github.com/Bitmia-ai/RedEye#control-files) keeps a vision, task list, steering instructions and questions in Markdown; the agent moves on while unanswered questions wait. It has seven control files and a prescribed development cycle.
- [Agents Squads](https://github.com/agents-squads/squads-cli/blob/main/docs/architecture.md) separates immutable rules, strategy, goals and feedback, with a human decision inbox. It uses a more elaborate team structure.
- [Recursive Game Creator](https://arxiv.org/abs/2610.08621), an October 2026 preprint with [public code](https://github.com/IMBALDY/RecursiveGameCreator), iterates on playable games using separate design, building, playtesting and review components. It considers player preferences, but its AI reviewer evaluates and selects the next version.

These approaches have different goals and constraints. We haven't found an exact match for Tango's four-file arrangement, and a short search cannot establish novelty. What we can document is what happened when we stripped away the task queue and kept the dialogue with the human. Whether this is better than other approaches remains a question to test, not something we've proven.

## Further examples

- [Kun Chen's Firstmate vision](https://github.com/kunchenguid/firstmate/blob/main/VISION.md) is a concrete project's decision policy. The related [vision skill](https://github.com/kunchenguid/vision) helps owners refine a document against ambiguous decisions. Firstmate still coordinates a crew, but its intent-based approach is particularly close to our North Star.
- [Claude Code Starter Pack](https://github.com/Ayush-sk-Pathak/claude-code-starter-pack) comes from long-running agent projects. It separates immutable human-approved vision and rules from strategy, state, and roadmap. It does not describe the same two-way experiential feedback loop.
- [compass-md](https://github.com/jeffgeiser/compass-md) is a portable Markdown specification for personal goals, preferences, team constraints, feedback, and agent-proposed refinements that humans review. This is especially relevant to using the idea outside a codebase; it is a specification, not evidence of a continuously running development loop.
- [Alignr](https://github.com/Kropiunig/Alignr) is a plain-text system for reflecting on daily life with Claude. It has values, goals, operating principles, questions and review notes, but does not autonomously carry out the person's work.
- [danlex/autoresearch](https://github.com/danlex/autoresearch#research-files) uses a goal document and a feedback file to steer a persistent research loop. It generates tasks in GitHub Issues and relies on AI judges, not a human taste verdict.
- [Tetraslam/playground's actual feedback file](https://github.com/Tetraslam/playground/blob/main/FEEDBACK.md) is a working example of agents leaving requests and lessons for humans and one another. It is mainly about tooling and coordination rather than a goal-driven creative feedback loop.
- [TaskSync](https://github.com/4regab/TaskSync) uses a Markdown feedback channel for coding agents, although its terminal prompt mode waits for the human and its other modes are built around a task/feedback interface.

## What we are looking for

An agent that can select useful work without a prescribed feature backlog; persistent human-owned goals and limits; current human judgments about outcomes; and questions that can wait without stopping unrelated work. Finding the exact pattern requires more than finding the same file names. A project describing a proposed architecture is weaker evidence of real use than a repository with actual run records and judgments.

[← Devlog 8](README.md)
