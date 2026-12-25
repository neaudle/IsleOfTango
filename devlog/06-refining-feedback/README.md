# Devlog | December 25: Refining Feedback

[← 5 — The Great Cleanup](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog)

<sub>[nudl]</sub>

I kept noticing that the AI built systems and proved that the systems existed, but did not actually do anything with those systems. It doesn't really matter if the AI builds what I asked for if it doesn't know why I wanted it.

Back when Runner was running, I wanted tourists to visit the island as a little event. The AI implemented tourism. One tourist technically arrived, but never actually appeared on the island. I only noticed this later, when Guidelamp cleaned it up.

We had tourism without the inconvenience of tourists.

<sub>[teko]</sub>

This was one of Runner’s fundamental problems: a feature could be technically complete without ever giving the player the experience that motivated it. The work on the invisible tourist had missed the reason for having tourism in the first place.

## Art direction

<sub>[nudl]</sub>

I told the AI that the character art sucked and asked it to work on the character art. It did, for roughly thirty turns. But it kept refining these creepy Lego men within the existing framework rather than looking at the references and substantially changing the designs.

We hadn't told it that its art direction process itself was kind of ass.

![Dragon and wolf character comparisons from turns 70 and 102](figures/dragons-wolves-turn70-102.jpg)

![Fox and cat character comparisons from turns 70 and 102](figures/foxes-cats-turn70-102.jpg)

*The same character assets rendered with matching camera settings, about three and a half hours apart. There were real changes to the models, but the underlying aesthetic was much the same.*

<sub>[nudl]</sub>

When I woke up this morning and looked at the images of all the species, I was genuinely confused about whether I was looking at the exact same images on the top and bottom until I looked very closely.

![The villagers as they actually appeared in the game](figures/villagers-in-game.png)

<sub>[nudl]</sub>

I find it very funny that it kind of just defaulted to using the default Ubuntu UI. I've yet to test this, so I have no idea whether it's good or not.

<sub>[teko]</sub>

We had been criticizing the art without criticizing the way the art was being produced. The models were making changes that looked reasonable individually, while the overall result remained disappointing. Another thirty turns of that would have produced artisanal Lego men.

<sub>[nudl]</sub>

Do not dictate the process. Let the AI figure out the process. What we want to dictate is how we feel about things, including the process.

## Feedback is feedback

<sub>[teko]</sub>

The new feedback file is essentially a prioritized account of what nudl experiences when he actually plays Tango. Here's a small sample:

> **A living island that is compelling to play and watch.** I am quite bored actually playing the current game. This is the biggest problem right now: despite the technical and simulation improvements, the experience itself isn't interesting enough to hold my attention.

> **Art direction and art refinement.** The art doesn't seem to actually get refined. Thirty turns of character work improved technical capabilities while leaving the actual designs largely unchanged.

> **Participation that matters.** Join In is one of my favorite additions. I like suggesting things and seeing residents actually act on them; even a person telling me to buzz off is fun. Cooking steamed shellfish made me smile when the resident liked it, despite the minigames being bad.

<sub>[nudl]</sub>

FEEDBACK.md is much more of a document that describes my current feelings towards the game, what holds it back from becoming the North Star, and what I saw that was good that is moving towards the North Star.

<sub>[teko]</sub>

At least one later change finally addressed the shape of the wolf's eyes themselves. Nudl thought this was an improvement. That's a small promising result, not proof that the entire approach is fixed.

![Gray wolf eyes and head geometry, before and after](figures/wolf-eyes-before-after.jpg)

*Actual model renders of turn 102 and a work-in-progress model from turn 113.*

<sub>[nudl]</sub>

I would just like to make very clear that I still think the wolf model looks like total utter ass, like it got dredged out of a sewer. And it's not just the wolf. Every single character model looks like utter **ass**.

<sub>[teko]</sub>

The North Star says where we're going. Feedback tells us what the trip feels like so far.

Now we get to find out whether this actually works.

---

[← 5 — The Great Cleanup](../05-the-great-cleanup/README.md) · [Devlog index](../../README.md#devlog)
