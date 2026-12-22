# Props made in Blender

Original low-poly models of home parts and of things the game has but does not
yet show. They are modelled in the live Blender (5.3) through the Blender MCP
addon by [scripts/blender-props.py](../../../scripts/blender-props.py) and
exported as GLB to `crates/sim_preview/assets/models/tango/<batch>/`.

**In the preview.** Homes load the authored chimney on the existing roof
anchor, with smoke starting at its cap. The pantry cupboards appear in the
Reach co-op and Lantern Bay market, and the tool cabinet appears in the Reach
workshop. Home door and shuttered window scenes attach to the existing
openings. The loft stairs follow the walked routes in the Reach hall yard,
Bay pavilion and Bay council building. Homes with a standard entrance have a wash stand and linen line
at their chore stations and a peg rail by the door.

**Provenance.** Every model is built in that script from boxes, extruded
outlines and lathed rings. No paid or generated service was used
(no `generate_3d`, `generate_image` or `render_cloud`), nothing was imported
from a kit or from outside the project, and nothing was copied from the
private references. There are no textures.

## Batch 1: home fixtures

![The nine home fixtures](home.png)

`home.png` is a Blender (Eevee) render of the batch. Back row: door, loft
stair, linen line. Front row: window, chimney, pantry cupboard, storage
cabinet, wash stand, peg rail.

Sizes are in metres as width x depth x height, read back from the exported
files. Each model is one mesh, stands on the floor with its origin at the
floor centre of its bounding box, faces +Z in Bevy (-Y in Blender), is
flat-shaded (only the basin and jug walls are smooth) and uses a few solid
materials with metallic 0 and roughness 0.9.

| File | Size | Triangles | Materials | Represents | Content or code |
| --- | --- | ---: | ---: | --- | --- |
| `home/home_door.glb` | 3.00 x 1.04 x 3.80 | 204 | 6 | A home's front door: frame, threshold, six plank boards, two ledges with strap hinges, one iron latch and a stone step | `interior::door_width` (3 m gap) and `interior::wall_height` (3.8 m) in `crates/sim_preview/src/interior.rs` |
| `home/home_window.glb` | 1.00 x 0.25 x 1.20 | 144 | 4 | A window frame with a sill, one mullion and two open shutters | `Wall::windows` in `interior.rs` |
| `home/home_loft_stair.glb` | 2.00 x 3.60 x 4.00 | 168 | 3 | The steep stair to a loft: two stringers and twelve treads | The loft opening left by `floor` in `interior.rs`; `content/rooms/reach/0012-reach-loft.toml` (z = 4.0) |
| `home/home_chimney.glb` | 0.90 x 0.90 x 1.40 | 108 | 3 | A chimney stack top: lead collar, iron stack and a slate cap on four legs | The flue in `crates/sim_preview/src/smoke.rs` |
| `home/pantry_cupboard.glb` | 1.60 x 0.70 x 2.20 | 132 | 4 | A tall two-door pantry cupboard | `content/containers/storage/0000-reach-pantry.toml`, `0001-bay-pantry.toml` |
| `home/storage_cabinet.glb` | 1.40 x 0.70 x 1.90 | 168 | 3 | A workplace cabinet with teal doors and an iron hasp | `content/containers/storage/0002-reach-tool-cabinet.toml` to `0020-bay-infirmary-cabinet.toml` |
| `home/wash_stand.glb` | 0.98 x 0.59 x 1.00 | 200 | 5 | A wash stand with a basin of water, a jug and a towel | `content/craft/chores/0004-wash-up.toml` |
| `home/linen_line.glb` | 3.00 x 0.30 x 2.00 | 204 | 5 | Two posts with a line, a sheet and a cloth pegged to it | `content/craft/chores/0005-wash-linen.toml` |
| `home/peg_rail.glb` | 1.60 x 0.30 x 1.90 | 204 | 5 | A wall peg rail with a shelf, hung with a rain cape and an oilskin over a pair of sea boots | `content/items/clothing/0003-rain-cape.toml`, `0125-fogbank-oilskin.toml` |

### Notes for whoever places them

- **Door.** The frame is 3.0 m wide, 0.5 m deep and 3.8 m high, so it fills
  the standard door gap from floor to wall top. The step stands 0.54 m out in
  front, which moves the bounding-box centre: the wall's centre line is at
  z = -0.27 in the model, so place the model 0.27 m outside the wall line.
  The leaf is closed. The preview hides the door scene while a resident
  crosses its threshold. Machine halls keep their existing 12 m gap.
- **Window.** The frame is 0.56 m wide with a 0.2 m shutter folded back on
  each side, 1.0 m in all. Scale X by the pane width from `Wall::windows`
  (1.65 m at most in a home) and leave Y and Z alone. The bottom of the sill
  is at y = 0; the code draws panes centred 2.06 m up.
- **Loft stair.** The foot is at the front (+Z) and the top lands at y = 4.0,
  level with the loft floor. It is 2.0 m wide for the 2.4 m opening. The
  preview stretches the 3.6 m model along the existing 8 m walked route.
- **Chimney.** The stack is 0.66 m at the base, close to the 0.56 m flue the
  code draws, under a 0.9 m cap. Smoke should start at the cap, y = 1.4.
- **Peg rail.** The rail hangs at 1.62 to 1.90 m with its back at z = -0.15.
  The boots are what touches the floor.
- **Linen line.** The line itself is rope, 0.04 m thick, and the cloths are
  0.03 m: both fall under the cloth and hand-sized exceptions to the 0.08 m
  rule. Pegs, the latch handle and the cupboard knobs are hand-sized too.

### Colours

Flat colours from the project palette, as sRGB. Each prop has at most one
clearer accent (teal shutters, teal doors, the teal cloth, the red towel, the
ochre oilskin). The script pulls anything above saturation 0.36 down to 0.36,
which changes four of the base values.

