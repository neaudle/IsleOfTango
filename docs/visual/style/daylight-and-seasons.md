# Daylight and the seasons

## What the references show

- **Winter light (r39, r255).** In r39 the upper branches catch gold while the snow around the dog stays blue-grey. In r255 the slope above the road is cream and pink, the snow below the houses blue. Across r255, cream `#f4e4cc` accounts for 17% of the picture and blue `#6189ad` for 15%.
- **Low light (r126, r190, matcha-10).** In r126 orange light runs along the road behind the bicycle while the trees stay dark. In r190 peach ridges sit above a cool road between dark trees. In matcha-10 the pink sky gives way to violet hills and a charcoal coat. Reading r190 as dawn and matcha-10 as dusk is an *inference*.
- **Shadow length and softness (r126, r121, r287, r110).** In r126 the wheel shadows stretch towards the viewer. In r121 the thin post casts a distinct line across much softer patches of shade. In r287 the shadow stays blue and sharp under the tyres and softens across the snow. In r110 the tufts barely cast a visible shadow.
- **Distance and fog (r236, r165).** In r236 each successive ridge is paler and closer to sky blue. In r165 the far bridge tower fades into blue-grey fog while the near railing stays red.
- **The year on the hills (r157, r240, r110, r247).** In r157 dark olive clumps break up lighter grass, with whole-image swatches of `#435437` and `#677841`. In r240 a band of yellow light crosses a green slope above grey water. In r110 dry straw shows through snow, and in r247 gold fields sit below blue slopes. Treating r110 as winter, r157 as summer and r247 as autumn on one island is an *inference*.

## Where the preview differs today

Source files here are in `crates/sim_preview/src/`.

- **The winter sun has already changed.** The [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md) found near-white `#fff4e2` above 0.20 radians. `style.rs::mood` now blends from `#ff9a5c` with `fade(0.05, 0.70, elevation)`. At 53° N, `scene.rs::solar_elevation` gives 0.244 radians at noon on day 0, or about `#ffad79` in clear weather (calculated). `style.rs::winter_noon_sun_stays_warm` checks the contrast with summer. By the spring equinox noon already reaches about `#fff2df`.
- **Morning and evening share one sky.** `style.rs::mood` receives elevation and weather alone. At equal heights both horizons get the same peach haze. Both clear noons get `#6fb4dc` sky, `#c4dfe8` haze and `#b4c8f6` ambient light before the cold adjustment. Fog takes the daytime haze to green-grey `#c9d2d0`. [Island](../island.png) shows a pale band over the distant sea, with no open sky to judge.
- **The saved views predate the ground fix.** In [street](../street.png) the poles stand on uninterrupted brown ground. In [house](../house.png) the two halves of the red roof differ sharply, yet no long shadow anchors the house. `terrain.rs::build` now lets the ground receive shadows. `terrain.rs::build_roads` still excludes regional road ribbons. `scene.rs::atmosphere` clamps the light angle at 0.025 radians, so a shadow can reach 40 times its caster's height on level ground.
- **Town grass and heath follow different calendars.** [Midsummer](../midsummer.png) shows a broad bright green field around the houses and [autumn](../autumn.png) a straw-coloured one. `ambient.rs::season` peaks on day 182 and `tint` turns grass towards ochre in autumn. `terrain.rs::heath` reaches its summer colour on day 196. `terrain.rs::repaint` blends that cover into town grass, then applies wetness or snow. Since the playtest reported an ochre cast across the January island, the repaint has changed. Only heath changes season on the open moor. Peat, rock and shingle keep their base colours.

## Targets

**Inferred design targets.** The swatches above describe whole pictures. All colours below are proposed sRGB inputs before weather and exposure. The blend heights and seasonal timing are proposals too.

