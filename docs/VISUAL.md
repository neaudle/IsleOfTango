# Preview reference and style guide

The Bevy preview displays the simulation. Start with the reference images for the [island](visual/island.png), [street](visual/street.png), [house](visual/house.png), and [night lighting](visual/night.png). To check the Bay Quay today, take a fresh capture rather than relying on the old comparison.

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
| `cape-surf` | Storm Cape Light's seaward rocks (29070, -4300), span 300, sea drawn for a 60 km/h wind | 5100 |
| `bay-surf` | Lantern Bay's natural south bank (20030, 620), span 300, the same 60 km/h wind | 5100 |
| `kittiwake` | Kittiwake Island, Boat shed (17500, 9300) | 5100 |
| `lighthouse-arrival` | The Storm Cape Light button's close shot (`landmark::shot`) | 5100 |
| `lighthouse-wide` | The same button clicked again: ridge and open sea beyond | 5100 |
| `kittiwake-arrival` | The Kittiwake Island button's low shot across the water | 5100 |
| `hillside` | Hill path above Kettle Reach at street distance (600, 250) | 5100 |
| `lookout-junction` | The Lookout trail junction at street distance (880, 444); with `hillside`, both junctions the walking-surface pass joined | 5100 |
| `home-interior` | The home of the `house` scene from close up (span 30), where the preview hides the roof and the furniture shows | 5100 |
| `breakfast` | Kettle Reach cafe at 07:30 on day 3 | 4770 |
| `storm` | Village camera on a stormy day. **Unconfirmed:** no seed 42 storm minute is documented, so this is a late-January weather sample (day 27, 12:00) that may not show a storm. | 39600 |

The `storm` scene may also take up to 1200 seconds.

`lighthouse-arrival`, `lighthouse-wide` and `kittiwake-arrival` are what the toolbar's settlement buttons show (`landmark.rs`). Storm Cape Light is framed from the landward side toward the nearest open sea, found by walking the real ground: the keepers' buildings and the yard walk in front, the banded tower against the seaward ridge. A second click widens to the ridge and the sea behind it. The tower's lantern glows by day, lights at dusk, in fog or while a keeper is tending the lamp, and then sweeps its beam. A limewashed wall rings the keepers' yard, with gates where the streets and the trail cross it. Kittiwake Island is seen low from its ferry landing across the water, with its weather mast, whose sock streams downwind. Lantern Bay and Kettle Reach keep the plain framing.

For the gallery duty comparison, run the seed 42 locator on the candidate build with
`cargo test -p sim_preview --bin sim_preview landmark::tests::seed_42_finds_two_lamp_duties_and_an_inactive_control -- --exact --nocapture`.
It prints two ordinary shifts and an inactive minute between them. Use
`sim_preview 42 --minute MINUTE --capture-settlement light` at each printed
minute and keep each `target/town.png` before capturing the next. This is the
`lighthouse-arrival` framing at span 210. Review the first active frame, the
inactive control, then the second active frame. Check that the printed keeper
stands on the gallery beside the lens with their name and lamp duty visible
at arrival zoom. The inactive frame should have an empty gallery and no duty
caption. The beacon can still be lit by darkness or fog.

`cape-surf` and `bay-surf` are a matched pair for the sea's exposure (`surf.rs`). Each rock off Storm Cape gets an exposure from how many 2 km rays from it stay over water, and the surf on it grows with that exposure, the wind speed and how directly the wind blows onshore. Breakers gather on the rocks and the shore foam between them is held back, so the gaps stay dark. Lantern Bay's enclosed bank scores less than half the cape's exposure and keeps its short broken wash.

### Kettle Reach and Lantern Bay harbors