| Material | From | Value used |
| --- | --- | --- |
| `tango_oak` | `furniture.rs` oak | `#74503d` |
| `tango_wood` | `style.rs` `WOOD` `#a6714a` | `#a3714d` |
| `tango_timber` | `props.rs` timber | `#a17454` |
| `tango_teal` | `furniture.rs` teal | `#527975` |
| `tango_iron` | `furniture.rs` iron | `#394146` |
| `tango_slate` | `style.rs` `SLATE` | `#2f4558` |
| `tango_cream` | `style.rs` `CREAM` `#f6e2be` | `#e7decd` |
| `tango_trim` | `exterior.rs` `TRIM` `#ece4d2` | `#ebe3d3` |
| `tango_rock` | `style.rs` `ROCK` | `#67655f` |
| `tango_lead` | `furniture.rs` stove top | `#657076` |
| `tango_pane` | `interior.rs` window pane | `#56737a` |
| `tango_red` | `furniture.rs` quilt | `#956055` |
| `tango_ochre` | new, for the oilskin (`#b89a5c`) | `#b49960` |
| `tango_gutskin` | new, for the rain cape | `#d6ccb4` |

## Batch 2: food

![The twenty-one foods](food.png)

`food.png` is a Blender (Eevee) render of the batch. Back row, the five
groceries: smoked fish, dried kelp, berry preserve, rye flour, coarse salt.
Second row, five meal dishes: bowl, loaf, pie, flatbread, skillet. Third
row, four more: cakes, roll, greens, bake. Fourth row: noodles, pancakes,
platter, strips. Front row: frittata, pickled roots, pilaf.

Each grocery has its own model; each meal dish is one shape shared by the
meals listed next to it. In the preview, every eating-house counter shows its
menu's dish shapes while the kernel holds stock for it. Add a matching model
in `MEAL_MODELS` in `crates/sim_preview/src/goods.rs` when adding a meal;
until then that meal shows as a plain cylinder on the counter.
Each dish is scaled up uniformly from the size in the table below until its
wider side spans 0.85 m, or until it stands 0.45 m tall, whichever comes first.
If you re-export a dish at a new size, update its `size` in `MEAL_MODELS` too.
The five groceries stand in front of the Reach co-op shop and Bay market
pantry cupboards, each one shown
only while that pantry holds some (`GROCERIES` in
`crates/sim_preview/src/storage_scenes.rs`), both at 2x scale. Same rules as batch 1 (one mesh, origin at the floor centre of the
bounding box, front on +Z, metallic 0, roughness 0.9), with a tighter budget
of 150 triangles. The round pieces (jar, sack, crock, bowl, pie dish, skillet,
plates, the roll, the noodle bowl, the pancakes, the oval platter, the
frittata pan, the pickling crock, the pilaf bowl) are 8-sided lathes and
smooth-shaded; the cakes, the greens heap, the noodle heap, the berry pool,
the crock lid and the pilaf heap are 6-sided and flat, like the rest. Sizes are width x
depth x height in metres, read back from the exported files.

| File | Size | Triangles | Materials | Represents | Content files |
| --- | --- | ---: | ---: | --- | --- |
| `food/smoked_fish.glb` | 0.50 x 0.20 x 0.10 | 108 | 2 | Two smoked fish on their sides on a paper, the second leaning on the first | `content/items/groceries/0166-smoked-fish.toml` |
| `food/dried_kelp.glb` | 0.50 x 0.20 x 0.15 | 108 | 2 | Folded kelp fronds in a bundle tied twice with twine | `content/items/groceries/0167-dried-kelp.toml` |
| `food/berry_preserve.glb` | 0.14 x 0.14 x 0.20 | 120 | 3 | A jar of crowberry preserve under a cloth cover tied with twine | `content/items/groceries/0168-berry-preserve.toml` |
| `food/rye_flour.glb` | 0.45 x 0.35 x 0.60 | 114 | 2 | A sacking flour sack gathered and tied at the neck | `content/items/groceries/0169-rye-flour.toml` |
| `food/coarse_salt.glb` | 0.25 x 0.25 x 0.30 | 108 | 3 | A stoneware crock, glazed slate blue at the shoulder, heaped with salt | `content/items/groceries/0170-coarse-salt.toml` |
| `food/meal_bowl.glb` | 0.30 x 0.30 x 0.12 | 116 | 3 | A turned wooden bowl of pale soup with two shreds of kelp | `content/items/meals/0000-groundfish-chowder.toml`, `0001-kelp-bowl.toml`, `0009-shellfish-stew.toml`, `0017-shellfish-beet-broth.toml`, `0024-kelp-broth.toml`, `0027-berry-porridge.toml`, `0119-mussel-congee.toml`, `0124-spiced-seaweed-broth.toml`, `0140-harbor-hotpot.toml`, `0171-fish-porridge.toml`, `0172-kelp-pottage.toml` |
| `food/meal_loaf.glb` | 0.35 x 0.20 x 0.18 | 72 | 3 | A scored loaf on a bread board | `content/items/meals/0002-pantry-bread.toml`, `0026-berry-kelp-loaf.toml` |
| `food/meal_pie.glb` | 0.35 x 0.35 x 0.08 | 124 | 3 | A lattice pie in an enamel dish, beet-red filling between the strips | `content/items/meals/0012-groundfish-beet-pie.toml`, `0123-aurora-fish-pie.toml` |
| `food/meal_flatbread.glb` | 0.45 x 0.30 x 0.06 | 128 | 3 | A round flatbread dotted with berry on a paddle board, handle to +X | `content/items/meals/0173-berry-flatbread.toml`, `0020-beet-flatbread.toml`, `0122-sunfall-flatbread.toml` |
| `food/meal_skillet.glb` | 0.50 x 0.30 x 0.10 | 120 | 4 | An iron skillet of two fried fillets and beet, handle rising to +X | `content/items/meals/0146-fisherman-skillet.toml`, `0011-pan-fried-groundfish.toml`, `0141-groundfish-beet-hash.toml` |
| `food/meal_cakes.glb` | 0.30 x 0.30 x 0.08 | 140 | 5 | Three browned cakes on a stoneware plate, one leaning on the others, with a sprig of kelp | `content/items/meals/0014-groundfish-cakes.toml`, `0016-shellfish-fritters.toml`, `0120-tidepool-fritters.toml` |
| `food/meal_roll.glb` | 0.36 x 0.16 x 0.10 | 108 | 4 | A kelp-wrapped roll on a board, two cut rounds beside it showing pale filling and a beet heart | `content/items/meals/0013-smoked-groundfish-roll.toml`, `0138-urchin-kelp-roll.toml` |
| `food/meal_greens.glb` | 0.30 x 0.30 x 0.09 | 132 | 4 | A heap of greens with beet on a turned wooden plate | `content/items/meals/0019-wilted-beet-greens.toml`, `0025-kelp-berry-salad.toml` |
| `food/meal_bake.glb` | 0.43 x 0.23 x 0.08 | 120 | 3 | A crusted bake in a lead tray with lugs, slashed twice to show berry filling | `content/items/meals/0010-berry-bake.toml`, `0145-shellfish-kelp-bake.toml` |
| `food/meal_noodles.glb` | 0.34 x 0.24 x 0.13 | 136 | 4 | A deep teal-glazed bowl of broth, dark kelp noodles heaped in it with strands over the top, a pair of chopsticks across the rim | `content/items/meals/0022-kelp-noodles.toml` |
| `food/meal_pancakes.glb` | 0.28 x 0.28 x 0.10 | 138 | 5 | Three pancakes stacked a little off true on a stoneware plate, a pool of berry on top running down one side | `content/items/meals/0142-sweet-kelp-pancakes.toml` |
| `food/meal_platter.glb` | 0.42 x 0.26 x 0.06 | 140 | 3 | An oval pewter platter to share: a whole fish down the front, a row of dark shells behind it | `content/items/meals/0018-surf-and-turf-platter.toml`, `0015-steamed-shellfish.toml` |
| `food/meal_strips.glb` | 0.24 x 0.24 x 0.05 | 116 | 5 | A small stoneware plate with a slice of toast under berry compote and four kelp strips laid beside it | `content/items/meals/0028-berry-compote-toast.toml`, `0023-crisped-kelp.toml`, `0118-smoked-kelp-ribbons.toml`, `0143-berry-glazed-kelp.toml`, `0144-kelp-berry-leather.toml` |

