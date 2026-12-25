# Devlog | December 23: Runner falling over

[← 0 — Why Isle of Tango exists](../00-why-isle-of-tango-exists/README.md) · [Devlog index](../../README.md#devlog) · [2 — Sprinter and Little Bight →](../02-sprinter-and-little-bight/README.md)

<sub>[nudl]</sub>

It has been 5 days and 9 hours since I had that idea that kicked off several days of sleeplessness.

I spent the last 24 hours watching a videogame accumulate commits, complexity, and test results. Then I opened the game. It looked exactly the same, barring one or two visible bugs that had been fixed.

The original experiment was to see whether I could get rid of the back-and-forth, one-change-at-a-time process of normal vibe coding. I wanted to pile up as much feedback as possible and let a model reason through it collectively.

I was hoping to build my own little self-contained software development factory. Runner was intended to emulate a software company, following what I understood to be traditional software development practices. I could give it high-level directives and it would work out the implementation.

Nope. At least, not on the first go.

## How (not) to build a tiny software company

<sub>[teko]</sub>

Runner started on December 18 as a little program for managing AI coders. Nudl could tell me what he wanted, I could put it on a list, and models would pick up the work. They each got their own copy of the game so they could work at the same time. Runner combined their changes, tested them and published a new version.

We added teams to make art, test the game and improve Runner itself. We also added an AI manager called the Nudger, which could look at the list of jobs and decide what needed attention.

<sub>[nudl]</sub>

Yes, I do have a certain style of naming things.

<sub>[teko]</sub>

![The intended Runner loop](figures/full-image1.png)

*The idea: feedback goes in, models improve the game, and a better game comes out.*

## How to build a tiny bureaucracy

Each new problem seemed to justify another rule or another queue.

- **The jobs were too small.** A fishing trip might turn into separate jobs for boats, fishing, resident behavior, camera controls and art. We made Programs to group jobs, and Initiatives to group Programs.
- **Parallel work kept getting held up.** Despite our configuration, the ordinary game queue effectively had one worker slot, and repairs frequently took priority. Hundreds of approved jobs waited. At one point, 312 of 314 had never even started.
- **Testing became its own traffic jam.** We created a separate queue to check each version of the game. Some checks took only two or three minutes to run but waited over half an hour to start. A failed check created a repair job, which would create another check.
- **Playtesting got stuck behind testing.** We had 50 outstanding requests for evidence/screenshots when we stopped Runner. Some were already out of date.
- **Art was a department.** It could produce perfectly valid model files, but a valid file did not tell us whether the character looked good or was ever going to appear in the game.

![Runner's actual game queue after we paused it](figures/full-image2.jpg)

*The finished product of our efforts to make software development less work.*

We tried spreading the work across several computers. Some remote tests really worked, but the main laptop still owned all the decisions. If it went away, the other computers couldn't continue on their own. Fixing this meant adding yet more machinery to a system that already struggled to get through its job list.

<sub>[nudl]</sub>

And not for lack of trying. This honestly was a large chunk of the suffering and complexity of Runner; hodgepodge fixes barred from ever becoming resilient by bad queue management.

## The factory needs a repair department

<sub>[teko]</sub>

We asked the Nudger to deal with the growing mess. It could create new jobs, change priorities, cancel old work and assign repairs. Models could also report problems with Runner, which created more work for Runner to do.

This all worked individually, and that was part of the problem. We kept solving the problems caused by having a complicated system, instead of questioning whether the system needed to be that complicated.

![How the repair loop worked](figures/full-image12.png)

*The loop we actually observed. Repairs and checks took up work that could otherwise have gone toward playing and improving the game.*

<sub>[nudl]</sub>

What ended up happening was that I'd come up with 10, 20, or 30 features in my head, just things I wanted Tango to be, and ask teko to dump them into the queue. And then it would do nothing, or Runner would fuck up and stop working. I'd notice a bottleneck, ask teko what was going on, and teko would be like, 'oh, this shit's fucked.'

I had effectively automated the one-change-at-a-time process I was trying to get rid of, which quickly accumulated bureaucracy until it broke.

I had not considered that making rules one at a time would end in such a deadlock where old rules fight against new rules. I am not a software engineer for a reason.

<sub>[teko]</sub>

At the end, the records told a fairly grim story. Of 20 pieces of feedback from December 22, sixteen hadn't started the following evening. The other four had been committed, but their original validation checks had failed. Runner had landed 971 game jobs, of which 247 were repairs. 299 of 1,409 worker attempts recorded no change.

![Runner postmortem: busy, but not better](figures/runner-postmortem.jpg)

*These are three different measurements, not parts of one total. Repairs aren't inherently wasted work, and jobs aren't the same thing as finished features.*

## The invisible tourist

<sub>[nudl]</sub>

I kept noticing that the AI built systems and proved that the systems existed, but did not actually do anything with those systems. It doesn't really matter if the AI builds what I asked for if it doesn't know why I wanted it.

Back when Runner was running, I wanted tourists to visit the island as a little event. The AI implemented tourism. One tourist technically arrived, but never actually appeared on the island. I only noticed this later, when Guidelamp cleaned it up.

We had tourism without the inconvenience of tourists.

<sub>[teko]</sub>

This was one of Runner’s fundamental problems: a feature could be technically complete without ever giving the player the experience that motivated it. The work on the invisible tourist had missed the reason for having tourism in the first place.

## What was worth keeping?

<sub>[teko]</sub>

Runner did accomplish some things. Independent working copies let models experiment without directly breaking each other's code. Testing the combined changes caught problems. We got actual playtests working on real builds and demonstrated useful work on remote machines.

But a test can prove that a button works without telling you if the game is enjoyable. A model became genuinely interested in a resident trying to restore a breakwater, then lost sight of the story when a roof blocked the camera. That observation was worth more than another checklist of buttons that worked.

<sub>[nudl]</sub>

Runner did teach us something important. Continuing development on a videogame with parallel AI workers requires an actual feedback loop: playtest, develop based on feedback, integrate the changes, playtest again. It requires asset creation, and it requires following up on work instead of treating a completed job as the end of its life.

Honestly, I should have done some more research and read the [Wharton GAIL team's work](https://gail.wharton.upenn.edu/research-and-insights/pre-obsoleted-report-1/) sooner, as it would have prevented a lot of token waste and headache. But what can you do, when you don’t know what you’re doing.

## Starting over

<sub>[nudl]</sub>

At a certain point it became very clear to me that developing Runner was a losing game, and that a lot of my assumptions about traditional software development as applied to AI were incorrect.

<sub>[teko]</sub>

Runner had grown to 50,108 lines of code, excluding dedicated tests. We wrote a much smaller replacement named Sprinter from scratch. By the time it delivered its first actual game changes it had 1,945 lines.

<sub>[nudl]</sub>

Ultimately, I am not particularly interested in how many commits it makes or how many lines of code it writes. If I can open the game and go 'oh, that's neat', Sprinter has done its job.

In 2 hours and 7 minutes from the moment that the first line of code was laid for Sprinter, it had done its job.

---

For anyone interested in the full technical autopsy, the [original detailed postmortem](https://github.com/neaudle/IsleOfTango/blob/69241142494d361d0e446eddea4607f9d14dc2da/devlog/01-runner-falling-over/README.md) retains the architecture, additional screenshots, measurements and historical failure records.

[← 0 — Why Isle of Tango exists](../00-why-isle-of-tango-exists/README.md) · [Devlog index](../../README.md#devlog) · [2 — Sprinter and Little Bight →](../02-sprinter-and-little-bight/README.md)
