# Fungus object assets

Small, original models for objects already authored in simulation content. Each
file is one complete `Scene0`; no item is added to the simulation by this pack.
The generator uses Blender's Z-up scene, but exports glTF with Y-up. In the
exported asset, local `+Y` is up and the resting surface is about 1–2 mm above
the origin. Dimensions below are width × depth × height, measured after
re-importing the GLBs into Blender.

| Content ID | Item key | GLB | Approx. dimensions (m) | Intended visible detail |
| --- | --- | --- | --- | --- |
| 20006 | `carving-blank` | `carving-blank.glb` | 0.164 × 0.0496 × 0.0472 | Knotted driftwood, faint guide marks |
| 20007 | `split-carving` | `carving-split.glb` | 0.164 × 0.0648 × 0.0365 | One broken prototype: both halves and the dark split are in the same scene |
| 20008 | `shallow-carving` | `carving-shallow.glb` | 0.155 × 0.060 × 0.0269 | Pale offcut with shallow, long-tail sea-creature relief |
| 0174 | `reading-spectacles` | `reading-spectacles.glb` | 0.1301 × 0.0494 × 0.0062 | Folded smoke-brown readers with warm lenses and small brass hinges |
| 0184 | `folding-umbrella` | `folding-umbrella.glb` | 0.2875 × 0.0265 × 0.0255 | Closed tide-green umbrella, stitched gores, keeper strap and hooked handle |
| — | active X mark | `table-game-x.glb` | 0.199 × 0.199 × 0.014 | One pair of low vermilion-lacquer cedar strokes, joined with a small sea-glass stud |
| — | active O mark | `table-game-o.glb` | 0.19 × 0.19 × 0.026 | One faceted, sea-glass-blue ring with three tiny cedar inlays |
| — | `bay-rope-crate` | `bay-rope-crate.glb` | 0.96 × 0.76 × 0.639 | Open working crate with tarred rope coils and a blue whipping splice |
| — | `bay-floats-crate` | `bay-floats-crate.glb` | 0.96 × 0.76 × 0.643 | Open working crate with lacquered orange/sea-glass net floats and lashings |
| — | `bay-fittings-crate` | `bay-fittings-crate.glb` | 0.96 × 0.76 × 0.639 | Open working crate with forged mooring rings, couplers and timber chocks |

Regenerate all models from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-fungus-objects.py -- \
    crates/sim_preview/assets/models/tango/fungus
```

The carving stages reflect the existing ordinary session sequence: a resident
roughs out a knotted blank; on a later day a deep cut splits that same item;
on a later session a separate shallow relief is made from spare wood. The
broken prototype is intentionally one scene because it remains one simulation
object. These models do not add any new events or authored inventory.

`table-game-x.glb` and `table-game-o.glb` are visual marks only: no board or
new game logic is included. The furniture already has an inlaid board; the
marker footprint matches the currently planned ~0.20 m cell pitch. If that
layout is rescaled, update `GAME_X_FOOTPRINT` and `GAME_O_OUTER_DIAMETER` in
the generator and regenerate.

The three bay crates are replacements for already-authored placed cargo
(`bay-rope-crate`, `bay-floats-crate`, `bay-fittings-crate`), not new scene
props. Their bounds match the current generic body (0.96 × 0.64 × 0.76 m in
Preview X/Y/Z, with Y up); cargo is visible inside the open crate. Each has a
`-wet.glb` companion with the same geometry and brine-darkened wood, for the
existing wet/dry state. Keep model choice tied to actual content kind and wet
state, never slot order or random assignment.
