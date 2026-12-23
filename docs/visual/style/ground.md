# Style pass: the island ground and moor

This pass sets how the ground outside buildings should look. It answers question 2 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): flat or painterly colour with generated grain, or a photographic texture?

**Answer: painterly colour in clear patches, with a light generated grain. No photographic texture.** Seen from the height the preview uses, every reference ground is a few broad fields of quiet colour with ragged but readable edges. The painted references add a small number of brush marks on top. None shows leaf-level or pebble-level detail at that distance. The optional photo texture in `crates/sim_preview/src/cc0.rs` should be removed (see [Targets](#targets)).

**How this was done.** The catalogue in [README.md](README.md) was read in full. Twenty-two images were opened and looked at. Seventeen are tagged for the ground: r56, r97, r109, r137, r157, r162, r167, r168, r177, r197, r208, r215, r217, r229, r247, r264 and r266. Five more are tagged for other topics but show northern ground, shore or snow clearly: r72, r101, r110, r240 and r255. Together they cover moor, shore, rock, snow and painted ground. The other ground-tagged images are mostly forest floor, desert, mud tracks and city paving. They were read through the catalogue and the private `measurements.md` only, and are named below where they were left out.

Three kinds of colour value appear below:

- `#rrggbb` with no mark is a swatch quoted from `measurements.md`.
- `#rrggbb` *(region mean)* is the average colour of one area of the image (for example "the sunlit slope"), measured for this pass. It is good to about one step of lightness, because the area was chosen by eye.
- `#rrggbb` *(by eye)* is an estimate made while looking.

The preview's default framing matters for every size below. The camera uses a narrow 30° perspective lens and shows 316 m of ground from top to bottom at its focus (`main.rs`, `View::default`, `span: 316.`). On a window 560 to 1080 pixels tall, one pixel covers about 0.3 to 0.6 m. A resident is 1.7 m tall.

## What the references show

### Painted or photographic

- The painted references draw ground as flat fills with soft, broken edges and a few visible strokes. r167 is the closest to the preview's own camera: a small house seen from above on a plinth of one sage green, with two or three lighter strokes, a tan path and pale rock blocks. r168, r266, r215, r110 and r197 work the same way at other angles.
- The photographs agree once the camera is far enough back. In r240, r101, r229 and r56 a hillside reads as smooth colour that shifts slowly, broken by a few larger shapes (a gully, a scree streak, a band of dry grass). Blades and stones are not visible.
- Photographic detail only shows when the camera is a few metres from the ground. r264 is a ground-level view where single tussocks fill the frame, and r157 shows shrub clumps only in the nearest third of the picture. Both turn into even colour within about 50 m of the camera *(distance inferred from the size of the clumps)*.
- The ground is quiet so that made things stand out. In r97 dull brown rock carries dozens of painted houses. In r240 grey timber and red roofs sit on olive and straw. In r162 one white chair is the brightest thing on a field of two greens.
- Ground has a narrow range of lightness inside one patch. r264 runs from 0.21 to 0.45 across the whole image, even though it is the most detailed ground in the set. r167's grass is close to one value throughout.

### Patch size and shape

- There are three sizes of patch, and they nest. The largest are whole slopes or flats, 100 m or more across: the lit and shaded hillsides in r240, the heather hill above the moor in r56, the knolls in r101 *(sizes inferred from houses and roads in the same images)*.
- The middle size is 10 to 40 m: the mown field beside the long grass in r162, the russet and gold bands across the slope in r229, the grass between rock outcrops in r168, the dry tufts standing out of snow in r110 *(sizes inferred from the chair, boulders, cottages and tower)*.
- The smallest size that still reads is a clump 0.5 to 2 m wide: the blue-grey tussocks in r264, the shrubs in r157, the strokes of dark grass in r215. From above these merge into a texture, not separate objects (r167, r255).
- Patches follow the land. Scree and gullies run straight down the slope in r56, r157 and r240. Colour bands run along the slope in r229. Wet, dark ground sits in the hollows and beside water in r215 and r240.
- On flat ground patches are rounded and uneven, with lobes and islands: the grass edge against sand in r215, the snow against grass in r110, the meadow in r264.
- No patch has a straight or evenly curved edge unless people made it. The only straight edges on the ground are the road and mown field in r162 and the path in r168.

### Edges between ground types

- Edges are narrow but ragged. The line between mown and long grass in r162 is under a metre wide. Grass meets sand in r215 over one to three metres, as a broken edge with small islands of each colour on the wrong side. Snow meets dry grass in r110 the same way.
- Rock against grass is the sharpest edge. In r167 and r168 pale rock blocks have a hard painted edge against the green. In r229 dark pinnacles and boulders stand straight out of gold grass, and in r97 the rock is bare with only thin strips of turf in its cracks.
- Slow blends happen only over long distances and are caused by light or haze, not by one ground type fading into another: the sun and shadow on the slopes in r240 and r157, the haze in r208 and r56.
- The shore is a set of clear bands. r240 shows green turf, then a dark shingle beach, then water. r217 shows sand, a white foam line and water with no blending between them. r72 shows dark weed and rock at the waterline under grass.
- Scattered small shapes carry an edge further than a gradient does. In r229 loose boulders thin out downhill from the crags over 50 m or so. In r110 single tufts stand ahead of the main grass. *(Inferred:)* this is how the references make an edge look natural without blurring it.

### Colours

- **Heath and moor grass, cold months: brown-olive.** r56 gives `#715b48`, `#605036` and `#9a8a6e`, and its far moor is `#765b44` *(region mean)*. The foreground grass in r177 is `#5c4837` *(region mean)*.
- **Heather: a muted plum-brown, darker than the grass.** The hills in r177 are `#503737` and `#3c2d2e`, and `#4d3039` to `#554047` *(region means)*. The upper hill in r56 is `#6d5c5c` *(region mean)*. This is a second heath colour that lies in large patches beside the grass.
- **Heath in summer: olive green, never lawn green.** r157 gives `#677841`, `#596e44` and `#435437`, with foreground scrub at `#6a7834` *(region mean)*. The long grass in r162 is `#716e36` *(region mean)* and its measured swatches are `#576025` and `#707050`. The slopes in r240 are `#988a48` in sun and `#8d8b5e` in shade *(region means)*.
- **Clear green appears only as small, tended or very wet patches.** The mown strip in r162 and the turf around the houses in r240 are the greenest ground in those images. r264's `#3f7028` to `#749b4f` is a close view of fresh spring growth, and the palette pass already treats it as an outlier.
- **Heath in autumn: russet and dull gold.** The grass in r110 is `#8d663a` *(region mean)*. The dry slopes in r229 are `#af8b3b`, deeper in shade at `#635638` *(region mean)*. The foreground in r240 is `#887335` *(region mean)*. r137 is a strong gold, `#a57a39` and `#8d6d3f`, and r247 is stronger still; both are low-sun or rendered images and sit at the bright end.
- **Dry straw: a pale warm tan in patches.** r162 has `#848573` and a far field at `#7d7346` *(region mean)*. r56 has `#9a8a6e`.
- **Peat and wet ground: very dark warm brown, close to black-olive.** The dark grass and wet ground in r215 are `#25271f`, with `#25271c` *(region mean)* for the grass. The dark hills in r101 are `#2e3220`. The shaded sand in r266 is `#50453b` *(region mean)*. No reference shows cut peat or open bog, so this colour is partly inferred.
- **Rock: grey with a slight warm or lilac cast.** The outcrops in r168 are `#6d6d67` *(region mean)*. The scree in r56 is `#756868` *(region mean)*. The boulders in r266 are `#b9bebc` in light and `#706b67` in shade. The far bare slope in r240 is `#6c7169` *(region mean)*. r97's rock is much browner (`#746354`, `#5c3925`) under low sun.
- **Rock in a painting is two or three flat tones.** r266 uses a light top, a mid side and a dark underside on each boulder, with a thin warm edge. r167 and r168 use a pale top and one shadow tone.
- **Shore: the references disagree, and both are plausible.** The painted cove in r266 has pale warm sand, `#a59a8b` and `#bdab90` in sun *(region mean)*, and r215's sand is `#b7ae9f` *(region mean)*. The northern village in r240 has a dark grey-brown beach, `#69605d` *(region mean)*, and the gravel between its houses is `#6d645d` *(region mean)*. The shore in r72 is darker again where it is wet.
- **Snow is pale blue-grey, not white.** r110 gives `#e1e6e6` and `#f1f3f2` for the brightest strokes, `#c8d0de` for most of the field and `#a9aeb8` in the shadows. r255 gives `#d5d9dc` in sun *(region mean)*, `#babbd3` and `#c4d9e7` in open shade, and a deep `#6f8c9b` *(region mean)* in the shadow of buildings.
- **Snow takes its colour from the sky.** In r255 the same snow is cream and pink where the low sun reaches it and blue in shadow. In r247 distant snow in direct sun is near white, `#f4f2f1` *(region mean)*.
- **Snow lies in patches with ground showing through.** r110 keeps a wide band of orange-brown grass standing in the snow. r255 leaves tufts, rocks and posts poking out. r208 and r247 show snow in streaks and gullies on high ground with bare rock between. r240 shows the same in summer on the far peaks.

### Fine detail at a distance

- At village distance there is no fine detail on the ground at all. r240, r101 and r97 show whole settlements, and the ground between houses is smooth colour with only paths, rock ledges and shadow as marks.
- The painted references place a few marks and leave the rest flat. r167 has a handful of lighter strokes and some small flowers near the door. r168 puts tufts, stones and flowers along the path edge only. r255 puts a few tufts and footprints in otherwise flat snow.
- Marks are directional. Grass strokes in r215 and r110 lean one way, as if blown. Snow strokes in r110 follow the drifts. *(Inferred:)* a generated grain should be made of short strokes with a direction, not round speckles.
- Colour accents on the ground are tiny and rare: orange flowers as dots in r264, white dots in r215, a single green bottle in r266.

### Left out of this pass

- Forest floor, jungle mud, desert and dunes do not match a treeless northern island: r39, r62, r116, r124, r146, r149, r156, r233, r275, r276, r277, r278, r279, r281, r282 and r293 *(from the catalogue; not opened)*. r44, r43 and r148 are useful only for how small figures read against a very large, quiet ground.
- City paving and car parks belong to the roads pass: r12, r22, r121, r189 and matcha-08 *(from the catalogue; not opened)*.
- r109 is a black-and-white photo. It shows low houses half hidden by tall plants and worn footpaths, but gives no colour.

## Where the preview differs today

All files are in `crates/sim_preview/src`. Several captures are older than the code, so treat each one as a hint until a fresh same-camera capture confirms it.

- **The photo texture is already off by default, but still ships.** `cc0.rs::apply` now swaps the photographed grass texture in only when F9 is pressed. The playtest note describes it as the default, and [street.png](../street.png) appears to show it still: an even camouflage of small blotches with no patches of peat, straw or rock. That capture is probably out of date. The module, its plugin registration in `main.rs` and a 1k JPG are all still in the build.
- **The generated grain is too strong and too fine.** `terrain.rs::detail_texture` adds five layers of noise whose swings sum to more than ±0.7 around a mean of 1, then subtracts dark blotches of up to 0.22 and shifts red and blue apart by up to about ±11% and ∓14%. Its two finest layers repeat every 0.4 m and 0.19 m, which is smaller than one pixel at the default framing. The result is the salt-and-pepper speckle across [midsummer.png](../midsummer.png) and [autumn.png](../autumn.png). The references keep one patch within a narrow band of lightness (r167, r264).
- **The grain is round, not stroked.** `terrain.rs::tile_noise` is plain value noise, the same in every direction. The references use short marks that lean one way (r215, r110).
- **The grain repeats visibly.** `terrain.rs::TILE` is 48 m, so the texture repeats about six and a half times down the default view and about 37 times down the view in [village.png](../village.png), where a faint regular grid shows across the whole moor.
- **Edges between ground types are about 40 m wide.** `terrain.rs::ground_cover` picks one cover per mesh vertex, and the island mesh has a vertex every 40 m (`terrain.rs::CELL`), so the colour fades from one cover to the next across a whole cell. In [village.png](../village.png) the peat shows as soft dark clouds with no edge. The references change ground type within one to three metres (r162, r215). Near harbours the mesh is finer (`terrain.rs::PATCH_STEP`, 2.5 m), so edges there are sharper than anywhere else on the island.
- **Patch shape is limited by the same mesh.** `terrain.rs::paint` bends the inputs with noise that repeats about every 55 m and every 600 m. The 55 m layer is close to the 40 m vertex spacing, so it cannot draw lobes or islands, only nudge whole cells. Nothing stretches a patch down or along a slope, as r56, r157 and r229 do.
- **There is no middle size of patch.** Between the cover regions (hundreds of metres) and the grain (a few metres) the only variation is a brightness change of ±12% (`shade` in `terrain.rs::paint`). The heath is one colour everywhere on a given day (`terrain.rs::heath`). The references mix grass, heather and straw in patches of 10 to 40 m (r56, r162, r177, r229).
- **Near a settlement the heath is replaced by lawn green.** `terrain.rs::repaint` blends the ground toward the settlement's grass colour within 500 m of any building (`1. - smooth(0., 500., gap)` in `terrain.rs::paint`). That colour comes from `ambient.rs::tint`: `0x6f9072` in winter to `0x6c9a58` in summer, pushed toward `0x86ab62` in spring and `0x9a8d52` in autumn. So the `style.rs::HEATH` keyframes are not what the player sees around a village. [midsummer.png](../midsummer.png) is one even green, about `#7fae5e` *(by eye)*, and [autumn.png](../autumn.png) is one even mustard, about `#9a8a50` *(by eye)*. The references keep clear green for small tended plots (r162, r240). This also answers the palette pass's question about why the midsummer capture is so much greener than `HEATH`.
- **The heath keyframes themselves are close.** `style.rs::HEATH` is `0x6b6446` in January, `0x6b7449` in July and `0x86623f` in October. These sit inside the reference ranges (r56, r157, r110). The July value is a little grey beside r157 and r162.
- **Near trails should sit closer to the dirt than the old dark grooves.** `scene.rs::trail_tint` now uses a dusty, muted earth tone when fresh (`0x9a8a6d`), darkening with foot traffic rather than starting at `0x6a5d3f`. Crossings use the same palette. This changes paint only, not traffic or path width; no fresh capture yet verifies the result.
- **Peat reads as shadow, not as ground.** `style.rs::PEAT` (`0x45402f`) is a sound colour (r215, r101), but with 40 m edges it looks like cloud shadow in [village.png](../village.png). The playtest note also found no dark wet patches at all in the January captures of the village.
- **Rock is one flat grey.** `style.rs::ROCK` (`0x67655f`) is close to r168 and r240. On [island.png](../island.png) the high ground reads as a smooth brown-grey wash, with none of the light-top and dark-side tones of r266 or the downhill streaks of r56.
- **Shingle is pale and unbanded.** `style.rs::SHINGLE` (`0x8b877c`) sits between the pale sand of r266 and the dark beach of r240. `terrain.rs::ground_cover` gives it to everything under 4 m, with no darker wet band at the waterline (r240, r72, r217). At the bottom of [midsummer.png](../midsummer.png) and [autumn.png](../autumn.png) the land meets the sea with no visible beach.
- **Summit snow is a smooth cap.** `terrain.rs::paint` fades snow in between 760 m and 980 m with the literal `0xe4edf0`, shifted by up to ±60 m of patch noise. On [island.png](../island.png) it is one soft white area on Needle Peak. The references show streaks and gullies with rock between (r208, r247, r240).
- **Lying snow is an even sheet.** `ambient.rs` lays one colour over all land at up to 75% opacity, about `#ebf2f5` at full snow. It is the same everywhere, so it cannot leave tufts or drift into hollows as in r110 and r255. No existing capture shows lying snow, so this is from the code only.
- **Ground shadows may already be fixed, but no capture shows them.** The playtest note says the island mesh is spawned with `NotShadowReceiver`, a marker that stops a mesh from showing shadows cast on it. In the code today only the road ribbons in `terrain.rs::build_roads` carry that marker; the island mesh in `terrain.rs::build` does not. [street.png](../street.png) and [house.png](../house.png) still show houses with no shadow on the ground, so they are probably older than the fix. Cast shadows matter here because the largest patches in r240 and r157 are lit and shaded slopes.
- **Small plants ignore the season.** The tussock mounds in `scene.rs::setup` (`0x70834b`) and the crowberry mounds in `flora.rs` (`0x57653a`, `0x6d7846`) are fixed colours, so they stay green on winter-brown heath, as the playtest note reports for [house.png](../house.png).
- **[VISUAL.md](../../VISUAL.md) is out of step in two places.** Its "Ground cover" section says the ground blends into the settlement grass "so no seam shows", without saying that the blend reaches 500 m. Its style guide line says "no photoreal textures" while the F9 photo texture still exists.

## Targets

Qualities to aim for:

- A ground that reads first as three or four broad colour fields, each with an edge you could trace.
- Edges that are narrow and ragged, with small islands of each colour on the other side.
- A grain made of sparse short strokes, strong enough to tell grass from rock and weak enough to leave faces and clothes as the sharpest things on screen.
- Clear green only where residents tend the ground.
- Snow that lies in patches and shows the ground through it.

Every number below is a proposal *(inferred)*. Each one moves an existing value toward the references. None is copied as a set from one image. Each needs a same-camera capture before and after, at least `midsummer`, `autumn`, `village` and `hillside` from [scripts/capture-visual.py](../../../scripts/capture-visual.py), plus a `--force-snow` capture for snow.

### Colours by ground kind and season

Files: `crates/sim_preview/src/style.rs` (`HEATH`, `PEAT`, `ROCK`, `SHINGLE`), and `crates/sim_preview/src/terrain.rs` (`paint`) for the new second and third heath tones and for snow.

The January, July and October columns are the days already used as keyframes in `HEATH` (days 15, 196 and 288).

| Ground kind | January | July | October | Today | Informed by |
| --- | --- | --- | --- | --- | --- |
| Heath, grass (main tone) | `0x6b6446` (keep) | `0x6a7a45` | `0x86623f` (keep) | `0x6b6446`, `0x6b7449`, `0x86623f` | r56, r157, r162, r110 |
| Heath, heather (new, darker patches) | `0x5a4a42` | `0x5c5a44` | `0x6a4d44` | none | r177, r56 |
| Heath, dry straw (new, paler patches) | `0x9a8a63` | `0x8f8c60` | `0xa38c58` | none | r56, r162, r229 |
| Peat | `0x45402f` (keep) | `0x45402f` | `0x45402f` | `0x45402f` | r215, r101 |
| Peat, standing wet (new, centre of a hollow) | `0x322e24` | `0x322e24` | `0x322e24` | none | r215 |
| Rock and scree, lit | `0x6b665e` | `0x6b665e` | `0x6b665e` | `0x67655f` | r168, r56, r240 |
| Rock, steep or shaded face (new) | `0x4a4744` | `0x4a4744` | `0x4a4744` | none | r266, r229 |
| Shingle, dry | `0x9a9282` | `0x9a9282` | `0x9a9282` | `0x8b877c` | r266, r215 |
| Shingle, wet band at the waterline (new) | `0x625c56` | `0x625c56` | `0x625c56` | none | r240, r72 |
| Snow, open | `0xdde3ea` | `0xdde3ea` | `0xdde3ea` | `0xe4edf0` | r110, r255 |
| Snow, hollows and north faces (new) | `0xb4bccb` | `0xb4bccb` | `0xb4bccb` | none | r110, r255 |

Notes on the table:

- The grass, rock and dry shingle values match the [palette pass](palette.md), so the two files give one set of numbers. The straw value for January is the palette pass's `0x9a8a63`.
- The other two `HEATH` keyframes (day 140, `0x6c6e48`, and day 345, `0x72634a`) stay as they are.
- Peat, rock and shingle keep one colour all year, as today. The references do not show the same rock or beach in two seasons, so there is nothing to base a seasonal change on.
- Heather and straw should each cover roughly a fifth of the heath, leaving grass as the main tone *(inferred from r56 and r162)*.
- Snow stays below pure white so that lit window frames and pale fur remain the lightest things in a winter view. The blue ambient light already in the preview will cool it further in shade.
- Settlement grass (`ambient.rs::tint`, the `blade` mix `0x6f9072` to `0x6c9a58` and its `0x86ab62` and `0x9a8d52` turns): move one step toward the heath, to about `0x6f8a5a` in July and `0x8c8350` in October, and shrink its reach as described below.
- Tussock and crowberry mounds (`scene.rs::setup`, `flora.rs`): take the day's grass or heather tone, not a fixed green.

### Patch size, shape and edges

File: `crates/sim_preview/src/terrain.rs` (`paint`, `ground_cover`, `CELL`), with `ambient.rs` for lying snow.

| Quality | Today | Target | Informed by |
| --- | --- | --- | --- |
| Cover regions (heath, peat, rock, shingle) | hundreds of metres, set by height, slope and wetness | keep the rules in `ground_cover`; regions 100 to 400 m | r240, r56, r101 |
| Patches inside the heath (grass, heather, straw) | none | 15 to 40 m across | r162, r229, r177 |
| Clumps and strokes | round noise, 0.2 to 12 m | strokes 1.5 to 3 m long and about 0.5 m wide, leaning one way | r215, r110, r264 |
| Smallest mark | 0.19 m | nothing under 1 m | r167, r240 |
| Edge width between covers | about 40 m (one mesh cell) | 2 to 4 m | r162, r215 |
| Edge shape | smooth | ragged, with lobes 5 to 15 m deep and a few islands 2 to 6 m wide within 20 m of the edge | r215, r110, r229 |
| Rock against grass | 40 m blend | 1 m or less | r167, r168, r229 |
| Patch shape on slopes | round | stretched two to four times longer down the slope for scree and wet runnels | r56, r157, r240 |
| Patch shape on flats | round | rounded and uneven, no straight edges | r215, r264 |
| Shore | one shingle colour under 4 m | two bands: wet shingle from the waterline to about 1 m above it, dry shingle above that to 4 m | r240, r217, r72 |
| Summit snow | smooth fade from 760 to 980 m | same heights, but broken into streaks: snow first in gullies and on gentle ground, bare rock on steep faces | r208, r247 |
| Lying snow | even sheet, up to 75% opaque | patchy: full cover on flats and in hollows, 30 to 50% on steep and windward ground, with heath tufts showing | r110, r255 |
| Reach of settlement grass | 500 m from any building | about 40 m, with the same ragged edge | r162, r240 |

Edges this narrow cannot come from one colour per 40 m vertex. *(Inferred:)* the cover has to be chosen per pixel, either in a ground shader that reads height, slope and wetness, or from a painted mask texture of a few metres per texel. Which one is a code decision and outside this pass. The rules in `ground_cover` and the tests whose names contain `ground_cover` can stay as they are either way.

### Grain

File: `crates/sim_preview/src/terrain.rs` (`detail_texture`, `tile_noise`, `TILE`).

| Quality | Today | Target | Informed by |
| --- | --- | --- | --- |
| Lightness swing inside one patch | up to about ±75% at the extremes | about ±6% | r167, r264 |
| Hue shift inside one patch | red and blue pulled apart by up to about ±11% and ∓14% | about ±3% | r167, r168 |
| Dark blotches (`dark`) | up to −0.22, about 5 m wide | remove; peat and heather patches do this job | r56, r215 |
| Bright flecks (`spot`) | up to +0.35, about 0.25 m | remove at this size; if kept, one fleck of 1 m in every 200 m² or so, as flowers or stones | r264, r215 |
| Finest layers (`fine` at 0.4 m, `grit` at 0.19 m) | present | remove | r240, r167 |
| Shape | round | short strokes with one direction per region | r215, r110 |
| Repeat distance (`TILE`) | 48 m | 160 m or more, or two layers at unrelated sizes, so no grid shows at village distance | r240, r101 |
| Per kind | one texture for all ground | weaker on rock, shingle and snow than on heath | r266, r255 |

At the default framing this should leave a resident standing on a field that looks hand-coloured: the patch colour, a few strokes, and the edge of the next patch somewhere in view.

### Photo texture: remove

Files: `crates/sim_preview/src/cc0.rs` (delete) and `crates/sim_preview/src/main.rs` (drop `mod cc0;` and `.add_plugins(cc0::Cc0Plugin)`).

Remove it. The reasons:

- No reference shows photographic ground detail from the preview's distance (r240, r101, r167, r255).
- It is the only use of `cc0.rs`, it is off unless F9 is pressed, and [VISUAL.md](../../VISUAL.md) already says "no photoreal textures".
- When it is on, it multiplies the base colour by 3 and replaces the generated grain, so every colour target above would need tuning twice.

The same change should delete `crates/sim_preview/assets/textures/aerial_grass_rock_diff_1k.jpg` and its rows in `crates/sim_preview/assets/LICENSES.md` and [ASSETS.md](../../ASSETS.md). The file is CC0 and cost nothing, so removing it loses nothing that cannot be fetched again. The five other textures in that folder are marked "not yet wired" and are not used by any code. Whether they go too is open question 6.

### Shadows

File: `crates/sim_preview/src/terrain.rs` (`build` for the island mesh, `build_roads` for the road ribbons).

Keep the island mesh receiving shadows, and confirm it with a fresh `house` capture. The largest patches in the references are lit and shaded slopes (r240, r157, r229), and r167 and r168 both paint the shadow a house casts on its ground. Consider removing `NotShadowReceiver` from the road ribbons too, so that a house shadow does not stop at the road edge *(inferred from the code; no capture shows this)*.

### Docs to bring in line (for a later docs job)

- [VISUAL.md](../../VISUAL.md), "Ground cover": add the heather and straw tones, the wet shingle band and the new reach of the settlement grass, once they exist in code.
- [VISUAL.md](../../VISUAL.md), style guide: the palette line should list the same hex values as the table above.

## Open questions for the operator

1. **Pale beach or dark beach?** The painted cove in r266 is pale sand. The northern village in r240 has a dark grey-brown beach, and the island's rock is described as basalt, which makes dark shingle. The targets keep a pale dry shingle (to match the palette pass and to give the frame a light value) with a dark wet band. Should the whole beach be dark, as in r240?
2. **How much green around a village?** Today everything within 500 m of a building is lawn green. The target cuts that to about 40 m and makes the green duller. r240 shows more green than that around its houses, and r162 shows a wide mown field. Should villages sit in a larger green area, for example 100 m?
3. **Is heather wanted?** The plum-brown second tone comes mainly from r177 and the upper hill in r56. It gives the moor a second colour without adding saturation, but it also makes the winter island darker. If the island should stay lighter and grassier, drop the heather row and use only grass and straw.
4. **How strong should autumn be?** r229, r137 and r247 show strong gold under low sun. The October target stays at the current russet, which is quieter. Should October go further toward gold for a few weeks, as a `mood` light tint and not a ground colour?
5. **Should peat, rock and shingle change with weather?** The references show wet ground as darker (r215, r72). The preview already darkens the ground after rain through `ambient.rs`. Is that enough, or should peat hollows hold visible standing water after a wet week?
6. **Remove the five unused textures too?** `coast_sand_01`, `rock_wall_08`, `wood_planks`, `roof_tiles_14` and `cobblestone_floor_08` are in `crates/sim_preview/assets/textures/` and no code reads them. If the answer to question 2 of the playtest is "no photo textures anywhere", they can go with the grass one. If walls or roofs may still use them, they should stay until the houses pass decides.
7. **Per-pixel ground cover.** Edges of 2 to 4 m need the cover to be chosen per pixel, which means a custom ground shader or a mask texture. The operator note for this run says tests miss WGSL shaders, so such a change needs captures of every preset to check it. Is that work wanted now, or should the first step be the cheaper one: quieter grain, removed photo texture, shorter settlement blend and the new colours on the existing 40 m mesh?
8. **Snow line.** Summit snow starts at 760 m all year. The playtest note says the climate is to be made colder. Should the snow line move with the season (lower in January, gone or nearly gone in July), and should lying snow at sea level be common in winter?
9. **Were the right images opened?** Seventeen of the 63 ground-tagged images were opened, and five others, chosen because they show moor, shore, rock or snow. If one image is meant to set the ground above the others, name it and this file should be redone around it.
