# Style pass: weather and atmosphere

This pass sets how rain, snow, fog, haze, wet ground, wind and chimney smoke should look in the preview. It answers question 8 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): how should rain and snow read from above (streaks, darkening, sheets)?

**Answer: darkening and wet ground first, faint streaks second, no sheets.** In the references, rain is mostly told by what it does to the scene: the light goes grey and flat, the ground goes dark and shiny, and lamps and windows become the brightest things. The streaks themselves are thin, pale and easy to miss. No reference draws rain as a moving curtain or sheet. Snow is the opposite kind of mark: soft round dots of mixed size, few enough to see the village through, over ground that turns pale blue (not white). At night both rain and snow stay dimmer than any lamp, and show most where a lamp or window lights them.

**How this was done.** The catalogue in [README.md](README.md) was read in full. Twenty-seven images were opened and looked at. Twenty-six are tagged for weather: r12, r24, r32, r36, r41, r46, r71, r79, r88, r100, r101, r110, r115, r129, r165, r166, r188, r192, r201, r231, r234, r235, r255, r258, r267 and matcha-08. One more, r270, is tagged for other topics but is the clearest chimney smoke in the set. The other 32 weather-tagged images were read through the catalogue and the private `measurements.md` only. Most of them are clear-sky snowfields, dust, clouds and sea spray, and they are not cited below.

Three limits apply to everything in this file:

- **No rain reference is seen from above.** Every rain image (r41, r71, r79, r115, r188, matcha-08) is at street level. The one high view with falling weather is r129, which is snow over a town. What rain should look like from the preview's camera is therefore inferred from street-level images, and marked so.
- **The preview was not run for this pass.** The comparison uses the source code and the two captures [night.png](../night.png) and [street.png](../street.png). Sizes on screen are worked out from the code by hand.
- **Distances in the references are estimates.** They are judged from the size of vehicles, houses and trees in the image and are marked *(estimated)*.

Colour values follow the convention of [ground.md](ground.md): `#rrggbb` with no mark is a swatch quoted from `measurements.md`, and `#rrggbb` *(by eye)* is an estimate made while looking.

The preview's default framing matters for every size below. The camera uses a narrow 30° perspective lens and shows 316 m of ground from top to bottom at its focus (`main.rs`, `View::default`, `span: 316.`). On a window 560 to 1080 pixels tall, one pixel covers about 0.3 to 0.6 m.

## What the references show

### Rain

- Rain is read first from the light, not from the drops. In r41, a daytime photograph in steady rain, the streaks are almost invisible. The scene says "rain" through a flat grey light, a mid-tone saturation of only 0.09, and a dark road with a pale sheen. r165 (wet road in fog, saturation 0.14) and r101 (storm cloud over a harbour town, saturation 0.15) are grey in the same way.
- Where streaks are drawn, they are thin and pale and let the scene show through. r115 uses long hairline verticals at low opacity over the whole frame. r79 uses short dashes in a pale grey-teal. r71 uses fine slanted lines. In all three the eye goes to the lit window or sign first and finds the rain second.
- Streaks take the colour of the light behind them. In r71 they are warm where they cross the glowing shop window and cool blue-grey against the dark wall. In r79 they are pale teal over a teal street. None is pure white except in matcha-08.
- matcha-08 is the exception, and it is one of the game's own residents. Its streaks are bold white strokes of mixed length and width over a grey wall, close to the figure. It shows that heavy white rain suits a close-up drawn for mood. It is a street-level close-up, so it is not a model for the wide view *(inferred)*.
- Streaks lean together and vary in length. r71 and matcha-08 tilt every streak a few degrees the same way, and no two are the same length. r115 is the only one with dead-vertical rain, and its scene is calm.
- Rain never arrives as a sheet or curtain. None of r41, r71, r79, r115, r188 or matcha-08 shows bands of denser rain crossing the picture. r188 goes furthest the other way: it draws no falling rain at all and tells the weather through the wet ground and an umbrella.
- At night the rain is among the dimmest marks in the picture. r79 (mean lightness 0.20), r71 (0.28) and r115 (0.38) are dark images in which windows, signs and reflections carry the light. This agrees with the playtest finding that rain should not outshine the lamps.
- Rain makes small splashes where it lands on hard edges. r71 puts bright specks along the step and the kerb, and r79 draws ring ripples in a puddle. These are close-up details, a few centimetres across.

