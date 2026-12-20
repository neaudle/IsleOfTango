# Night on the island

## What the references show

- **Sky and ground.** In r120 the sky lightens behind a dark figure while the blue-grey path and rails remain easy to follow. In r267 the grass, cliffs and water are distinct even in deep shade. Both images have a mean lightness of 0.21 on a scale of 0 to 1 (r120, r267).
- **How much light.** Two small lights pick out a bend between houses in r100. One lamp picks out steps among dark trees in r237. The repeated lights in r122 follow the pier and stop at the water. Mean lightness across the whole image ranges from 0.08 in r237 through 0.16 in r100 to 0.37 in r122.
- **Windows.** In r166 the cabin's amber openings occupy a tiny part of a scene that measures 84% cool. In r71 warm colour covers 37% of the close shop view. Dark glazing bars still divide the brightest orange panes (r71).
- **Light on surfaces.** Warm streaks catch the edges of wet steps in r71. Plank seams run right through the light in r122. Tree shadows break up the bright snow in r237. In all three, the surface is still easy to identify where the light falls (r71, r122, r237).
- **Residents.** A dark head and coat stand out against the lighter sky in r120. Up close, a pale face and hands stand out against dark sleeves in r220. Mint hair and orange ears keep their colour against a grey street in matcha-08.

## Where the preview differs today

The [visual guide's Light line](../../VISUAL.md#style-guide-short) calls for blue ambient light, sky-tinted fog and glowing windows in occupied rooms after dark. The preview already does much of this. Source files below are in `crates/sim_preview/src/`.

- **Darkness.** In clear weather `style.rs::mood` gives deep night a `#121a34` sky, `#1c2748` haze and `#6f84d0` fill. The fill setting rises from 270 at noon to 330 at night while the sun falls from 8,600 lux to zero. `scene.rs::atmosphere` applies both. Excluding the top 40 pixels of each view, median HSL lightness measures 0.155 in [night.png](../night.png) and 0.378 in [street.png](../street.png). That suggests roughly 40% as a starting point. The daytime view is at 13:00 and the cameras and weather differ.
- **Windows.** `lights.rs::shine` gives occupancy a useful meaning. Below 0.14 radians of solar elevation or in fog, a room glows if someone there is awake and staying put. `lights.rs::build` colours the panes with `style.rs::LAMP` (`#ffc866`).
- **Spacing.** The [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#unrealistic) reported lamps about every 76 m across empty moor. The rows are visible in [night.png](../night.png). Today `infra.rs::build` still considers alternate poles at nominal 38 m pole spacing, but `lamp_wanted` requires a door or junction within 40 m. Several approaches can still light the same junction.
- **Beige pools.** [night.png](../night.png) shows pale beads along roads and tan ovals beside houses. [changed-plans.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/why-readout/changed-plans.png) shows the hard edge below a lit pane. The [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#looks-bad) recorded a 7 m lamp radius at 0.55 alpha and 14 m of window spill. The code has since changed. `infra.rs::pool` now fades to zero over 3.5 m at peak alpha 0.275. `lights.rs::spill_size` now gives 7 m of depth at additive alpha 0.08. `lights.rs::build` still puts one flat-coloured oval on each long side of a room regardless of pane position.
- **People.** `scene.rs::show_activity` makes the coloured bases glow. They show up in [night.png](../night.png), but faces are too small to judge there. [resident.png](../resident.png) shows daylight. Night face contrast remains unverified.

## Targets

**Answer to [playtest question 7](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder).** Aim for unlit ground at **40% of noon lightness**, one street lamp per group of doors or junction and none along empty stretches. **Yes, show light pools on the ground.** At street distance the light should reveal the gravel. From across the village the lit windows should draw the eye first.

The targets below are design choices inferred from the images and preview. The distances and light settings need checking in the game.

| Part | Target | File under `crates/sim_preview/src/` |
| --- | --- | --- |
| Sky and ambient | Keep the clear night sky at `#121a34` and haze at `#1c2748`. Try a greyer blue fill of `#7488be` at 330 with zero sun. Keep the horizon lighter than the roofs (r120, r267). | `style.rs` · `mood` |
| Brightness | Tune night fill until the same unlit patch of heath at 22:00 keeps 35–45% of its noon lightness. Compare median HSL lightness with the camera, season and clear weather held fixed. | `style.rs` · `mood` |
| Windows | Keep amber `#ffc866` on the glass and leave the frames dark (r71, r166). Keep the current rule for occupancy and fog. Switch off the panes and spill together when the last person leaves or falls asleep. | `style.rs` · `LAMP`, `lights.rs` · `build`, `shine` |
| Street lamps | For each junction of three or more roads, then each door, choose the nearest roadside pole within 40 m. Skip candidates within 60 m of any chosen lamp, including across road segments. Keep poles 5.2 m off the centreline with heads facing the road. Leave trails unlit (r100, r237). | `infra.rs` · `build`, `lamp_wanted`, `junctions` |
| Lamp pools | Keep a 3.5 m radius. Try additive alpha 0.18 directly under the head, 0.045 halfway out and zero at the rim. Follow the road surface so the light stays on the gravel even on slopes (r100, r122). | `infra.rs` · `POOL_RADIUS`, `POOL_ALPHA`, `POOL_RINGS`, `pool`, `glow` |
| Window spill | Start beneath each lit ground-floor pane. Fade from additive alpha 0.08 at the sill's foot to zero in a 2 m radius. Clip at the wall and cap overlapping spill at 0.08. Leave blank walls dark (r71, r166). | `lights.rs` · `build`, `spill_size`, `style.rs` · `LAMP_SPILL_ALPHA` |
| Residents | Between lamps at 22:00, check ear and tail shapes at street distance. In a front close-up, keep dark eyes distinct from fur and the pale muzzle distinct from the coat. Adjust the pale markings first if they merge. Keep fur and cloth matte and let the base alone signal activity (r220, matcha-08). | `figure.rs` · `model`, `palette`, `scene.rs` · `setup`, `show_activity` |

## Open questions for the operator

- Should a junction far from any door get one lamp for wayfinding, or should the moor stay completely dark there? The spacing rule above allows one.
- Should an open shop cast light farther than a home? The proposed 2 m reach applies to both, with a wider shop window lighting more of the frontage.
