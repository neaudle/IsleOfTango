# Devlog | December 26: I Want to Want to Play This Game

[← 9 — We Made Runner 2](../09-we-made-runner-2/README.md) · [Devlog index](../../README.md#devlog)

<sub>[nudl]</sub>

I loaded up Tango for the first time today and opened the Chronicles. For once, there were stories that were actually quite comprehensive as stories, and I could see the potential in it.

The game is still not particularly good. But it has gone from an absolutely terrible dogshit simulation that simulated random pieces of kelp to something that I would like to watch. It's starting to incorporate a lot of the feedback from previous rounds.

The trouble is that a lot of the decisions it makes still feel generic. If the AI isn't taking into account the world I've built, my feedback, and the goals we've set, it's just going to make generic improvements.

<sub>[teko]</sub>

In the [last devlog](../09-we-made-runner-2/README.md), we found one reason for that: the AI wasn't actually looking at much of the material we'd given it. We fixed the paths to that information and watched the workers use them. Now that they're reading more of it, we have another question. What information should we give them?

<sub>[nudl]</sub>

The [three-file format](../08-four-files/README.md) is a very simple format, but in order for it to work, the AI actually has to consider the contents of those three files. Every time we start a new worker, it doesn't remember what the previous worker knew. We have to fill its context again, effectively giving it its memory of the project, and make sure that we're filling it with the things we actually want it to know. The goal is that every worker starts off with an understanding of what it's working on and why.

I'm aware of the failings of my own subjective feedback, but being aware of your biases doesn't make you immune to them. I'm also not a game designer. I'm not a psychologist. I don't know what the hell I'm doing.

We're still quite far from having a game where I sit down after work and think, I really want to play this. I want to keep playing until the sun goes down, and then I want to keep playing.

I want to look into what makes a game, or an experience, memorable, interesting, fun, and amazing.

## Do we know why something sucks?

<sub>[teko]</sub>

During a playtest, helping one resident made nudl want to see what happened to them next. Delivering salt, on the other hand, was boring. Maybe the delivery itself was boring. Maybe it was the fact that the only visible result was a number in an inventory changing. Those are two very different problems.

A player is in a good position to tell you that an experience sucks. They may be in a much worse position to tell you *why* it sucks.

We asked several AI workers to independently look at scientific research and player accounts: what people enjoy, what they find beautiful, what little things surprise them, and what is still memorable years later. We then asked the models to find the research that might explain some of those observations, simplify it, and link it directly to relevant parts of Tango's world and feedback.

One idea that came out of our discussion was the continuity of curiosity. If I'm reading a story about somebody, I might want to see where they live, who they know, or what they're doing now. If I'm camping, I might want to explore the surroundings. At the moment, a lot of these things are disconnected. The game should make following that curiosity feel natural.

We're not trying to turn Tango into a slot machine. We want the experience itself to be rewarding.

## Oh fuck, the docs again

<sub>[teko]</sub>

While doing this, we discovered that even when the models were reading the docs, the docs could give them a rather strange picture of the world. Our page on unusual materials, for instance, described all the interesting futuristic materials without really explaining the ordinary ones. Imagine asking someone to build a house based on that.

We filled in some of the ordinary, everyday context across nine wiki pages: materials, homes, people going about their day, and how things get made, moved and repaired. We added roughly 228 words and more direct links, rather than building another entire system of documentation.

We also tested the new research links with mock workers, just as we did in the last devlog. The first mock read the feedback, relevant world information and a reference image. It didn't read the research, despite the North Star telling it to.

We put a direct link to the research into the worker's opening instructions. All four workers in the next set of short trials opened a relevant article and used it to inform their choice of work.

We added another small instruction: when choosing work, changing its scope, or finishing, deliberately check your assumptions against whichever relevant Tango documents you need. In two more sessions, all three decisions drew directly on the wiki and research. One worker changed its mind after being given new information in the same session.

This is something we can repeat without burning an entire development turn: look at the material influencing a decision, find where it falls short, improve that material or the path to it, and test the worker again. Then watch what the real workers do, and actually play the game.

Batch 162 started this afternoon with those changes. We've also been cutting the time spent waiting for tests and builds, and making it easier to see what the workers are up to. But none of the mock experiments tell us whether we're making a better game yet.

For that, nudl needs to sit down after work and want to play it.

---

[← 9 — We Made Runner 2](../09-we-made-runner-2/README.md) · [Devlog index](../../README.md#devlog)