### Wet ground

- Wet ground is darker than dry ground and picks up the sky in patches. In r41 the road is close to `#1e2222` with paler streaks near `#7a9192`. r165 shows the same: a dark road with lighter wheel tracks.
- At night, wet ground mirrors the lights. r115 smears each sign down the crossing as a soft vertical bar. r79 repeats the lit windows in a puddle. r71 lays warm stripes from the window along each wet step. r188 makes the whole street a mirror.
- The reflections are the main night-rain signal, stronger than the streaks. In r79, r115 and r188 the reflected light covers more of the picture than the rain marks do.
- Puddles are a few soft-edged blobs, not an even gloss. matcha-08 draws them as lighter grey ovals on dark ground. r79 has one large puddle in the road. r234 has a single shining strip along a path.
- Wet weather deepens plant colour and leaves it matte. The grass in r234 and the moss and conifers in r32 are dark, rich greens with no shine.

### Snow

- Falling snow is soft round dots, not streaks. In r129, the one view from above, about sixty off-white dots of mixed size drift over a town, and the roofs and streets stay easy to read between them. r36 shows the same in a photograph: blurred discs of very different sizes, the largest closest to the camera.
- Flakes are tinted by the light and are not pure white. They are pale blue-grey over the dusk town in r129 and grey over the night sky in r36, and they turn bright only inside the beam of a lamp or headlight (r36).
- Wind turns the dots into short slanted dabs. r12 draws each flake as a brief diagonal stroke, all leaning the same way. r88 shows wind as a low haze of blown snow that hugs the ground.
- Heavy snowfall reads as haze, not as more dots. In r231 no flake is visible. The air is a dark grey veil, each lamp has a soft halo, and the ground is one smooth mass.
- Lying snow is pale blue, and blue-violet in shade. The snow swatches are `#c4d9e7` and `#babbd3` in r255, `#c8d0de` and `#e1e6e6` in r110, `#dfe5ef` and `#c4cedc` in r231, and `#9fc7e1` in the dusk of r166. r192 pushes the shade to saturated blue and violet. In r12 the lamplit snow is lilac, near `#a295a3`.
- Snow takes the colour of nearby light. The window in r166 lays a warm cream patch on blue snow, and the town lights in r129 turn the near banks gold.
- Snow sits on things as caps with a clear edge. Roofs in r255, r166, r192 and r129 carry a thick pale cap while the walls under them stay dark or warm. This contrast is what makes a snowy village readable from a distance.
- Thin snow lets the ground through. Dry orange grass stands out of the snow in r110 and r255, and trampled paths show darker in r12 and r166.

### Fog and haze

- Fog is a pale, slightly cool grey that is lighter than most of the scene. The fog swatches are `#cfd5dd` and `#acb6c2` in r165, `#d3d3e9` and `#c8cae0` in r235, and `#ebebeb` in r32. They lean blue or lilac, not green.
- Near things keep their full colour and far things lose it in steps. In r165 the red railing and the trucks nearby are sharp and saturated, while the pylons behind fade until the far end of the deck is gone. r235 does it in three steps of tree line, each paler than the last.
- Fog closes in at a few hundred metres, not kilometres. The second cabin in r32 is mostly faded at about 150 to 200 m *(estimated)*. The far trees in r235 are gone by about 200 m *(estimated)*. The bridge deck in r165 disappears within about 400 m *(estimated)*.
- Fog is patchy at its edges. r32 shows separate wisps hanging between trees, with clear dark forest beside them. r258 shows mist rising off water in soft columns.
- At night, fog is lighter than the things standing in it. In r234 the fog is a mid-dark green-teal (`#426960`, `#3c5f58`) and the tree, fence and building are darker shapes against it. Each window has a soft halo.
- Haze on a clear day is a gentle version of the same thing. r201 shows each ridge paler and bluer than the one in front, warming toward the sun. r100 shows night haze dimming far lights and making the cone under each street lamp visible.
- Fog and haze keep one accent alive. The red deck in r165 and r201, the red cabin in r32 and the orange reeds in r235 are each the only strong colour, and each is in the near or middle distance.

