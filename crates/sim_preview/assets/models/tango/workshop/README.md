# Workshop models

| GLB | Size (m, w × h × d) | Triangles | What it shows |
| --- | --- | --- | --- |
| `needle_cove_net_frame.glb` | 3.50 × 2.50 × 0.70 | 1,783 (frame 275, net 1,508) | The Needle Cove boat shed's net-mending frame, with a torn net half mended in tarred twine |

`bench_vise.glb` and `stone_chisel.glb` are recorded in `src/tango_models.rs`
and the scripts that build them.

## Needle Cove net frame

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-net-frame.py`. No reference image, downloaded asset, or paid
or AI generator was used. No existing project model fitted: the only other net
frame is the cube stand-in drawn in `workbenches.rs`. Regenerate it from the
repo root:

```sh
blender -b --factory-startup -P scripts/blender-net-frame.py -- \
    crates/sim_preview/assets/models/tango/workshop/needle_cove_net_frame.glb \
    [front.png [three_quarter.png [frame_only.png]]]
```

**Scale and orientation.** The units are metres, and the file is Y-up like all
glTF files. The sole plates rest on y = 0, and the origin is the floor under
the middle of the frame. This matches the stand-in in `workbenches.rs`: posts
centred at x = ±1.6 (the 3.2 m frame), a 3.5 m head beam whose top is at
y = 2.5, and a foot rail at y = 0.35. The sole plates run 0.35 m to each side
along Z, so the frame stands free of the walls. The net hangs on the +Z face,
toward the mender, who stands at +Z (`STAND_Z`) and faces −Z. Place it at the
station with the same transform as the stand-in's root and no extra rotation.

**Two nodes.** Both are at the identity transform, so they share that origin:

- `net_frame` (mesh 0): the timber frame. It is always there, like the
  stand-in's `Role::Fixture` pieces.
- `net_frame_net` (mesh 1): the net being mended. Show it only while a repair
  is active, like the `Role::Handled` panel. Its head rope hangs from pegs at
  y ≈ 2.38, so a gentle sway should rotate it about X around that line
  (x = 0, y = 2.38, z = 0.11), not around the origin. Nothing in it reaches
  below y = 0.4, so it never cuts through the foot rail.

**What it shows.** Spruce posts and a head beam in the game's timber brown,
silvered on the end grain and darkened at the feet where the floor stays damp.
They are braced at the knees and under the beam, and through-bolted with
rust running from the bolts. Nine oak pegs carry the head rope, which sags
between them and holds four sun-faded orange floats. The green nylon mesh
bellies toward the mender. A lead line with seven sinkers runs along the
bottom. A torn hole right of centre is half mended: the lower part is new
black tarred twine, with a working end still hanging loose, and broken green
strands dangle into the open part. That is the repair `sim_core::workshop`
describes. An older patch lower left was done in greyer twine. On the left
post, the co-op's faded ochre band sits over seven knife tallies, one for each
net mended this season. On the right post, a spool of tarred twine hangs on a
nail above the wooden netting needle that gives the cove its name. Both posts
are darkened by hands at gripping height.

**Budget.** The cube stand-in is a fixture big enough to need more than the
250-triangle prop limit, so `tango_models_needle_cove_net_frame` in
`src/tango_models.rs` holds it to 2,000 triangles. That test also checks the
size, origin, matte materials, both named nodes and where the net sits. The
net cords are single flat quads with double-sided materials. All 18 materials
are matte.

This pass adds only the file and its contract check. Putting it in the Needle
Cove shed and toggling the net with the repair is up to the Game job that
asked for it.
