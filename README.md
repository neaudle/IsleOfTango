# Isle of Tango

Somewhere in the northern Pacific Ocean, a little island gets on with its life. People fall in love, fix broken things, make terrible decisions, and change each other's lives. Even a coffee mug has a past. There is no main character, and the island doesn't wait for you. Watch from afar, follow a story, or slip into someone's life as the island's machine spirit.

It's a game and an experiment in making a game with AI. The devlog follows both, including all the bad ideas.

[**How to run**](HOWTORUN.md)

README.md is maintained by Noodle and Teko only. Workers must not edit it or append gameplay features to it unless explicitly instructed by Noodle or Teko.

## What we've learned so far

What we've learned from making Tango, roughly in order of importance. This is what worked for us, not a set of rules for every project.

1. **Four files.**
   - `CORE_RULES.md`: what the AI must never do.
   - `NORTHSTAR.md`: what you want the project to become.
   - `FEEDBACK.md`: what you like and dislike about its work.
   - `FEEDBACK-REQUESTS.md`: what the AI wants you to judge or decide.

   Give the AI those four files and let it choose what to do next. [Devlog: Four Files](devlog/08-four-files/README.md).
2. **Make sure the workers actually have the information they need.** Having useful information doesn't mean the AI is reading it. It's remarkably good at filling gaps with plausible assumptions. If its work seems reasonable but generic, watch what it reads and how it chooses its work. Test that with mock workers. [Devlog: We Made Runner 2](devlog/09-we-made-runner-2/README.md#mock-workers).
3. **Give feedback, not implementation plans.** Tell the AI how you feel about what it made. Criticize or praise its plans and results rather than planning the work for it. [Devlog: Feedback is feedback](devlog/06-refining-feedback/README.md#feedback-is-feedback).
4. **Implementation details have disproportionate influence.** A concrete implementation detail gives a worker a bounded task, while a broad goal leaves it to choose what to do. If a worker runs into an implementation detail anywhere in the information chain, it can latch onto it and disregard earlier guidance. This isn't always a bad thing; a concrete suggestion can be useful. Be deliberate about which details you include, and make sure they serve the goal.
5. **If you request a feature without explaining why it exists, expect the model to implement a conventional version of that feature, not necessarily the version your project needs.**
6. **Don't mistake creation for improvement.** AI is very good at creating things, and it's easy to mistake that for progress. Just because a feature exists doesn't mean it makes the game more interesting. Play it and find out. [Devlog: The classroom](devlog/04-parallel-experiments/README.md#the-classroom).
7. **Use good models, not just more models.** For Tango, fewer capable models made better coordinated changes than a big group of cheaper ones. Run enough workers to make good use of your subscriptions without making them get in each other's way. [Parallel experiments](devlog/04-parallel-experiments/README.md#what-did-we-learn).

## Devlog

The story of a dumbass and their AI assistant trying to eliminate software development, only to independently invent every software development problem in chronological order.

- [0 — Why Isle of Tango exists](devlog/00-why-isle-of-tango-exists/README.md)
- [1 — Runner falling over](devlog/01-runner-falling-over/README.md)
- [2 — Sprinter and Little Bight](devlog/02-sprinter-and-little-bight/README.md)
- [3 — Guidelamp](devlog/03-guidelamp/README.md)
- [4 — One Astra, two Astras, and a classroom](devlog/04-parallel-experiments/README.md)
- [5 — The Great Cleanup and the North Star](devlog/05-the-great-cleanup/README.md)
- [6 — Ugly Ass](devlog/06-refining-feedback/README.md)
- [7 — What Even Is Software Development Anymore?](devlog/07-from-implementation-to-feedback/README.md)
- [8 — Four Files.](devlog/08-four-files/README.md)
- [9 — We Made Runner 2](devlog/09-we-made-runner-2/README.md)
- [10 — I Want to Want to Play This Game](devlog/10-i-want-to-want-to-play-this-game/README.md)

## Development

[The North Star](https://github.com/neaudle/IsleOfTango-private/blob/main/NORTHSTAR.md) defines the game's end goals (private; authorized collaborators only). [Core rules](CORE_RULES.md) are immutable.

## License

Code: [MPL 2.0](LICENSE). Original creative content is excluded; see [licensing details](LICENSING.md).
