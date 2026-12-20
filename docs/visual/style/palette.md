# Style pass: the overall palette

This pass answers question 1 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): do the references look muted and weathered, or bright and gouache-like?

**Answer: a stated middle.** The land, sea, rock and sky in the references are muted and weathered. The things people painted (house walls, metal roofs, boats, clothing details, lamps) are clear and sometimes strong, but small. The look is a quiet field with a few clean accents. It is not grey all over, and it is not bright all over.

**How this was done.** The numbers come from the private `measurements.md`, which covers every reference. The catalogue in [README.md](README.md) was read in full. About two dozen images tagged for the palette were opened and looked at: r13, r56, r72, r97, r101, r110, r114, r119, r138, r139, r158, r160, r162, r167, r168, r184, r192, r206, r240, r255, r264, r266, matcha-07 and tanny-04. Statements about other IDs rest on the catalogue and the measurements, not on a fresh look, and say so.

Hex values written as `#rrggbb` with a share are swatches quoted from `measurements.md`. Hex values marked *(by eye)* are estimates made while looking at the image. They are good to about one step of lightness or saturation, no better.

## What the references show

### Saturation

- Most of the set is quiet. Mid-tone saturation is 0.09 in r53, 0.10 in r158, 0.09 in r160, 0.15 in r101, 0.11 in r266 and 0.21 in r240. The catalogue gives a median of 0.20 for the whole set, with about seven in ten images below 0.30 *(from the catalogue and `measurements.md`, not recounted here)*.
- The scenes closest to the island are in the quiet group. Two northern harbour villages measure 0.15 and 0.21 (r101, r240). A hillside village measures 0.27 (r97). A moor under cloud measures 0.30 (r56).
- The muted part is the land, not the buildings. In r97 the rock is dull brown (`#422d1f`, `#5c3925`, `#746354`) while the house walls are clear red, blue, green and yellow: about `#a8322a`, `#1f6fb5`, `#1f8a4c` and `#e0a52a` *(by eye)*. In r240 the slopes and timber are dull (`#888773`, `#7e6f43`, `#5e5038`) while the metal roofs are a clear red, about `#b0303a` *(by eye)*, and one wall is a clear teal, about `#1f9a94` *(by eye)*. In r101 the hills and bay are dull (`#2e3220`, `#9199a1`) while single roofs are green, blue and red and one wall is yellow, about `#e0c64a` *(by eye)*.
- Strong paint is also worn paint. The largest red house in r97 is chipped and faded to grey-pink in patches, and several houses in r97 and r240 are bare silver-grey timber, about `#7d7468` *(by eye)*. Bright and weathered sit side by side on the same street.
- The saturated images are mostly sky, dusk or warm sea, not daylight ground. r192 (0.75) is a blue dusk. r229 (0.64) is a deep blue sky. r113 (0.54), r114 (0.41) and r119 (0.46) are warm turquoise shallows. r264 (0.44) is a close view of fresh spring grass.
- The catalogue names r08 and r17 as saturation outliers that work against the muted majority *(from the catalogue; not reopened)*. This pass agrees with reading them as accent references only.
- Character art follows the same rule. Clothing and fur are greyed, with one or two clean notes. r13 is olive, brown and cream (`#494633`, `#cdc6b4`, `#b9b095`) with one warm lamp glow. r138 and r139 put beige, grey and brown clothes (`#967a71`, `#a29077`, `#c6b9ae`) beside a yellow sash and small green and orange props. matcha-07 has a grey-blue jacket, about `#8fa3b5` *(by eye)*, against orange ears and mint hair. tanny-04 uses three colours plus one red-orange tongue.

### Contrast