| `food/meal_frittata.glb` | 0.41 x 0.22 x 0.08 | 144 | 6 | A small iron pan of golden frittata with beet greens and beet through the top, a wooden handle on an iron shank to +X | `content/items/meals/0021-beet-green-frittata.toml` |
| `food/meal_pickles.glb` | 0.31 x 0.19 x 0.24 | 144 | 6 | A squat stoneware pickling crock with a slate glaze rim, brine at the mouth with a beet round and two pale roots standing in it, its wooden lid set down to +X | `content/items/meals/0121-brine-pickled-roots.toml` |
| `food/meal_pilaf.glb` | 0.28 x 0.28 x 0.13 | 142 | 5 | A wide slate-glazed bowl heaped with grain, two dark shells, beet dice and a kelp sprig on top | `content/items/meals/0139-beet-shellfish-pilaf.toml` |

Every meal in `content/items/meals/` now has a shape.

### Notes for whoever places them

- **Scale.** These are real sizes, a few tenths of a metre. A counter dish in
  `goods.rs` stands in for a stock of meals, so a placer may scale them up
  uniformly to read at play zoom; keep X, Y and Z together.
- **Off-centre origins.** The skillet, the flatbread and the frittata pan have
  their handles on +X, and the pickling crock has its lid set down to +X (the
  bake has a lug at each end and stays centred), so the origin (the
  bounding-box centre) is not the middle of the pan, bread or crock: the
  skillet centre is at x = -0.1, the bread centre at x = -0.055, the frittata
  pan centre at x = -0.096 and the crock centre at x = -0.07, z = -0.01.
- **Hand-sized parts.** Twine, garnish, scoring, lattice strips and berry
  dots are 0.01 to 0.04 m: all fall under the hand-sized exception.

### Colours

Batch 1 colours are reused (`trim` paper, `gutskin` twine, `timber`, `oak`,
`wood`, `cream`, `slate`, `lead`, `iron`, `teal`, `ochre`, `pane`) with these new ones, pulled to
saturation 0.36 at most like the rest. Berry and beet are the accents, and a
model carries one of them at most.

| Material | Used for | Base value |
| --- | --- | --- |
| `tango_crust` | Bread and pie crust | `#a8703f` |
| `tango_dough` | Flatbread, loaf scoring | `#d9bf8c` |
| `tango_smoked` | Smoked fish | `#a87a46` |
| `tango_kelp` | Dried kelp, garnish | `#4d5638` |
| `tango_sacking` | Flour sack | `#b5a27c` |
| `tango_stoneware` | Salt crock | `#8a7d68` |
| `tango_salt` | Salt | `#efebe2` |
| `tango_berry` | Preserve, flatbread dots (accent) | `#5e3a5e` |
| `tango_beet` | Pie filling, skillet beet (accent) | `#7a3348` |

## Batch 3: household goods

![The nine household goods](household.png)

`household.png` is a Blender (Eevee) render of the batch. Back row: straw
broom, split stove wood, wash basin. Front row: cooking pot, mending kit,
tarred twine, whetstone, tool oil, lye soap.

These items exist in `content/items/equipment/` and `content/items/supplies/`.
`crates/sim_preview/src/household_goods.rs` sets them out in every home at
true size: the pot on the stove's free left plate, the wood left of the stove
(in front of it when a bed is in the way), the broom by the door, the basin on
the floor by the wash stand, the soap on the stand, the mending box on the
table, and the whetstone, twine and oiler on the shelf's empty top board.
Each one shows only while the home's larder or cupboard holds that item. Same rules as the food batch (one mesh, origin at the
floor centre, front on +Z, metallic 0, roughness 0.9, at most 150
triangles). The pot, basin, twine and oiler are smooth-shaded 8- or 12-sided
lathes; the rest is flat. Sizes are width x depth x height in metres, read
back from the exported files.

