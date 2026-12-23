# Shop stall models

| GLB | Size (m, w × h × d) | Triangles | What it shows |
| --- | --- | --- | --- |
| `stall_crate_empty.glb` | 0.62 × 0.30 × 0.64 | 208 | A worn, open-top slatted produce crate, emptied for the day |
| `shutter_leaf.glb` | 0.60 × 1.90 × 0.06 | 196 | One weathered board-and-batten window shutter leaf, hinged on one side |

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-stall-crate.py`. No reference image, downloaded asset or
paid or AI generator was used. Regenerate it from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-stall-crate.py -- \
    crates/sim_preview/assets/models/tango/shop/stall_crate_empty.glb
```

Add a second path to save a preview render too.

**Scale and orientation.** The units are metres, and the file is Y-up like
all glTF files. The skids rest on y = 0, and the origin is the centre of the
footprint. The 0.62 m width runs along X and the 0.64 m depth along Z. That
matches the placeholder crate on the stall in `storefront.rs`: a 0.62 × 0.64
base whose sides reach 0.30 m. The front faces +Z. It carries a faded teal
grower's stencil, a cedar board fitted to replace one that split, a chalk tally
and mud splashed up from wet ground. Handholds are on both X ends, and a chip
in the back top board shows where the crate was dropped.

**Budget.** The crate is one mesh with nine matte materials and keeps the
250-triangle prop rule checked by `tango_models_shop` in `src/tango_models.rs`.
To stay under it, faces that rest against another board or face down are
never built. The handholds, paint and nail heads are flat marks on the board
faces.

This pass adds only the file and its contract check. Putting it on the stall is
up to the Game job that asked for it.

## Shutter leaf

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-shutter-leaf.py`. No reference image, downloaded asset or
paid or AI generator was used. Regenerate it from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-shutter-leaf.py -- \
    crates/sim_preview/assets/models/tango/shop/shutter_leaf.glb [shut.png [half-open.png]]
```

**Scale and orientation.** Metres, Y-up. The bottom of the leaf rests on
y = 0 and the origin is the centre of its footprint. The 0.60 m width runs
along X, the 1.90 m height along Y and the 0.06 m depth along Z, matching one
leaf of the cube placeholder pair in `storefront.rs` (`(width + 0.12) / 2 -
0.03` wide, 1.9 high, 0.06 deep). The battened, painted face looks out from
the wall along +Z, and the plain inner boards face −Z toward the window.

**Hinge.** The two strap hinges and their pintle barrels are on the +X edge.
The hinge pins lie on the vertical line x = +0.285, z = −0.012, so a leaf
swings open by rotating about Y around that line, with the free (−X) edge
moving toward +Z. For the left leaf of a pair, mirror it in X so its hinges
sit on the outer edge; check that the mirrored faces still render the right
way out. The Z-brace climbs from the hinge side at the bottom, as a real
brace must to hold the free edge up, and mirroring keeps that true.

**What it shows.** Five spruce boards in the shop's sun-faded teal, with the
middle board replaced in cedar and never painted to match. Three battens and
a Z-brace carry two tarred strap hinges that bleed rust onto the paint. The
middle batten is rubbed bare where the locking bar rests when the shop is
shut. The free edge has an iron pull and a hand-greyed patch where it is
opened every morning. Peeled patches, salt bloom and rot darkening sit along
the bottom, and five chalk ticks on the top batten count the storms it was
barred for.

**Budget.** One mesh, 196 triangles, eleven matte materials; it keeps the
250-triangle prop rule checked by `tango_models_shop`. This pass adds only
the file and its contract check. Swapping it in for the cube leaves is up to
the Game job that asked for it.