- The value range is wide, even where colour is quiet. The median image runs from lightness 0.17 in its darkest tenth to 0.77 in its brightest, with a mean of 0.47 *(set medians from `measurements.md`)*. r101 runs 0.13 to 0.75, r97 runs 0.10 to 0.60 and r240 runs 0.27 to 0.76.
- On buildings the contrast is roof against wall against trim. r97 has near-black roofs, about `#2a2624` *(by eye)*, over mid-value paint with white window frames. r168 has near-white plaster, about `#e6e2de` *(by eye)*, under terracotta roofs with dark timber gables. r167 shows the same three steps on one small cottage.
- The ground itself is low in contrast. r56, r162 and r264 show grass that varies in hue and patch, but stays within a narrow band of lightness (0.21 to 0.45 in r264).
- Soft, flat light is common. r56, r160, r266 and r110 are overcast, with pale skies and no hard shadows.
- Low sun gives warm lit faces and cool blue-violet shadows. r97 shows it on walls and rock, r255 on snow, r192 on a peak at dusk and r162 on a far cliff.

### Main hues

- **Ground: olive, brown-olive and straw.** r56 gives `#715b48`, `#605036` and `#9a8a6e`. r162 gives `#576025`, `#707050` and `#848573`. r157 gives `#435437`, `#677841` and `#596e44`. r240 gives `#888773` and `#7e6f43`, with sunlit slopes about `#9aa04a` *(by eye)*.
- **Grass in patches, not one carpet.** r264 mixes blue-grey tussocks with vivid green blades (`#3f7028`, `#668b49`, `#749b4f`). r162 sets dry straw beside mown green.
- **Rock and stone: warm grey-brown or cool grey.** r97 rock is `#746354` to `#422d1f`. r266 boulders are `#b9bebc` and `#706b67` with a faint lilac cast. r56 memorial stones are about `#8f8c86` *(by eye)*.
- **Sand and shingle: pale warm tan.** r266 sand is `#a59a8b`, lighter where the sun falls, about `#c9b089` *(by eye)*.
- **Northern sea: slate, grey-blue and steel.** r101 bay water is `#9199a1` and `#3c6371`. r266 open sea is a dark navy-slate, about `#2b3a52` *(by eye)*. r160 storm sea is `#373f44` with teal only inside breaking crests, about `#4fa09a` *(by eye)*. r72 on a clear day is `#6a859c` and `#54626f`. r240 is a calm steel blue, about `#5c7890` *(by eye)*.
- **Turquoise belongs to warm, shallow, sunlit water.** r114 (`#379f7c`, `#336358`) and r119 (`#29a48e`, `#40806c`) are close top-down views of clear shallows over a dark seabed. *(Inferred:)* they show how depth and seabed patches should read from above, more than what colour a northern sea should be.
- **Foam is off-white.** r160 spray is `#dddfe1` and `#b8bec1`. r266 spray is a thin grey-white.
- **Sky: pale grey to soft blue.** r56 is a warm grey, about `#d6cfc9` *(by eye)*. r266 is `#bdcace`. r97 is a dull teal-blue, `#73979f`. r168 and r72 are a clearer blue (`#598fb8`, `#7ea4c8`).
- **Timber: silver-grey where bare, warm brown where sheltered.** r240 huts are about `#6f675c` *(by eye)*. r206 pilings and hulls are `#333129` and `#625842`. r167 gables are about `#5b4a3c` *(by eye)*.
- **Walls: pale plaster, or a short list of paints.** r167 and r168 are near-white plaster. r97 uses brick red, blue, green, yellow and bare grey. r240 uses red, teal and bare grey. r101 uses white, cream and yellow.
- **Roofs: dark, terracotta, or coloured sheet metal.** r97 roofs are near-black. r167 and r168 roofs are terracotta, about `#a5583c` *(by eye)*. r240 has red and pale grey metal. r101 has green, blue and red metal. r110 has a dark blue-black slate cone, about `#2a2c3a` *(by eye)*.

### Accents

