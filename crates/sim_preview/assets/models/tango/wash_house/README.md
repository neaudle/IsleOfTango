# Wash house models

| GLB | Size (m, w × h × d) | Triangles | What it shows |
| --- | --- | --- | --- |
| `coopered_tub.glb` | 2.59 × 1.18 × 1.67 | 814 | An oval coopered soaking tub with three iron hoops, filled to a visible waterline |
| `waiting_settle.glb` | 3.41 × 1.40 × 0.81 | 590 | A high-backed oak settle by the door, where bathers wait their turn |
| `laundry_basin.glb` | 1.40 × 1.15 × 0.93 | 858 | A shallow zinc wash basin on an oak trestle, with a washboard, brush, soap and rinse pail |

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

`Piece::wash_house_scene` in `src/furniture.rs` draws it in place of the
block stand-in, whose blocks now only give the footprint.

## Waiting settle

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-waiting-settle.py`. No reference image, downloaded asset or
paid or AI generator was used. No existing project model fitted: the
workshop `bench_vise.glb` is a work bench, and no seat in the project has a
back or reaches 3.4 m. Regenerate it from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-waiting-settle.py -- \
    crates/sim_preview/assets/models/tango/wash_house/waiting_settle.glb [front.png [high.png [end.png [back.png]]]]
```

**Scale and orientation.** Metres, Y-up. The feet rest on y = 0 and the
origin is the centre of the footprint. The 3.4 m length runs along X and the
0.8 m depth along Z, the same as the block stand-in for `Item::Settle` in
`src/furniture.rs` (3.4 × 0.8 seat, back along local -Z). The seat top is at
0.46 m and the back rail at 1.40 m. The seat front faces +Z, so it can be used
at scale 1 with the same yaw as the stand-in (`put(Settle, wash_bench(size),
Vec2::NEG_Y)`). The 3.41 × 0.81 bounds include the 3 mm wet band round the
feet.

**Waiting places.** `occupancy.rs` puts two people at `wash_bench` plus
(±0.55, -0.2) in the room, which is x = ±0.55 and 0.2 m toward the front in
the model. The front seat planks are rubbed paler in two 0.44 m patches
centred on x = ±0.55, and nothing stands on the seat between x = -1.0 and
+1.0. The folded blanket sits at the +X end (x 1.08 to 1.54) and the clogs
are under the seat near x = -0.95, clear of both places.

**What it shows.** There are ten raked tongue-and-groove back boards in
uneven weathered oak. The seventh was replaced in paler pine. The arm caps
and top rail are rubbed pale by hands. A dark wet band runs round the
bracket feet, where the floor is sluiced like the tub's. A chalked tally of
five counts the queue at the left, and a small kittiwake is cut into the
back between the two places. Three turned pegs stand on the back, and a blue
towel with a cream stripe hangs on the right one to dry. A folded red rag
blanket is left on the far end for cold waits, and someone's wooden-soled
clogs have been kicked under the seat.

**Budget.** One mesh with 15 matte materials, and 590 triangles. It is
checked by `tango_models_wash_house` against the same 900-triangle fixture
budget as the tub.

`Piece::wash_house_scene` in `src/furniture.rs` draws it in place of the
block stand-in, whose blocks now only give the footprint.

## Laundry basin

**Source.** An original model, built from scratch in Blender 5.3 by
`scripts/blender-laundry-basin.py`. No reference image, downloaded asset or
paid or AI generator was used. No existing project model fitted. The
coopered tub is a 2.6 m bath for a whole person, and `home/wash_stand.glb`
is a 1.0 m washstand with a face bowl and jug, too small and too deep-sided
to scrub a coat in. Regenerate it from the repo root:

```sh
blender -b --factory-startup -P scripts/blender-laundry-basin.py -- \
    crates/sim_preview/assets/models/tango/wash_house/laundry_basin.glb [front.png [high.png [end.png [back.png]]]]
```

**Scale and orientation.** Metres, Y-up. The trestle feet rest on y = 0 and
the origin is the centre of the footprint. The 1.40 m length, end handles
included, runs along X. The 0.93 m depth runs along Z. The washboard top is
the highest point, at 1.15 m. The washer's side faces +Z, like the tub and
settle, so a piece placed with `Vec2::Y` faces the room. The basin's floor
rests at 0.62 m, the soapy water is at 0.80 m and the rolled rim is at 0.95 m,
about hip height. The pose `show_laundry` in `src/scene.rs` uses for a
garment being washed is 1.1 m up, so the garment sits just above the water,
between the washer and the board.

**Room for the washer.** The basin is shallow, with 0.18 m of water, so arms
reach the bottom without bending over a tall wall. The oval inside measures
about 1.09 × 0.76 m at the water. The washboard stands in the back third. Its
foot is about 0.26 m behind the centre and it leans 23° back onto the rear
rim, so the front of the water, from the front rim back to about 0.2 m behind
the centre and ±0.5 m across, is clear for the garment (0.55 m wide in the
pose). The stand has no front stretcher or apron below the rim rail, so the
washer can stand with their toes under the basin, about 0.35 m in front of the
front rim at z ≈ +0.46. The pale, rubbed middle of the front rail is where
hips lean.

**What it shows.** A galvanised zinc oval basin, its rolled rim rubbed paler.
A dented spot on the front right is patched with a dark smear of solder. A
pale soap-scum band sits above the waterline, and suds have drifted to the
back and the left end. Pressed handles at both ends are for tipping it out.
The washboard has a pine header with an owner's notch burnt in, and six zinc
ribs above the water. A scrubbing brush is laid across the right end of the
rim. The oak trestle has dark wet bands round its feet, where the floor is
sluiced, as under the tub and settle. A small wing is cut into its front
rail. Its back shelf has one newer pine board, a half-used bar of yellow
soap with a spare beside it, and a staved rinse pail with an iron hoop.

**Budget.** One mesh with 17 matte materials, and 858 triangles. It is
checked by `tango_models_wash_house` against the same 900-triangle fixture
budget as the tub. Faces nobody sees are never built, such as the inner wall
below the water.

**Not wired yet.** The receiving Game job places it at the laundry work
position and draws it in `Piece::wash_house_scene`. Nothing in the preview
loads it yet.
