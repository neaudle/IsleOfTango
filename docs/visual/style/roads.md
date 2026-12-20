# Style pass: roads, trails, poles and street lamps

This pass sets how the paths through the village and across the moor should look. It answers question 11 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): paved or gravel? What colour and width, and should lamps and poles line them at all?

**Answer.**

- **Gravel, not paved.** Roads are packed grey-brown gravel with no kerb and no painted lines. Trails are trodden earth.
- **Road colour:** `#9a8f7c` when new, through `#8b8273`, to `#7f776a` when worn. This is what the code already uses.
- **Trail colour:** `#75694f` when faint to `#8c7d62` when well trodden. This is paler than the code's current peat browns, and it is the main change this pass asks for.
- **Width:** roads 4 m of gravel plus a 0.6 m verge on each side. Trails 0.5 m to 1.2 m.
- **Poles: yes, but only where there are buildings to serve.** A line of poles follows village streets and runs out to outlying buildings. Roads that lead to no building get none.
- **Lamps: yes, but only at groups of doors and at junctions.** No lamps along empty road, and none on trails. The [night pass](night.md) sets the spacing and the light pools.

**How this was done.** The catalogue in [README.md](README.md) was read in full. Twenty-one images were opened and looked at. Sixteen are tagged for roads: r22, r36, r48, r53, r97, r100, r109, r126, r148, r180, r189, r190, r247, r275, r278 and r299. Five more are tagged for other topics but show village paths or poles clearly: r162, r167, r168, r240 and r255. The other road-tagged images were read through the catalogue and the private `measurements.md` only. Most of those are vehicles, city crossings, highway bridges and jungle tracks, and they are named below where they were left out.

Three kinds of colour value appear below, as in the [ground pass](ground.md):

- `#rrggbb` with no mark is a value quoted from the code or from another style pass.
- `#rrggbb` *(region median)* is the middle colour of one area of an image (for example "the gravel between the houses"), measured for this pass. The area was chosen by eye, so it is good to about one step of lightness.
- `#rrggbb` *(by eye)* is an estimate made while looking.

## What the references show

### Surface: gravel in the village, tarmac only where there are cars

- The two northern villages have unsealed roads. r97 has one dirt road curving up between the houses, and r240 has gravel tracks and gravel yards with turf running right up to them. Neither has a kerb, a painted line or a pavement.
- Sealed tarmac appears only with motor traffic: the two-lane country roads in r247 and r299, the car park in r189, the cycle path in r22 and the city streets in r36, r53 and r180. All of these carry painted lines, and r299 and r36 add steel barriers.
- Where sealed and unsealed meet, the difference is easy to read. In r299 a gravel lay-by sits beside the tarmac: the gravel is patchy, has potholes and a ragged edge, and the tarmac is smooth with a crisp white edge line.
- The painted references use trodden earth and stone, never tarmac. r167 gives each house a short tan earth path to its gate. r168 has an earth path with flat stones set into the grass.
- Tracks across open country are bare ground with wheel marks and loose stones (r148, r275). r278 shows what heavy use and rain do to such a track: deep ruts and churned mud across the full width.
- Timber carries a road over water or soft ground. r48 is a plank bridge deck, `#c8ac9b` in sun *(region median)*, with grey weathered rails at `#988c83` *(region median)*.

### Colour

