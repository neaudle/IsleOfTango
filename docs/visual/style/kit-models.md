# Style pass: kit models or shapes built in code

This pass answers question 3 of the [playtest pass](https://github.com/neaudle/IsleOfTango/blob/7470edc9347255520a3f0d43ef2ff65356c5e709/docs/investigations/playtest-2026-12-18.md#needs-the-style-folder): do the references mix in stylised kit models, or is everything simple primitives? A kit model here means a ready-made 3D model from a bought or free pack, such as the Kenney packs listed in [ASSETS.md](../../ASSETS.md).

**Answer: neither.** No reference looks like a ready-made toy kit, and none is built from bare boxes and cones. The painted references show chunky, hand-shaped props that take their colours from the scene around them. The photographs show real machines with a plain, boxy build and one or two paint colours. The target is a small set of props made for this island: thicker and more shaped than a primitive, far simpler than a real object, and coloured from the project palette. A kit model's shape can stay where it already has that build. Its colours cannot.

**How this was done.** The catalogue in [README.md](README.md) was read for all 92 images tagged `kit-models`. All 92 were opened and looked at, plus 28 more that show boats, shore, rocks, houses or ground (among them r54, r97, r101, r110, r114, r119, r157, r162, r168, r229, r240, r255, r264). The rest of the set is character art and was read through the catalogue only.

Three kinds of colour value appear below:

- `#rrggbb` with no mark is a swatch quoted from the private `measurements.md`.
- `#rrggbb` *(region mean)* is the average colour of a small area chosen by eye, such as "the bench" or "the kettle body", measured for this pass.
- `#rrggbb` *(file)* is a colour read from a model file in this repository.

Saturation (S) and lightness (L) use the same 0 to 1 scale as `measurements.md`.

The 21 kit models were measured from their files for this pass: triangle count, size and colours. They were also drawn with a small script to see their shapes. Nothing was built or run in the preview, so every statement about how a kit model looks in the game is *(inferred from the files and the code)*.

## What the references show

### Kit, primitive or made for the scene

- The painted scenes draw each prop as part of the place. The benches, fences, awning and rock blocks in r167 are painted with the same brush, edge and colour family as the cottage they stand beside. r168 and r255 do the same for carts, fences, poles and jetties.
- The prop sheets design each object for its owner. The kettle, cauldron, bowl, basket and pack in r139 repeat the rounded shapes and cream-and-brown colours of the rabbit's clothes, and r138 does the same for a whole travelling party.
- Only one image has the look of a bright toy kit: r08, a glossy render with a mid-tone saturation of 0.99. The catalogue already lists it as a saturation outlier, and nothing else in the set looks like it.
- Nothing is a bare primitive either. The simplest props in the set still have a rim, a handle, a taper or a plank joint (the well winch and bowl in r139, the bench in r167, the boat's thick top edge in r119).
- The two rendered references nearest to a village view use few, large shapes and no small parts: the pyramid-roofed house on its mound in r137 and the scale-model shop in r111. r111 is dense with small goods, but it is a street-level close-up, not the preview's high camera.
- More than half of the 92 tagged images are photographs of real vehicles and equipment (for example r19, r33, r38, r41, r108, r145, r150, r259, r291). They show what a machine on the island could look like. They do not show a way of drawing props. *(Inferred: the preview draws no vehicles today, so these inform a later job, not the models in ASSETS.md.)*

### How chunky or fine props are

- Props in the painted references are thick for their size. The fence posts and rails in r167 and r168 are about as thick as a figure's arm, and the bench planks are about a hand deep *(by eye, against the small figure in each image)*.
- A prop carries one to three details that name it, and no more. In r139 the kettle has a handle, a spout and a lid knob; the cauldron has a rim, a stand and a fire. In r119 the boat has a thick top edge, two seats and a box at the stern.
- Rocks are blocks with a few flat faces. The boulders in r266 each show three to five planes with a hard light and dark side, and the rock blocks around the plinths in r167 are single slabs with one bright top face. They are wider than they are tall in both images.
- Small boats are open, broad and simple. r119 shows a rowing boat about three figures long with a pale inside and a dark band under the top edge. r114 shows a small covered work boat from directly above as one hull shape and one cover shape.
- The other boat type is long and very narrow: a skin boat for one or two paddlers, five or more times as long as it is wide *(by eye)*, in r54 and r89.
- Low plants are rounded clumps and strokes, not leaf shapes. The tussocks in r264, the shrub clumps in r157 and the grass strokes on the plinths in r167 have no separate leaves at any distance beyond a few metres.
- Flowers never appear as single flower heads from a distance. Colour on open ground reads as bands and specks: the gold and russet bands in r229, the dry orange tufts in r110, the light strokes on the grass in r167.
- No treeless northern scene in the set has tree stumps or sawn logs lying on open ground (r97, r101, r229, r240). The only loose wood on the ground is thin, bleached driftwood on the beach in r266.
- Real machines in the photographs are slab-sided and carry their load outside. The vans in r19 and r41 are rounded boxes, the motorbikes in r38, r67 and r98 are a few flat panels over large tyres, and the wagons in r145 and r291 carry lamps, racks and cases on the roof.
- Fine mechanical detail appears only in close-ups and studio shots (the control desk in r80, the terminal in r59, the dashboard in r199, the robot legs in r194). From far away the same kind of object is one block of colour (the yellow trucks in r70 and r150, the convoy in r278).

### Polygon budget

- No reference is a low-polygon render, so no triangle count can be read from the set. The budgets under [Targets](#targets) are inferred from how many planes and parts the painted props show (r139, r167, r266) and from the size of a prop on screen.
- A prop reads through its outline and two or three tones. The rocks in r266 and r167 work with three to five planes each, and the cottage props in r167 are a few strokes each next to a figure that is itself only about 45 pixels tall in a 1920-pixel image.
- Rounded forms are smooth, not faceted. The kettle and cauldron in r139, the chair in r152 and the van bodies in r19 and r41 show no flat facets on their curves.

### Whether props share the palette

- Props share the scene's quiet base colours. In r167 the bench is `#615448` *(region mean)* and the roof `#936653` *(region mean)*, against swatches of `#82725f` and `#afab99` for the whole image, whose mid-tone saturation is 0.15.
- In r139 the kettle `#cbb499`, the basket `#ae916e` and the bowl `#a08366` *(region means)* sit beside the image's own swatch `#a29077`. Their saturation is 0.23 to 0.32.
- Rocks are near-neutral. The lit boulder in r266 is `#b4b0af` *(region mean, S 0.04)* and the rock blocks in r167 are `#ded6d1` *(region mean, S 0.17)*. Neither is brown or orange.
- Each scene keeps one or two clearer notes for made things, and they are small. r167 has a single teal awning, `#54a099` *(region mean, S 0.31)*. r139 has the red beet, `#b5626a` *(region mean, S 0.36)*. The glass bottle in r266 is `#566a5b` *(region mean, S 0.11)*.
- Boats take paint, in the same family as walls. The rowing boat in r119 has a red-brown hull, `#895951` *(region mean, S 0.26)*, and a pale blue-grey inside, `#7aabbe` *(region mean, S 0.34)*. The work boat in r114 is yellow with a grey cover. [palette.md](palette.md) reads these two images the same way.
- Across the props measured above, saturation runs from 0.01 to 0.36 and lightness from 0.33 to 0.70, apart from the pale rocks (r139, r167, r266, r119).
- Machines use two paint colours and one mark. The vans in r19 and r41 are teal over cream with one logo, the snowmobiles in r33 and r34 are cream and navy with a thin stripe, and the trucks in r70 and r150 are one yellow.
- Finishes are matte or worn. The motorbike in r38 is matte grey, the chair in r152 is matte cloth, and the wagons in r145, r277 and r278 are dulled by mud. Gloss shows only in r08 and on the show cars in r52 and r302, which are left out below.

### Left out of this pass

- r08, r52, r289 and r302 are glossy, studio-lit or highly saturated and contradict the rest of the set. They are not used as targets.
- r29, r81, r106, r182, r205, r245, r289 and r297 show spacecraft, hover vehicles, a mechanical creature and armour. They say nothing about a fishing village's props.
- tanny-02, tanny-03, tanny-05 and tanny-06 show a robot resident. That body belongs to the species and proportions passes. Only the small wagon of equipment in tanny-02 is a prop, and it is too small in the image to measure.
- r77, r78, r80, r104 and r199 show interiors and equipment close up. They belong to the interiors pass.

## Where the preview differs today

The Kenney models are loaded by `crates/sim_preview/src/kenney.rs`. The function `scene` loads one model file by name, and nothing changes its colours or materials afterwards.

- **Colour.** The kit colours are bright pastels. The Nature Kit leaf colour is `#73eddd` *(file, S 0.77, L 0.69)*, its bark and "rock" colour is `#f2be9e` *(file, S 0.76, L 0.78)*, and the canoe is `#ffc5a7` *(file, S 1.00)*. The Pirate Kit wood is mostly `#ea9168` *(file, S 0.76)*, with pale grey trim on the large boat and blue-grey barrel bands `#adb5d9`. The reference props sit at S 0.01 to 0.36. The project's own harbour props in `crates/sim_preview/src/props.rs` (`build`) already use quiet timber such as `0x8c6441` and `0xa17454` (S 0.31 to 0.37), so the two sets stand side by side in different colour ranges.
- **Rocks that are not rock-coloured.** The five kit rocks use the kit's peach dirt colour with a mint cap, and `rock_largeB` and `rock_tallA` also have pure white faces. The project's rock colour is `style.rs::ROCK`, `0x67655f`.
- **Plant shapes.** The four kit bushes are sprays of large pointed leaves, the opposite of the rounded clumps in the references. `kenney.rs::flora` draws them at scale 5.0 (the `HEATH` list), so one bush is 1.4 to 2.8 m wide for the 0.7 to 1.4 size factor that `flora.rs::scatter` gives each plant. `plant_bushDetailed` reaches 2.1 to 4.2 m.
- **A pinnacle scattered like a pebble.** `rock_tallA` in the same `HEATH` list stands 3.5 to 7 m tall at that scale. It is as tall as it is wide, and a seeded pick places it anywhere on the heath.
- **Stumps and logs on an island with no trees.** The `BLOOM` list in `kenney.rs::flora` holds `stump_old`, `stump_round`, `log` and `log_large`, drawn at scale 3.5. The same function's comment says the island has no trees. `log_large` comes out about 3.5 m long and 1.5 m high.
- **Flowers the size of a child.** The three kit flowers are block-shaped cups on a stem. At scale 3.5 they are about 0.4 to 0.9 m wide and 0.5 to 1.4 m tall, in `#f19398`, `#cfc2ff` and `#ffd990` *(file)*. `kenney.rs::FLOWER_DAYS` and `seasonal_flowers` show them only on days 150 to 239.
- **Two drawings at one spot.** `crates/sim_preview/src/flora.rs` (`build`) hands 3.5% of its plant positions, up to 2,500, to `kenney.rs::flora` through `Scatter`. It still draws its own plant there too: `Geometry::plant` makes a six-triangle crowberry mound in olive `0x57653a` and `0x6d7846`, or a tuft with pale pink petals `0xd3acc5`. The kit model then stands on top of a plant that is already in the project's shape and colour.
- **Cargo drawn twice.** `kenney.rs::harbour` places the kit `barrel` and `crate` (the `CARGO` list, scale 0.75) on the pier deck. `props.rs::build` already draws barrels and crates on the quay as drums and boxes. The kit barrel is about 1.0 m wide and 0.9 m tall, wider than a real barrel of that height.
- **A canoe too small to sit in.** *(Since fixed: the harbour moors only the project skiff now; the canoe is not drawn.)* `kenney.rs::harbour` drew the `BOATS` list at scale 1.7. The two row boats come out 4.0 and 4.85 m long, which suits two residents. The `canoe` comes out 1.96 m long and 0.5 m wide, next to residents 1.7 m tall.
- **The sea-leg boat.** *(Since fixed: `boat.rs` and `kenney.rs::harbour` now draw the project's own `models/tango/skiff.glb` at scale 1, and the kit row boats are gone from both.)* `crates/sim_preview/src/boat.rs` (`build`) drew a resident's boat at sea with `boat-row-large` at scale 1.8, about 5.1 m long. Its box stand-in, shown until the model loads, uses hull `0x704a35` and trim `0xd4c4a1`. The stand-in was in the project palette and the model that replaced it was not.
- **Material values.** Every Nature Kit material in the files has a metallic value of 1, where the project's matte surfaces use 0. *(Inferred: this likely darkens or tints the models under the preview's lighting. It was not captured.)*
- **Triangle counts are fine.** The 21 models have 16 to 200 triangles each. The largest are `canoe` and `log` at 200, the two row boats at 174 and 168, and `barrel` at 148. All meet the rule in [VISUAL.md](../../VISUAL.md), "no model over a few hundred triangles except terrain". The same rule says "cuboid and cone/ico primitives or small generated meshes", which the kit models are not, and the Naming line still says "Third-party assets: none so far".
- **The playtest note is partly out of date.** It lists pirate chests, bottle crates and pines. `kenney.rs` no longer draws any of them. The files are still shipped: 25 unused models in `assets/models/kenney/nature/` and 16 in `assets/models/kenney/pirate/`, among them `chest`, `cannon`, palms and two ships.
- **No capture shows the kit models.** [harbor.png](../harbor.png) and [preview-shore/harbor-after.png](https://github.com/neaudle/IsleOfTango/blob/716cc32c90e2f8387bc85669e4de8f19e423f21b/docs/visual/preview-shore/harbor-after.png) frame the pier where the kit boats and cargo are placed, but at that distance a 5 m boat is a few pixels and none can be picked out. [midsummer.png](../midsummer.png) is dated 2 July, inside `FLOWER_DAYS`, and shows no flowers, bushes or rocks at village distance. A close capture of the pier and of one heath patch is needed before and after any change below.
- **A closer example already exists.** The five furniture models in [blender-home-furniture](../blender-home-furniture/README.md) were made for this project: 144 to 228 triangles, flat colours, thick planks, one or two details each ([pieces.png](../blender-home-furniture/pieces.png)). They are nearer to r139 and r167 than any kit model is. The preview does not load them today.

## Targets

Every number below is a proposal *(inferred)*. The references set the qualities: thick parts, one to three naming details, quiet shared colours, one small accent. The triangle counts and sizes are this pass's reading of what those qualities need at the preview's camera, where one pixel covers 0.3 to 0.6 m at the default view and about 3 cm at the closest one.

### Rules for any prop

| Quality | Target | Informed by |
| --- | --- | --- |
| Source | Built in code, or modelled for this project and exported to `crates/sim_preview/assets/models/tango/`. A kit model stays only if its shape already fits and its colours are replaced. | r139, r167, r168 |
| Thickness | No part thinner than 0.08 m. Posts, rails, rims and top edges 0.10 to 0.20 m. | r167, r168, r119 |
| Detail | One to three details that name the prop. Nothing smaller than 0.10 m. | r139, r119 |
| Colour | Base colours from `style.rs` and the timber values in `props.rs`, at S 0.36 or below. At most one clearer accent per prop, and only on painted or dyed parts. | r139, r167, r266, r119 |
| Finish | Matte, metallic 0, roughness as [shading.md](shading.md) sets for kit parts. | r38, r152, r145 |
| Curves | Smooth shading on barrels, pots and hulls; hard edges on planks, crates and rock. | r139, r152, r266 |

### A call for each model in ASSETS.md

"Recolour" keeps the model file and replaces its colours when it is loaded. "Replace" stops drawing the kit model and names what stands in its place. No model gets a plain "keep", because none has usable colours.

| Model | Triangles | Call | What to do | File | Informed by |
| --- | ---: | --- | --- | --- | --- |
| `canoe` | 200 | Replace | Too small and too orange. Draw a long narrow skin boat, 5 to 6 m by 0.7 m, with a pale hull and dark frame lines. | `kenney.rs` (`harbour`, `BOATS`) | r54, r89 |
| `plant_bush` | 32 | Replace | Stop drawing it. The crowberry mound from `Geometry::plant` is the plant at that spot. | `kenney.rs` (`flora`, `HEATH`), `flora.rs` | r157, r264, r167 |
| `plant_bushLarge` | 60 | Replace | As `plant_bush`. For variety, give the code mound two or three sizes. | `kenney.rs`, `flora.rs` | r157, r264 |
| `plant_bushSmall` | 16 | Replace | As `plant_bush`. | `kenney.rs`, `flora.rs` | r264, r167 |
| `plant_bushDetailed` | 104 | Replace | As `plant_bush`. Its many leaf points are the furthest from the references. | `kenney.rs`, `flora.rs` | r157, r264 |
| `rock_largeA` | 80 | Recolour | The low slab with flat faces fits. Body to `style.rs::ROCK`, cap to the heath colour of the season so it reads as turf on rock. | `kenney.rs` (`flora`) | r167, r266, r97 |
| `rock_largeB` | 85 | Recolour | As `rock_largeA`. Its white faces become a lighter rock tone, not white. | `kenney.rs` (`flora`) | r266, r167 |
| `rock_smallA` | 16 | Recolour | As `rock_largeA`. Lower the scale so it is 0.5 to 1 m wide. | `kenney.rs` (`flora`) | r266, r168 |
| `rock_smallB` | 24 | Recolour | As `rock_smallA`. | `kenney.rs` (`flora`) | r266, r168 |
| `rock_tallA` | 136 | Replace | Remove from the scatter. Use the four recoloured rocks in its place. A pinnacle belongs only on an authored landmark. | `kenney.rs` (`flora`, `HEATH`) | r266, r167, r229 |
| `stump_old` | 120 | Replace | Remove. Nothing takes its place on the heath. | `kenney.rs` (`flora`, `BLOOM`) | r97, r240, r229 |
| `stump_round` | 56 | Replace | Remove, as `stump_old`. | `kenney.rs` (`flora`, `BLOOM`) | r97, r240, r101 |
| `log` | 200 | Replace | Remove from the heath. Draw thin, bleached driftwood on shingle only, built in code. | `kenney.rs` (`flora`, `BLOOM`), `flora.rs` | r266 |
| `log_large` | 96 | Replace | As `log`. | `kenney.rs`, `flora.rs` | r266 |
| `flower_purpleA` | 76 | Replace | Stop drawing it. Summer colour comes from the petals that `Geometry::plant` already draws, shown on the same days. | `kenney.rs` (`flora`, `FLOWER_DAYS`), `flora.rs` | r229, r110, r167 |
| `flower_yellowA` | 76 | Replace | As `flower_purpleA`. | `kenney.rs`, `flora.rs` | r229, r110 |
| `flower_redA` | 76 | Replace | As `flower_purpleA`. | `kenney.rs`, `flora.rs` | r229, r110 |
| `boat-row-large` | 174 | Recolour | The broad open shape with a thick top edge and seats fits. Hull from `PAINT[0]` to `PAINT[3]` as [palette.md](palette.md) proposes, inside pale grey timber, oars plain timber. | `ferry.rs` (`build`, hull mesh only); replaced by the project skiff in `kenney.rs` and `boat.rs` | r119, r114 |
| `boat-row-small` | 168 | Removed | Replaced by the project skiff; the file is deleted. | none | r119 |
| `barrel` | 148 | Recolour | Staves to the barrel timber `0x8c6441`, bands to the bollard iron `0x2b2f35`. Draw it or the `props.rs` drum, not both. | `kenney.rs` (`harbour`, `CARGO`), `props.rs` | r139, r167 |
| `crate` | 76 | Recolour | Timber from the `props.rs` crate colours. Draw it or the `props.rs` box, not both. | `kenney.rs` (`harbour`, `CARGO`), `props.rs` | r167, r139 |

How to recolour *(a suggestion, not checked in the preview)*:

- The Nature Kit models use plain named materials (`grass`, `dirt`, `woodBark`, `woodInner`, `_defaultMat`). A system in `kenney.rs` can swap each for a project colour by name once the model has loaded, and set metallic to 0.
- The four Pirate Kit models read their colours from one shared image, `colormap.png`. Painting the boats in different hull colours needs either a project copy of that image with quieter swatches, or a per-boat material set in `kenney.rs`. Either one is a modification, and [ASSETS.md](../../ASSETS.md) must then say so in its Modifications column.

### Triangle budget per prop

VISUAL.md's rule stays: nothing but terrain goes over a few hundred triangles. This table puts a number on each kind of prop. Today's largest kit model in use has 200.

| Prop | Size | Budget (triangles) | Today | File |
| --- | --- | ---: | ---: | --- |
| Heath mound or tussock | 0.8 to 2.5 m | 6 to 24 | 6 (code), 16 to 104 (kit bush) | `flora.rs` (`Geometry::plant`) |
| Summer flower specks, per plant | under 0.3 m | 3 to 9 | 3 (code), 76 (kit flower) | `flora.rs` (`Geometry::plant`) |
| Small rock | 0.5 to 1 m | 24 | 16 to 24 | `kenney.rs` (`flora`) |
| Boulder | 2 to 5 m | 100 | 80 to 136 | `kenney.rs` (`flora`) |
| Driftwood piece | 1 to 3 m | 40 | 96 to 200 (kit logs) | `flora.rs` |
| Crate | under 1 m | 80 | 76 (kit), 12 (box) | `kenney.rs` (`harbour`), `props.rs` |
| Barrel | 0.6 m by 0.9 m | 150 | 148 (kit) | `kenney.rs` (`harbour`), `props.rs` |
| Rowing boat | 4 to 5 m | 200 | 168 to 174 | `kenney.rs` (`harbour`), `boat.rs` (`build`) |
| Skin boat | 5 to 6 m | 200 | 200 (kit canoe) | `kenney.rs` (`harbour`) |
| Any other single prop | up to 3 m | 250 | none | the file that draws it |
| A vehicle, if one is ever drawn | 3 to 8 m | 400 | none | a new file |

The upper numbers allow smooth curves on hulls and barrels (r139, r152). The low numbers for plants and rocks follow the three to five planes a rock shows in r266 and r167.

### Captures to take with any of these changes

- A close view of one pier with boats and cargo, before and after, from the same camera. `--capture-harbor` is too far away to judge a 5 m boat.
- A street-distance view of open heath in January and in July (`hillside` and a midsummer minute), with and without `--no-models`.
- The seed 42 `harbor`, `bay` and `kittiwake` scenes from [scripts/capture-visual.py](../../../scripts/capture-visual.py), to check nothing else moved.

### Docs to bring in line (for a later docs job)

- [VISUAL.md](../../VISUAL.md): the Model complexity line should add a per-prop number and say that models made for the project are allowed. The Naming line should stop saying there are no third-party assets.
- [ASSETS.md](../../ASSETS.md) and `crates/sim_preview/assets/LICENSES.md`: record each recolour as a modification, and drop models that are no longer drawn.
- `crates/sim_preview/assets/LICENSES.md` says `src/furniture.rs` uses the five `tango` models. No code in `crates/sim_preview/src` loads them today.

## Open questions for the operator

1. **Recolour or remake the four Pirate Kit pieces?** Recolouring is the smaller job and the shapes fit (r119, r139). Remaking them in Blender for this project, like the furniture, would give every boat and barrel the same hand as the rest. Which do you prefer?
2. **Is a skin boat right for 2410?** The references show one (r54, r89), and the furniture notes already nod to that heritage. The other choice is to drop the canoe and moor only rowing boats.
3. **May the unused kit files be deleted?** 41 shipped models are not drawn, among them palms, a cannon, a chest and two ships. They are CC0 and cost nothing, but they invite reuse. This pass did not touch them.
4. **Should stumps go with no successor?** The call above removes them because the island has no trees. If the island once had trees, or wood is shipped in, a few sawn posts near buildings could stay as built props.
5. **Do the vehicle photographs mean vehicles?** More than half of the tagged references show vans, wagons, motorbikes, snowmobiles and a small plane (r19, r33, r41, r108, r145, r259). The preview draws none. If the island should have a few, they need their own pass and the 400-triangle budget above.
6. **Barrels and crates: which drawing wins?** The pier has the kit pieces and the quay has `props.rs` drums and boxes. One shape language for both would be calmer. The recoloured kit pieces are the more shaped of the two.
7. **Should the furniture models come back?** They match this pass's target better than any kit model, but the preview draws primitive furniture today.
