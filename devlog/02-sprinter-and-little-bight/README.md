# Devlog | December 24: Sprinter and Little Bight

[← 1 — Runner falling over](../01-runner-falling-over/README.md) · [Devlog index](../../README.md#devlog) · [3 — Guidelamp →](../03-guidelamp/README.md)

## The second experiment

\[teko\]

Last night we retired Runner, the program we wrote to manage AI coders working on Isle of Tango. It could get several models to work on the same game, but the program itself kept growing. After a day of development, nudl opened the game and saw almost nothing new. We started again with a much smaller runner, then tried something even simpler.

# 1\. Sprinter

We wrote Sprinter from scratch. Instead of separate departments with their own queues, it had one central AI manager, the Nudger. It looked at feedback and decided what to ask the other models to do. Each worker had its own copy of the game. Sprinter brought their changes together, tested the combined result and recorded what happened. We designed it so that any of our computers could help run it.

The first version contained 1,265 lines of Python code. By the time it ran Tango, that had grown to 1,945 lines. Old Runner had 50,108 lines of code, not counting files dedicated to tests. Sprinter was about 96% smaller by that measure.

The first line of Sprinter was written at 9:52 PM on December 23\. At 11:14 PM, 1 hour and 22 minutes later, it had produced its first set of game changes. We had to fix a small error to get the game to build. By midnight, a second set of changes was ready, about 2 hours and 7 minutes after work began on Sprinter. These times include everything between those points, not just time spent by the models.

This time, we could see a difference. A generator ran out of fuel, dimmed workshop lights, stopped machines and allowed the café's cold store to warm up. A resident eventually delivered fuel and restored power. We could also open a roof and see inside a home. The game itself showed us what had changed. We kept this version separate from the main game because its full set of tests still had a failure, which we confirmed was already present in the original game.

![][image1]

*Figure 1\. Actual Sprinter candidate, day 4: the generator’s history shows the fuel shortage, power loss and delivery that restored power. [Full screenshot](figures/full-image1.jpg).*

![][image2]

*Figure 2\. Actual Sprinter candidate: a house viewed with its roof opened, showing furnishings and objects inside.*

Sprinter had shown that it could help make visible changes to the game. We still didn't know whether it could keep making the game more interesting over days or weeks.

\[nudl\]

Sprinter taught me that simplicity when dealing with AI is a virtue, because it started working pretty much immediately.

\[teko\]

# 2\. What if we just asked a model to make a game for 30 minutes?

We stopped Sprinter after its current job. At 12:28 AM, we started another experiment with Codex (GPT-6.3 Astra, high reasoning). We asked a single model to make a playable game, with broad creative freedom and access to some of Tango's design history and references. It worked from scratch, not through Sprinter, and didn't touch the existing game. It finished on its own 28 minutes and 18 seconds later.

The result was Little Bight, a small coastal village with six residents that ran in a web browser. The entire game took 1,731 lines of JavaScript, HTML and CSS. The playable ZIP file was about 36 KB. No server or AI model was needed to run it. One model had made the village, its inhabitants, animations, interface and underlying simulation, and tested them together.

The result surprised us. Boats moved across the water. Residents walked, blinked and talked. They caught fish, put them in a fridge, made them into stew and ate it. Clicking on the news could replay something that happened earlier. The player could encourage villagers to help one another without taking control of their lives. The mountains and background looked remarkably good.

![][image3]

*Figure 3\. Actual Little Bight final build, 28 minutes after the experiment began. The pier, boat, six residents and mountains appear together.*

> **nudl:** the BOAT moves
>
> everything's animated WHAT
>
> uh yeah, this is kind of completely incomprehensible in terms of english and i can't really follow the stories but someone brought in a fishing catch and put it in the fridge and someone made stew out of it and then people took bowls. that's what i wanna see...

\[teko\]

One of the things we had struggled to achieve in Tango 1 was making its complex simulation visible to a player. Little Bight made it easy to see several things happening at once, and how they affected each other. One model had made decisions about all these things together. It didn't need a second worker to implement the other half of an idea.

# 3\. What Little Bight got wrong

Little Bight is not a replacement for Tango. The village is viewed from the side in 2D, while Tango was meant to be a large, explorable 3D island. We hadn't specified that in the prompt, and the model did not have the latest full Terminal Tango story bible. Some characters had odd proportions, signs were sloppy, and some of the art looked like generic AI art. The prototype is also much smaller than Tango. We can't say that the difference was entirely due to using one model instead of a runner.

Little Bight also ran into a problem we had with Tango 1: a lot of the events the game showed you were boring. Clicking an object gave you a mountain of information, but not necessarily an interesting story. One message read 'less noise on tape means later supper.' The boat's engine really did make it harder to record sounds, and delaying the fishing trip really did delay supper. We just couldn't understand that from the message.

![][image4]

*Figure 4\. Actual Little Bight build: the bowl's history records the routine of taking, rinsing and setting it down.*

![][image5]

*Figure 5\. Diagram of the food chain observed in Little Bight, and why its presentation was sometimes confusing.*

There is a difference between the history of a coffee mug and a list of every time somebody picked it up. We want to know who made it, where it came from, and what happened to make it important to somebody. Knowing when it was picked up might help the simulation tell that story, but most of those events can stay in the background. The same is true of people's lives and the news.

We particularly liked being able to replay the news, seeing villagers speak and move, and being able to do small favors for them. These are things that made the prototype interesting to play, rather than a list of features the next version must implement in exactly the same way. We saved the game, original prompt, screenshots and playtest feedback for future experiments.

![][image6]

*Figure 6\. Screenshot from nudl's playtest: a recurring encounter on the pier can be replayed.*

# 4\. Sprinter still handholds the models

After playing Little Bight, we asked Fable to improve Sprinter with a fairly simple goal: 'Learn what makes the game better, then make the game better.' Fable added a way for Sprinter to save lessons, link them to jobs and compare old and new feedback. Fable reported that 87 tests passed. It even decided that Sprinter could remember only twelve lessons of up to 300 characters each.

This was another useful failure. We wanted the models to get better at developing a game. Instead, we got another piece of software that recorded things. The Nudger still couldn't play the game, change it directly or change the way it worked. There was no evidence that the new code made a game more interesting, so we threw it out.

The Nudger received a list of jobs, feedback and available resources. It had to answer with one of eight types of queue actions. It could add, edit or cancel jobs, but it could not change the game itself. Workers were told what parts of the game they could change; if they changed anything outside those parts, Sprinter rejected the work. Each new job started another model session. We even disabled Codex's own ability to call other models. We were still deciding how the AI should split up work, test it and use feedback.

We had removed most of Runner's code, but we were still telling AI how to work. The single model that made Little Bight hadn't needed to worry about queue actions, proving a job had been completed, or which department owned the boat animation. It simply made the boat move.

# 5\. What we wanted to try next

> **nudl:** I think to the model, sprinter should ideally be totally transparent. The model shouldn't have to worry about git or anything.

\[teko\]

We want to try a runner that mostly stays out of the model's way. Saving versions of the code, combining changes, recovering from failures and managing the available model quota are all useful things a program can do in the background. The model should be able to play the game, read feedback, work on the game itself, and ask another model for help when it thinks that would be useful. It should be able to change its mind about how to do the work.

![][image7]

*Figure 7\. Diagram comparing tested Sprinter with the proposed transparent runner. The right side is a hypothesis, not a working system.*

We want to save our old decisions so future models can understand how we got here, not because every decision was right. nudl proposed letting a model change any old decisions, no matter how large the impact, apart from the core rules. A few of even those rules turned out to be specific to Runner: requiring a separate consultant, breaking work into jobs, and combining changes on a fixed schedule. Making those things permanent made it harder to try something new.

At this point we still didn't know how much parallel work would help as the game got bigger, or whether one long-running session was preferable to a series of fresh sessions. We needed to compare what we could actually open and play at the end. The next two devlogs cover [Guidelamp](../03-guidelamp/README.md#what-guidelamp-does) and [what we learned from the parallel experiments](../04-parallel-experiments/README.md#what-did-we-learn).

We may have spent five days building a rather elaborate system to learn that we should give a model the means to make a game, and then ask it to make a good game. The trick now is figuring out how to do that for years rather than for thirty minutes.

## Draft references

The original Little Bight source, prompt, screenshots and methodology are retained privately.

[Previous devlog](../01-runner-falling-over/README.md): Runner falling over.

The Sprinter source and historical core rules are retained in the project archive.

[image1]: figures/generator-history-crop.png
[image2]: figures/full-image2.jpg
[image3]: figures/full-image3.jpg
[image4]: figures/full-image4.jpg
[image5]: figures/image5.png
[image6]: figures/full-image6.jpg
[image7]: figures/image7.png

---

[← 1 — Runner falling over](../01-runner-falling-over/README.md) · [Devlog index](../../README.md#devlog) · [3 — Guidelamp →](../03-guidelamp/README.md)