The working harbors are straight piers projecting from the natural shore,
not inland basins. Kettle Reach retains a shorter work pier; Lantern Bay
has a longer ferry pier. The same shore frame places ferry berths,
boardwalks, lights, boats and float props. The natural ground is not cut.
Short finger floats are loosely informed by
[False Pass](https://commons.wikimedia.org/wiki/File:Falsepass_ak_dock-beringpacificsfds-north2009.JPG)
and [Seldovia](https://commons.wikimedia.org/wiki/File:Harbor_at_Seldovia.jpg).
No reference photographs are included in the game assets.


### Fog and camera pans

Fog still changes the sky, daylight, shadows and water. The overhead
camera does not apply depth haze: its distance from the ground depends
on zoom and pan, which used to draw a grey band across the top of the
view. To check the old failure range in the same fog: seed 42, minute 720,
`--capture-town 560 180 1450` and `--capture-town 840 450 1450`.
Minute 900 at the same view is a clear-weather control.

## Style guide (short)

These are design targets. See the [preview style direction](visual/STYLE-DIRECTION.md)
for the decisions and the [20 reference passes](visual/style/README.md) for the
measurements behind them. The captures above and ground cover below describe
the preview at different stages of development. The older numbers and captures
are starting points, not an artistic ceiling. For layout, lighting, character
and camera work, judge the visual result in ordinary play at more than one scale.

- **[Palette](visual/style/palette.md)** — Keep `CHROMA` and `CONTRAST` at 1.0. Use at most three accent hues per street view, led by clothes and lit windows. Use bare timber grey and lime wash alongside brick, ochre, teal and harbour blue in `style.rs::PAINT`. Pair coloured walls with slate or pale metal and reserve rust and red roofs for neutral walls.
  - [Sea](visual/style/sea-and-shore.md) fades from shallow teal `0x3d6a6a` to slate `0x2c4a5e` by 20 m depth. Break up the off-white foam `0xd9e2e1` along the shore. Use `0x4c8782` for fresh water.
  - [Heath](visual/style/ground.md) shifts from January brown-olive `0x6b6446` through July olive `0x6a7a45` to October russet `0x86623f`. Break it up with heather, straw, peat `0x45402f` and rock `0x6b665e`. Use wet shingle `0x625c56` for the first metre above water, dry `0x9a9282` up to 4 m and patchy snow `0xdde3ea` in winter.
- **[Materials](visual/style/shading.md)** — Use matte fur, skin and cloth (roughness 0.95, reflectance 0.25), walls, roofs and props (0.87–0.90, 0.35) and ground (0.92, 0.25). Roads and plants can reach 1.0 roughness. Use 0.35 roughness for a small eye glint. Water and lamp glass can shine. Give ground a faint procedural grain with short strokes. Avoid photographic textures. Let light and colour define edges without drawn outlines.
- **[Model complexity](visual/style/kit-models.md)** — Build low-poly props in code or model them for the island. Recolour any kit shapes that fit. Use one to three identifying details. Budget up to 250 triangles for a typical prop, 200 for a rowing boat, 150 for a barrel and 100 for a boulder. Follow the [room budgets](visual/style/interiors.md) for furniture.
- **Scale** — A [1.70 m adult](visual/style/proportions.md) stands 5.5 heads tall without ears. Aim for [homes](visual/style/houses.md) of 12 × 8 m with 3.2 m walls, 35° gables and 1.2 × 2.1 m doors. On existing 20 × 14 m footprints keep 3.8 m walls. Give [roads](visual/style/roads.md) 4 m of gravel plus two 0.6 m verges. Keep the [pier](visual/style/harbour.md) 4 m wide. The terrain mesh uses 40 m cells (2.5 m near harbours).
- **[Light](visual/style/daylight-and-seasons.md)** — Start with 7,000 lux of sun and ambient brightness 520 at full day. Pair warm winter noon `#ffb47e` with blue fill `#afc6f6` and summer noon `#fff4e2` with `#b4c8f6`. Let long shadows shorten in summer. Keep the shaded side of a form at 65–75% of its lit lightness. Shift from cool dawn fill to violet at dusk. In daytime fog, bring the sky toward `#cdd3db`, cool the ambient light, and suppress shadows. At [night](visual/style/night.md), keep the heath near 40% of noon lightness and light windows amber where someone is awake and staying put.
- **Naming and organisation** — Keep `*.wgsl` shaders beside their Rust modules. Record the source, licence and modifications of third-party assets in [ASSETS.md](ASSETS.md).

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
- The [feature inventory](FEATURES.md) lists implemented preview behavior. For open visual issues and their checks, follow the [handoff](../HANDOFF.md) to the Runner. The original visual audit, requirements ledger, and debug timings are preserved in `git show 3e55142:docs/VISUAL.md`.
