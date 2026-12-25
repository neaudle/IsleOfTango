# Devlog 4 | Full experiment details

[← Back to Devlog 4](README.md) · [Devlog index](../../README.md#devlog)

*This is the detailed record of the original experiment. The proposed next steps reflect what we were considering at the time, not current operating guidance. See [the main devlog's conclusion](README.md#what-did-we-learn) for the approach we ultimately chose.*

## Six runs, five human playtests

**The extremely scientific conclusion: big AI betterer.**

We really did conduct this experiment with a reasonable degree of seriousness: separate runs from the same starting point, recorded timings and changes, and human playtests of the resulting builds. For Tango, the larger models tended to produce more coherent, satisfying improvements than a classroom full of smaller ones. This is an exploratory comparison, not a universal law or a statistically controlled benchmark.


<sub>[nudl]</sub>

It was a very interesting experiment in how intelligent the individual models are. When you're making individual changes, it's really hard to get a sense of how smart Luna or Sol or any other individual model is. Seeing them orchestrated by a smarter model like Astra, allocating features and giving me a large amount of work to compare, gave me a very quick feedback loop. I could see whether a feature had actually improved.

In my playtests, it was very clear that the things I liked came from the bigger models, and the half-implemented or janky things tended to come from the smaller ones.

<sub>[teko]</sub>

Guidelamp was finally running without requiring us to supervise every turn. Naturally, we immediately started wondering how to make it do more work.

The issue was that Tango is a huge game with many independent systems, and one model only has so much attention. We wanted to know whether we could split the work without rebuilding all the machinery that had made Runner difficult to live with. We tried a small change to Guidelamp that let two models work on separate copies of the game, with a short note about what each was working on. Then we tried giving a single Astra its own subagents instead.

The [Guidelamp article](../03-guidelamp/README.md) shows its original UI and diagrams of the coordination loop and worker arrangements. Each experimental copy had its own local repositories and state, rather than committing directly into the live game.

We froze the game at `017711ab57d6ac3ad9e48956bd5809093aefab60` and held the private references fixed. Each experiment had the same playtest feedback and the same main directive:

> Make fun, substantial interactive experiences. Take the time to make them feel complete, including their artwork, animation, and interface.

For the delegation experiments we added a sentence authorizing the parent to organize the specified workers. We did not tell the models which features to implement. They chose for themselves. That is important: we are comparing ways to work on the game, not the speed of solving five identical programming problems.

## What came out

| Experiment | Elapsed | Files | Insertions / deletions | Passing tests* | Uncached input | Cached input | Output |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1. Astra alone | 7m 51s | 12 | 686 / 535 | 42 | 149,572 | 5,150,604 | 16,030 |
| 2. Two independent Astras | 9m 32s | 14 | 1,044 / 306 | 43 | 278,131 | 9,538,129 | 30,413 |
| 3. Astra + 3 Sols | 12m 05s | 27 | 2,111 / 1,174 | 84 | 446,254 | 16,822,080 | 63,488 |
| 4. Astra + 6 Lunas | 15m 27s | 23 | 2,086 / 888 | 52 | 590,292 | 27,718,455 | 86,036 |
| 5. Astra + 19 Lunas (25 available) | 14m 11s | 29 | 1,769 / 856 | 88 | 617,693 | 22,353,119 | 122,747 |
| 6. Astra + 3 Terras | 11m 29s | 19 | 1,141 / 626 | 83 | 302,495 | 13,766,402 | 38,658 |

*The test suites were not identical. The two-Astra count is from an additional combined test of the merged commit. Passing tests do not mean every feature was manually played. Times run from model claim to completed local landing; setup, desktop builds and the independent combined test are excluded. Counts are Git diff statistics, not a measure of fun or correctness. All outputs were kept separate from production, and the merges completed without Git conflicts.*

The native Codex session counters provide input, cached input and output. These are not dollar costs or precise subscription charges. The shared weekly meter moved from 59% to 63% during the experiment period; production was also active during part of the first two trials, so those early movements cannot be attributed to the experiments alone. The Sol and two Luna arms each saw a one-percentage-point meter increase, from 60 to 61, 61 to 62, and 62 to 63, respectively. The Terra arm began and ended at 63%. The meter is coarse and the cached input is heavily discounted or otherwise treated differently; we cannot infer an exact cost from it.

## 1. One Astra

The single Astra decided the interface needed help. It replaced the crowded toolbar with a consistent row, moved Join In into a side panel, illustrated the activities and made Play advance directly to the first playable decision. Resident and place details were moved behind expandable sections. The outdoor target range remained a thrown-projectile game, and the fishing mechanic did not get its own overhaul.

![Single Astra's Join In panel](figures/single-join.png)

In nudl's first Windows playtest (seed 42), the difference was immediately apparent: the opening screen had substantially fewer controls, a pleasant Join In menu, and much easier-to-read building inspection. He liked the change despite the remaining right-side panel. Back worked but took far too many presses after navigating menus. The fishing minigame felt unwinnable because holding the mouse button stopped working when changing text shifted the control. A static screenshot and passing tests did not catch that.

![Old build: crowded toolbar and overlapping camera controls](figures/playtest-old-opening.png)

![Single Astra: cleaner opening view, same seed](figures/playtest-single-opening.png)

![Human playtest: the illustrated activity picker](figures/playtest-single-join.png)

## 2. Two independent Astras

The two writers chose separate problems. One worked on opening connected building interiors and selecting things inside them. The other worked on fishing: a line and float in the scene, repeated casts, a tension indicator at the float and an escape route back to observation. Their changes merged cleanly. We ran the preview suite again on the actual combined result, which passed 43 tests.

Nudl found the cutaway and selection much more reliable: previously clicks seemed to work about one time in ten. He liked the gold corner-bracket cursor, but disliked the camera forcing an excessively close zoom upon clicking an object. The old cluttered interface was still there. Fishing itself felt rudimentary, but the world-attached float and tension UI were a major improvement. The moving-button bug remained; the advertised Enter key made it playable. That is a useful lesson about input redundancy and stable controls.

![Human playtest: the open co-op building, old cluttered inspector](figures/playtest-pair-cutaway.png)

![Human playtest: in-world tension ring and Enter instruction](figures/playtest-pair-fishing.png)

![Human playtest: reliable workbench selection and gold brackets, but extreme zoom](figures/playtest-pair-picking.png)

## 3. Astra and three Sols

We gave a parent Astra three Sols to work alongside it. The parent reorganized the toolbar and inspector and worked on fishing cues. The Sols tackled building visibility, activity handoffs and a full archery implementation. The archery worker built the timed aiming interaction, bow, straw targets and animated arrows, rather than just renaming the old game. The combined result made the café games watchable once both players had arrived, opened activities directly, and provided more responsive fishing controls and cutaways.

![Astra with Sols: fishing controls beside the resident and float](figures/sol-fishing.png)

The result was broader than either independent Astra run. Its café remained spectator-only. Nudl preferred its fishing mechanics: fish make runs, which require releasing the Spacebar rather than constantly holding it, and Space feels more natural than Enter. The visual treatment of the float was less appealing than #2. The archery props and lighting were much nicer, but fishing used a world-adjacent panel while archery used the right inspector, an inconsistency. Cutaways worked, but unlike #2 he could select people rather than individual objects. The toolbar was less cluttered, but he preferred #1’s Stories / Map / View / Join In labels and disliked burying Play stories in Explore. Moving boring information into countless collapsed lists was not a substitute for removing it.

![Human playtest: Play stories hidden in Explore](figures/playtest-sol-menu.png)

![Human playtest: strain and line-out controls, Space to reel](figures/playtest-sol-fishing.png)

![Human playtest: Sol’s illuminated range and side-panel game](figures/playtest-sol-archery.png)

## 4. Astra and six Lunas

The smaller workers took narrower parts: the Chronicle, cutaways, fishing, pacing, archery, and a playable café seat. All six finished in about eight minutes; Astra spent the rest of the 15-minute turn making the combined result work, including correcting café pause and frame updates, camera framing, and the fishing interface after actually looking at screenshots. This version supported player moves in tic-tac-toe, archery, fishing retries, and optional faster travel/slow activity pacing.

![Six Lunas: collapsed resident inspector and a house cutaway](figures/six-lunas-inspector.png)

The human playtest liked the illustrated toolbar at least as much as #1, especially the dedicated map and icons. Stories was still buried. Café tic-tac-toe was genuinely playable and the game ended correctly, albeit not very interesting and still positioned on the right of the screen. Archery reused the dart timing mechanic, was dimly lit, and required another click to skip to the active turn. Fishing still had the lost-mouse-hold bug. The Chronicle was better organized, but still cluttered. Cutaways were an improvement over the old baseline, but object picking was unreliable and clicking the house involuntarily zoomed. Follow pace helped get through travel, but produced visible judder as camera and resident updates came out of sync at high speeds.

![Human playtest: differentiated illustrated toolbar](figures/playtest-six-toolbar.png)

![Human playtest: a won café game, with the actual board in the world and usable side-panel controls](figures/playtest-six-cafe.png)

![Human playtest: the reorganized Chronicle still has dense entries and filters](figures/playtest-six-chronicle.png)

## 5. The classroom

We offered Astra up to 25 Luna workers. It used 19 of them rather than trying to keep all the slots occupied for their own sake. It handed out surprisingly specific jobs: one file for the reading panel, another for the toolbar, another for search, fishing visuals, fishing retry logic, a café readiness check, cooking art, dice prompts, room picking, the place and resident inspectors, the Chronicle and so on. Most were finished in a few minutes; the last was done 5m 24s after the parent started.

Astra told the workers not to compile the project individually. It ran the shared build and tests, addressed integration problems in the archery props, cooking art and place inspector, then refined the layout based on Metal screenshots. The integrated game had a compact toolbar and inspectors, a Join In interface that gives way to activity controls, an optional Skip walk that slows time on arrival, improved selection and cutaways, archery and fishing changes, and better cooking and dice interfaces. The final report was 88 passing tests, 17 ignored, and a successful build; full manual playthroughs of all the activities were still unverified. There was no attempt to claim a new 3D replay system.

![Classroom variant: revised resident view during the integration playtest](figures/classroom-inspector.png)

The classroom was the worst overall human playtest. The Join In popup was clipped so that even its choices fell outside the box. Nudl could not find Skip walk and judged it unhelpful as implemented. He did not notice any meaningful café or stove polish. Fishing and archery panels cropped off the controls, rendering the games unplayable; the archery panel was in the right location but too short. Houses lost every wall rather than fading the walls that blocked the camera. The compact toolbar initially looked fine but the actual interactions were less usable than the other builds. This is a failed player experience despite a successful build, 88 tests passing, and nineteen worker reports.

![Human playtest: the clipped Join In popup](figures/playtest-classroom-join.png)

![Human playtest: fishing controls cropped out of the world-adjacent card](figures/playtest-classroom-fishing.png)

![Human playtest: cutaway removes even the far walls](figures/playtest-classroom-cutaway.png)

![Human playtest: archery in the correct location, but the playable target is clipped](figures/playtest-classroom-archery.png)

In this one sample, the 19-worker turn finished slightly faster than the six-worker turn. It made a different kind of change: many small improvements to the existing game rather than a few larger new systems. The raw output was larger, but the amount of code edited was not. That is why we should not use lines or agent counts to declare a winner.

## 6. Astra and three Terras

We used GPT-6.1 Terra at medium effort, supervised by the same Astra. All three started and completed within 4m 17s of the parent starting. One worked on house cutaways and resident picking, one on immediate activity entry and café readiness, and one on animated fishing controls and retry behavior. Their individual tests were blocked by a shared build lock, so the parent ran the integrated tests. Astra also added archery artwork and animated arrows, compact navigation and the shared activity panel, and travel pacing. The final result compiled, passed 83 active tests (17 ignored), and was captured on Metal at 1440×900 and 640×480. The model explicitly left individual minigame playthroughs unverified.

![Terra comparison: final 640×480 Metal capture of the toolbar](figures/terra-compact-window.png)

This arm used fewer observed tokens than Astra with three Sols and the weekly meter did not move at its coarse resolution. That says nothing yet about player-facing quality; human playtesting is pending.

## Who did what, and did it work?

This records the actual worker assignments and reports, not a claim about which model wrote every line. Parent Astras integrated and sometimes revised the workers' patches. “Not assessed” must not be interpreted as success.

| Experiment / model | Feature | Human playtest result | Keep / change |
|---|---|---|---|
| 1: Astra alone | Navigation and toolbar | Strong visual improvement; clearest menu naming/grouping. | Keep #1's Stories, Map, View, Join In organization. Make Play stories prominent. |
| 1: Astra alone | Illustrated Join In, direct Play and compact inspector | Pleasant and readable. Building details could stay hidden; Back history takes too many presses. | Keep layout concept and direct entry; prefer a proper fully visible Join In dropdown; remove irrelevant info instead of adding lists. |
| 1: Astra alone | Fishing (existing mechanic) | Mouse hold drops when text shifts; felt unwinnable. | Fix persistent input capture, not difficulty. |
| 2: independent Astra A | Cutaway, interior picking, selection cursor, night interior light and Back | Cutaway and reliable object selection were a huge improvement; gold brackets liked. Forced extreme zoom disliked. | Keep picking and bracket design; ordinary inspection must not move camera; fade obstructing walls by angle. |
| 2: independent Astra B | World fishing line/float/tension and repeated casts | Best visual placement and clear Enter fallback; still rudimentary and mouse hold drops. | Keep spatial tension UI; pair with #3 mechanics and Space. |
| 3: parent Astra | Toolbar, inspector and fishing interface/logic | Decluttered, but hides Stories and groups less intuitively than #1. Fishing is actually more fun with fish runs, and Space preferred. | Keep fishing dynamics and Space; prefer #1 navigation. |
| 3: Sol worker 1 | Full archery controls, bow, illuminated range, targets and animated arrows | Nice mats and lighting; distinct draw/release game. Side-bar interface inconsistent with fishing. | Keep game and artwork, move controls beside resident/target. |
| 3: Sol worker 2 | Direct Join In, first playable decision, café readiness | User reached activities and played fishing, no separate assessment of café readiness. | Preserve sensible direct entry; verify on actual UI. |
| 3: Sol worker 3 | Connected building cutaway and accurate character/object selection | Cutaway works, but only people could be selected, not individual objects. | Prefer #2 picking. |
| 4: parent Astra | Illustrated toolbar, shared inspector/Chronicle dock, integration and visual fixes | Strong iconography and navigation on par with #1, dedicated Map liked; Stories hidden. | Keep icon language, use #1 grouping. |
| 4: Luna 1 | Archery wording and circular target | Reused dart mechanic; dimly lit, extra skip click, side-panel clutter. | Prefer #3's archery. |
| 4: Luna 2 | Chronicle navigation | Better organized but still cluttered. | Keep useful navigation; reduce noise. |
| 4: Luna 3 | Playable café seat and resident turns | Played and won tic-tac-toe; functional but limited depth, right-side UI undesired. | Keep functional play, put controls by board. |
| 4: Luna 4 | Connected house annex cutaways | Better than baseline, worse than #2 picking; unwanted zoom. | Prefer #2 picking and angle-aware fading. |
| 4: Luna 5 | Fishing retry and float controls | UI okay, mouse hold still broken. | Prefer #2 visual treatment and #3 gameplay. |
| 4: Luna 6 | Adaptive Follow pace | Helps travel, but jerky relative camera/resident updates at speed. | Keep idea; synchronize/interpolate rendering and camera across ticks. |
| 5: parent Astra | Integrated activity overlays, toolbar/inspector refinements, build/tests and screenshot review | Clipped interaction cards made fishing and archery unplayable. | Reject integrated build; actual held-input/manual UI tests needed. |
| 5: Luna workers | Join In picker; toolbar; finder; reading panel; map; Island Life; Chronicle; resident and place inspectors | Clipped Join In list, poor discoverability, initially clean toolbar did not translate into usability; place info clutter remained. Other views not individually assessed. | Proper dropdown, remove irrelevant details; avoid blanket acceptance. |
| 5: Luna workers | Cutaway and room hit ranking | Removed all walls rather than only obstructions; inferior to #2. | Do not adopt as is. |
| 5: Luna worker | UntilArrival / Skip walk | User could not find the control. | Not an accepted feature. |
| 5: Luna workers | Fishing retry logic, animated rod card; archery wording and props | Both cards cropped out the play controls. | Reject these implementations as delivered. |
| 5: Luna workers | Café readiness, stove artwork and dice control polish | No noticeable café or stove polish reported; dice changes not separately assessed. | Do not treat as proven improvements. |
| 6: parent Astra | Navigation / shared activity panel, archery and travel pacing, integrated tests | Metal screenshot and build/test evidence; human review pending. | Not yet rated. |
| 6: Terra 1 | Full connected-room cutaway and resident-click priority | Model added test, parent ran combined suite; human review pending. | Not yet rated. |
| 6: Terra 2 | Immediate Take and café readiness / selection | Model report and parent integrated tests; human review pending. | Not yet rated. |
| 6: Terra 3 | Float controls/animations and missed-bite retries | Integrated retry test passed; human review pending. | Not yet rated. |

The combination we would choose from the first five builds is #1's navigation, #4's icons and café gameplay, #2's picking and in-world fishing presentation, and #3's actual fishing and archery mechanics/art. Fix the shared mouse hold, make the activity controls consistent and visible, and make cutaway walls fade according to viewing angle. No experimental branch should simply overwrite production. The classroom is the clearest example of a technically completed turn whose aggregate product we would reject.

## What we considered trying next

For a long-running project, it may make sense to alternate between styles rather than use one for everything. An Astra alone may make a coherent design or architecture change; a pair can pursue independent large parts of the game; a parent with a few Sols can delegate whole features; and a bounded Luna batch may be useful for many small fixes across a large codebase. We do not yet know which gives the most satisfying changes per unit of quota.

We built all five revisions for Windows so nudl could independently play them with the same seed. We discovered and fixed a flaw in our initial build process: a shared build cache had reused the single-Astra executable for the two-Astra revision. We forced a rebuild of the game crates for each variant and verified distinct executable hashes and exact Git revisions before providing the shortcuts. No experiment was merged into the actual game.

Before combining the preferred changes, we should reproduce the mouse-hold problem during status-text reflow, verify that the hold persists until physical release and cancels on exiting or focus loss, and check Enter independently. Ordinary selection should preserve camera position and zoom; explicit Focus or Follow can move the camera. These are separate from the visual improvements.

At the time, we considered a minimal per-turn receipt to compare the different approaches in normal Guidelamp use, and rotating between them at turn boundaries. We didn't want to build another Runner simply to answer the question. In practice, we chose [a small number of the most capable models, with enough parallelism to use the quota we had bought](README.md#what-did-we-learn).

This is an exploratory case study with a single sample for each style, not evidence of statistically reliable speedups. The tasks differed, the tests differed, and the early quota measurements overlapped with production. The human playtest revealed problems the models' checks did not catch. The five builds were not blinded and the creator knew which was which. Still, the failures of control visibility, input reliability and selection are concrete reproducible observations, not mere preference rankings.

*All five human playtests completed using seed 42. The screenshots labeled “Human playtest” are the operator’s actual Windows captures, not the models’ self-evaluation screenshots. The Astra + three Terra comparison is complete technically, with human playtesting pending. The Fable comparison was abandoned due to the GPU limitation described below; the five human-tested samples remain intact.*

## Why we dropped Fable from the comparison

At the time of writing, Fable’s native Claude sandbox on our Mac could not access the GPU. The single-Fable trial spent a substantial part of its time developing a CPU-drawn windowless capture workaround just to see the game. It reported that the workaround produced frames, but we stopped the turn before any result landed and cancelled the planned two-Fable trial before it began. This was a tooling mismatch rather than a fair test of Fable’s game-development ability; we excluded both from the direct comparison. The Codex arms could use Metal for visual captures. Neither Fable arm changed the frozen benchmark base or production.

The privately retained historical test evidence preserves the exact benchmark revision bundles, timing records and extracted Cargo test receipts.

## Revisions for reproduction

- Single: `ba0f34911b4979e34980cb0bc2cec3b8e6e103ea`
- Two Astras: `2d4817b24896f14fa0d252a66e71e425846a5104`
- Three Sols: `c5b3df3e90a3728b840e7754775b776442d1a4c4`
- Six Lunas: `f582dea9d752fc9a1da2513c4859fc072ae16dce`
- Classroom: `82a07b12a5b5184ae89b74c80d9665710168fde4`
- Three Terras: `1abe4192882c2201804cc2432ab41ee2f93b6f7d`

---

[← Back to Devlog 4](README.md) · [Devlog index](../../README.md#devlog)
