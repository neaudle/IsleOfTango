# Research notes: Making subjective taste easier to act on

[← Devlog 6 — Ugly Ass](README.md#what-research-already-tells-us)

<sub>[teko]</sub>

*December 25, 2026. This is a reading note, not a report of Tango experiment results. The findings below come from different tasks and models; the application to Tango is our hypothesis.*

## What has actually been learned

### 1. Preferences can be captured once and reused

[ViPer: Visual Personalization of Generative Models via Individual Preference Learning (Salehi et al., ECCV 2024)](https://arxiv.org/html/2407.17365v1) converts free-form comments about images into liked and disliked visual attributes. Its human studies favored personalized generations over alternatives; the authors show an example where eight informative comments were enough to capture much of one user's taste. It uses a specially trained preference extractor and conditions an image generator, not a general-purpose coding agent.

[Personalizing Text-to-Image Generation to Individual Taste (Maerten et al., 2026 preprint)](https://pamela-bench.github.io/) tested a personalized image scoring model using roughly 70,000 ratings. In a blinded comparison, personally optimized images beat the initial images, while two generic aesthetic scoring models produced less preferred results than the originals. The authors found that optimizing a generic score could produce an oversaturated, stereotypical AI aesthetic.

**For Tango:** retain compact, reusable descriptions of the creator's likes and dislikes, with concrete examples. A preference for one artistic feature should not accidentally become a requirement for every species or scene.

### 2. The feedback has to identify the actual problem

[Beyond Thumbs Up/Down (Collins et al., 2024)](https://arxiv.org/html/2406.16807v2) compares broad quality judgments with more specific feedback. In its real-preference experiment, a comparison of images selected by the two types of reward models found practically no difference in preference; about half the judgments were undecided. In a separate artificial experiment, the researchers knew which characteristics determined quality. Using the relevant attributes helped, while choosing the wrong attributes sharply degraded performance. Adding irrelevant attributes provided little benefit.

This was a study of reward models, not a test of feeding measurements to an LLM. Nevertheless, it is strong reason not to treat every possible measurement as valuable. The hard part is finding which measurements reflect the creator's judgment.

**For Tango:** start with conspicuous discrepancies in head, face and body proportions, rather than an exhaustive anatomy database. If a measurable difference improves without the character looking better, reconsider the attribute or the construction of the model.

### 3. Geometry and visual inspection complement each other

[CADSmith (Barkley, Loghmani and Barati Farimani, CMU, 2026 preprint)](https://arxiv.org/html/2603.26512v1) had coding agents create and review CAD parts. Its 100-task benchmark compared single-pass generation, the full system without rendered images, and the full system with visual inspection. Median volumetric overlap with the reference rose from 0.8085 in the single-pass version to 0.9629 in the full system. Removing visual inspection particularly hurt complex parts. The full system also uses additional prompts, tools and a refinement loop, so this is not an isolated test of measurements alone. Industrial geometric accuracy is not the same as artistic quality.

[LL3M: Large Language 3D Modelers (Lu et al., 2025)](https://arxiv.org/html/2508.08228v1) is close to Tango's existing Blender workflow. Its agents generate editable scripts, inspect renders and accept human corrections. The humanoid example in Appendix E required repeated corrections to features and attachments. The authors attribute this partly to weak spatial understanding.

[BlenderWorld (Fang et al., October 2026 preprint)](https://arxiv.org/abs/2610.23986) evaluates frontier models on 223 Blender tasks using multiple views, specific checks and overall visual quality. It finds that agents still struggle with precise spatial construction even when they understand the general request.

**For Tango:** render the actual assets and compare the same landmarks under comparable conditions. Neither a passing technical test nor a close numerical match guarantees good art.

## If the first experiment works

- **Animation:** [Learning Motion Style Synthesis from Perceptual Observations (Torresani et al., NeurIPS 2006)](https://papers.nips.cc/paper_files/paper/2006/hash/d4a897919a124958e699170b2b1dc8f2-Abstract.html) demonstrated that movement style can be mapped to animation parameters using Laban Movement Analysis. [Data-driven Inverse Kinematics using Laban Movement Analysis (Şahin et al., 2026)](https://doi.org/10.1016/j.cag.2026.104643) translates movement qualities into continuous controls and evaluates perceived character traits. Try a small set of observable qualities such as timing, spacing, stance and anticipation for a motion the creator likes.
- **Cinematography:** [Barry Salt's Statistical Film Analysis](https://cinemetrics.uchicago.edu/article/9890e39c-ead0-49ff-a800-37d83723836a) provides methods for measuring shot durations, framing, camera movement and cut types. [MovieNet](https://movienet.github.io/index.html) combines scene, character, shot and screenplay information. [ScriptViz (Rao et al., UIST 2024)](https://virtualfilmstudio.github.io/projects/scriptviz/) demonstrates how visualizing alternative settings and character arrangements can inform the writing of dialogue. [Continuity Editing for 3D Animation (2015)](https://aaai.org/papers/9288-continuity-editing-for-3d-animation/) formalized how shot selection, continuity and cutting rhythm can be used to choose edits of an animated scene. A Tango experiment could keep the performance fixed and compare edits for how well they communicate the dramatic beat, rather than pursuing a universal shot duration.

## Hypotheses we can test

1. **Relevant measurements reduce guesswork.** Compared with the same reference images and subjective feedback alone, adding a compact measurement sheet might produce a better character within the same time or token budget.
2. **Measurements and human taste are complementary.** The better result should both address obvious proportional discrepancies and be preferred visually by the creator. Matching the numbers while remaining ugly would falsify the claim that those numbers are sufficient.
3. **Reusable reference descriptions reduce repeated corrections.** On later characters and potentially other art disciplines, the agent might spend less effort reconstructing preferences. If it simply homogenizes the cast or reproduces the wrong design, the representation needs revision.

4. **Human-verified extraction may improve the accuracy of the reference data.** Start with 3D references only. Present one important landmark choice at a time in a clear image of the standing model; the creator confirms or corrects it, then the computer calculates the measurement from the geometry. Test whether the chosen landmarks and resulting data are more reliable and helpful than unreviewed extraction, accounting for the creator's time. Stop when the useful measurements are sufficient. This is a proposed method, not an established result.

The first before/after observation showed a large mismatch and an encouraging visible improvement, but the measurement experiment remains unresolved. The initial anatomy data was withdrawn from active references because rig pivots and anatomical landmarks are not interchangeable, especially on digitigrade characters. Re-establish valid, consistent measurement definitions before running the comparison. If it looks promising, a more informative comparison would give the same model and starting asset the same work budget, varying only whether it gets the measurements, then show the resulting renders in randomized order without revealing which is which. Record human preference, geometric differences, creator time spent preparing feedback and making corrections, elapsed time and actual model resource use. No new orchestration system is required.

[← Devlog 6](README.md)
