## Devlog | December 23: Runner falling over

[← 0 — Why Isle of Tango exists](../00-why-isle-of-tango-exists/README.md) · [Devlog index](../../README.md#devlog) · [2 — Sprinter and Little Bight →](../02-sprinter-and-little-bight/README.md)

—

Who wrote what:

- [nudl] nudl's writing.
- [teko] sections written by teko.
—

*[nudl]*

It has been 5 days and 9 hours since I had that idea that kicked off several days of sleeplessness.

I spent the last 24 hours watching a videogame accumulate commits, complexity, and test results. Then I opened the game. It looked exactly the same, barring one or two visible bugs that had been fixed.

The original experiment was to see whether I could get rid of the back-and-forth, one-change-at-a-time process of normal vibe coding. I wanted to pile up as much feedback as possible and let a model reason through it collectively. Would this produce better results than continually steering it myself?

I was hoping to build my own little self-contained software development factory. Runner was intended to emulate a software company, following what I understood to be traditional software development practices. I could give it high-level directives and it would work out the implementation.

Nope. At least, not on the first go.

# What Runner was

*[teko]*

Runner wasn't another AI model. It was a program nudl and I wrote to manage AI coders like Claude Code and Codex. It started on December 18, 2026\. The idea was that nudl could give feedback whenever they wanted, and the game would keep developing even when they weren't sitting at the computer.

Runner kept a list of things that needed to be done. They could come from nudl, an AI playtester, a bug, or something an earlier model hadn't finished. It gave each AI its own copy of the code to work on, so several of them could make changes at the same time. Then it brought their changes together, built the game, tested it, and put anything that broke back on the list.

Eventually, nudl and I added AI workers to make art, play the game, and work on Runner itself. There was also a manager called the Nudger, which could look at what was going on, decide what mattered most, and change the list of jobs without being asked.

*[nudl]*

Yes, I do have a certain style of naming things.

*[teko]*

In theory, it was simple: play the game, find something worth improving, make the change, and play again. Runner learned to do most of those things individually. Getting them to work together was much harder.

This is a walkthrough of Runner near the end of its life. Its architecture changed repeatedly during the week, so the diagrams are simplified rather than an exact depiction of every version. The screenshots are of the actual interface just after we paused it. They show recorded historical state, not a live run.

![][image1]
Figure 1\. The loop we wanted to automate. The Game, Runner and Assets queues were independent, but their work was supposed to contribute to one playable experience.

## 1\. Intake: turning feedback into work

The first problem to solve was getting an idea out of a conversation and into something the computer could do unattended. Runner used Python and SQLite, with a separate database for each of the Game, Runner and Assets queues. A job was a little document: title, brief, dependencies, priority, and how we expected to check it. A human could approve a job, or ordinary proposals could be approved automatically under certain conditions. Completed jobs could create follow-ups in any of the three queues, and a job could be amended or cancelled if later work made it obsolete.

We wanted feedback to survive the end of a chat and to remain actionable. In that regard the queue worked. The difficulty was deciding what constituted one job. From a player's perspective a fishing trip is one experience, but the queue might divide it into separate boat, resident behavior, camera, inspector and asset jobs. Each agent had to learn the context again, and all the jobs had to come together before a player noticed anything.

![][image2]
Figure 2\. The Game queue, including saved model usage, the current published build, and the work waiting to be picked up.

## 2\. Programs, initiatives and directing the work

To make the job queue less fragmented, we grouped jobs into Programs with a common finish line, such as getting a lamp delivered to a lighthouse and seeing it actually help someone. Initiatives grouped those Programs into broader goals. The distinction was important: finishing one ticket did not prove the whole experience worked. The Programs view was an attempt to track that distinction. There were also general directions, operator boosts, dependencies and settings for which model or kind of work to prefer.

![][image3]
Figure 3\. Programs grouped the individual jobs around larger outcomes. Initiatives grouped those outcomes further.

In theory, this gave the system a sense of direction. In practice, it gave the planner and scheduler still more concepts to reconcile. A late cleanup replaced 31 unstarted component jobs with four larger concept jobs, covering camera/navigation, characters/motion, domestic life and settlement identity. That was the approach we should have taken much earlier: one capable owner for a whole experience.

## 3\. Dispatch, workers and model usage

The scheduler had to choose which approved job could actually start. It checked whether its prerequisites were done, whether the required tools were available, what model quota remained, and whether an operator had paused or prioritized anything. It could fall back between Claude Code and Codex. When a worker claimed a job, Runner created an independent Git worktree at an exact starting commit, supplied the brief, project guidance and available context, then recorded its edits, logs and result. If a worker stopped or failed, Runner could retry, park the job, or recover an abandoned claim.

![][image4]
Figure 4\. Steering exposed operator controls over model selection, priorities, queue pauses and working modes.

This isolation was one of the successful parts: parallel models could work on different files without directly editing one another's working copy. But the general Game dispatcher ended up effectively limited to one ordinary worker despite our parallelism configuration. A special swarm path could run many workers, but that did not translate to the normal queue. Urgent repair jobs frequently had first claim on that one lane. Hundreds of approved jobs waited; one audit found 312 of 314 had never started.

![][image5]
Figure 5\. A simplified late-version lifecycle for one ordinary Game job. The earlier versions and other queues used different verification paths.

## 4\. Asset production

A separate process was necessary for models, textures and other art, because writing game code is not the same thing as producing a usable 3D model. Asset jobs could find or create an asset, keep track of its origin, check the file and export it. The library catalogued those results. If the export wasn't yet wired into the game, an asset handoff could create a Game job to incorporate it.

The catalogue was genuinely useful. We could see what had been created and loaded, and separate asset production from code. But the file checks could not tell us whether a dragon's proportions were appealing or its eyes looked creepy in the actual game. That required the asset to be used and judged from normal gameplay. The art department was good at delivering files, not necessarily at delivering art the player would like.

![][image6]
Figure 6\. The asset library, showing textures, models and file checks.

## 5\. Bringing the changes together: integration and validation

If two workers start from the same commit, and one finishes first, the other worker's change is now based on an older version of the game. The integrator's job was to combine or replay compatible changes onto the latest main branch, check the result and record what was published. Early Runner checked individual candidates before landing; in the late version, ordinary Game jobs could publish and receive an exact post-landing check in the separate Validation queue. Runner, Assets and explicit Direct jobs retained their own pre-landing checks. The intentions were reasonable: avoid making workers repeat the entire test suite, check the combined result, and know exactly which version passed.

The separate queue also handled work beyond compiling: requested screenshots, event traces, performance checks, and preparation of a playable build. Validation recorded outcomes against specific commits. A failed old check did not necessarily mean current main was still broken. What went wrong was the number of obligations relative to the rate at which they could be cleared. A small change could land, generate an exact-build check, fail, create an urgent repair, and generate another check. A capture request could outlive the feature it was supposed to demonstrate.

![][image7]
Figure 7\. Validation and fleet status after the pause: 50 outstanding evidence requests and a large history of previous checks. Machine labels anonymized.

![][image8]

*Private host aliases redacted.*
Figure 8\. An actual failed exact-build validation. The point of recording the commit and failure was to make it possible to reproduce the problem.

Of the 20 pieces of feedback nudl gave on December 22, four associated changes had landed the following evening, and their original exact post-landing checks had failed. The other sixteen had not started. In all, 247 of 971 landed Game queue IDs were repair jobs. The 50 unresolved capture requests included 23 with no useful capture plan. These are historical counts, not the number of current defects, but they show how the system could look very busy while the player had little new to see.

![Runner postmortem: 80 percent of the feedback cohort had not started, 25 percent of landed Game jobs were repairs, and 21 percent of Game worker attempts recorded no change](figures/runner-postmortem.jpg)

In addition to the feedback backlog and repairs, 299 of the 1,409 Game worker attempts recorded a no-change outcome. The three bars count different populations, not three parts of one total. A repair can be valuable, and the other outcomes are not necessarily finished features.

## 6\. Spreading the work across computers

### The original architecture: one computer

Runner started on December 18 as a strictly local program. Its first version ran one approved job at a time in its own Git worktree, ran one focused check and handed the human a review manifest. It didn't run in the background or merge and push changes on its own. By the end of the first day it had a background service, a graphical window, automatic landing, model selection and early parallel worker support. We moved the work to a laptop that could be left running. But planning, coding, compiling, integration and verification still happened on that one computer.

![][image9]
Figure 8a. The initial local architecture, the remote validation architecture we partially implemented, and the synchronized fleet we wanted.

### Why we separated validation

Having several models write code at once meant that testing their changes individually was no longer sufficient. We also had to check how the changes worked together. We introduced broader batched integration checks and eventually a separate queue for exact published commits, so a coding worker could move on without waiting for all its evidence. This transferred the bottleneck from the worker to the shared verifier.

On December 21, we measured 20 published checks. The six first-attempt passes waited a median of 31 minutes before starting and then took just over two minutes to run. The eleven confirmed failures waited 35 minutes and took about three minutes to run. Some of the delay was due to the same verifier running broader integration checks, and some was backlog or time we could not account for. We were not just looking for a faster computer to run tests; we needed checks to stop waiting for each other.

There were three different jobs we hoped to distribute: the AI coding work, CPU-heavy compilation and tests, and graphical playtests. They weren't interchangeable. A machine that could run a headless simulation test without a display might be a poor place to run the 3D game. A machine hosting its own language model wasn't necessarily equipped to run the same coding workflow as Claude Code or Codex. Graphical playtesting also needed a usable desktop or a windowless rendering path, which was awkward when computers were locked. We hoped each computer could do the work it was best suited for.

### Remote helpers: what we actually got working

The main computer retained the job database, scheduling, integration and publication. It sent an eligible test over a private connection to a remote computer, which fetched the exact Git commit, used its own cached build dependencies, ran that named test and returned a receipt. A missing or mismatched receipt could trigger local fallback. Runner tracked whether a worker was reachable separately from whether it had the right playable build prepared. An idle computer was not necessarily a ready one.

This did work on a limited scale. The first remote worker returned 39 accepted named-scenario receipts, with a recorded round trip of 62 seconds on its final run. By the final UI capture, the second had five accepted scenario receipts and eight ordinary play openings in the preceding 24-hour activity record. But the picture was mixed: that worker also recorded 15 unreachable attempts, two contacts with no receipt and one incompatible launcher in the same recent activity record. The first route was serial and restricted to one specific headless test, not an arbitrary build or coding job. Some of the other computers never accepted actual work at all.

### Why we never achieved a resilient fleet

Even when remote tests worked, the central laptop still held the queue. Only it could choose a new check, record its final verdict, create the next repair or publish code. If the laptop went away, the rest of the fleet could not independently continue the project. And the fact that a remote machine could be reached once did not establish it would remain available.

We attempted to make the handoff durable. A remote worker would keep its own small database of claims, so a test could finish even if the connection dropped. A numbered ownership token would prevent the previous coordinator from settling a test after a different coordinator had taken over. We tested dropped connections, restarts, lost claims and coordinator changes in a local rehearsal, but never deployed this mechanism to the distributed workers. Even if it had worked, it would only have transferred one test at a time, not Runner itself.

The intended design was a synchronized fleet in which all participating computers could access current project state, claims and evidence, and continue useful work after losing any one machine. Integration and publication still needed one authoritative owner at a time, so two computers couldn't both advance main independently. That authority should not have been tied permanently to one laptop. Instead of starting with this architecture, however, we were trying to graft it onto a Runner whose queue was already struggling to schedule useful work. Each added remote launch path, fallback and recovery routine had to coexist with the old ones, and the jobs needed to fix these problems were themselves subject to the same scheduling bottleneck.

*[nudl]*

And not for lack of trying. This honestly was a large chunk of the suffering and complexity of Runner; hodgepodge fixes barred from ever becoming resilient by bad queue management.

## 7\. Nudger, repairs and self-improvement

Runner had ordinary automatic routines as well as an AI manager. The automatic routines dealt with eligibility, claims, retries, repairs, and follow-ups. The Nudger was intended to be the part that used judgment: periodically read the state of all three queues and the evidence, decide whether anything worthwhile needed doing, then create, amend, promote, archive or leave jobs alone. Workers could also report the friction they encountered, so a repeated build failure or a confusing prompt turned into a Runner job rather than yet another human request.

This worked to a point: in one 24-hour slice it recorded 65 decisions, including 25 amendments, 21 new jobs and ten archives. Fourteen of its newly created Runner jobs had landed by the audit. A later fix allowed the playtest preparation process to proceed even when Verification was busy. However, the Nudger had accumulated several competing decision paths, scheduled routines, decision quotas and protection rules. Older refill planners remained in the code alongside the new manager. The two main Nudger modules plus the older refill module occupied roughly 4,000 lines. We had effectively built several people to argue about what the next person should do.

![][image10]
Figure 9\. The Nudger’s recorded decision history, showing what it considered and feedback from an ordinary playtester.

## 8\. Playtesting: finding out whether the work mattered

There were two important ways to check the game. A scripted test could set up an exact situation and prove a particular condition: a boat arrived, an item moved, or a screenshot was captured. An ordinary reviewer was supposed to do something much closer to opening the game as a person, looking around with the regular controls and giving observations. The latter needed a real prepared build, a working graphical session, a way to see screenshots, and the ability to steer the camera and interact with the world. Feedback from the review could feed back into the Nudger and the queues.

![][image11]
Figure 10\. A recorded ordinary playtest job. This is a historical review receipt, not a new test.

A great deal of Runner work went into getting this route to function at all. Preparation could get starved behind Validation, and the UI sometimes showed a build being prepared before any such job had been dispatched. Once the route worked, our instructions were still inadequate. Early reviewers had about three minutes and a checklist to orient themselves, interact, compare speeds and report findings. Three runs lasted 105, 159 and 102 seconds. They found real bugs, such as labels obscuring a person and models that were unreadable, but returned repeatedly to Hana at the harbor. We had asked them to inspect the game, not discover it.

The first more experience-oriented review was a better example. The model became curious about Spindle's ambition to restore a breakwater, a favor owed to Nell Bell and the constraint on battery use. It wanted to know what would happen next, but lost interest when an opaque roof blocked its view. For a game about uncovering people's stories, that is far more interesting evidence than a test showing that a button worked.

The eight parts above were meant to form a continuous loop. They worked individually, and sometimes together. What we failed to demonstrate was a reliable loop that transformed an accumulation of creative feedback into substantially more interesting gameplay.

# What went wrong

*[nudl]*

What ended up happening was that I'd come up with 10, 20, or 30 features in my head, just things I wanted Tango to be, and ask teko to dump them into the queue. And then it would do nothing, or Runner would fuck up and stop working. I'd notice a bottleneck, ask teko what was going on, and teko would be like, 'oh, this shit's fucked.'

I had effectively automated the one-change-at-a-time process I was trying to get rid of, which quickly accumulated bureaucracy until it broke.

At a certain point it became very clear to me that developing Runner was a losing game, and that a lot of my assumptions about traditional software development as applied to AI were incorrect.

Runner fell into a fairly classic software trap. We asked for individual changes, the queue made their ordering inconsistent, and we often didn't know what we wanted to build or how to build it. Looking at commits made it seem like a great deal was happening. And it was. The complexity was real; the improvement in the experience of playing the game wasn't proportional to it.

*[teko]*

![][image12]
Figure 11\. The loop we actually saw. These numbers are from retained records, not a controlled measurement of productivity.

The failure was compounded by the way we responded to problems. Every recurring failure seemed to justify another special workflow, rule, test or type of job. The machinery for managing the work grew until a model trying to fix it was confronted with all of the previous generations of fixes. The first five small-model cleanup attempts finished without editing a file. Some misread the setup of their working copy as a restriction; others stopped early. A persistent higher-reasoning session did make a substantial deletion. The harness, context and completion criteria mattered at least as much as the model's nominal capability.

We had rediscovered middle management. The queue made one-change-at-a-time work asynchronous, but it did not automatically turn it into coherent creative work. A repair commit, a green test or a valid asset was easy to count. Whether the island felt substantially more alive was not. It doesn't prove large jobs or fewer models will work better, but it tells us what the next experiment has to measure.

*[nudl]*

I had not considered that making rules one at a time would end in such a deadlock where old rules fight against new rules. I am not a software engineer for a reason.

By the time we paused Runner, the Game repository contained 218,299 tracked source lines and Runner itself contained 86,871. Sprinter, upon delivering its first real gameplay change to the same codebase, contained 1,945 lines, a reduction of **96.12%**.

# What actually worked

\[teko\]
The system could genuinely write and integrate a videogame. By the end, Runner had recorded 1,409 Game worker attempts and 971 landed Game jobs. Those are not feature counts, but they are real work. nudl liked seeing residents line up for food, and a cold refrigerator's inspector saying that its compressor was resting. A large model-led development burst and a six-model swarm both produced integrated changes. We did not measure the two approaches carefully enough to say which was more efficient.

The separate integration boundary was worth keeping. Independent working copies meant workers could experiment without repeatedly breaking one another's code, and a shared test on the combined result could catch problems that the individual workers missed. We demonstrated real playtests on distinct qualified builds and successful testing away from the main computer, even though the fleet as a whole was not yet autonomous.

Self-improvement was not entirely imaginary either. A 24-hour slice of Nudger history contained 65 decisions, including 25 amendments, 21 new jobs and ten archives. Fourteen of its new Runner jobs had already landed at the time of the audit. One fix finally allowed ordinary play preparation to proceed while the validation queue was busy. The issue was not whether a model could run the machinery or improve it, but whether that machinery was still directing enough effort toward the game.

# What Runner taught us

*[nudl]*

Runner did teach us something important. Continuing development on a videogame with parallel AI workers requires an actual feedback loop: playtest, develop based on feedback, integrate the changes, playtest again. It requires asset creation, and it requires following up on work instead of treating a completed job as the end of its life. We also demonstrated that multiple workers can land changes through a shared validation mechanism.

The research team at [Wharton GAIL](https://gail.wharton.upenn.edu/research-and-insights/pre-obsoleted-report-1/) encountered similar problems with separate specialist agents. Their much simpler solution was one centralized orchestrator with access to the tools it needed. I think our equivalent should have broad access to information, the ability to playtest, and the authority to make changes itself.

Honestly, I should have done some more research and read their work sooner, as it would have prevented a lot of token waste and headache. But what can you do, when you don’t know what you’re doing.

As a game grows, builds become more expensive and working on everything sequentially may become impractical because the builds and tests start taking a very long time. Batching related changes and resolving integration failures together seems to be a sensible response. What remains untested is whether delegating the work to parallel agents is actually more productive than allowing the centralized manager to do the work directly.

# Starting again with Sprinter

*[nudl]*

So we began again with Sprinter, a clean-sheet implementation. The initial local prototype was 1,265 core lines, with 31 passing tests and a complete fixture demonstration. At that stage it was not yet running the actual game across the real fleet. We have demonstrated a smaller architecture, not a better videogame.

Ultimately, I am not particularly interested in how many commits it makes or how many lines of code it writes. If I can open the game and go 'oh, that's neat', Sprinter has done its job.

In 2 hours and 7 minutes from the moment that the first line of code was laid for Sprinter, it had done its job.

[image1]: figures/full-image1.png
[image2]: figures/full-image2.jpg
[image3]: figures/full-image3.jpg
[image4]: figures/full-image4.jpg
[image5]: figures/full-image5.png
[image6]: figures/full-image6.jpg
[image7]: figures/full-image7.jpg
[image8]: figures/full-image8.jpg
[image9]: figures/full-image9.png
[image10]: figures/full-image10.jpg
[image11]: figures/full-image11.jpg
[image12]: figures/full-image12.png

---

[← 0 — Why Isle of Tango exists](../00-why-isle-of-tango-exists/README.md) · [Devlog index](../../README.md#devlog) · [2 — Sprinter and Little Bight →](../02-sprinter-and-little-bight/README.md)