- **One to three accent hues in a frame is the norm.** r53, r32 and r165 each have a single one (an orange figure, a red cabin, red railings) *(from the catalogue; not reopened)*. r110 has only orange dry grass against grey snow. r266 has one green bottle. r13 has one lamp glow. r158 has two: a red machine, about `#c8332e` *(by eye)*, and a window of clear blue sky.
- **Accents are small.** In r158, r110 and r266 the strong colour covers a few percent of the picture. In r240 the red roofs are the brightest thing in view and still cover well under a tenth of it.
- **Villages are the exception, and a controlled one.** r97 repeats about four paint hues over dozens of houses. It still reads as calm because the rock around them is dull, the roofs are all one dark colour and the trim is all white.
- **Accents sit on made things.** Paint on walls and roofs in r97, r240 and r101. A boat in r114 (yellow hull, about `#d8c26a` *(by eye)*) and r119 (red-brown and white). Clothing details in r138, r139 and matcha-07. Signs and a hat in r255.
- **Nature gives few accents, and small ones.** Orange flowers are dots in r264. Dry grass is the one warm note in r110. Seaweed is a dull ochre in r72.
- **At dusk and night the accent is warm light.** r192 has a few orange windows, about `#ffb36b` *(by eye)*, in an all-blue scene. r255 has orange huts and lit windows on blue snow. r184 shows one street twice: pastel teal and cream by day, glowing orange against plum at night.
- **Red and orange are the most common accent hues, then yellow, then teal or blue.** Red: r158, r240, r97, tanny-04. Orange: r110, r255, matcha-07. Yellow: r101, r114, r138. Teal or blue: r240, r97, r167 (a small teal awning).

## Where the preview differs today

The playtest note was written against an older `style.rs`. Some of what it reports has already been fixed, so this section starts with what now agrees.

