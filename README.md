# Isle of Tango

Somewhere in the northern Pacific Ocean, a little island gets on with its life. People fall in love, fix broken things, make terrible decisions, and change each other's lives. Even a coffee mug has a past. There is no main character, and the island doesn't wait for you. Watch from afar, follow a story, or slip into someone's life as the island's machine spirit.

It's a game and an experiment in making a game with AI. The devlog follows both, including all the bad ideas.

[**How to run**](HOWTORUN.md) · [Gameplay guide](GAMEPLAY.md)

## What we've learned so far

What we've learned from making Tango, roughly in order of importance. This is what worked for us, not a set of rules for every project.

1. **Four files.** Tell the AI what you want, what it must never do, and what you like or dislike about its work. Give it somewhere to ask questions, and let it choose what to do next. Putting feedback in the game lets me give notes while playing instead of stopping to write reports. [Devlog: Four Files](devlog/08-four-files/README.md).
2. **Tell the AI what you want to end up with.** A thousand finished features can still make a boring game. A clear goal and honest feedback give the AI room to figure out better ways to get there. [Devlog: One North Star](devlog/05-the-great-cleanup/README.md#one-north-star).
3. **Let the AI do the coding. You decide what feels good.** Tell it what feels wrong, what makes you smile, and what makes you want to keep playing. Praise matters as much as criticism. [Devlog: Feedback is feedback](devlog/06-refining-feedback/README.md#feedback-is-feedback).
4. **Don't build another project just to run this one.** Runner grew so many queues, approvals and repairs that managing the work became a project of its own. Guidelamp worked better with fewer moving parts. [Devlog: How to build a tiny bureaucracy](devlog/01-runner-falling-over/README.md#how-to-build-a-tiny-bureaucracy).
5. **Measure what you actually care about.** Passing tests, writing more code and finishing features don't tell you if a game is fun. Play it, look at it, and watch what happens. [Devlog: The classroom](devlog/04-parallel-experiments/README.md#the-classroom).
6. **Watch the workers.** Look at what they actually read, how they choose their work, and what they do, even when everything seems to be running fine. A reliable pipeline can hide bad decisions.
7. **Build things, then clean up.** Keep what works and remove what doesn't. Thirty tiny improvements won't necessarily fix a bad design. [Devlog: Let it breathe](devlog/05-the-great-cleanup/README.md#let-it-breathe).
8. **Use good models, not just more models.** For Tango, fewer capable models made better coordinated changes than a big group of cheaper ones. Run enough workers to use the subscriptions you're paying for, without making them get in each other's way. [Parallel experiments](devlog/04-parallel-experiments/README.md#what-did-we-learn).
9. **Not everything can be top priority.** Making character art the highest priority got a lot of work done, but about thirty turns of tiny changes barely changed the overall design. Change priorities when work stops making a noticeable difference. [Devlog: Art direction](devlog/06-refining-feedback/README.md#art-direction).
10. **Make sure every worker can actually finish its job.** In a ten-worker trial, five workers finished their changes but couldn't publish them because their fresh Git checkouts had no author configured. That was a setup problem, not proof that ten workers couldn't work together.
11. **Just because you have the four files doesn’t mean your documentation can’t become a hidden nightmare for the AI.** Keep the path from the four files to the relevant information short and obvious.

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

## Development

[The North Star](https://github.com/neaudle/IsleOfTango-private/blob/main/NORTHSTAR.md) defines the game's end goals (private; authorized collaborators only). [Core rules](CORE_RULES.md) are immutable.

## License

Code: [MPL 2.0](LICENSE). Original creative content is excluded; see [licensing details](LICENSING.md).