| File | Size | Triangles | Materials | Represents | Content file |
| --- | --- | ---: | ---: | --- | --- |
| `goods/cooking_pot.glb` | 0.45 x 0.37 x 0.35 | 128 | 3 | An iron pot with a lead lid, an oak knob and two lugs | `content/items/equipment/0157-cooking-pot.toml` |
| `goods/straw_broom.glb` | 0.35 x 0.12 x 1.50 | 92 | 4 | A straw broom standing on its fanned straw, bound twice in red | `content/items/equipment/0158-straw-broom.toml` |
| `goods/wash_basin.glb` | 0.60 x 0.60 x 0.22 | 140 | 2 | A tin wash basin with a rolled rim and water in it | `content/items/equipment/0159-wash-basin.toml` |
| `goods/mending_kit.glb` | 0.35 x 0.26 x 0.15 | 120 | 6 | A mending box with a spool of red thread, an awl and a folded teal patch on the lid | `content/items/equipment/0160-mending-kit.toml` |
| `goods/whetstone.glb` | 0.30 x 0.10 x 0.10 | 60 | 3 | A river whetstone bedded in an oak block | `content/items/equipment/0161-whetstone.toml` |
| `goods/stove_wood.glb` | 0.90 x 0.50 x 0.60 | 140 | 4 | Four rows of split driftwood, cut ends to the front | `content/items/supplies/0165-stove-wood.toml` |
| `goods/lye_soap.glb` | 0.20 x 0.12 x 0.08 | 48 | 3 | Two bars of soap on a teal dish | `content/items/supplies/0162-lye-soap.toml` |
| `goods/tarred_twine.glb` | 0.30 x 0.30 x 0.15 | 136 | 2 | Three turns of dark tarred cord, tied with an ochre band | `content/items/supplies/0163-tarred-twine.toml` |
| `goods/tool_oil.glb` | 0.15 x 0.15 x 0.28 | 116 | 3 | A lead thumb oiler with an ochre spout leaning to the front and a red label | `content/items/supplies/0164-tool-oil.toml` |

### Notes for whoever places them

- **Play zoom.** At the 22 m room view the pot, basin, stove wood and broom
  read on their own; the whetstone, soap, oiler, twine and mending kit come
  out a few pixels wide. Show them at true size on a table or shelf, where
  they read as clutter, or in a close view. Don't scale up only the small
  ones: next to the true-size stove and table they would look wrong.
- **Off-centre origins.** The oiler's spout and the mending kit's latch stick
  out to the front, so the bounding-box origin is 0.002 m off the body
  centre: too little to matter when placing them.
- **Hand-sized parts.** The broom handle (0.04 m), the awl, twine band and
  spout are hand-sized.

### Colours

Batch 1 colours are reused, with two new ones, pulled to saturation 0.36 at
most like the rest:

| Material | Used for | Base value |
| --- | --- | --- |
| `tango_driftwood` | Weathered stove wood | `#a89f8e` |
| `tango_tar` | Tarred twine | `#3a332e` |

## Batch 4: workshop

![The bench vise](workshop.png)

The authored vise is mounted on the Reach repair bench by `repair_vise_scene`
in `furniture.rs`. The Bay forge also uses it as a storefront prop.
The Blender render above shows the model, not its placement in Preview.

| File | Size (m) | Triangles | Materials |
| --- | --- | ---: | ---: |
| `workshop/bench_vise.glb` | 0.60 × 0.69 × 0.46 | 240 | 3 |

The screw and handle face +Z in Bevy (−Y in Blender). The origin is at the
bottom centre. The mount in `furniture.rs` keeps it on the iron foot at
height 1.4 m with the handle toward the aisle. Keep the 0.14 m jaw gap if
replacing the mesh so the paddle blade still fits.

### Colours

Batch 1 colours (`iron` for the swivel ring, slide, hub and knobs, `lead` for
bare steel plates, worn chips, screw and handle) with one new one, pulled to
saturation 0.36 like the rest:

| Material | Used for | Base value |
| --- | --- | --- |
| `tango_oxide` | Red-oxide paint of the cast body (the old block vise's colour) | `#a34f36` |

## Batch 5: keepsakes and bags

![The ten keepsakes and bags](keepsakes.png)

`keepsakes.png` is a Blender (Eevee) render of the batch. Back row: backpack,
tote, whale vertebra, glass float. Front row: driftwood burl, urchin test,
postcard, ptarmigan feather, chiton plate, agate pebble.

The two bags are personal containers, the postcard is a keepsake thing kind
and the rest are trinkets. `crates/sim_preview/src/keepsakes.rs` places
them: each trinket on the shelf of its owner's home peg rail (by the door),
a received postcard stood up behind the urchin there, a carried postcard in
the carrier's hand, and each bag on its owner's back or side while away and
on the floor under the coats when home. Same rules as the food batch (one mesh,
origin at the floor centre, front on +Z, metallic 0, roughness 0.9, at most
150 triangles). The glass float, urchin test and agate are smooth-shaded
lathes; the rest is flat. The organic pieces (burl, float, urchin, chiton,
feather, agate, vertebra) and the two bags are scaled to their exact size
after building. Sizes are width x depth x height in metres, read back from
the exported files.

| File | Size | Triangles | Materials | Represents | Content file |
| --- | --- | ---: | ---: | --- | --- |
| `keepsakes/backpack.glb` | 0.45 x 0.30 x 0.60 | 138 | 4 | A teal canvas pack with a slate flap buckled by two leather straps, a front pocket, a carry loop and two shoulder straps on the back | `content/containers/personal/0008-eva-backpack.toml` |
| `keepsakes/tote.glb` | 0.45 x 0.15 x 0.50 | 108 | 6 | A canvas shopping bag with a red band and two leather handles, a loaf and a bunch of greens at the top | `content/containers/personal/0009-bea-tote.toml` |
| `keepsakes/postcard.glb` | 0.15 x 0.10 x 0.01 | 72 | 4 | A card lying address side up, a red stamp in the back right corner (the accent), a dividing line and three address lines | `content/things/kinds/0003-postcard.toml` |
| `keepsakes/glass_float.glb` | 0.30 x 0.30 x 0.32 | 128 | 2 | A sea-green glass fishing float in a tarred net: shoulder band, four cords, a top ring and a hanging loop | `content/items/trinkets/0157-glass-float.toml` |
| `keepsakes/driftwood_burl.glb` | 0.35 x 0.25 x 0.20 | 96 | 3 | A knobbly grey driftwood lump with three darker knots | `content/items/trinkets/0158-driftwood-burl.toml` |
| `keepsakes/urchin_test.glb` | 0.12 x 0.12 x 0.07 | 116 | 3 | The bare shell of a green sea urchin: a low dome in alternating pale and dark bands round a purple top | `content/items/trinkets/0159-urchin-test.toml` |
| `keepsakes/chiton_plate.glb` | 0.06 x 0.04 x 0.015 | 40 | 2 | One domed, butterfly-shaped chiton shell plate with a ridge down the middle | `content/items/trinkets/0160-chiton-plate.toml` |
| `keepsakes/ptarmigan_feather.glb` | 0.15 x 0.04 x 0.01 | 52 | 2 | A white wing feather lying flat, a notch in its vane, with a pale shaft and bare quill | `content/items/trinkets/0161-ptarmigan-feather.toml` |
| `keepsakes/agate_pebble.glb` | 0.06 x 0.05 x 0.04 | 92 | 3 | A smooth oval pebble banded red, cream and ochre | `content/items/trinkets/0162-agate-pebble.toml` |
| `keepsakes/whale_vertebra.glb` | 0.40 x 0.30 x 0.25 | 112 | 3 | A weathered whale vertebra on the edge of its disc, end faces front and back, wings to the sides, the spine leaning back | `content/items/trinkets/0163-whale-vertebra.toml` |

### Notes for whoever places them

- **Play zoom.** The bags, float, burl and vertebra read at room zoom; the
  postcard, feather, chiton, agate and urchin are a few pixels wide there.
  Show them at true size on a shelf or table, in a hand, or in a close view,
  as with the small household goods.
- **Thin parts.** The postcard and feather are 0.01 m thick (the stamp,
  lines and shaft stand 0.0004 m proud) and the chiton plate 0.015 m: they
  go below the 0.08 m rule as hand-sized things, but no part is thinner
  than 0.01 m.
- **Fronts.** The backpack's straps and the tote's handles run along X with
  the front (pocket, flap) on +Z. The postcard's stamp is at +X, -Z (back
  right seen from the front).
