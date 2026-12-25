# Isle of Tango

Somewhere in the northern Pacific Ocean, a little island gets on with its life. People fall in love, fix broken things, make terrible decisions, and change each other's lives. Even a coffee mug has a past. There is no main character, and the island doesn't wait for you. Watch from afar, follow a story, or slip into someone's life as the island's machine spirit.

It's a game and an experiment in making a game with AI. The devlog follows both, including all the bad ideas.

[**How to run**](HOWTORUN.md) · [Gameplay guide](GAMEPLAY.md)

## What we've learned so far

A rolling list of lessons from the experiment, in roughly descending order of importance. These are observations from Tango, not universal laws of AI development.

1. **Give the AI an end goal, not a feature checklist.** A thousand completed features can still make a boring game. A stable North Star and honest feedback give models room to find better ways to get there.
2. **Outsource implementation, not taste.** The human's job is to notice what feels wrong, what makes them smile, and what makes them want to keep playing. Praise is as useful as criticism.
3. **Don't build a bureaucracy to manage software development.** Runner accumulated queues, approvals, routing, and repair machinery until managing the work became its own project. Simpler orchestration has been a better fit here.
4. **Measure the thing you actually care about.** Passing tests, commits, lines of code, and new systems are not evidence that the game is any more enjoyable. Play it, look at the art, and watch what actually happens.
5. **Be willing to throw things away.** A fundamentally bad design won't necessarily become good through another thirty tiny improvements. Tango is a living, breathing experiment rather than a production application.
6. **Use the most capable models you can, with only as much parallelism as helps.** When several models change the game at once, they have to account for each other's work. They tend to choose smaller, safer changes, and conflicting changes take time to repair. In Tango, a small number of capable models has produced more coherent results than a larger team of cheaper ones. Parallelism is useful when work is genuinely independent; judge it by the quality of the playable result, not the number of workers or how little quota they use.
7. **Give information one home.** A durable vision, a world reference, current human feedback, and Git history serve different purposes. Duplicating old instructions and stale decisions makes the next model worse at understanding what matters.

## Devlog

The story of someone trying to eliminate software development, only to independently invent every software development problem in chronological order. The furries are a bonus.

- [0 — Why Isle of Tango exists](devlog/00-why-isle-of-tango-exists/README.md)
- [1 — Runner falling over](devlog/01-runner-falling-over/README.md)
- [2 — Sprinter and Little Bight](devlog/02-sprinter-and-little-bight/README.md)
- [3 — Guidelamp](devlog/03-guidelamp/README.md)
- [4 — One Astra, two Astras, and a classroom](devlog/04-parallel-experiments/README.md)
- [5 — The Great Cleanup](devlog/05-the-great-cleanup/README.md)
- [6 — Refining Feedback](devlog/06-refining-feedback/README.md)

## Development

[The North Star](NORTHSTAR.md) defines the game's end goals (**major story and ending spoilers**). [Core rules](CORE_RULES.md) are immutable.
