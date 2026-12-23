# Shop stall models

| GLB | Size (m, w × h × d) | Triangles | What it shows |
| --- | --- | --- | --- |
| `stall_crate_empty.glb` | 0.62 × 0.30 × 0.64 | 208 | A worn, open-top slatted produce crate, emptied for the day |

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