| Clear light | Sun height in radians | Sun | Ambient fill | Sky | Distance haze | File and function |
| --- | --- | --- | --- | --- | --- | --- |
| Dawn | 0.05, rising | `#ffa675` | `#a4b9df` | `#91aac9` | `#efd4cf` | `crates/sim_preview/src/style.rs` · `mood` |
| Winter noon | 0.24 | `#ffb47e` | `#afc6f6` | `#92b6d7` | `#d1dfea` | `crates/sim_preview/src/style.rs` · `mood` |
| Summer noon | 1.05 | `#fff4e2` | `#b4c8f6` | `#79afd1` | `#c4dfe8` | `crates/sim_preview/src/style.rs` · `mood` |
| Dusk | 0.05, falling | `#ff985e` | `#b09dce` | `#9289af` | `#edb3a4` | `crates/sim_preview/src/style.rs` · `mood` |

**Blend by height.** In `style.rs::mood`, use `fade` between adjacent rows in elevation order. From −0.13 to 0.05 radians blend the [night](night.md) sky, haze and fill into dawn or dusk. Fade direct sunlight in from zero at the horizon. From 0.05 to 0.24 blend either low sun towards winter noon. From 0.24 to 1.05 move towards summer noon, keeping some warmth through spring. Clamp at the ends. Pass the same local minute through `scene.rs::atmosphere`, `water.rs::update` and `ambient.rs::dampen` so the sea and rain follow the sky. Use dawn before noon and dusk after it.

**Keep the warm light directional.** In `style.rs::mood` try the [shading](shading.md) pass's 7,000 lux and 520 fill brightness at full day. A sunlit cream wall should look buttery in January, with blue still visible under the eaves. In July the wall should read as cream against greener ground. In fog bring sky and haze together near `#cdd3db` by day, suppress the sun glow and keep shadows off. In `scene.rs::atmosphere` let the far roofs fade first and keep the nearest coat readable (r165, [weather](weather.md)).

**Let the shadows shorten.** In `scene.rs::atmosphere` use the true solar angle above 0.05 radians. Below that, hold the angle at 0.05 while the direct light fades to zero. On level ground a 3 m post would cast about 12 m at winter noon and 1.7 m at summer noon, calculated as height divided by the tangent of elevation. In `scene.rs::setup` aim for a firm contact at the foot and a 0.3–0.5 m soft edge at the far end of a house shadow at street zoom. In `terrain.rs::build_roads` let that shadow continue across the road (r121, r126).

**Give each quarter a ground tint.** These are base colours for living cover. Let the light shift the colour of walls, rock and water. Keep the [ground](ground.md) and [vegetation](vegetation.md) passes on the same dates, counting from day 0.

| Quarter and day | Open heath | Town grass | What should stand out | Files in `crates/sim_preview/src/` |
| --- | --- | --- | --- | --- |
| Winter · 15 | `#6b6446` | `#747355` | Straw tips against cool shade and dark wet hollows (r110, r56) | `style.rs` · `HEATH`, `ambient.rs` · `tint` |
| Spring · 140 | `#6c6e48` | `#798754` | Fresh green around doors while the hill still carries brown stems (r162, r189) | `style.rs` · `HEATH`, `ambient.rs` · `tint` |
| Summer · 196 | `#6a7a45` | `#6f8a5a` | Olive slopes with lighter strips under the sun (r157, r240) | `style.rs` · `HEATH`, `ambient.rs` · `tint` |
| Autumn · 288 | `#86623f` | `#8c8350` | Russet heath with gold strongest on sun-facing banks (r229, r247) | `style.rs` · `HEATH`, `ambient.rs` · `tint` |

In `ambient.rs::tint` follow the linear colour blends in `terrain.rs::heath`, keeping day 345 as a step back to winter. Use `#72634a` for heath and `#797650` for town grass there. Keep `terrain.rs::repaint` applying weather last. Check the same seed 42 house at both clear noons, then pull back to the island. The roof should keep its identity and the peat hollows should stay dark through July.

## Open questions for the operator

1. Should dusk regularly turn violet like matcha-10, or should that colour appear only on especially clear evenings?
2. Should the gold in r247 spread across the October moor for a few weeks, or stay confined to sunlit banks above the russet heath?