- **Already in line.** `crates/sim_preview/src/style.rs` now has `CHROMA = 1.0` and `CONTRAST = 1.0`, where the playtest note quotes 1.22 and 1.08. Its header now asks for a muted, weathered maritime palette, and `PAINT` no longer holds marigold `0xf3b23f`. The "Palette decision" in [STYLE-DIRECTION.md](../STYLE-DIRECTION.md) still says the header calls for saturated teal. That sentence is out of date.
- **Captures may be older than the code.** [house.png](../house.png) still shows a red roof on red walls, and [harbor.png](../harbor.png) still shows stacked containers and orange gantries. Both have since been changed in code. Treat every capture named below as a hint until a fresh same-camera capture confirms it.
- **House paint is quieter than the references' paint.** `style.rs::PAINT` is brick `0xa8503e`, ochre `0xc29a52`, grey teal `0x4f7f7c`, harbour blue `0x5f84a2`, oxblood `0x84403c` and lime wash `0xd8cfb4`. The reference paints are a step cleaner (r97, r240, r101). `PAINT` also has no bare timber grey, which is the most common wall in r240. In [village.png](../village.png) the houses hardly stand out from the ground.
- **Roofs miss two reference types.** `style.rs::SLATE` (`0x2f4558`) is a blue slate and `scene.rs::RUST_ROOF` (`0x923f32`) is a dark rust. The references add a near-black neutral roof (r97) and pale grey sheet metal (r240). No light trim colour is set apart for window frames and gable edges, which r97 and r240 both rely on. `style.rs::CREAM` (`0xf6e2be`) is the nearest and is quite yellow.
- **The deep sea is bluer and stronger than the references and than VISUAL.md.** `style.rs::SEA_DEEP` is `0x285f7c`. [VISUAL.md](../../VISUAL.md) says slate `0x09202b`, and the northern references sit between slate and steel (r101, r266, r160). The docs and the code also disagree on the shallows: VISUAL.md says `0x335f5f` and `style.rs::SEA_SHALLOW` is `0x3d6a6a`. [midsummer.png](../midsummer.png) shows a bright blue sea with a pale turquoise rim at the shore.
- **Fresh water is the brightest natural colour on the island.** `style.rs::FRESH_WATER` is `0x3fa3a0`. Nothing natural in r56, r162 or r240 is that clean.
- **Resident coats are all accents.** `style.rs::COATS` holds seven near-pure colours (`0xf2643c`, `0x0f7f9c`, `0xf5b02e`, `0xb0365c`, `0x7a4fc0`, `0x3c5fd0`, `0xf4ead2`), and `scene.rs` makes them slightly emissive. The references dress characters in greyed cloth with one small strong note (r13, r138, r139, matcha-07).
- **Activity markers are stronger than anything in the references.** `style.rs::activity` uses `0xffb020`, `0x58c94a`, `0xff5c8a` and `0x1fb5b0`. They show as bright cyan dots across [village.png](../village.png) and [midsummer.png](../midsummer.png). These are interface marks, so the ui pass should decide them; they are listed here because they are the most saturated pixels in the frame.
- **Far-zoom roads are pale cream.** `terrain.rs::CLASSES` tints roads and shortcuts `0xf0e3c2` and tracks `0xdcc59a`. Near roads were already moved to grey-brown gravel in `scene.rs::refresh_roads` (`0x7f776a` to `0x9a8f7c`). The two disagree. Reference tracks are grey gravel (r97, r240, r162). In [midsummer.png](../midsummer.png) the cream road web is the strongest pattern on the land, and in [village.png](../village.png) and [street.png](../street.png) the roads read orange-tan.
- **Summer ground in the capture is a single lawn green.** [midsummer.png](../midsummer.png) shows an even bright green, about `#7fae5e` *(by eye)*, across the whole view. `style.rs::HEATH` in July is `0x6b7449` and the settlement plate grass in `terrain.rs` (`GroundPaint.grass`) is `0x728769`, both far duller than the capture. Either the capture is old or lighting lifts the colour. The references want olive with patches (r157, r162, r264), so this needs a fresh capture before any change.
- **Winter ground is close in hue but flat.** `style.rs::HEATH` in January is `0x6b6446`, near r56's `#715b48` and `#605036`. [street.png](../street.png) and [house.png](../house.png) show one ochre-brown field with photographic blotches and no dark peat or pale straw patches. The ground pass covers the texture; the palette point is that `PEAT` (`0x45402f`) and a straw tone should show as separate patches, as in r56 and r162.
- **Value range looks narrow** *(inferred from the captures, not measured)*. In [village.png](../village.png) ground, roads and roofs sit in the middle of the range, and nothing is near the 0.17 and 0.77 ends that the references reach (r101, r97). The cause is authored colours of similar lightness and the missing ground shadows that the playtest note lists, not `CONTRAST`.

## Targets

Qualities to aim for:

- A quiet, greyed field: ground, rock, sea and sky at low saturation, varied by patch and by season.
- Clear, slightly worn paint on a minority of buildings, over dark or metal roofs, with light trim.
- A wide value range that comes from the authored colours: dark roofs, mid walls, light trim, pale shingle.
- At most three accent hues in a street-distance view. Residents' clothing details and lit windows come first.
- No natural surface more saturated than the paint next to it.

Every value below is a proposal *(inferred)*. Each one moves an existing colour toward the references. None is sampled as a set from one image, and each needs a same-camera capture before and after.

### Grade

| Constant | Today | Target | File |
| --- | --- | --- | --- |
| `CHROMA` | 1.0 | **1.0** | `crates/sim_preview/src/style.rs` |
| `CONTRAST` | 1.0 | **1.0** | `crates/sim_preview/src/style.rs` |

Keep both at 1.0. The references need stronger colour only on paint and clothing, and a global chroma grade above 1.0 would push the ground and the sea as well. A global contrast grade pivots on mid lightness, where the ground already sits, so it would not separate roofs, walls and trim. Set those steps in the authored colours below.

### Ground

File: `crates/sim_preview/src/style.rs` (`HEATH`, `PEAT`, `ROCK`, `SHINGLE`).

