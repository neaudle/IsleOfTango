# Sea and shore

## What the references show

- **Open water.** Long bands of steel blue cross the bay below the houses in r240. Small ripples catch the blue sky in r72, while the sea below the snowy mountain in r102 stays dark navy even in sunshine.
- **Shallows.** Dark patches of seabed show through strong green turquoise in r114 and r119. In r72 the water between patches of brown weed is a pale, silvery blue. Median mid-tone saturation across the whole image is 0.41 in r114 and 0.46 in r119, against 0.21 in r240 and 0.15 in r101.
- **Waterline.** A dark strip of beach separates turf from water in r240. In r217 the white wash widens and narrows along the sand. In r266 the brightest spray catches on projecting rocks, leaving gaps of dark water between them.
- **Rough water.** A few white crests break the dark surface in r102. In r160 the waves turn teal just below the breaking tops, with white spray against the supports and long, thinning trails of foam behind them.
- **Weather and light.** Under heavy cloud the bay looks grey-green in r101, and in fog the blue-grey water almost disappears into the sky in r217. Low light makes peach columns broken into short horizontal strokes in r141. At night in r122, narrow reflections hang below distant lights and most of the harbour stays indigo.

## Where the preview differs today

Source files below are in `crates/sim_preview/src/`. The captures show earlier builds.

- **Palette.** [VISUAL.md](../../VISUAL.md) gives `0x335f5f` to `0x09202b`. The “Palette decision” in [STYLE-DIRECTION.md](../STYLE-DIRECTION.md) calls for softened teal. The header in `style.rs` now agrees, but `SEA_SHALLOW` is lighter at `0x3d6a6a` and `SEA_DEEP` is much bluer at `0x285f7c`. [island.png](../island.png) shows a quiet dark sea at island scale. In [midsummer.png](../midsummer.png) a bright turquoise fringe touches the grass.
- **Shore.** `terrain.rs::ground_cover` separates low shingle from steep rock. `terrain.rs::paint` darkens the submerged bed but gives exposed shingle no wet band. In `water.wgsl::fragment`, swell changes how the surface catches light. The foam can reach full strength in daylight. Its width varies from 1.35 to 3 m (`FOAM_M`) before the depth cutoff, with no allowance for shelter.
- **Harbour seam.** [harbor.png](../harbor.png) and the quay views [before](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/preview-shore/harbor-before.png) and [after](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/preview-shore/harbor-after.png) show the rounded rectangle around the pier tracked in [HANDOFF.md](../../../HANDOFF.md). A pale rectangle also extends offshore at bottom left in [autumn.png](../autumn.png) and [midsummer.png](../midsummer.png). `terrain.rs::basin` shapes the bank. `water.rs::build` supplies finer harbour meshes and a basin weight. The shader mirrors `water.rs::tint_depth` to give the basin open-sea colour, but uses local depth for foam and transparency. *Inferred* — check both the bank and the mesh boundary. The captures alone cannot establish a common cause.
- **Reflections.** `water.rs::update` passes the sky and sea tint from `style.rs::mood` to `water.wgsl::fragment`. Over deep water the sky mix rises from 22% in clear daylight to 47% at low sun. Even slight storm darkening switches it to at least 50%. This spreads sky colour across the sea, whereas the warm light in r141 falls in distinct paths.
- **Streams.** The ordinary drainage links used to draw as straight, even-width ribbons except where both endpoints happened to land on the 200 m survey grid. `streams.rs::course` now gives every link a bounded, length-scaled bend; the ordinary water and gravel ribbons also vary gently in width while keeping their shared junctions fixed. The terrain, drainage network, water level and engineered spillway/fall widths do not change. The code has a focused junction/width regression test, but this branch has no fresh free-camera capture yet, so the rope-to-river improvement is not visually verified.

## Targets

These are inferred starting values for the preview. Colours are sRGB before lighting, following the [palette](palette.md) and [ground](ground.md) passes. Percentages describe shader colour mixes.