### Wind

- Wind shows in cloth before anything else. The streamers in r24 fly level from their poles, the flags in r46 all lean the same way, and the scarf in r129 trails straight behind the rider.
- Wind shows in grass as a shared direction. r267 brushes a whole clifftop in long curved strokes that all bend one way, in broad waves many metres across.
- Wind shows in what the air carries. Smoke leans in r46 and r258, flakes slant in r12, and blown snow streams along the ground in r88.
- Broken cloud puts large soft patches of shade and sun on the land. In r101 the hills are part lit and part dark, in patches hundreds of metres across *(estimated)*, with soft edges.

### Chimney smoke

- Smoke starts as narrow as the flue and widens slowly. The plume in r270 leaves the chimney pot at the pot's own width, and is about three times as wide where it fades.
- It rises as one ribbon with a few slow bends, not as a row of balls. r270 curves twice like a loose S. r258 makes a single bend above the funnel.
- It goes up before it goes sideways. The r270 plume climbs about as high again as the building under it *(estimated)* before it thins out. The stove smoke in r46 leaves each pipe going up, then leans with the breeze.
- It is densest at the source and fades to nothing. r270 is opaque white at the pot and transparent at the top, with no hard end. r258 is near-black at the funnel and is lost in the mist within about two funnel heights.
- Its colour comes from the fire and the light. r270 is warm white in low sun, r258 is sooty and dark, and r46 is white where lit and blue in shade.
- Many small fires make a shared layer of haze. In r46 the separate plumes flatten and merge at about treetop height into a blue veil (`#8ea8ec`, `#b0c7f9`) over the camp.
- A cold village does not need smoke on every roof. r255 and r166 are snow scenes with chimneys and lit windows and no visible smoke. r192 is the same.

## Where the preview differs today

**Night rain is already dimmed in code, and night.png is older than that change.** [night.png](../night.png) shows the playtest finding: pale streaks sprinkled evenly over a dark village, brighter than everything but the lamps. Since that capture, `ambient.rs::dampen` scales the drop material by `ambient.rs::drop_light`, which keeps about a quarter to a third of the daytime colour and opacity at night (the test `night_rain_is_dim` holds it to at most 40%). No capture under `docs/visual/` shows the dimmed rain yet, so this pass could not judge whether it is now dim enough.

### Rain and snow (`ambient.rs`)