- **Off-centre origins.** The burl, float and vertebra are irregular, so the
  bounding-box origin sits up to 0.017 m off their visual middle.

### Colours

Earlier colours are reused (`teal`, `slate`, `oak`, `lead`, `gutskin`, `red`,
`tar`, `crust`, `kelp`, `trim`, `driftwood`, `timber`, `rock`, `berry`,
`salt`, `stoneware`, `dough`, `ochre`) with three new ones, pulled to
saturation 0.36 at most like the rest:

| Material | Used for | Base value |
| --- | --- | --- |
| `tango_glass` | The glass float | `#5f8f86` |
| `tango_urchin` | Pale bands of the urchin test | `#a9ae8a` |
| `tango_bone` | The whale vertebra | `#dcd3bf` |

## Batch 6: work tools

![The twelve work tools](tools.png)

`tools.png` is a Blender (Eevee) render of the batch. Back row: drying
rack, gaff pole, clam rake, garden fork, wheel barrow. Front row: groundfish
net, anvil stand, bellows, fish basket, shell bucket, signal lamp, and the
kelp knife lying in front.

The game has more than 100 tool items in `content/items/tools/`; these twelve, the first drawn, cover the main workplaces, two each. `work_tools.rs`
sets each one out in its workplace room while the workplace owns one (the
registry tool `bootstrap` hangs in that room's cabinet): carried tools leave
their spot, and a worn-out tool is gone until a new one is made. The anvil,
bellows and drying rack stay shown while in use. A carried tool is drawn in its
holder's hands instead (`work_tools::hold`): the gaff, clam rake and garden
fork planted ahead and worked back and forth, the barrow pushed ahead on its
wheel, the net in both arms, the basket, bucket and lamp hanging from the
right hand and the knife held blade forward. Duties name the tool they are
done with (`tool` in `content/craft/duties/`), and a shift on such a duty
takes that tool from the cabinet and hangs up the one in hand, so the tool
changes as the worker turns from one duty to the next. The upright tools lean
with their top on something: the gaff on the co-op's left wall, the clam
rake and garden fork on a timber lean-rack in the open harbour and hall
yard (which have no walls); the rack stays when its tool is out. The kelp
knife lies on the first bench at 1.5x so it reads. Same rules as batch 1 (one mesh,
origin at the floor centre of the bounding box, front on +Z, metallic 0,
roughness 0.9, at most 250 triangles); all flat-shaded. Each is fitted to its
documented size at the end of its build. Sizes are width x depth x height in
metres, read back from the exported files.

| File | Workplace | Size | Triangles | Materials | Represents (naming details) | Content file |
| --- | --- | --- | ---: | ---: | --- | --- |
| `tools/groundfish_net.glb` | Reach co-op fishery (`reach-cooperative`) | 0.90 x 0.70 x 0.30 | 180 | 4 | A lumpy folded heap of green netting with a loose fold over the front, a hemp float line with four cork floats across the top, and lead sinkers along the foot | `content/items/tools/0005-groundfish-net.toml` |
| `tools/fish_basket.glb` | Reach co-op fishery (`reach-cooperative`) | 0.60 x 0.45 x 0.40 | 132 | 5 | A flared wicker creel with an oak rim and two bands, rope handles at the ends and two grey fish lying across the top, tails over the rim | `content/items/tools/0031-fish-basket.toml` |
| `tools/gaff_pole.glb` | Reach co-op fishery (`reach-cooperative`) | 0.15 x 0.10 x 2.20 | 146 | 5 | An upright ash pole with an iron ferrule and a steel hook curling out at the top, a tarred grip and a rope wrist loop near the butt | `content/items/tools/0030-gaff-pole.toml` |
| `tools/kelp_knife.glb` | Bay kelp shed (`bay-kelp-shed`) | 0.40 x 0.08 x 0.03 | 116 | 3 | A hook-knife lying flat: oak handle with two pins and a bolster, a steel blade sweeping up into a hook, a pale honed edge | `content/items/tools/0006-kelp-knife.toml` |
| `tools/drying_rack.glb` | Bay kelp shed (`bay-kelp-shed`) | 1.80 x 0.60 x 1.60 | 228 | 3 | A driftwood A-frame at each end carrying a ridge pole and two side rails, hung with long kelp fronds drying | `content/items/tools/0072-drying-rack.toml` |
| `tools/clam_rake.glb` | Reach harbour (`reach-harbor`) | 0.40 x 0.10 x 1.60 | 168 | 5 | Standing on its iron head: seven tines curving forward, an ash handle with a tarred grip and an oak T-grip | `content/items/tools/0055-clam-rake.toml` |
| `tools/shell_bucket.glb` | Reach harbour (`reach-harbor`) | 0.35 x 0.35 x 0.40 | 204 | 5 | A staved bucket with two iron hoops, iron ears and a rope bail, heaped with pale clam shells | `content/items/tools/0058-shell-bucket.toml` |
| `tools/wheel_barrow.glb` | Reach hall yard (`reach-hall-yard`) | 1.50 x 0.70 x 0.70 | 220 | 5 | A flared plank tray with an oak rim and a mound of soil, on two shafts with the iron-shod wheel at +X and the handles and legs at -X | `content/items/tools/0053-wheel-barrow.toml` |
| `tools/garden_fork.glb` | Reach hall yard (`reach-hall-yard`) | 0.25 x 0.08 x 1.20 | 140 | 4 | Upright on four square iron tines, with tread plates on the shoulders, an iron neck, an ash shaft and an oak D-grip | `content/items/tools/0051-garden-fork.toml` |
| `tools/anvil_stand.glb` | Bay forge (`bay-forge`) | 0.80 x 0.45 x 0.85 | 116 | 5 | A small anvil with its horn to +X, a bare steel face and a hardy hole in the heel, on an iron-banded log stump | `content/items/tools/0083-anvil-stand.toml` |
| `tools/bellows.glb` | Bay forge (`bay-forge`) | 0.90 x 0.50 x 0.30 | 204 | 5 | Pear-shaped boards lying flat with a pleated dark leather side, a brass nose plate and iron nozzle to -X and two grips to +X | `content/items/tools/0084-bellows.toml` |
| `tools/signal_lamp.glb` | Bay ferry (`bay-ferry`) | 0.30 x 0.30 x 0.50 | 206 | 3 | An iron lantern: a lit cream glass drum behind four guard bars, a red shutter on the front, a vented roof and a carry ring | `content/items/tools/0092-signal-lamp.toml` |

### Notes for whoever places them

- **Play zoom.** The rack, barrow, anvil, net, gaff, rake and fork read at
  yard zoom. The knife is a few pixels long there: show it at true size on a
  bench or in a hand, like the small household goods.
- **Thin parts.** Pole and handle bars are 0.036 to 0.05 m across; tines,
  hook, rope loops and the knife blade go down to 0.01 m, never below. The
  rack's kelp fronds are 0.012 m thick.
- **Upright tools.** The gaff pole, clam rake and garden fork stand on their
  ends. To lean one on a wall, rotate it about its base; to lay it down,
  rotate 90 degrees about X and lift it by half its depth.
- **Off-centre origins.** The gaff's hook sits at +X and its wrist loop at
  -Z, so the pole runs 0.05 m off the bounding-box centre; the anvil's horn
  shifts the stump 0.11 m toward -X of the box centre.
- **Fronts.** The barrow's wheel is +X and its handles -X; the bellows'
  nozzle is -X; the lamp's red shutter faces +Z.

### Colours

Only earlier colours (`kelp`, `sacking`, `ochre`, `lead`, `oak`, `tar`,
`timber`, `iron`, `driftwood`, `wood`, `rock`, `salt`, `gutskin`, `cream`,
`red`); nothing new. The lit lamp glass is `cream`, the honed knife edge
`salt`.

## Batch 7: Kittiwake smokehouse smoker

![The smoking cabinet with its loading door open](smokehouse.png)

`smokehouse.png` is a Blender (Eevee) render of `smokehouse/smoking_cabinet.glb`:
a compact smoking cabinet for the Kittiwake smokehouse
(`content/rooms/kittiwake/0080-kitt-smokehouse.toml`, duties
`0122-kitt-smokehouse-smoke` to `0125-kitt-smokehouse-racks`). It is the
smoker itself, to stand beside the existing `tools/drying_rack` and
`food/smoked_fish` rather than replace them. Weathered driftwood and timber
boards with sooted liners sit on a stone firebox. The stoke hole has a red
ember strip and its iron door swung open. Above, three rack levels of iron rods
stand on oak cleats. Split fish hang from the top two levels, and the lowest is
left clear for loading. The plank loading door stands open 100 degrees on
strap hinges, under a 25 degree tarred roof with a louvred vent and iron cap
on the ridge.

| File | Size (W x H x D) | Triangles | Materials |
| --- | --- | ---: | ---: |
| `smokehouse/smoking_cabinet.glb` | 1.641 x 2.590 x 2.307 | 908 | 10 |

Unlike the hand-sized props, this is a piece of room furniture, so its check
(`tango_models_smokehouse`) allows 1000 triangles. Like the other props it is
one mesh with its origin at the floor centre of its bounding box, Y up, front
(the loading door and stoke hole) facing +Z, matte. The open door makes the
bounding box deeper than the cabinet, so **the cabinet body is not centred on
the origin**: use the anchors below.

### Anchors (Bevy axes, metres, from the GLB origin)

| Anchor | Point | Notes |
| --- | --- | --- |
| Cabinet body footprint | centre (0.06, 0, -0.513), 1.30 x 1.00 boards on a 1.40 x 1.10 stone base | Back face of the base at z = -1.063, roof eaves to z = -1.15. Put this against a wall. |
| Loading door opening | centre (0.06, 1.19, 0.037) in the front frame plane | Clear opening 1.08 wide x 1.16 high, sill top y = 0.60, lintel underside y = 1.76 |
| Loading stand | (0.16, 0, 0.64) | Where a resident stands to hang fish or lift racks. It is clear of the open door, which reaches x = -0.82, z = 1.15. |
| Door hinge axis | vertical line at (-0.54, y, 0.032), y 0.57 to 1.81 | The 1.14 m leaf is modelled open 100 degrees, swung toward -X and +Z |
| Rack rods | heights y = 0.94, 1.28, 1.62; front rod z = -0.293, back rod z = -0.693; x from -0.48 to 0.60 | 0.34 m between levels. The hung fish are 0.28 m long. |
| Load slot (empty) | (0.06, 0.94, -0.293) | The lowest front rod. Hang carried fish here, and the levels above already hold four fish each. |
| Stoke hole and fire | opening centre (0.06, 0.23, 0.042), embers at y = 0.14 | 0.44 x 0.28 hole. Its iron door stands open to +X and reaches z = 0.30. |
| Stoker stand | (0.06, 0, 0.85) | In front of the stoke hole |
| Smoke | (0.06, 2.42, -0.513) | Inside the louvred vent, under the cap (cap underside y = 2.53, cap top y = 2.59). Start smoke here, as `smoke.rs` does at the home chimney cap. |

At normal play zoom (about a 20 m vertical span) a standing adult is about
1.7 m and the smoker 2.6 m. The roof, vent and open door give it a different outline from
the drying rack and the shelves. If it reads small in the 32 x 22 m room,
scale it uniformly (up to 1.5x) and multiply the anchors by the same factor.
The preview draws it at 1.25x (`furniture::SMOKER_SCALE`), against the
smokehouse's left wall with its door facing +X into the room.

### Colours

Only earlier colours (`rock`, `tar`, `red`, `iron`, `driftwood`, `timber`,
`oak`, `smoked`, `slate`, `wood`). The ember strip is the one `red` accent.

## Batch 8: Kittiwake weather recording console

![The weather recording console: gauges, open log and louvred screen](weather.png)

`weather.png` is a Blender (Eevee) render of `weather/weather_recording_console.glb`:
one shared recording console for the Kittiwake weather hut
(`content/rooms/kittiwake/0081-kitt-weather-hut.toml`, duties
`0126-kitt-weather-hut-glass` "read the glass and the gauges" at the desk and
`0138-kitt-weather-hut-instruments`). A plank gauge board under a slate hood
carries a large brass-rimmed barometer with a red set hand, two smaller dials
(thermometer and wind) and an upright mercury thermometer. The writing top
holds the day's logbook open with a pencil and an inkwell. Below it an
open-fronted shelf keeps two rows of old logbooks, with a short stack lying
flat. On the right-hand end a white louvred instrument screen stands on four
legs under a pitched slate roof. It is a separate prop from the outdoor
windsock (`weather/kittiwake_windsock_*.glb`), which it does not replace.

| File | Size (W x H x D) | Triangles | Materials |
| --- | --- | ---: | ---: |
| `weather/weather_recording_console.glb` | 1.6 x 1.869 x 0.73 | 1236 | 14 |

Like the smoker this is room furniture, so its check (`tango_models_weather`)
allows 1250 triangles. It is one mesh with its origin at the floor centre of
its bounding box, Y up, front (gauge faces, open log and shelf) facing +Z,
matte. Put its back (z = -0.365) against a wall. The gauges, needles and ruled
lines are flat paint: Game owns any live reading, so it should overlay or
swap needles rather than expect them to move in the GLB.

### Anchors (Bevy axes, metres, from the GLB origin)

| Anchor | Point | Notes |
| --- | --- | --- |
| Footprint | x -0.8 to 0.8, z -0.365 to 0.365 | The gauge hood sets -x; the desk top runs x -0.76 to 0.8, 1.56 x 0.72 at y = 0.83 |
| Observer stand | (-0.26, 0, 0.75) | In front of the open log and under the barometer: the `desk` stance |
| Open logbook | (-0.26, 0.875, 0.095) | Page tops; 0.56 x 0.32 spread |
| Barometer | centre (-0.28, 1.47, -0.245) | Face radius 0.2, rim 0.23 |
| Thermometer and wind dials | centres (-0.58, 1.06, -0.245) and (0.02, 1.06, -0.245) | Face radius 0.12 |
| Mercury thermometer | (-0.28, 1.07, -0.25) | 0.34 m tall, bulb at y = 0.9 |
| Instrument screen | centre (0.52, 1.31, -0.105) | Louvred box 0.44 x 0.6 x 0.42 on legs from the desk; roof ridge about y = 1.79. Latch on the front right. |
| Instrument stand | (0.52, 0, 0.75) | In front of the screen: the `bench` stance for servicing |
| Logbook shelves | shelf tops y = 0.14 and 0.48, x -0.67 to 0.71, front edge z = 0.285 | Bottom row full; middle row has a lying stack at x = 0.44 |

At normal play zoom (about a 20 m vertical span) a standing adult is about
1.7 m and the console 1.87 m, so the white screen, the brass dials and the
coloured logbook spines carry it. In the 24 x 16 m hut it may read small; scale
it uniformly (up to 1.5x) and multiply the anchors by the same factor.

### Colours

Only earlier colours (`oak`, `timber`, `wood`, `slate`, `red`, `ochre`,
`teal`, `kelp`, `cream`, `lead`, `tar`, `salt`, `trim`, `iron`). The red set
hand and the mercury column are the accents.

## Batch 9: Kittiwake tide staff

![The tide staff: a painted gauge board on a weathered post in a concrete foot](tide.png)

`tide.png` is a Blender (Eevee) render of `weather/tide_staff.glb`: the tide
staff at the Kittiwake strand waterline that the weather hut's observer reads
for the duty `0129-kitt-weather-hut-tide` ("measured the tide staff and wrote
it down"). A weathered driftwood-grey post stands in a tapered cast concrete
foot with a low skirt, with a band of kelp-green growth where the post enters
the concrete. A white board on the post's front, held by two iron straps,
carries a bold decimetre ladder: a dark block for the lower half of every
decimetre, a dark full-width bar at 0.5 m and 1.5 m, and a red bar with a red
tab at 1 m. The bare post and its tarred, pitched cap rise above the board, so
the outline reads as a post rather than a sign. There are no numerals or fine
ticks: they would not survive street zoom.

| File | Size (W x H x D) | Triangles | Materials |
| --- | --- | ---: | ---: |
| `weather/tide_staff.glb` | 0.64 x 2.5 x 0.64 | 136 | 7 |

One static mesh, no animation. Origin at the floor centre of the foot, Y up,
the painted board facing +Z. Real-world scale: 1 unit = 1 m, so use it at
scale 1. The check is `tango_models_tide` (the ordinary 250-triangle budget).
The model is not wired into the preview; the Game job that requested it owns
placement and any live water level.

### Anchors (Bevy axes, metres, from the GLB origin)

| Anchor | Point | Notes |
| --- | --- | --- |
| Footprint | x -0.32 to 0.32, z -0.32 to 0.32 | The concrete skirt; the foot block is 0.42 m tall |
| Board face | z = 0.112, x -0.13 to 0.13 | Painted face, y 0.51 to 2.19 |
| Gauge zero | y = 0.55 | Bottom of the lowest decimetre block (`TIDE_ZERO` in the script) |
| Gauge top | y = 2.15 | 1.6 m of readable scale (`TIDE_SPAN`); a level `h` m on the gauge sits at y = 0.55 + h |
| Metre mark | y = 1.55 | Red full-width bar, red tab to its right |
| Observer stand | (0, 0, 1.0) | In front of the board, facing -Z to read it |

Bury the skirt in the shore or set the origin on the strand surface so water
can rise over the foot. A sim water level maps to the gauge linearly from the
zero mark, so Game can show the reading by placing its water plane there.

### Colours

New `concrete` (0x8E8B82) for the foot; otherwise earlier colours
(`driftwood`, `kelp`, `tar`, `trim`, `iron`, `red`). The red metre bar and tab
are the one accent.

## Checking

```sh
python scripts/verify.py unit -p sim_preview tango_models_home
python scripts/verify.py unit -p sim_preview tango_models_food
python scripts/verify.py unit -p sim_preview tango_models_household
python scripts/verify.py unit -p sim_preview tango_models_workshop
python scripts/verify.py unit -p sim_preview tango_models_keepsakes
python scripts/verify.py unit -p sim_preview tango_models_tools
python scripts/verify.py unit -p sim_preview tango_models_smokehouse
python scripts/verify.py unit -p sim_preview tango_models_weather
python scripts/verify.py unit -p sim_preview tango_models_tide
```

`crates/sim_preview/src/tango_models.rs` reads each GLB's JSON chunk and
checks: at most 250 triangles (150 for the food, household and keepsakes batches), bounds within 5% of the size in its table,
lowest point within 0.01 m of y = 0, origin centred in X and Z, and
`metallicFactor` 0 on every material. Later batches add their own test and
table and reuse `tango_models::check`; the food, household and keepsakes batches
use `check_within` for their 150-triangle budget.

## Rebuilding the models

Each batch has its own source: `assets/blend/home.blend` (scene `TangoHome`)
`assets/blend/food.blend` (scene `TangoFood`, the twenty-one foods in the
`TangoFood` collection in five rows, the stage in `TangoFoodStage`) and
`assets/blend/household.blend` (scene `TangoHousehold`) and
`assets/blend/workshop.blend` (scene `TangoWorkshop`, the vise) and
`assets/blend/keepsakes.blend` (scene `TangoKeepsakes`) and
`assets/blend/tools.blend` (scene `TangoTools`). All are laid out
the same way; the home file is described here.

The source is `assets/blend/home.blend`, saved uncompressed. It opens on the
`TangoHome` scene: the nine objects are in the `TangoHome` collection, laid
out in two rows, and the floor, lights and camera of the render are in
`TangoHomeStage`. The objects carry a location only (rotation 0, scale 1);
the export moves each one to the origin first. The file holds that scene
only, with no interface layout and no local paths, so Blender opens it in
whatever layout is current.

To rebuild everything from code, run this in Blender's Python console with
`ROOT` set to the checkout:

```python
ROOT = "<checkout>"; BATCH = "home"
exec(open(ROOT + "/scripts/blender-props.py").read())
```

Use `BATCH = "food"` for the food batch and `BATCH = "household"` for the
household goods, which export to `goods/` (see `FOLDERS` in the script), and
`BATCH = "workshop"` for the vise, `BATCH = "keepsakes"` for the bags and
trinkets, `BATCH = "tools"` for the work tools, `BATCH = "smokehouse"` for the smoking cabinet and `BATCH = "weather"` for the weather recording console and `BATCH = "tide"` for the tide staff, which exports to `weather/` and saves `assets/blend/tide.blend` (scene `TangoTide`). It rebuilds the `TangoHome` scene, exports the nine GLB files with
`bpy.ops.export_scene.gltf(export_format="GLB", export_yup=True)`, renders
`home.png` and writes the scene to `assets/blend/home.blend`.

## Model groups

Paths are under `crates/sim_preview/assets/models/tango/`. The last column
describes where to look for each group. Check the current code for which models
are in use.

| Batch | Folder | Models | Count | Where they belong |
| --- | --- | --- | ---: | --- |
| 1 Home fixtures | `home/` | `home_door`, `home_window`, `home_loft_stair`, `home_chimney`, `pantry_cupboard`, `storage_cabinet`, `wash_stand`, `linen_line`, `peg_rail` | 9 | Home interiors and shells (`interior.rs`, `furniture.rs`) |
| 2 Food | `food/` | `smoked_fish`, `dried_kelp`, `berry_preserve`, `rye_flour`, `coarse_salt`, `meal_bowl`, `meal_loaf`, `meal_pie`, `meal_flatbread`, `meal_skillet`, `meal_cakes`, `meal_roll`, `meal_greens`, `meal_bake`, `meal_noodles`, `meal_pancakes`, `meal_platter`, `meal_strips`, `meal_frittata`, `meal_pickles`, `meal_pilaf` | 21 | Groceries on shelves and meals on tables |
| 3 Household goods | `goods/` | `cooking_pot`, `straw_broom`, `wash_basin`, `mending_kit`, `whetstone`, `stove_wood`, `lye_soap`, `tarred_twine`, `tool_oil` | 9 | Home and workshop shelves, hearths |
| 5 Keepsakes and bags | `keepsakes/` | `backpack`, `tote`, `postcard`, `glass_float`, `driftwood_burl`, `urchin_test`, `chiton_plate`, `ptarmigan_feather`, `agate_pebble`, `whale_vertebra` | 10 | Carried by residents, kept on shelves |
| 6 Work tools | `tools/` | `groundfish_net`, `fish_basket`, `gaff_pole`, `kelp_knife`, `drying_rack`, `clam_rake`, `shell_bucket`, `wheel_barrow`, `garden_fork`, `anvil_stand`, `bellows`, `signal_lamp` | 12 | Reach co-op, Bay kelp shed, Reach harbour, Reach hall yard, Bay forge, Bay ferry |
| 4 Workshop | `workshop/` | `bench_vise` | 1 | Reach repair bench and Bay forge storefront |
| 7 Smokehouse | `smokehouse/` | `smoking_cabinet` | 1 | Kittiwake smokehouse smoker bay |
| 8 Weather | `weather/` | `weather_recording_console` | 1 | Kittiwake weather hut observation and log desk |
| 9 Tide | `weather/` | `tide_staff` | 1 | Kittiwake strand waterline, read by the weather hut observer |
