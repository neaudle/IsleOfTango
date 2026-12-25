# Isle of Tango

Somewhere in the northern Pacific Ocean, a little island gets on with its life. People fall in love, fix broken things, make terrible decisions, and change each other's lives. Even a coffee mug has a past. There is no main character, and the island doesn't wait for you. Watch from afar, follow a story, or slip into someone's life as the island's machine spirit.

It's a game and an experiment in making a game with AI. The devlog follows both, including all the bad ideas.

[**How to run**](HOWTORUN.md) · [Gameplay guide](GAMEPLAY.md)

## What we've learned so far

A rolling list of lessons from the experiment, in roughly descending order of importance. These are observations from Tango, not universal laws of AI development.

1. **Give the AI an end goal, not a feature checklist.** A thousand completed features can still make a boring game. A stable North Star and honest feedback give models room to find better ways to get there. [Devlog: One North Star](devlog/05-the-great-cleanup/README.md#one-north-star).
2. **Outsource implementation, not taste.** The human's job is to notice what feels wrong, what makes them smile, and what makes them want to keep playing. Praise is as useful as criticism. If the process is failing, say so without prescribing a new process. [Devlog: Feedback is feedback](devlog/06-refining-feedback/README.md#feedback-is-feedback).
3. **Keep the human in the loop with four files.** Core rules define the boundaries, the North Star defines the goal, `FEEDBACK.md` records what the human likes and dislikes, and `FEEDBACK-REQUESTS.md` lets the AI ask for judgment without blocking progress. After trying to build an entire software company, this simple two-way conversation proved far more useful than elaborate orchestration. Keep the world reference separate and let Git preserve history. [Devlog: Human in the loop](devlog/05-the-great-cleanup/README.md#human-in-the-loop).
4. **Don't build a bureaucracy to manage software development.** Runner accumulated queues, approvals, routing, and repair machinery until managing the work became its own project. Simpler orchestration has been a better fit here. [Devlog: How to build a tiny bureaucracy](devlog/01-runner-falling-over/README.md#how-to-build-a-tiny-bureaucracy).
5. **Measure the thing you actually care about.** Passing tests, commits, lines of code, and new systems are not evidence that the game is any more enjoyable. Play it, look at the art, and watch what actually happens. [Devlog: The classroom](devlog/04-parallel-experiments/README.md#the-classroom).
6. **Alternate growth and cleanup.** Keep what works, remove what doesn't, and build on what is good. A fundamentally bad design won't necessarily become good through another thirty tiny improvements. [Devlog: Let it breathe](devlog/05-the-great-cleanup/README.md#let-it-breathe).
7. **Use the most capable models you can, with as little parallelism as necessary to use the quota you have paid for.** For Tango, fewer capable models produced more coherent improvements than a larger team of cheaper ones. [What we learned from the parallel experiments.](devlog/04-parallel-experiments/README.md#what-did-we-learn)
8. **Priority is scarce attention.** Making character art the highest priority got it worked on, but about thirty turns of small revisions barely changed the overall design. Reassess priorities when the work stops producing meaningful results. [Devlog: Art direction](devlog/06-refining-feedback/README.md#art-direction).

## Devlog

The story of a dumbass and their AI assistant trying to eliminate software development, only to independently invent every software development problem in chronological order.

- [0 — Why Isle of Tango exists](devlog/00-why-isle-of-tango-exists/README.md)
- [1 — Runner falling over](devlog/01-runner-falling-over/README.md)
- [2 — Sprinter and Little Bight](devlog/02-sprinter-and-little-bight/README.md)
- [3 — Guidelamp](devlog/03-guidelamp/README.md)
- [4 — One Astra, two Astras, and a classroom](devlog/04-parallel-experiments/README.md)
- [5 — The Great Cleanup](devlog/05-the-great-cleanup/README.md)
- [6 — Refining Feedback](devlog/06-refining-feedback/README.md)
- [7 — What Even Is Software Development Anymore?](devlog/07-from-implementation-to-feedback/README.md)

## Development

[The North Star](NORTHSTAR.md) defines the game's end goals (**major story and ending spoilers**). [Core rules](CORE_RULES.md) are immutable.

## License

Code: [MPL 2.0](LICENSE). Original creative content is excluded; see [licensing details](LICENSING.md).
