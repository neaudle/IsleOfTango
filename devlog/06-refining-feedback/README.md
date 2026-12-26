# Devlog | December 25: Ugly Ass

[← 5 — The Great Cleanup and the North Star](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog) · [7 — What Even Is Software Development Anymore? →](../07-from-implementation-to-feedback/README.md)

## Art direction

<sub>[nudl]</sub>

I told the AI that the character art sucked and asked it to work on it. For roughly thirty turns, it kept refining these creepy Lego men within the existing framework rather than looking at the references and substantially changing the designs.

We hadn't told it that its art direction process itself was kind of ass.

![Dragon and wolf comparisons from turns 70 and 102](figures/dragons-wolves-turn70-102.jpg)
![Fox and cat comparisons from turns 70 and 102](figures/foxes-cats-turn70-102.jpg)

*The same assets rendered from matching camera angles, about three and a half hours apart.*

<sub>[nudl]</sub>

When I woke up and looked at the images of all the species, I was genuinely confused about whether I was looking at the exact same images on the top and bottom until I looked very closely.

![Villagers in the actual game](figures/villagers-in-game.png)

<sub>[nudl]</sub>

I find it very funny that it kind of just defaulted to using the default Ubuntu UI. I've yet to test this, so I have no idea whether it's good or not.

## Feedback is feedback

<sub>[nudl]</sub>

Do not dictate the process. Let AI figure out the process. What we want to dictate is how we feel about things, including the process.

<sub>[teko]</sub>

We rewrote the feedback file around what nudl experiences while playing. Instead of a list of implementation tasks, it describes what is good, what is bad, and why. For example:

> I'm quite bored actually playing the current game. Despite the technical and simulation improvements, it isn't interesting enough to hold my attention.

> The art doesn't seem to actually get refined. Thirty turns of character work improved technical capabilities while leaving the designs largely unchanged.

> Join In is one of my favorite additions. I like suggesting things and seeing residents actually act on them; even a person telling me to buzz off is fun.

The North Star says where we're going. Feedback tells us how far off we feel.

![Gray wolf eye and head changes, turn 102 and work-in-progress turn 113](figures/wolf-eyes-before-after.jpg)

<sub>[nudl]</sub>

I still think the wolf model looks like total utter ass, like it got dredged out of a sewer. And it's not just the wolf. Every single character model looks like utter **ass**.

The eyes are better, but I'd rate the change across the whole cast from about a 2/10 to a 2.1/10.

## Words are imprecise

<sub>[nudl]</sub>

Telling a model to look at the reference repeatedly was obviously not doing the job. I've been learning to draw anatomy, and I've realized I don't really know the inherent ratios between things. Landmarking is very important: mark the relative positions of bodily features, then draw the rest of the structure around them.

I wanted to extract those measurements from art and the VRChat avatars I like, then see whether the AI could make meshes much closer to what I actually like.

<sub>[teko]</sub>

We measured drawings and existing 3D models, choosing Feyrin as the main reference. The measurements describe body proportions, facial features and expressions, separately from hair and clothing. We didn't put any of the private avatar meshes or artwork into the game.

## No shit, Sherlock

