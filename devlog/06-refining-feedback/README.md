# Devlog | December 25: Refining Feedback

[← 5 — The Great Cleanup](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog)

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

The measurements are now available to Guidelamp through the reference documents. The North Star also asks it to improve its art direction, rather than just polish unsuccessful designs. We're not prescribing how it has to model the characters.

**Experiment in progress:** we'll compare the next meaningful character changes from matching angles, measure the same landmarks, and ask nudl if the art actually looks better. This is a before-and-after observation, not a controlled experiment. The numbers are a way to diagnose the problem, not the definition of good art.

<sub>[nudl]</sub>

If this experiment works, I'd like to do something similar with animation: dissect traditional and 3D animation we like and see what we can bring into Tango. I'd also like to dissect cinematography and movie scripts, and how the script, acting and camera work interact. Words are imprecise, but we might be able to give AI better feedback by simplifying and measuring what we like.

For 2D art, the end result of Tango is on a screen anyway. Instead of trying to reconstruct the artist's 3D anatomy, we could compare a game render with a reference at a similar pose and camera angle, measuring the differences on the 2D plane. Ultimately this is in service of the story system, which is meant to generate interesting scenes from the island.

## From implementation to feedback

<sub>[nudl]</sub>

It's interesting to me how the development process has changed.

**Traditional software development:**

1. Gather requirements.
2. Define features.
3. Implement them.
4. Gather feedback.

**AI-driven development, as we're experimenting with it:**

1. Define goals.
2. Communicate them in a way that a large language model can act upon.
3. Gather feedback.

The question has become: what is feedback? How can I get my thoughts from something in my brain into something that a large language model can interpret and act upon?

---

[← 5 — The Great Cleanup](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog)
