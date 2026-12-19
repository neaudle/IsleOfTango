# Home furniture made in Blender

Five original low-poly pieces, modelled in the live Blender (5.3) through the
Blender MCP addon and exported as GLB to `crates/sim_preview/assets/models/tango/`.
This page records the earlier model-based layout. The current preview uses
primitive furniture, and these files remain available as original assets.

![The five pieces side by side](pieces.png)

`pieces.png` is a Blender render of the five pieces: table, stool, bed, lamp
and basket, left to right.

## The look

Tango is set in 2410, so these are modern island homes with nods to Unangax̂
heritage, not museum replicas: driftwood as the wood, a woven grass mat on the
sleeping bench, a carved stone oil lamp shaped as a seal head, and a lidded
twined grass basket. Background reading (ideas only, nothing copied):

- https://www.nps.gov/aleu/learn/historyculture/unangax-history-and-culture.htm
- https://archaeology.org/news/2023/08/30/230831-alaska-grass-weaving/
- https://unangaxheritage.org/taxonomy/term/3

## Sizes

Measured by importing each exported file back into Blender. Sizes are in
metres as width x depth x height. Every piece stands on the floor with its
origin at the floor centre, is flat-shaded, and uses a few solid materials
with no textures.

| File | Size | Triangles | Materials |
| --- | --- | --- | --- |
| `table.glb` | 3.21 x 1.80 x 0.90 | 168 | 4 |
| `stool.glb` | 0.80 x 0.80 x 0.60 | 144 | 4 |
| `bed.glb` | 2.01 x 3.52 x 1.40 | 228 | 9 |
| `lamp.glb` | 0.41 x 0.26 x 0.24 | 204 | 4 |
| `basket.glb` | 0.34 x 0.33 x 0.40 | 198 | 3 |

The bed differs from the brief in one number. The brief asks for about 1 m at
the headboard. Sleeping residents are drawn lying 1.15 m up, on the old box
bed whose blanket top is at 1.0 m, so the model keeps its blanket top at 1.0 m
and the headboard rises to 1.4 m (the old box headboard reached 1.68 m). A
1 m headboard would leave sleepers floating above the bed.

## How they are placed

- Bed: at each bed spot of the room, headboard on the same side as before.
- Table: at (-w * 0.12, l / 2 - 5) in the room, as before.
- Stools: at the four spots in `activity::STOOLS`, which `activity::seat`
  also uses to seat residents.
- Lamp: on the table top where the cup box stood, muzzle along the table.
- Basket: in place of the last of the four boxes on the shelf. The shelf also
  gains a thin ledge under each row, so the basket and boxes stand on
  something.

Each model replaces its box stand-in only once its file has loaded
(`kenney::Stand`). With a file missing, or with `--no-models`, the box stays.
All boxes and models carry the room's `Part`, so furniture on an upper floor
hides with the floor toggle.

## Not checked here

The job that made these could not build or run the preview. The check it had
only compiles the headless crates and checks formatting, so the new code in
`sim_preview` was not compiled or tested by that job, and there is no
screenshot of the models inside a home yet. To check and capture one:

```sh
python scripts/verify.py unit -p sim_preview furniture
python scripts/capture-visual.py --out docs/visual/blender-home-furniture home-interior
```

`home-interior` is the home of the `house` scene from close up, where the
preview hides the roof.

## Rebuilding the models

The pieces are in the `TangoHomeFurniture` collection of the Blender session
they were made in (`home_table`, `home_stool`, `home_bed`, `home_lamp`,
`home_basket`). Blender is Z up; the export used `bpy.ops.export_scene.gltf`
with `export_format="GLB"`, `export_yup=True` and the object moved to the
origin, so the bed's headboard (+Y in Blender) lands on -Z in Bevy.