- **Village gravel is a warm grey, a little paler and much greyer than the grass beside it.** In r240 the gravel between the houses is `#6e6762` and the track in the foreground is `#726651`, against turf at `#554b36` *(region medians)*. The gravel lay-by in r299 is `#605c5a` *(region median)*.
- **Dirt road on rock is browner.** The road in r97 is `#836248` to `#876850` *(region medians)* under low sun, which warms it. It is still paler than the rock around it.
- **Worn tarmac ends up close to gravel.** The old car park in r189 is `#7c7169` *(region median)*, a warm grey, not black. Fresh tarmac is darker and bluer: `#5a5f75` in r299 and `#3e5056` in r53 *(region medians)*.
- **Trodden paths are paler and less green than the grass, not darker.** The path in r167 is `#a2967b` against grass at `#999a77`. The path in r168 is `#938a5b` against grass at `#7b8344` *(region medians)*. In r109, a black-and-white photo, the footpaths are the palest ground in the picture.
- **The step in lightness between path and ground is small.** In r167 and r168 the path differs from the grass mostly in hue (warmer, less green). In r240 the gravel is about one step lighter than the turf. No reference road is the brightest thing in its image (r97, r240, r167).
- **Wear makes a road darker, browner and patchier.** The lay-by in r299 has darker hollows where water stands. The ruts in r278 are darker and redder than the dry crown between them. *(Inferred:)* fresh gravel is the palest and greyest state, and use moves it toward the colour of the soil beneath.
- **Strong road colours come from the soil or the light, and are local.** r275 is a pink clay track at `#ebb598`, r278 is red mud at `#9a6a66`, and r148 is brown stony ground at `#7f5e4e` *(region medians)*. r247 reads gold, `#bdae7e` *(region median)*, only because of the low sun. None is a model for a northern island; they show that a track takes the colour of the ground it crosses.

### Width

- Village roads are one vehicle wide. The road in r97 is roughly half as wide as the gable of the houses beside it, which puts it at 3 to 4 m *(inferred from the houses)*. The track in r240 is about one and a half times the width of the pickup parked on the grass, about 3 m *(inferred)*. The lane in r162 is a single lane too.
- Two-lane roads of 6 to 7 m appear only as tarmac with a centre line (r247, r299) *(width inferred from the car in r299)*.
- Footpaths are one or two people wide. The paths in r109 are about 1 m, and they split in two around clumps of plants and join again. The path in r168 is about 1.5 m, and the paths in r167 are about as wide as the figure standing beside them is tall *(all inferred from figures and plants)*.

### Edges

- Unsealed roads have a soft edge and no kerb. In r240 the grass creeps into the gravel in tongues. In r97 the road edge follows the rock and wanders by half a metre or so. In r299 the lay-by breaks up into loose stones and weeds over about a metre.
- Sealed edges are crisp. r162 and r22 both show a clean line between tarmac and mown grass, and r22 keeps the grass a few centimetres proud of the path.
- Paths in the painted references have broken edges. r167 lays the path as a few strokes of tan with the grass colour showing between them. r168 scatters flat stones along the path, with grass between them, so the path has no edge line at all.
- A track in open country is two wheel lines with a crown between them. r109 shows the middle strip grown over with plants, and r278 shows the crown standing above the ruts. r148 and r275 show the track fading into the stony ground on both sides with no edge.
- Small things mark a road edge better than a line does: the low fence posts in r168 and r247, the timber stair rails in r97, the wheel stops and stone wall in r189.

### How paths meet buildings and each other

- A road does not run up to a wall. In r240 the gravel widens into a yard in front of a house, and the turf fills the gap between the yard and the next house. The houses in r97 stand back from the road on their own footings.
- Houses off the road are reached on foot. r97 links its upper tiers to the road with long timber stairs and boardwalks, and r167 gives each house one short path from gate to door.
- The path ends at the door with a change of material: a stone step in r168, a timber stair in r97, a porch on a block footing in r100.
- Junctions are one continuous surface. Where the road forks in r97 the two branches flare into each other with rounded inner corners. In r100 the side street meets the hill road as one widened patch of the same surface. The lay-by in r299 merges with the road along its whole length.
- Roads bend and follow the ground. The road in r97 curves round each tier, the lane in r162 follows the edge of the field, and r247 swings round the fence line. Straight lines appear only in the city streets (r53, r180) and in the forest cutting in r190.

### Utility poles

- Poles are plain timber, a dark weathered brown. The pole in r299 is `#524a3d` *(region median)*. The poles in r100 are bare trunks with one or two crossarms, and they look black wherever a lamp does not reach them. r126 and r180 show poles as dark silhouettes against the sky.
- Poles stand on the verge, never on the road surface. In r100 they are within about a metre of the road edge. In r189 the pole stands on the grass bank above the car park with a stay wire to the ground. In r22 the lamp posts are set about a metre back on the grass.
- Poles go where the buildings are. In r255 a line of poles follows the path down to the harbour huts and one pole stands beside almost every building. In r100 poles cluster at the street corner beside the houses.
- A line across open country does not have to follow a road. The two poles in r162 cross the meadow on their own line, well away from the lane.
- Not every village has them. r240 shows a whole settlement with no pole, wire or lamp in view, and r97 shows only thin lamp columns.
- Poles are rarely perfectly upright or evenly spaced in the painted reference. In r255 they lean a few degrees, differ in height, and the wires hang in deep loops.
- Wires are thin dark lines that sag between poles (r100, r126, r255). Dense tangles of cable and equipment, as in r53 and r180, belong to a city street and are far busier than a village.