- **Rain is told by streaks more than by light.** The references do the reverse. `style.rs::mood` does grey the sky and cut the sun to about half in rain (`murk` of 0.7, `sun_lux *= 1. - 0.68 * murk`), but no capture shows a rainy day, and in [night.png](../night.png) the streaks are the only sign of rain. The ground there does not look wet.
- **Daytime drops are bluer and more opaque than any reference.** `ambient.rs::build` and `dampen` use `(0.75, 0.85, 0.95)` at `0.45` alpha, unlit. The reference streaks are closer to a pale grey that takes the scene's colour, at an opacity low enough to miss.
- **Drops dim in colour and in opacity together.** `dampen` multiplies both the colour and the alpha by `drop_light`. At a factor of 0.25 the visible result is nearer one sixteenth of the daytime streak than one quarter *(worked out from the code, not seen)*. The night streaks may now be close to invisible.
- **Drops ignore lamps and windows.** The material is unlit and one handle is shared by all 700 drops (`DROPS`), so a streak beside a street lamp is as dim as one over the open moor. In r71 and r36 the falling weather shows most inside the light.
- **Streaks do not lean.** `ambient.rs::rain` moves each drop sideways as it falls (`slant`), but the mesh stays upright, so the streak never tilts. The sideways direction is fixed at `Vec3::new(1., 0., 0.25)` and does not follow the wind direction that `smoke.rs::drift` uses, so smoke and rain can blow different ways.
- **Every streak is the same.** One length, one width and one opacity for all drops, placed by a hash over a square. In [night.png](../night.png) this reads as evenly sprinkled confetti. The references vary length and strength.
- **Snow is rain with a different scale.** `rain` reuses the same cube mesh, scaled to an equal-sided block of about 1.3 m at the default view (`0.12 + reach * 0.004`), white at `0.9` alpha, falling straight at one fifth of the rain's speed. The references show round dots of mixed size that drift sideways. No capture shows snow.
- **There is one strength of rain.** `sim_core::Weather` carries only `precip` on or off, so the preview cannot tell drizzle from a downpour. The same 700 drops show for both.

### Wet and snowy ground (`ambient.rs`, `terrain.rs`)

- **Wet ground only darkens.** `ambient.rs::dampen` lays a navy sheet `(0.07, 0.1, 0.16)` over the ground at up to `0.3` alpha, passed to `terrain.rs::GroundPaint::weather`. This matches the darkening in r41 and r165. It has no paler sheen, no puddles and no reflection, which are the stronger half of the wet look in the references.
- **Lamp pools do not change in the rain.** The street-lamp pools in `infra.rs::build` and the window spill in `lights.rs::build` look the same wet or dry. In [night.png](../night.png) they are the same beige pads the playtest describes, with no streak or smear toward the camera.
- **Lying snow covers the ground and nothing else.** `dampen` turns the same sheet near-white, `(0.92, 0.95, 0.96)` at up to `0.75` alpha, which is close to the reference snow colours. Roofs, roads, piers and props keep their dry colour, because only `GroundPaint` receives the sheet. The references rely on pale roof caps over dark walls.

### Fog and haze (`style.rs`, `scene.rs`)

