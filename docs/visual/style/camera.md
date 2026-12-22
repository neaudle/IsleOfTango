# Camera and street framing

## What the references show

- In r53 the street narrows between two rows of doorways towards a figure in red, roughly a tenth of the frame height *(by eye)*. In r168 a much nearer walker fills about a quarter of the height, with the path and the entrances uphill still in view *(by eye)*.
- In r131 the view looks down far enough to see both feet and a long shadow, while the side of the train and the front of the jacket stay visible. In r121 the pale path separates the outlines of the animals gathered at the traveller's feet.
- In r217 the high view shows the whole bend along the shore, with the person on the sand about 6% of the frame height *(by eye)*. In r114 the boat's deck and outline dominate the overhead view.
- In matcha-10 and tanny-05 the two figures sit close enough in the frame to see a glance or a hand at work. In tanny-06 the raised claws loom above the viewer and the ground drops out of sight.

## Where the preview differs today

Source files below are in `crates/sim_preview/src/` unless otherwise indicated.

- `scene.rs::main_projection` gives the main camera a restrained 30° vertical perspective lens (`OVERHEAD_FOV`). `main.rs::main_camera_transform` stands the eye back far enough that the span fills the view height at the focus, so every zoom and named framing keeps the old orthographic size at its subject while near roofs stand visibly above far streets. `main.rs::View::default` opens at **38.4° below horizontal** (0.67 radians). In `panel.rs::panel`, **Top** looks almost straight down (90°) and **Iso** looks down 41.3° with a −45° yaw. Both buttons keep the current zoom. Only the optional follow inset uses perspective (`pip.rs::build`).
- [CHARACTERS.md](../CHARACTERS.md) calls 300 m the default for judging silhouettes. The opening span in `main.rs::View::default` is **316 m vertically**, or 506 m across at 1440 × 900. Even with the enlargement above 90 m in `main.rs::animate`, a standing 1.70 m adult at unit base scale projects to about **1.1%** of frame height *(calculated)*.
- In `scripts/capture-visual.py`, `SCENES` sets [night](../night.png) to 300 m and [street](../street.png) to 140 m. Both use 43° in `main.rs::capture`. Street shows a triangle of roads with a roof at the bottom edge. [Shopfront](../shopfront.png) comes closer at 26 m but looks down 46° into the café. [Resident](../resident.png) goes to 7 m at 14° and shows one person at a table.

## Targets

**Playtest question 9 — open on a street in a lower orthographic view, looking down 25° with a 20 m vertical span.** These are inferred design choices. The dimensions below are calculated for the full window before panels cover any of it.

| Target | Where to set or check it |
| --- | --- |
| Superseded: the overhead camera is now a 30° perspective lens, chosen so the island reads as a place. At this narrow angle a walker crossing a 20 m view changes size only slightly; angled paths and overlapping doorways still help suggest depth (r53, r168). | `scene.rs::OVERHEAD_FOV`; the framing at the focus comes from `scene.rs::overhead_distance`. |
| Set pitch to 25° below horizontal (0.436 radians). Show the front of a coat and leave enough ground between walkers to follow their steps (r131, r121). | Set `tilt` in `main.rs::View::default`. Keep Top and Iso available in `panel.rs::panel`. |
| Set both `zoom` and `span` to 20 m. At 1440 × 900 that fits **32 m of street** running across the screen, or 47 m from near edge to far edge on level ground. Aim at a doorway and its approach. | Set the opening aim and span in `main.rs::View::default`. `View::reset_camera` inherits them. The perspective lens puts the camera **37 m from focus** (`scene.rs::overhead_distance`). |
| Aim for **7.7% of frame height** (69 px at 900 px) from sole to crown, excluding ears, for a standing 1.70 m adult. That puts the walker between r217 and r53 in apparent size. Preserve differences between residents. | Tune the span in `main.rs::View::default`. At this distance `main.rs::animate` adds no enlargement. The fraction is `1.70 × cos(25°) / 20`. |

Keep 300 m for the distant silhouette check. Add a separate opening view to `scripts/capture-visual.py` using the actual defaults in `main.rs`. At seed 42, minute 5100, check that a walker can be distinguished from a companion all the way to the door. Below 45 m, `main.rs::animate` hides roofs automatically, so check for foreground walls blocking the walk.

## Open questions for the operator

- Should the opening view always show the same entrance, or pick a busy doorway when the seed changes?
- At street distance, should roofs stay on until someone inspects a building, or should every interior remain visible as in [shopfront](../shopfront.png)?