### Street lamps

- Village lamps are few and each one marks a place. r100 lights one street corner with two lamps, and the road in the foreground is left dark. r97 has a handful of thin lamp columns along the road and beside the stairs, tens of metres apart.
- The lamp is a small head on a bracket fixed to a utility pole, not a separate ornate post (r100, r299).
- Lamp light on the road is warm and dim. The lit road in r100 is `#453622` and the unlit road in front of it is `#121615` *(region medians)*. The road surface and its cracks stay readable inside the pool.
- Evenly spaced lamps along a whole road are a city pattern. r36 has tall steel columns at regular intervals down both sides, r53 has lanterns every few metres, and r22 has posts in a regular row. This is the "runway" look the playtest reported.
- Country roads have no lamps at all (r162, r247, r148, r190). The only lamp in r299 is on the pole beside the cabin.

### Left out

- Vehicles on plain grey ground tell little about island roads: r19, r41 and r302 *(from the catalogue; not opened)*.
- Jungle, desert and expedition tracks other than the ones cited above: r20, r26, r43, r44, r45, r146, r149, r156, r273, r274, r277 and r279 *(from the catalogue; not opened)*. Their soils are red clay or pale dust, which a northern moor does not have.
- City crossings, flyovers and highway bridges: r84, r115, r120, r131, r158, r165, r169, r184, r188, r201 and r231 *(from the catalogue; not opened)*. r120 is used by the [night pass](night.md).
- r51, r60, r62 and r197 show a pier bridge, a roadside booth, a forest boardwalk and an empty road with a sign *(from the catalogue; not opened)*. The harbour and kit-model passes are better places for them.
- r53 and r180 were opened but are used only as the upper limit for clutter. Their signs, lettering and liveries must not be copied.

## Where the preview differs today

Source files below are in `crates/sim_preview/src/`. The captures under `docs/visual/` were taken before the latest road changes, so each is a hint, not proof. A fresh `street` capture from `scripts/capture-visual.py` is needed before judging colour.

