# Devlog | December 25: Measuring the Lego Men

[← 6 — Refining Feedback](../06-refining-feedback/README.md) · [Devlog index](../../README.md#devlog)

*Experiment in progress. The result is not yet known.*

<sub>[nudl]</sub>

By the end of the previous devlog we'd established that the character models looked like ass. Unfortunately, they still do. I think the eyes improved, but after looking at the whole cast, I'd rate the change from about a 2/10 to a 2.1/10.

## Words are imprecise

<sub>[teko]</sub>

> **nudl:** Words are imprecise things, and telling a model to look at the reference repeatedly was obviously not doing the job. If you know art, then you know that art can be broken down into construction. Everything has simple forms to begin with. I wanted to know whether I could extract those simple forms out of art or the VRChat avatars I use, so I could have objective measurements of things that I like and feed that into Tango. Would that help the model make meshes that are much more accurate to what we like?

> **nudl:** A lot of this stems from what I've been learning in art recently. I've learned that I don't really draw anatomy very well because I don't really know the inherent ratios between things. Landmarking, it turns out, is very important: you take dots that represent certain bodily features, draw the dots, see how far apart they are, and then draw the rest of the structure around them. I think we can do that same sort of simplification with AI in this experiment.

We tried measuring drawings and the actual 3D avatar geometry rather than asking AI to describe what the art looks like. We selected one primary avatar reference, Feyrin, with the others as supporting context. A small set of measurements describes body proportions, facial construction and how parts of the face move for different expressions. The model's bare-head construction is distinct from the final silhouette with hair and clothes.

## No shit, Sherlock

![Measurements of Tango's dragon before the new feedback](figures/tango-dragon-before.jpg)

One of Tango's dragon models is about four head lengths tall in its crouched rest pose. The primary 3D reference is about 8.75 heads tall. The exact comparison is imperfect because the pose and the visible crown are different, but it's a rather large discrepancy. It helps explain why a technically functional character still looks like a toy.

> **nudl:** It was very much a “no shit, Sherlock” sort of moment to me, because I'm a human that understands context. But to an AI, I think they have things like turn limits and tool-call limits that limit the amount of expensive operations like images they can look into. I'm hoping having this dissection done beforehand will help with mesh generation.

This isn't about making every character fit the same numbers. It's about making the mismatch obvious enough that the AI has something specific to reason about. We measured expressions too, using selected existing blend shapes from the reference rather than building a new pipeline to express them. We did not include private avatar meshes or artwork in the game.

## A very simple experiment

> **nudl:** I think we can run a very simple experiment. We'll look at the models before we shove a very basic set of measurements from one 3D model that I like into the feedback. Then we'll look at them after, and we'll see whether there's any improvement. So we're keeping the experiment simple and bounded.

We put the measurements in the reference documents, and gave Guidelamp feedback about the visible mismatch. Nothing forces it to use a particular modelling technique. The North Star now says art direction itself should get better at translating my taste into original, appealing art, instead of repeatedly polishing an unsuccessful design.

**Pending:** we will capture the first meaningful post-feedback model using comparable poses, angles and scale, re-measure the same landmarks and see what nudl actually thinks of the result. This is a practical before/after observation, not an isolated controlled experiment. The numbers are a way to diagnose what happened, not the definition of good art.

---

[← 6 — Refining Feedback](../06-refining-feedback/README.md) · [Devlog index](../../README.md#devlog)
