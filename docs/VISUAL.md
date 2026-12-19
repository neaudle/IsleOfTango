# Preview reference and style guide

The Bevy preview displays the simulation. Start with the reference images for the [island](visual/island.png), [street](visual/street.png), [house](visual/house.png), and [night lighting](visual/night.png). For the Bay quay, see the [before](visual/preview-shore/harbor-before.png) and [after](visual/preview-shore/harbor-after.png) captures.

## Reproduce a reference scene

With a built preview and Pillow installed, run this from the repository root:

```sh
python scripts/capture-visual.py --out target/visual-review harbor house
```

The script uses seed 42 and a fixed minute and camera for each scene. With no scene names it captures all presets. It defaults to `target/debug/sim_preview.exe`. Use `--exe` for another build. The script flags a panic or nonzero exit, a missing screenshot, or a nearly uniform image. Open the PNGs to check appearance. A debug build can take several minutes per scene (the script waits up to 600 seconds, 1200 for `autumn`, and the previewer itself stops 240 seconds after its first frame) because it must simulate up to the requested minute and then load the wide views. See the [build guide](BUILD.md) and [capture script](../scripts/capture-visual.py).

These seed 42 scenes show places that the reference set does not cover yet. Use them to compare a place before and after a change. Coordinates come from the room files named in the script.

| Scene | Place | Minute |
| --- | --- | --- |
| `bay` | Lantern Bay at village distance, centred on the Pier walk (20260, 250) | 5100 |
| `bay-street` | Lantern Bay at street distance (span 140), same centre | 5100 |
| `lighthouse` | Storm Cape Light, Lighthouse yard (27700, -4300) | 5100 |
| `kittiwake` | Kittiwake Island, Boat shed (17500, 9300) | 5100 |
| `hillside` | Hill path above Kettle Reach at street distance (600, 250) | 5100 |
| `home-interior` | The home of the `house` scene from close up (span 30), where the preview hides the roof and the furniture shows | 5100 |
| `breakfast` | Kettle Reach cafe at 07:30 on day 3 | 4770 |
| `storm` | Village camera on a stormy day. **Unconfirmed:** no seed 42 storm minute is documented, so this is a late-January weather sample (day 27, 12:00) that may not show a storm. | 39600 |

The `storm` scene may also take up to 1200 seconds.

## Style guide (short)

Use a muted, weathered palette. See the [preview style direction](visual/STYLE-DIRECTION.md)
for resident proportions, colour choices and how to draw them.

- **Palette:** muted maritime. Sea: pale teal shallows (0x335f5f) to slate (0x09202b). Land outside settlements: heath that changes with the season (brown-olive 0x6b6446 in January, olive 0x6b7449 in July, russet 0x86623f in October), dark peat (0x45402f), grey rock and scree (0x67655f), pale shingle (0x8b877c), snow (0xe4edf0). See "Ground cover" below. Painted buildings in weathered brick red, ochre, teal, grey-blue and cream (`scene.rs::PAINT`) against dark slate or rust roofs.
- **Materials:** matte (roughness 0.87–0.95), no photoreal textures. One tileable procedural detail texture on the ground (`terrain.rs::detail_texture`, generated at start-up from fixed noise parameters, nothing to download); the sea is a custom shader (`water.wgsl`).
- **Model complexity:** low-poly, cuboid and cone/ico primitives or small generated meshes; no model over a few hundred triangles except terrain.
- **Scale:** characters ~1.7 m, doors 2 m, house wall 3.8 m, terrain mesh 40 m cells (2.5 m near harbours), road 5-6 m wide.
- **Light:** warm low winter sun, blue ambient, fog tinted by the sky; windows glow when a room is occupied after dark.
- **Naming/organisation:** shaders as `*.wgsl` beside their Rust module (embedded at build time, no runtime asset directory). Third-party assets: none so far; if one is added it goes in [ASSETS.md](ASSETS.md) with source, licence and modifications.

## Ground cover

The island mesh outside settlements is painted as broad patches of four kinds of ground. One pure function, `terrain.rs::ground_cover`, picks the kind for a point (pure means the same inputs always give the same answer). It takes the height above the sea, the slope (rise per metre), a wetness value from 0 (dry) to 1 (standing water) and the day of the year. It applies these rules in this order:

1. **Shingle:** less than 4 m above the sea and not steep.
2. **Rock** (scree and bare basalt): slope of 0.55 or more, or 380 m or more above the sea.
3. **Peat:** wetness of 0.55 or more, below 300 m.
4. **Heath:** everything else.

Wetness comes from the kernel's drainage, which the preview already reads (`terrain.rs::Wetness`). Stream channels and pools are marked on a 200 m grid, spread one cell to their banks and sampled smoothly between grid points. Larger catchments give wetter banks. If there is no wetness value, the function uses height and slope only: low, flat ground counts as wet.

To make the covers lie in patches that follow the land rather than in clean contour bands, `terrain.rs::paint` shifts each input slightly with fixed noise before calling `ground_cover`. It also varies the brightness a little within each patch. Snow on the summits is laid over the cover as before.

Only the heath changes with the season. Its colour moves between the keyframes in `style.rs::HEATH` from brown-olive in January to olive in July, russet in October and back again. Peat, rock and shingle (`style.rs::PEAT`, `ROCK`, `SHINGLE`) keep one colour all year. The repaint (`terrain.rs::repaint`, driven by `ambient.rs::tint`) recolours only the heath part of each vertex. Next to a settlement the ground still blends into the plate's grass, so no seam shows. The tests whose names contain `ground_cover` check these rules. The July heath must be clearly less saturated than the plate's summer grass.

## Where to work

- Terrain colour and ground detail live in `terrain.rs`. Water and surf use `water.rs` and `water.wgsl`, with wind from simulation weather.
- `scene.rs` builds the exterior kit and pictogram signs. `props.rs` places quay equipment such as bollards, crates, nets, and floats. `infra.rs` adds utility poles and street lighting.
- The [feature inventory](FEATURES.md) lists implemented preview behavior. The [handoff](../HANDOFF.md) tracks current visual issues. The original visual audit, requirements ledger, and debug timings are preserved in `git show 3e55142:docs/VISUAL.md`.