- **Road colour has already moved to gravel, but no capture shows it.** `scene.rs::refresh_roads` (the system that recolours each road strip as it wears) now tints roads `0x9a8f7c` when new, `0x8b8273` from wear 30 and `0x7f776a` from wear 55. That matches the reference gravel in hue and sits a step lighter. [street.png](../street.png) still shows the older tan: the road there measures about `#907761` against moor at `#6a6350` *(region medians)*, which is the cream-to-orange look the [playtest](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#unrealistic) reported.
- **Trails are darker than the ground, where the references make them paler.** `scene.rs::refresh_roads` tints trails `0x6a5d3f` when faint, `0x5a4a37` from tread 20 and `0x4a3b2c` from tread 65. The faint value is almost the January heath colour (`style.rs::HEATH`, `0x6b6446`), so a new trail may not show at all *(inferred from the hex values; not captured)*. The busy value is a dark peat brown. [street.png](../street.png) shows the older orange trail at about `#b28756` *(region median)*.
- **Far-zoom roads are still cream.** `terrain.rs::CLASSES` (the table of colours for the island-wide road ribbons) uses `0xf0e3c2` and `0xdcc59a`. The [palette pass](palette.md#roads) already lists the fix. [midsummer.png](../midsummer.png) shows it.
- **Roads are wider than any reference village road.** `scene.rs::refresh_roads` sets every road to 5.2 m, and `scene.rs::build_roads` (which builds the strips) lays a 6.4 m shoulder strip in `0x82765b` beneath it. [VISUAL.md](../../VISUAL.md#style-guide-short) says 5 to 6 m. The references show 3 to 4 m.
- **Trail width starts too thin to see.** `scene.rs::refresh_roads` gives a trail `0.36 + 0.026 × tread` metres. At the street camera one pixel covers 0.25 m (`scripts/capture-visual.py`, span 140 on a 562-pixel view), so an untrodden trail is one or two pixels wide.
- **Edges are ruler-straight.** `scene.rs::strip` (the helper that makes one road mesh) builds each piece as a flat ribbon of constant width with a hard edge. The shoulder shows as an even 0.6 m band on each side. Nothing breaks the edge, and there is no crown or wheel line. [street.png](../street.png) shows the straight edges.
- **Each street edge is its own straight strip.** `scene.rs::build_roads` overlaps neighbouring strips by 0.6 m and does not round the joint. The playtest listed the stepped trail and the stub ends in [street.png](../street.png) under [Broken](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#broken). The code is unchanged in this respect.
- **Roads stop square, 1.5 m from a wall, with nothing leading to the door.** `scene.rs::road_strip_pieces` now cuts strips that would pass through a room, using `ROAD_MARGIN`. That fixes the road-through-house finding. No yard, door path or step is drawn, so a house can sit beside a road with bare moor between them. [house.png](../house.png) is older than this change and still shows the clipping.
- **Every road has poles, whether or not it leads to a building.** `infra.rs::build` (which places poles, wires and lamps) walks every street that is a road and not a trail, and stands a pole every `SPACING` (38 m). [street.png](../street.png) shows poles across empty moor with one house in view.
- **Poles can still stand on another road.** `infra.rs::build` offsets each street's poles 5.2 m to one side and does not check other streets or junctions. The two poles at the top junction in [street.png](../street.png) are the case the playtest reported.
- **The pole line swaps sides from one street edge to the next.** `infra.rs::build` picks the side from `id % 2`, the street's index. Along a chain of edges the line can cross the road at every node *(inferred from the code)*. [street.png](../street.png) shows poles on both sides of the same road.
- **Pole colour and shape are close to the references.** Poles are `0x4a3f36` with a `0x3a3029` crossarm and two sagging wires in `0x1d1f22`, 8 m tall (`infra.rs::HEIGHT`). r299 measures `#524a3d`. All poles are exactly upright and the same height.
- **Lamps are already limited to doors and junctions.** `infra.rs::lamp_wanted` requires a door or junction within `LAMP_REACH` (40 m). [night.png](../night.png) is older and still shows the rows. The [night pass](night.md) covers what remains.

## Targets

The colour targets come from region medians and the code's own values. The widths, offsets and spacings are design choices inferred from the images, and need checking in the game with a fresh `street` capture and the seed-42 roads view.

| Part | Target | File under `crates/sim_preview/src/` |
| --- | --- | --- |
| Road surface | Packed gravel. No kerb, no painted line, no tarmac (r97, r240). | `scene.rs` · `build_roads` |
| Road colour | `#9a8f7c` new → `#8b8273` → `#7f776a` worn. Keep today's values. Check in a fresh capture that the road is at most one step lighter than the heath beside it and never the brightest thing in view (r240, r167). | `scene.rs` · `refresh_roads` |
| Road verge | `#82765b`, as today, but as a broken band (see Edge treatment). | `scene.rs` · `build_roads` |
| Trail colour | `#75694f` faint → `#80735a` → `#8c7d62` well trodden: paler and less green than the heath, and browner than a road (r167, r168, r109). Keep the three tread steps at 20 and 65. *(Inferred from region medians; the values are shifted toward the island's brown-olive heath.)* | `scene.rs` · `refresh_roads` |
| Far-zoom colour | Roads `0x9a8f7c`, tracks `0x7a6c52`, as the [palette pass](palette.md#roads) sets. | `terrain.rs` · `CLASSES` |
| Road width | 4.0 m of gravel, with the verge strip at 5.2 m so 0.6 m shows on each side (r97, r240). Update the "road 5-6 m wide" line in VISUAL.md when this lands. | `scene.rs` · `refresh_roads`, `build_roads` |
| Trail width | 0.5 m at no tread, growing to 1.2 m at full tread (r109, r168). Never wider than 1.5 m. | `scene.rs` · `refresh_roads` |
| Edge treatment | Vary each road's half-width by up to ±0.3 m from one 2.5 m step of the strip to the next, using a fixed hash of the position so it does not shimmer. Vary the verge separately so grass and gravel interlock (r240, r299). Trails get no verge; let their width wobble by ±0.15 m (r167). No texture and no outline. | `scene.rs` · `strip` |
| Wheel lines | *(Inferred, optional.)* On roads with wear 55 or more, draw two 0.9 m bands of the worn colour over the mid colour, 1.6 m apart, so the crown reads paler (r109, r278). | `scene.rs` · `build_roads`, `refresh_roads` |
| Joints | Build each connected chain of street edges as one strip with a rounded bend at each shared node. At a node where three or more roads meet, add a disc 1.2 times the road's half-width so the junction is one surface (r97, r100). A trail ends at the road's verge without overlapping the gravel. | `scene.rs` · `build_roads`, `strip` |
| Meeting a building | Keep the 1.5 m gap from walls (`ROAD_MARGIN`). From each ground-floor door, lay a 1.5 m path in the mid trail colour `#80735a` to the nearest road or trail, as the [houses pass](houses.md#targets) also asks. In front of a shop or public door, widen it to a gravel yard 4 m deep in the road colour (r240, r167, r168). | `scene.rs` · `build_roads`, `road_strip_pieces` |
| Where poles go | Only on roads that have a door within 40 m of some point along them, plus the shortest chain of roads linking each such group to the next. Roads that serve no building get no poles. Trails never do (r255, r100, r240). | `infra.rs` · `build` |
| Pole position | 1.2 m outside the gravel edge: 3.2 m from the centreline once roads are 4 m wide. Keep one side along a whole chain of edges instead of `id % 2`. Skip any pole within 4 m of another street's centreline or of a junction node, and any pole inside a room's footprint (r100, r189, r22). | `infra.rs` · `build` |
| Pole shape | Keep the timber colours `0x4a3f36` and `0x3a3029`, one crossarm and two sagging wires. Lower `HEIGHT` to 7 m so a pole is under twice the 3.8 m house wall. Lean each pole up to 2° and vary its height by ±0.4 m from a fixed hash (r299, r255). Keep `SPACING` at 38 m. | `infra.rs` · `build`, `HEIGHT`, `SPACING` |
| Lamps | A small head on a bracket on the utility pole, as now. One per group of doors or junction and none on empty stretches or trails, with the spacing and pools the [night pass](night.md#targets) sets. Warm light only (r100, r97). | `infra.rs` · `build`, `lamp_wanted` |

Qualities to check in a fresh capture:

- From across the village, the eye finds the houses first and the roads second. Roads read as worn ground, not as paint.
- At street distance, a road has an edge you could not draw with a ruler, and a trail is visible but quieter than a road.
- A pole line tells you where people live. Following it leads to a door.
- No pole stands on gravel, and no road or trail ends in a square stub.

## Open questions for the operator

- **Trail colour: paler or peat-dark?** The references show trodden paths paler than the grass (r167, r168, r109), and the targets follow them. The playtest suggested a darker peat brown, which the code now uses. No reference shows a path worn into peat. Should wet moor trails stay dark (`#4a3b2c`) and only dry ground go pale?
- **Is there motor traffic on the island?** A 4 m gravel road suits carts, barrows and one small vehicle (r97, r240). If the island should have vans or a bus, the main street needs passing places or 5.5 m.
- **Should the main quay street be set apart?** The references would support stone setts or plank decking at the harbour only (r48, r168). The targets keep one gravel surface everywhere.
- **Does the island have mains power at all?** r240 shows a village with no poles. If Isle of Tango runs on lamps and stoves, the pole line could shrink to one telegraph wire from the harbour to the lighthouse, and street lamps would become door lanterns.
- **Boardwalks on wet ground.** Should trails that cross standing water or bog switch to a plank walk, as r48 does for a bridge? The sim would need to say which stretches are wet.
- **Roads in snow.** No village road in the references is shown under snow from above (r255 and r36 are oblique and partly lit). Should a snowed-in road go pale blue-grey with darker wheel lines, or keep its gravel colour?
