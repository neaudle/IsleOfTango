# Props made in Blender

Original low-poly models of home parts and of things the game has but does not
yet show. They are modelled in the live Blender (5.3) through the Blender MCP
addon by [scripts/blender-props.py](../../../scripts/blender-props.py) and
exported as GLB to `crates/sim_preview/assets/models/tango/<batch>/`.

**Not wired yet.** This page and its models are assets only. Nothing in the
preview loads them: placing them in rooms and on buildings is a later job.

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

## Checking

```sh
python scripts/verify.py unit -p sim_preview tango_models_home
```

`crates/sim_preview/src/tango_models.rs` reads each GLB's JSON chunk and
checks: at most 250 triangles, bounds within 5% of the size in its table,
lowest point within 0.01 m of y = 0, origin centred in X and Z, and
`metallicFactor` 0 on every material. Later batches add their own test and
table and reuse `tango_models::check`.

## Rebuilding the models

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

It rebuilds the `TangoHome` scene, exports the nine GLB files with
`bpy.ops.export_scene.gltf(export_format="GLB", export_yup=True)`, renders
`home.png` and writes the scene to `assets/blend/home.blend`.