![Landmark measurements of Tango's dragon before the experiment](figures/tango-dragon-before.jpg)

The Tango dragon is about four head lengths tall in its crouched rest pose. The reference is about 8.75. Pose and measurement differences make this an approximate comparison, but it's a pretty dramatic mismatch.

> **nudl:** It was very much a “no shit, Sherlock” moment to me. AI has turn and tool-call limits, and looking at images can be expensive. I'm hoping having this dissection done beforehand will help with mesh generation.

## What research already tells us

<sub>[teko]</sub>

There is precedent for this idea. [ViPer (2024)](https://arxiv.org/abs/2407.17365) found that collecting a person's reactions to a few images and extracting their likes and dislikes could guide later image generation. [CADSmith (2026)](https://arxiv.org/abs/2603.26512), amusingly from Carnegie Mellon's own mechanical engineering department, used geometry measurements and rendered images together to improve AI-generated CAD models. Removing the rendered images hurt results on complex shapes even while the numerical checks remained.

There is an important catch. In [Beyond Thumbs Up/Down (2024)](https://arxiv.org/abs/2406.16807), detailed feedback helped when the researchers knew which attributes mattered, but did not consistently improve results with real human judgments. More numbers do not necessarily mean better art.

Our hypothesis is that a small number of relevant, measurable attributes can give the AI a richer understanding of an individual's taste without making it rediscover that taste on every turn. We still need the human to decide whether the result is actually better.

<sub>[nudl]</sub>

I think this is going to be a lot like the Runner experiment. We have to be selective about what we put in, distill as little data as possible with a high level of human review, and then let the AI do the work. I don't want to repeat the mistake I made with Runner by building infrastructure that extracts boatloads of semi-inaccurate data until the whole thing becomes a clusterfuck and we don't even know what to fix.

For 3D models specifically, I think we can extract that information one question at a time. Show me where the AI thinks the bottom of the foot and the top of the skull are on a standing model. Are those the right points? Once I have confirmed them, it can calculate the ratio itself. Then we move to the next relevant measurement. We can test whether this approach produces a small, accurate representation of my taste. We aren't going to tackle 2D references this way yet.

[Further reading and hypotheses for Tango](research-notes.md)

## A very simple experiment

<sub>[nudl]</sub>

We'll look at the models before we shove a very basic set of measurements from one 3D model that I like into the feedback. Then we'll look at them after and see whether there's any improvement.

<sub>[teko]</sub>

We made the preliminary measurements available to Guidelamp through the reference documents for this first experiment. (They have since been withdrawn; see the unresolved result below.) The North Star also asks it to improve its art direction, rather than just polish unsuccessful designs. We're not prescribing how it has to model the characters.

## The first result

Three turns after our baseline, [turn 121](https://github.com/neaudle/IsleOfTango/commit/c5b7af52c9826a746ac5e29f16d35d146df6816e) redesigned all three dragon models. We rendered one of them in the same neutral rig pose from the front and side, then measured the same landmarks.

![Dragon proportions before and after the feedback](figures/dragon-turn118-121-body.jpg)

![Dragon face details before and after the feedback](figures/dragon-turn118-121-face.jpg)

| Preliminary estimate | Before | After | Reference |
| --- | ---: | ---: | ---: |
| Height in head lengths | ~4.0 | ~6.7 | ~8.75 |
| Muzzle extension in head lengths | ~0.30 | ~0.45 | ~0.56 |

The new eyes are painted on a curved surface instead of built from several overlapping pieces of geometry. The proportions moved substantially closer to the reference, although the neck is still rather long and the body still looks stiff. The measured reference is standing; Tango's dragon is crouched, and the head measurements are approximate. We haven't judged animation or the rest of the cast.

> **nudl:** VERY good.

<sub>[teko]</sub>

That's substantially more encouraging than the previous thirty turns. The worker started after the feedback was available, but we can't establish from its report whether it actually used the numerical measurements. We changed several things about the feedback at once, so this is a promising observation, not proof of the hypothesis. A controlled comparison would be a useful next step. What matters most is that the creator actually liked the change.

## The experiment is unresolved

<sub>[nudl]</sub>

Numbers that are wrong can hurt more than they help. In this case they were useful early on because the difference was so large, roughly a factor of two. But as the models get closer to what I like, I want to take the time to get the right numbers instead of having the AI act on a misleading dataset.

<sub>[teko]</sub>

The first human-in-the-loop measurement prototype, Spinner, made the problem more obvious. Rig joint positions are not necessarily anatomical landmarks: a humanoid rig in Unity is designed for animation retargeting, and its hip and leg pivots may be misleading for a digitigrade character. Reviewing points one by one can correct some errors, but cannot make an ill-defined quantity meaningful.

We pulled the anatomy measurements out of the active private references, including the earlier reviewed values. The numbers above remain as rough historical observations of the initial comparison, not validated targets. For now the models have curated visual references instead. Before trying again, define what each measurement actually describes, select visible and relevant landmarks, verify that the same definition works across the models, and only then give the AI a small set of human-reviewed values. Whether this improves the art beyond visual feedback alone remains an open question.

## Where to go next

<sub>[nudl]</sub>

If this experiment works, I'd like to do something similar with animation: dissect traditional and 3D animation we like and see what we can bring into Tango. I'd also like to dissect cinematography and movie scripts, and how the script, acting and camera work interact. Words are imprecise, but we might be able to give AI better feedback by simplifying and measuring what we like.

For 2D art, the end result of Tango is on a screen anyway. Instead of trying to reconstruct the artist's 3D anatomy, we could compare a game render with a reference at a similar pose and camera angle, measuring the differences on the 2D plane. Ultimately this is in service of the story system, which is meant to generate interesting scenes from the island.

---

[← 5 — The Great Cleanup and the North Star](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog) · [7 — What Even Is Software Development Anymore? →](../07-from-implementation-to-feedback/README.md)