| Feature | Aim | File in `crates/sim_preview/src/` |
| --- | --- | --- |
| Shallows | Replace the guide’s `0x335f5f` with the current `0x3d6a6a`. Keep teal local to shallow coves and shelves. Let dark patches of the grey-olive bed (`0x50594f`) show through as in r114 and r119. | `style.rs` · `SEA_SHALLOW`, `SEABED` |
| Deep water | Replace the guide’s `0x09202b` and the preview’s `0x285f7c` with slate `0x2c4a5e`. Keep the fade to slate by 20 m depth and the same base inside the basin (r240, r266). | `style.rs` · `SEA_DEEP`, `water.rs` · `base_colour`, `SHALLOW_FADE` |
| Shingle and rock | Give the first metre above water dark wet shingle `0x625c56`, then dry shingle `0x9a9282` up to 4 m. Let steep rock meet the sea directly (r240, r72, r266). | `terrain.rs` · `paint`, `ground_cover`, `style.rs` · `SHINGLE` |
| Surf | Keep cool off-white `0xd9e2e1`. Let broken arcs advance and recede over 1–2 m of water beside shingle, reaching 3 m in rough weather. Leave gaps along rock with short bursts at points. Keep sheltered quay edges under 0.5 m (r217, r266, r122). | `style.rs` · `SEA_FOAM`, `water.wgsl` · `FOAM_M`, `fragment` |
| Foam strength | Peak at 60% on ordinary wash and 85% on breaking tips. Keep 45% of those strengths at night. Keep offshore whitecaps absent through 30 km/h, then gather them in sparse downwind streaks (r102, r160). | `water.wgsl` · `fragment`, `water.rs` · `whitecap_cover` |
| Sky reflection | Mix in 20% sky over open water on clear days and 6% at the shore. Ease towards 35% in slate rain and 50% in pale fog. At low sun keep 20% overall and reach 45% along a broken warm path. At night use 10% over indigo, with small glints below lights (r101, r217, r141, r122). | `style.rs` · `mood`, `water.rs` · `update`, `water.wgsl` · `fragment` |
| Falls and cascades | Falling water in the stream teal `0x3fa3a0` broken by `0xd9e2e1` streaks; plunge pools mixed toward the slate sea; foam and spray in the surf off-white. Basalt `0x67655f` shelves and rims, darker where wet. | `falls.rs` · `sheet_texture`, `streak_texture`, `foam_texture`, `spawn` |

At harbour distance, follow a ripple past the pier head into the bay. Its brightness and direction should carry across the edge of the fine mesh. Only the built quay should have a straight rim. At island distance the surf should disappear before it draws an outline around the island.

## Framing the waterfalls

Use seed 42 at minute 5100 to match the baseline views from `add47bf`.
Add `--print-falls` to the Preview command to list pool coordinates. Site
indices depend on the seed and terrain. The tuned coordinates need to be
confirmed in Validation.

| Location | Play view | Detail view |
| --- | --- | --- |
| Highest waterfall | `--capture-falls 0 600` | `--capture-falls 0 60` |
| Second-highest waterfall | `--capture-falls 1 600` | `--capture-falls 1 60` |
| Third-highest waterfall | `--capture-falls 2 600` | `--capture-falls 2 60` |
| Highest cascade step | | `--capture-falls cascade 40` |

The detail camera looks upstream from one side. Keep the lip below the
toolbar and leave room downstream of the foamy pool to see the outlet
rejoin the stream. Compare `falls`, `falls-close`, and `cascade-close` with
the baseline at the same spans. Resume time to check that streaks move down
the sheet and through the outlet, then pause to check that they hold still.

## Open questions for the operator

1. Should clear summer coves ever approach the turquoise of r119, or should even the sunniest shallows stay close to the silver-blue of r72?
2. Should the sheltered landing stay calm in a gale, or should occasional waves break against the outer piles as in r160?