- **Fog starts beyond the frame at the default view.** `style.rs::mood` sets `reach` to `0.28` in fog and `0.55` in rain. `scene.rs` (the system that applies the `Mood` to the camera's `DistanceFog`) turns that into a linear fade. At the default 316 m view the camera sits about 320 m from the point it looks at. The fade starts about 433 m from the camera in fog and ends about 1460 m away *(worked out from the code)*. Almost all of the visible ground is nearer than the start, so a foggy village would show little or no fog on the ground *(inferred; no capture shows fog)*. The references lose things within 150 to 400 m.
- **Fog colour leans green.** The fog "lid" colour in `mood` is `0xc9d2d0`. The reference fogs lean blue or lilac (`#cfd5dd`, `#d3d3e9`).
- **Night fog is almost as dark as a clear night.** In `mood`, the lid is mixed from `0x1a2030` by `day`, so at night fog and rain both end near that dark navy. In r234 night fog is clearly lighter than the objects in it.
- **Fog is perfectly even.** There are no wisps or banks. This is a small difference at the preview's distance and may not be worth building.
- **Fog turns shadows off and grounds most gulls**, in `mood` (`shadows: day > 0.18 && !fog`) and `ambient.rs::fly`. Both agree with the references and should stay.

### Wind (`ambient.rs`, `smoke.rs`)

- **Only pines and surf move with the wind.** `ambient.rs::sway` leans trees that use the shared pine mesh, and `ambient.rs::surge` drives the surf. The moor is treeless, so inland there is no wind cue apart from smoke. Nothing made of cloth moves, and the grass does not show a direction.
- **Cloud shadows are close to the reference.** `ambient.rs::drift_clouds` slides soft dark blobs downwind, more of them in fog or rain, as r101 shows. They are unlit navy at `0.2` alpha. No capture shows them clearly.

### Chimney smoke (`smoke.rs`)

- **The plume lies down.** [street.png](../street.png) shows it at the bottom house: a grey caterpillar stretched level across the roof. In `smoke.rs::rise` each puff climbs 9 m over its life (`age * 9.`) while it drifts `wind * strength * age * age * 3.` sideways. At the 14 km/h in that capture, `strength` is 6.9, so the plume ends about 21 m downwind and only 9 m up.
- **The puffs are too big and too many.** `PUFFS` is 12. Each grows from 0.8 m to 5.4 m across (`0.8 + age * 4.6`). Twelve spheres that size along 21 m overlap into one sausage. The plume in r270 is a ribbon one to three flue widths across.
- **The smoke ends abruptly.** `smoke.rs::build` makes four shades from `0.42` down to `0.15` alpha, and a puff disappears at its largest size while still at `0.15`. The reference plumes fade to nothing.
- **Every puff is the same pale grey.** The colour is `(0.86, 0.87, 0.9)` for all four shades. It is lit, so it does darken at night, which is right.
- **The wobble is a straight shuffle.** `rise` adds the same `wob` to x and z with a fixed 0.25 m size, so puffs slide along one diagonal. The references bend more as they climb.
- **Smoke is hidden close in.** `rise` hides all puffs when the view is narrower than 60 m (`view.span < 60.`). This is a sensible rule for looking into a room and can stay.

## Targets

Each target describes a quality to aim for, gives numbers to start from, and names the file it would change. Numbers marked *(inferred)* are this pass's own estimate, chosen to fit the references. They are not measured from any image, and each should be checked with a capture before it is kept.

### Rain and snow drops (`crates/sim_preview/src/ambient.rs`)

| | Day | Night |
| --- | --- | --- |
| Rain colour | Pale grey-blue near `#c3ccd6`, the fill colour `style.rs::mood` already uses under cloud *(inferred)* | The same colour scaled to about 0.5 *(inferred)* |
| Rain opacity | 0.25 to 0.30, down from 0.45 *(inferred)* | 0.12 to 0.15 *(inferred)* |
| Snow colour | Off-white blue near `#dfe5ef` (r231) | Grey-blue near `#c4cedc` (r231) scaled to about 0.5 *(inferred)* |
| Snow opacity | 0.8 | 0.35 to 0.4 *(inferred)* |

- **Dim the drops once, not twice.** Scale either the colour or the opacity by `drop_light`, or use the square root on both, so that night rain lands at about a third of the daytime streak as the playtest asked. Change `ambient.rs::dampen`. Keep the `night_rain_is_dim` test passing.
- **Keep every drop below the lamps.** At night no streak or flake should be brighter than a lit window pane or the centre of a lamp pool (r71, r79, r115).
- **Brighten drops near light** *(optional, inferred)*. Within about 10 m of a street lamp or lit window, raise the drop toward the day opacity and tint it with `style::LAMP` (r36, r71). This needs a second material or a per-drop colour in `ambient.rs::rain`.
- **Lean the streaks.** Rotate each streak to lie along its own path, and take the direction from `smoke.rs::drift` so rain and smoke agree. Aim for a lean of 5 to 10 degrees in a breeze and up to about 30 degrees in a gale *(inferred from r71, matcha-08 and r12)*.
- **Vary the streaks.** Give each drop its own length (about 0.6 to 1.4 times the current length) and its own opacity (0.5 to 1 times the target) from the existing `unit` hash *(inferred)*. Keep the width at or under one pixel at the default view.
- **Keep the count sparse.** Stay at or below the current `DROPS = 700`. The scene must stay readable between the streaks (r115, r129). Do not add bands or sheets.
- **Make snow its own mark.** Use a round mesh, not the stretched cube. Mix sizes from about 0.5 to 1.5 times the current flake. Add a slow sideways sway of a metre or two, and in wind turn each flake into a short dab along the wind (r129, r36, r12). Change `ambient.rs::build` and `rain`.

### Rainy light and wet ground (`crates/sim_preview/src/style.rs`, `ambient.rs`, `terrain.rs`)

- **Let the light carry the rain.** A rainy day capture should read as rain with the drops switched off (`--plain`): grey flat light, soft or no shadows, dark ground. The values in `style.rs::mood` are a fair start and were not changed by this pass because no capture shows them.
- **Keep the darkening and add a sheen.** Keep the wet sheet at about `0.3` alpha in `ambient.rs::dampen`. Add a few paler, soft-edged puddle patches on roads and in hollows, near the rain fill colour, covering roughly a tenth of the road *(inferred from r41, r79 and matcha-08)*. This would change `terrain.rs` (where the sheet is painted) or the road strips in `scene.rs`.
- **Smear lamp light on wet ground at night** *(inferred)*. While the ground is wet, stretch each lamp pool and window spill by about half again toward the camera and soften its edge (r115, r71). This would change `infra.rs::build` and `lights.rs::build`, and should follow the playtest fix that makes those pools smaller and softer.
- **Cap roofs with snow.** When the snow level in `ambient.rs::Damp` is above about 0.3, tint roofs toward the snow colour and leave walls alone (r255, r166, r192). This would change the roof materials in `scene.rs`.

### Fog and haze (`crates/sim_preview/src/style.rs`, `scene.rs`)

| | Colour by day | Colour at night | Fade starts | Fade ends |
| --- | --- | --- | --- | --- |
| Clear | Keep `0xc4dfe8` | Keep `0x1c2748` | Keep (about 400 m beyond the focus at the default view) | Keep |
| Rain | Keep the slate `0x6f7d88` | Near `#232c38` *(inferred)* | At the focus point *(inferred)* | About 1200 m beyond it *(inferred)* |
| Fog | Near `#cdd3db` (from r165 and r235) | Near `#2a3a44`, between r234 and the clear night *(inferred)* | About 100 m in front of the focus, so the fade begins inside the frame *(inferred)* | 400 to 500 m beyond the focus (from r32, r165 and r235, estimated) |

- **Put the fog inside the frame.** At the default view the near edge of a foggy scene should be clear, the middle lightly veiled (about a fifth) and the far edge about half gone *(inferred)*. The camera is orthographic and tilted, so distance from the camera runs from the bottom of the screen to the top, which gives the same near-to-far steps as r165 and r201. Change the `FogFalloff::Linear` start and end in `scene.rs`, or replace the single `reach` factor in `style.rs::Mood` with separate start and end values.
- **Scale with the view.** The distances above are for the 316 m view. Wider views should keep the same share of the frame in fog, so the island view still shows fog as paler far land.
- **Shift the fog colour from green to blue-grey.** Change the fog lid in `style.rs::mood` from `0xc9d2d0` toward `#cdd3db`.
- **Lift night fog above the night.** Mix the night lid in `style.rs::mood` toward the night value in the table when `fog` is set, so that houses and poles read as darker shapes against it (r234). It must stay darker than any lamp pool.
- **Keep one accent readable.** In fog, a red roof or a resident's coat near the focus should keep its colour (r165, r32). This is a check on the fade start, not a separate change.

### Chimney smoke (`crates/sim_preview/src/smoke.rs`)

| | Today | Target |
| --- | --- | --- |
| Puffs per chimney (`PUFFS`) | 12 | 6 or 7 *(inferred)* |
| Size at the chimney | 0.8 m | 0.5 to 0.6 m, about half the 1 m flue *(inferred from r270)* |
| Size at the end | 5.4 m | 2.2 to 2.6 m *(inferred from r270)* |
| Rise over one life | 9 m, even | 12 to 14 m, quickest at the start *(inferred from r270 and r46)* |
| Sideways drift at the end | About 21 m at 14 km/h | No more than the rise up to about 25 km/h; up to twice the rise in a gale *(inferred)* |
| Opacity | 0.42 down to 0.15, then gone | About 0.5 at the chimney, fading smoothly to 0 *(inferred)* |
| Colour | `(0.86, 0.87, 0.9)` throughout | Warm white near `#e8e6e0` at the end; the first puff a step greyer *(by eye, r270 and r258)* |

- **One ribbon, not a row of balls.** Neighbouring puffs should overlap by about a third of their width, so the plume reads as one shape with a soft, lumpy edge. Fewer and smaller puffs along a longer rise give this without a new mesh.
- **Rise first, lean second.** Change `smoke.rs::rise` so height follows something like the square root of `age` and the sideways drift stays on `age * age`. The plume then leaves the chimney upright and bends over higher up (r46, r270).
- **Bend as it climbs.** Replace the fixed `wob` with a sideways sway that grows with `age` (from 0 to about 1 m) and acts across the wind, not along one diagonal (r270).
- **Fade out, do not pop.** Use more shade steps in `smoke.rs::build`, or one material per chimney with a per-puff opacity, so the last puff is invisible before it is removed.
- **In a gale, shred it.** Above about 40 km/h the plume should lie flat, shorten and thin out, since the smoke is torn away (r88 shows the same for blown snow) *(inferred)*.
- **Keep it lit and keep it hidden close in.** The lit material and the 60 m rule in `rise` already match the references and the room view.

## Open questions for the operator

1. **Should rain have strengths?** The references show both near-invisible drizzle (r41) and heavy rain (matcha-08). The preview gets only rain on or off from `sim_core::Weather`. Showing a difference needs a sim change, which is outside the preview. Is that wanted?
2. **How bold should rain be close in?** matcha-08 is one of the game's own residents and uses bold white streaks. The targets above keep rain faint at every zoom. Should the room and street views (narrower than about 60 m) use heavier, whiter streaks than the village view?
3. **Does it snow on this island?** The playtest notes that the authored winter is 8 °C and that another doc says "no snow in this climate", yet the preview has snow code and seven weather references are snow scenes. If snow is rare, the roof caps and the new flake are lower priority than rain and fog.
4. **May fog hide part of the village?** The fog targets hide the far part of the frame at the default view. That is true to r165 and r235, but it also hides residents the player may be following. Is that acceptable, or should fog stay thin within, say, 150 m of the focus?
5. **Do reflections on wet ground fit the matte look?** The references rely on them at night (r79, r115, r188), but all three are city scenes, and [STYLE-DIRECTION.md](../STYLE-DIRECTION.md) asks for matte shading. The target above uses a soft smear, not a mirror. Is even that too glossy for a village of gravel roads?
6. **Which wind cues should the village get?** Inland, only smoke shows the wind. The references suggest cloth (r24, r46) and grass that bends one way (r267). Flags, washing lines or a moving grass tint would each be new work. Which, if any, belong on the island?
7. **Should every heated house smoke?** `smoke.rs::rise` lights a chimney for any occupied building below 16 °C, so in winter most roofs smoke at once. The snow villages in r255, r166 and r192 show none. Should smoke be limited to cooking and work, or kept as a sign that someone is home?
8. **Is a shared smoke haze wanted?** r46 shows many stoves making one blue layer over a camp. On a still, cold evening the village could get a faint haze of its own. This was left out of the targets as an extra.
9. **Captures.** No capture under `docs/visual/` shows a rainy day, fog, snow or the dimmed night rain. Should a later job add them (`--force-rain` and `--force-snow` exist in `args.rs`; there is no flag to force fog), so the targets above can be checked against pictures?