| Use | Today | Target | Informed by |
| --- | --- | --- | --- |
| Heath, January | `0x6b6446` | `0x6b6446` (keep) | r56 |
| Heath, July | `0x6b7449` | `0x6a7a45` | r157, r162 |
| Heath, October | `0x86623f` | `0x86623f` (keep) | r56, r110 |
| Dry straw patches (new) | none | `0x9a8a63` | r56, r162 |
| Peat | `0x45402f` | `0x45402f` (keep) | r56 |
| Rock and scree | `0x67655f` | `0x6b665e` | r97, r266 |
| Shingle | `0x8b877c` | `0x9a9282` | r266 |

Settlement grass (`GroundPaint.grass` in `crates/sim_preview/src/terrain.rs`): keep `0x728769` until a fresh midsummer capture shows what it looks like lit.

### Sea

File: `crates/sim_preview/src/style.rs` (`SEA_SHALLOW`, `SEA_DEEP`, `SEA_FOAM`, `SEABED`, `FRESH_WATER`).

| Use | Today | Target | Informed by |
| --- | --- | --- | --- |
| Shallows | `0x3d6a6a` | `0x3d6a6a` (keep) | r101, r160 |
| Open sea | `0x285f7c` | `0x2c4a5e` | r101, r266, r160 |
| Foam | `0xd9e2e1` | `0xd9e2e1` (keep) | r160, r266 |
| Seabed | `0x50594f` | `0x50594f` (keep) | r114, r119 |
| Fresh water | `0x3fa3a0` | `0x4c8782` | r162, r240 |

### Walls

File: `crates/sim_preview/src/style.rs` (`PAINT`, `CREAM`, `WOOD`). `scene.rs::roof_colour` depends on the order of `PAINT`, so keep the slots.

| Slot | Use | Today | Target | Informed by |
| --- | --- | --- | --- | --- |
| `PAINT[0]` | Brick red | `0xa8503e` | `0xa9433a` | r97, r240 |
| `PAINT[1]` | Ochre yellow | `0xc29a52` | `0xcfa44e` | r97, r101 |
| `PAINT[2]` | Teal | `0x4f7f7c` | `0x3f8a84` | r240, r97 |
| `PAINT[3]` | Harbour blue | `0x5f84a2` | `0x4a7ba6` | r97, r101 |
| `PAINT[4]` | Oxblood, or bare timber grey | `0x84403c` | `0x7d7468` (see open question 3) | r240, r97 |
| `PAINT[5]` | Lime wash | `0xd8cfb4` | `0xdcd6c6` | r167, r168 |
| `CREAM` | Trim, cabins | `0xf6e2be` | `0xece4d2` | r97, r240 |
| `WOOD` | Decks, sheltered timber | `0xa6714a` | `0x8a6a4c` | r206, r167 |

### Roofs

Files: `crates/sim_preview/src/style.rs` (`SLATE`) and `crates/sim_preview/src/scene.rs` (`RUST_ROOF`, `roof_colour`).

| Use | Today | Target | Informed by |
| --- | --- | --- | --- |
| Dark slate | `0x2f4558` | `0x2e3a44` | r97, r110 |
| Rust or terracotta | `0x923f32` | `0x9c4a35` | r167, r168 |
| Pale sheet metal (new) | none | `0xa9ada7` | r240 |
| Painted red metal (new, rare) | none | `0xa83a3a` | r240, r101 |

### Accents

