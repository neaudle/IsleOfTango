# Vegetation and stone on the open heath

## What the references show

- In r240 the eye can follow the shore past the roofs and up the grass slopes without crossing a tree line. In r97 even the high houses stand clear against dark rock. Tall conifers fill much of the skyline in r32 and form a solid backdrop to the cabin in r166.
- The long grass in r264 opens out in pale fans with short green turf between them. In r157 the darker, rounder clumps run together in the foreground and merge into broad bands farther up the valley.
- The field in r09 has many small pale marks close to the figure and few distinct marks uphill. In r170 the brightest yellow and white flowers gather in one corner of the headland. In r168 small dots of colour sit among stones beside the path.
- In r56 dark stems stand above olive grass at the foot of a bare slope. In r110 tawny tufts break through blue-grey snow in a ragged strip that thins to a few tips.
- The boulders in r168 sit low in the turf. In r266 light top faces meet dark sides at sharp angles, with smaller stones beside the large ones. In r229 the tallest rock belongs to the ridge and loose stones trail down the slope.
- Whole-image swatches include olive `#677841` and dark green `#435437` in r157, brown `#715b48` and straw `#9a8a6e` in r56, and greys `#b9bebc` and `#706b67` in r266.

## Where the preview differs today

Source files below are in `crates/sim_preview/src`.

- **Trees have already gone.** Since [playtest question 6](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md), `kenney.rs::flora` skips the former tree slot. The [Nature Kit row](../../ASSETS.md) matches the remaining choices. `HEATH` mixes four bushes with five rocks, and `BLOOM` mixes two stumps and two logs with three flowers. Wood can still appear inland all year. With the scale in `flora.rs::scatter` and the 5× multiplier in `kenney.rs::flora`, the 1 m kit mesh `rock_tallA` stands 3.5–7 m tall before burial.
- **Flowers are still tiny flecks at village distance.** `kenney.rs::seasonal_flowers` and the procedural petals both use `FLOWER_DAYS` (days 150–239). The procedural blooms now sit on a more varied six-leaf fan, with muted straw-gold early in the season and dusty pink later, rather than the same three sharp pink points on every tuft. The old captures predate this change; close-range colour and readability still need a fresh view.
- **Open ground has a deliberately stronger, patchier tuft pass.** In each eligible 40 m square (`terrain.rs::CELL`), `flora.rs::scatter` tries six positions with a 14–50% gate driven by an 80 m moisture field. That is about 9.8 clumps/ha before clearance *(calculated from the seeded field's mean gate; actual count varies by seed and terrain)*, rather than roughly two. It still excludes points within 16 m of levelled ground or 68 m of a route, so the real island-wide count is lower. Only 3.5% of remaining placements are passed to the kit, capped at 2,500, before the tree slot is skipped. A same-camera capture should judge whether this reads as broken heath or simply too busy.
- **Town tussocks have a separate season.** In [house.png](../house.png) a lone olive oval stands out against January brown at lower left. In `scene.rs::setup`, Reach and Bay each get 390 attempts at mounds 2.24–6.56 m wide. Every fourth index that passes the checks adds a boulder at the same offset. The mounds share the `#70834b` material registered as `Seasonal.shrub`. `ambient.rs::tint` does recolour it in spring and autumn, but returns it to olive in midwinter while `terrain.rs::heath` turns brown.

## Targets

**Answer to question 6 — keep the island treeless and give it low shrubs.** Leave the ridges open. Let grass catch the light in broken strips, with dark crowberry tucked behind stones. From the village view the roofs and residents should still draw the eye first (r240, r97, r157).

These are **inferred design targets**. The images give no scale survey, species list or flowering calendar. Count distinct clumps and stones per hectare of eligible heath after clearances, averaged over several hectares. Measure the widest span and height above ground in metres. The ground colour supplies continuous short turf.

| Kind | Per hectare | Width × height in metres | Shape and placement | Files in `crates/sim_preview/src` |
| --- | ---: | --- | --- | --- |
| Grass and sedge tussocks | 16–24 | 0.8–1.6 × 0.2–0.45 | Group 3–6 fans with uneven tips leaning together. Break up the town ovals the same way (r264, r110). | `flora.rs`, `scene.rs` |
| Crowberry shrubs | 4–8 | 1.2–2.5 × 0.3–0.65 | Join two or three low, dark mounds on sheltered slopes. Use these in place of the four kit bushes (r157, r56). | `flora.rs`, `kenney.rs` |
| Flowering grass | 2–4 in summer, 0 in bloom otherwise | 0.8–1.2 × 0.25–0.45 | A subset of the tussocks. Put three flecks under 0.15 m across on each, in neighbouring clumps (r09, r170). | `flora.rs`, `kenney.rs` |
| Small basalt stones | 2–4 | 0.5–1 × 0.15–0.4 | Nest `rock_smallA` and `rock_smallB` in grass, often downhill of a slab (r168, r229). | `flora.rs`, `kenney.rs` |
| Basalt boulders | 0.5–1 | 2–5 × 0.6–1.5 | Sink one edge of `rock_largeA` or `rock_largeB`. Give town rocks the same broad top and darker side (r266). | `scene.rs`, `flora.rs`, `kenney.rs` |
| Trees, cut stumps, logs and isolated rock spires | 0 | — | Keep the skyline clear of scattered tall objects (r240, r229). | `kenney.rs` |

In `flora.rs::scatter` and `scene.rs::setup`, use one seeded pattern for town edges and open heath. Leave gaps of 10–30 m between groups and keep paths, doors and roads clear. In `flora.rs::build` batch the small shapes near the camera and let the [ground patches](ground.md) carry them at distance. Give rocks their own placements so they can continue onto bare ground without a shrub underneath.

Use these proposed sRGB colours before lighting. In `style.rs`, follow the five existing `HEATH` dates. Blend between them through the year as `terrain.rs::heath` does. Have `ambient.rs::tint` update the town and wild plants together. Keep the same roots and rocks through all seasons.

| Surface | Winter 15 | Spring 140 | Summer 196 | Autumn 288 | Winter 345 | Files in `crates/sim_preview/src` |
| --- | --- | --- | --- | --- | --- | --- |
| Tussock tips | `#9a8a63` | `#878454` | `#808c56` | `#a38c58` | `#97805b` | `scene.rs`, `flora.rs` |
| Crowberry | `#574d40` | `#596039` | `#485a39` | `#694d40` | `#5b4b40` | `flora.rs` |
| Basalt top / side | `#6b665e` / `#4a4744` | Same | Same | Same | Same | `scene.rs`, `kenney.rs` |
| Petals | Hidden | Hidden | `#e2cb83` or `#d3acc5` | Hidden | Hidden | `flora.rs`, `kenney.rs` |

In `flora.rs::Geometry::plant`, separate petals from blades. In `kenney.rs`, retire the three kit flowers and use `flowers_out` for the petal batches. Keep `FLOWER_DAYS` at **days 150–239 inclusive**, counting from zero each year. Show one colour per group. On day 240 only the petals disappear. In winter let straw tips stand above patches of snow (r110).

## Open questions for the operator

- Should sheltered gardens have a few taller flowering plants, or should the same low silhouettes continue right up to the houses?
- Should snow hide petals during a late cold spell inside the summer window? The proposed rule follows the calendar alone.
