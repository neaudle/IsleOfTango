# Wash house models

| GLB | Size (m, w × h × d) | Triangles | What it shows |
| --- | --- | --- | --- |
| `coopered_tub.glb` | 2.59 × 1.18 × 1.67 | 814 | An oval coopered soaking tub with three iron hoops, filled to a visible waterline |

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-coopered-tub.py`. No reference image, downloaded asset or
paid or AI generator was used. No existing project model fitted. The nearest
was `home/wash_stand.glb`, a 1.0 m basin stand, which is far too small for
someone to stand in. Regenerate it from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-coopered-tub.py -- \
    crates/sim_preview/assets/models/tango/wash_house/coopered_tub.glb [front.png [top.png [end.png]]]
```

The optional paths save Cycles CPU preview renders, so they work without a GPU.

**Scale and orientation.** The units are metres, and the file is Y-up like
all glTF files. The skids rest on y = 0, and the origin is the centre of the
footprint. The 2.6 m length, grip ears included, runs along X and the 1.7 m
width along Z. That matches the block stand-in for `Item::Tub` in
`src/furniture.rs`: a 2.6 × 1.7 box with a 1.0 m rim and water at 0.78 m.
The tub keeps that rim (y = 1.0) and water line (y = 0.78), and only the two
grip ears at ±X rise to 1.18. The wash house places each tub with its front
toward the room's +Y (`put(Tub, tub, Vec2::Y)`), so it can be used at scale
1 with the same yaw as the stand-in. The front faces +Z, with the chalk
tally, the owner's brand and the drain bung.

**Clearance for the bather.** `occupancy.rs` stands the soaking resident on
the tub's centre point, facing the same way as the tub. Nothing is modelled
inside the staves except the opaque water surface at y = 0.78. The clear
oval measures about 2.43 × 1.52 m at the water and about 2.46 × 1.55 m at
the rim, so the figure's legs disappear into the water and nothing pokes
through the body.

**What it shows.** There are 32 oak staves in uneven weathered tones. The
back-left stave was replaced in cedar and has not darkened to match. A
darker wet band runs round the foot where the floor is sluiced each day.
Inside, above the water, a pale band of soap scum marks the waterline, and
the soaked wood above it is darker than the outside. The rim is rubbed pale.
Rust has run down from the three hoops in a few places. On the front, a
chalk tally counts this week's soaks, a small wing-shaped brand is burnt
into the wood, and a wooden bung plugs the drain at the bottom right. A red
bath cloth with a cream stripe is folded over the back rim to dry. The two
taller ear staves have hand holes for tipping the tub to drain it.

**Budget.** One mesh with 16 matte materials, and 814 triangles. It is a
room fixture, so `tango_models_wash_house` in `src/tango_models.rs` checks it
against a 900-triangle fixture budget instead of the 250-triangle prop rule.
Faces nobody sees are never built: the inner staves below the water, the
tub floor and the undersides of the skids.

This pass adds only the file and its contract check. Swapping it in for the
block stand-in is up to the Game job that asked for it.