| Use | Today | Target | File | Informed by |
| --- | --- | --- | --- | --- |
| Lamp and window light | `0xffc866` | `0xffc866` (keep) | `style.rs` (`LAMP`) | r192, r255 |
| Clothing accent, warm red | `0xf2643c` | `0xd9573a` | `style.rs` (`COATS`) | r158, tanny-04 |
| Clothing accent, yellow | `0xf5b02e` | `0xd9a441` | `style.rs` (`COATS`) | r138, r13 |
| Clothing accent, teal | `0x0f7f9c` | `0x2f8a8a` | `style.rs` (`COATS`) | r240, matcha-07 |
| Clothing base, greyed blue | `0x3c5fd0` | `0x7f93a8` | `style.rs` (`COATS`) | matcha-07 |
| Clothing base, olive | `0x7a4fc0` | `0x6e6a45` | `style.rs` (`COATS`) | r13 |
| Clothing base, clay | `0xb0365c` | `0x967a71` | `style.rs` (`COATS`) | r138, r139 |
| Clothing base, undyed | `0xf4ead2` | `0xdcd3c0` | `style.rs` (`COATS`) | r139 |
| Boat hull paint | `PAINT` | reuse `PAINT[0]` to `PAINT[3]` | `scene.rs` | r114, r119 |

That gives `COATS` three accents and four quiet bases, where today it has seven accents. The clothing pass should confirm the split.

Applied by the figures-fur-and-clothing job: `COATS` now holds the seven target values in this order, worn on cloth only and no longer emissive.

### Roads

| Use | Today | Target | File | Informed by |
| --- | --- | --- | --- | --- |
| Near roads | `0x7f776a` to `0x9a8f7c` | keep | `scene.rs::refresh_roads` | r97, r240 |
| Far-zoom roads and shortcuts | `0xf0e3c2` | `0x9a8f7c` | `terrain.rs` (`CLASSES`) | r97, r162 |
| Far-zoom tracks | `0xdcc59a` | `0x7a6c52` | `terrain.rs` (`CLASSES`) | r56, r240 |

### Docs to bring in line (for a later docs job)

- [VISUAL.md](../../VISUAL.md): the palette line gives the sea as `0x335f5f` to `0x09202b` and points at `scene.rs::PAINT`. The constants live in `style.rs` and hold different values.
- [STYLE-DIRECTION.md](../STYLE-DIRECTION.md): the "Palette decision" still says the `style.rs` header calls for saturated teal. Proposal 1 can be confirmed as "muted field, clear small accents".

## Open questions for the operator

1. **How bright should house paint be?** The reference villages (r97, r240, r101) have paint well above the current `PAINT`. The targets above move one step toward them, not all the way, so that residents stay the strongest thing on screen. Should houses go further, to the full strength of r97?
2. **Who carries the accent: houses or residents?** The references show both, in different images: bright houses with no figures (r97, r240), and figures with one accent on a plain ground (r13, r138, matcha-07). The preview shows both at once from above. This pass assumes residents first, houses second. Is that right?
3. **Bare timber or oxblood in `PAINT[4]`?** Bare grey timber is common in r240 and r97, and oxblood is close to brick. Replacing it leaves five paints and one unpainted wall. Keeping it means adding a seventh slot, and `scene.rs::roof_colour` and its test depend on the slot order.
4. **Should the sea ever turn turquoise?** r114 and r119 are warm-water views and the northern references are slate (r101, r266, r160). The targets keep teal for the shallows only. Is a brighter shallow wanted on clear summer days, as a `mood` tint and not a base colour?
5. **Is a `CONTRAST` trial wanted?** The target stays at 1.0 because the value range should come from authored colours. If fresh captures still look flat after the roof, trim and shadow changes, a trial at 1.05 is the next thing to try.
6. **Green and yellow houses?** r97 and r101 include green walls, green roofs and yellow walls. Green paint is left out here because it sits close to summer heath from above. Yellow is covered by ochre. Should a green be added?
7. **Activity markers.** The bright bases under residents (`style.rs::activity`) break the palette more than any building. Should they be toned down, shown only for the selected resident, or left to the ui pass?
8. **Were the right images opened?** About two dozen of the 238 palette-tagged images were looked at for this pass. The rest were read through the catalogue and the measurements. If one image is meant to set the palette above the others, name it and this file should be redone around it.
