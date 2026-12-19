# Props made in Blender

Original low-poly models of home parts and of things the game has but does not
yet show. They are modelled in the live Blender (5.3) through the Blender MCP
addon by [scripts/blender-props.py](../../../scripts/blender-props.py) and
exported as GLB to `crates/sim_preview/assets/models/tango/<batch>/`.

**In the preview.** Homes load the authored chimney on the existing roof
anchor, with smoke starting at its cap. The pantry cupboards appear in the
Reach co-op and Lantern Bay market, and the tool cabinet appears in the Reach
workshop. Other home fixtures still need their scene bindings.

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
  The leaf is closed. Machine halls use a 12 m gap and are not covered.
- **Window.** The frame is 0.56 m wide with a 0.2 m shutter folded back on
  each side, 1.0 m in all. Scale X by the pane width from `Wall::windows`
  (1.65 m at most in a home) and leave Y and Z alone. The bottom of the sill
  is at y = 0; the code draws panes centred 2.06 m up.
- **Loft stair.** The foot is at the front (+Z) and the top lands at y = 4.0,
  level with the loft floor. It is 2.0 m wide for the 2.4 m opening and takes
  3.6 m of the opening's 8 m length.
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

![The ten foods](food.png)

`food.png` is a Blender (Eevee) render of the batch. Back row, the five
groceries: smoked fish, dried kelp, berry preserve, rye flour, coarse salt.
Front row, the five meal dishes: bowl, loaf, pie, flatbread, skillet.

Groceries and meals exist as items, but the preview draws every dish on a
counter as a plain cylinder (`crates/sim_preview/src/goods.rs`). Each grocery
has its own model; each meal dish is one shape shared by the meals listed
next to it. Same rules as batch 1 (one mesh, origin at the floor centre of the
bounding box, front on +Z, metallic 0, roughness 0.9), with a tighter budget
of 150 triangles. The round pieces (jar, sack, crock, bowl, pie dish, skillet)
are 8-sided lathes and smooth-shaded; the rest is flat. Sizes are width x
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

Meals not listed (bakes, rolls, fritters, cakes, salads, platters, noodles
and the like) have no shape yet.

### Notes for whoever places them

- **Scale.** These are real sizes, a few tenths of a metre. A counter dish in
  `goods.rs` stands in for a stock of meals, so a placer may scale them up
  uniformly to read at play zoom; keep X, Y and Z together.
- **Off-centre origins.** The skillet and the flatbread have their handles on
  +X, so the origin (the bounding-box centre) is not the middle of the pan or
  the bread: the pan centre is at x = -0.1, the bread centre at x = -0.055.
- **Hand-sized parts.** Twine, garnish, scoring, lattice strips and berry
  dots are 0.01 to 0.04 m: all fall under the hand-sized exception.

### Colours

Batch 1 colours are reused (`trim` paper, `gutskin` twine, `timber`, `oak`,
`wood`, `cream`, `slate`, `lead`, `iron`) with these new ones, pulled to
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

These items exist in `content/items/equipment/` and `content/items/supplies/`,
but the preview does not draw any of them yet: no code loads
`models/tango/goods/`. Same rules as the food batch (one mesh, origin at the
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

`workshop.png` is a Blender (Eevee) render of the model. It was requested by
[the Reach vise request](../../asset-requests/repair-bench-vise.md) to replace
the box-built vise on the Reach repair bench (`Item::RepairBench` in
`crates/sim_preview/src/furniture.rs`). No earlier project model was a vise, so
this is new. The Game job owns wiring it in; nothing loads `models/tango/workshop/`
yet. Same rules as batch 1 (one mesh, origin at the floor centre of the
bounding box, metallic 0, roughness 0.9, at most 250 triangles); all flat-shaded.

| File | Size | Triangles | Materials | Represents | Content or code |
| --- | --- | ---: | ---: | --- | --- |
| `workshop/bench_vise.glb` | 0.60 x 0.69 x 0.46 | 240 | 3 | A cast-iron swivel bench vise in worn red-oxide paint: bolted foot and turned swivel ring, rear jaw with anvil, sliding front jaw on a bare slide, steel jaw plates with a 0.14 m gap, bare-iron chips on the front jaw, and the screw, hub and a short T-handle slid to one side and hanging tilted | The vise blocks under `RepairBench` in `furniture.rs` |

### Notes for whoever places it

- **Orientation.** The screw and handle are the front: +Z in Bevy (-Y in
  Blender). The jaws open along Z, so the jaw gap is a slot running along X,
  like the old blocks (jaw blocks at z = ±0.15, handle bar at z = 0.54). With
  the bench's `front` toward the aisle, the handle faces the aisle.
- **Scale and placement.** True size, metres; don't scale it. The old block
  vise spanned 0.68 x 0.52 x 0.79 m and stood on top of the bench's iron foot
  (`block(iron, 0.7, 1.3, 0., ...)`, top at y = 1.4). Put the origin at
  (0.7, 1.4, 0) in the piece's frame and keep the iron foot and worktop.
- **Jaw gap.** The gap is 0.14 m, from z = -0.076 to z = 0.064 (centre
  z = -0.006, from the 0.006 m bounding-box shift), with the jaw tops at
  y = 0.46. The paddle blade the bench holds is 0.14 m thick at z = 0 with
  its foot at y = 1.62, 0.22 m above the vise base, so it stays clamped in
  the jaws without moving.
- **Off-centre parts.** The handle is slid toward -X and tilted, which
  doesn't move the origin: the 0.6 m jaws set the width.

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
and the rest are trinkets. Nothing in the preview draws any of them yet: no
code loads `models/tango/keepsakes/`. Same rules as the food batch (one mesh,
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

## Checking

```sh
python scripts/verify.py unit -p sim_preview tango_models_home
python scripts/verify.py unit -p sim_preview tango_models_food
python scripts/verify.py unit -p sim_preview tango_models_household
python scripts/verify.py unit -p sim_preview tango_models_workshop
python scripts/verify.py unit -p sim_preview tango_models_keepsakes
```

`crates/sim_preview/src/tango_models.rs` reads each GLB's JSON chunk and
checks: at most 250 triangles (150 for the food, household and keepsakes batches), bounds within 5% of the size in its table,
lowest point within 0.01 m of y = 0, origin centred in X and Z, and
`metallicFactor` 0 on every material. Later batches add their own test and
table and reuse `tango_models::check`; the food, household and keepsakes batches
use `check_within` for their 150-triangle budget.

## Rebuilding the models

Each batch has its own source: `assets/blend/home.blend` (scene `TangoHome`)
`assets/blend/food.blend` (scene `TangoFood`, the ten foods in the
`TangoFood` collection in two rows, the stage in `TangoFoodStage`) and
`assets/blend/household.blend` (scene `TangoHousehold`) and
`assets/blend/workshop.blend` (scene `TangoWorkshop`, the vise) and
`assets/blend/keepsakes.blend` (scene `TangoKeepsakes`). All are laid out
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
`BATCH = "workshop"` for the vise and `BATCH = "keepsakes"` for the bags and
trinkets. It rebuilds the `TangoHome` scene, exports the nine GLB files with
`bpy.ops.export_scene.gltf(export_format="GLB", export_yup=True)`, renders
`home.png` and writes the scene to `assets/blend/home.blend`.
