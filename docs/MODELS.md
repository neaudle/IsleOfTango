# Using Blender models in Tango

## Try a replacement without compiling

1. Import [gull.glb](../crates/tango_game/assets/models/gull.glb) into an empty Blender scene. The rear panel fits between the rover's lamps. It measures 218 × 66 mm across the face. Its mounting point is the world origin, with Blender −Y pointing out of the back of the rover and Z up.
2. Change the sun's material or reshape the gull. Select all the panel parts. Export **glTF 2.0** as **glTF Binary (.glb)** with **Selected Objects**, **+Y Up**, materials and normals. Apply modifiers on export. Keep the scale at one metre per Blender unit. Save as `target/preview/gull.glb` in the workspace.
3. After [building once](../HOWTORUN.md), run from the workspace root.

```sh
TANGO_MODELS=target/preview ./target/debug/tango_game 42 --capture-harbor --windowless-capture panel
```

Open `target/harbor.png`. For a drive, omit everything after `tango_game`, then take the wheel. Re-export and relaunch to see another revision. The directory can contain just the models being replaced. Unset the variable to use the shipped art. A broken export may leave the part invisible. Check the game log and make sure the first scene contains the intended meshes.

## Ship a model

The example uses a self-contained GLB with packed textures, no cameras or lights, simple Principled BSDF materials and baked procedural textures. Independently moving pieces can be separate files. The file's world origin becomes its pivot in Tango. Blender +X, +Y and +Z map to game +X, −Z and +Y.

Put the file under [assets/models](../crates/tango_game/assets/models), record its origin and license in [asset credits](../crates/tango_game/assets/LICENSES.md) and attach it to the entity that controls its motion and visibility. For example, with a parent entity named `chassis` and a local offset in metres,

```rust
commands.spawn((
    crate::models::model!("gull.glb"),
    Transform::from_translation(offset),
    ChildOf(chassis),
));
```

The [loader](../crates/tango_game/src/parts/models.rs) embeds referenced files in the executable and instances scene zero below each attachment. The [rover](../crates/tango_game/src/parts/rover_view/body.rs) combines the panel with generated geometry this way. Collision, attachment points and behaviour are simulation data; the GLB provides the visual model. The preview can be used to check the fit. Rebuild to include the final file and verify with the preview override off.

## Edit Chompy and his hats

Open [chompy.glb](../crates/tango_game/assets/models/chompy.glb). He is posed looking ahead so you can see how he goes together. Work in Edit Mode: Tango takes each object's mesh about its own origin, and ignores where the object stands. Keep the names `Base`, `Yoke`, `Boom`, `Sleeve1` to `Sleeve6`, `Skull`, `Rail`, `UpperJaw` and `LowerJaw`.

- In a jaw's own axes the teeth meet at X 0, its nose points towards −Z and the upper jaw is on +X. Hats sit on the brow, at X 44 mm and Z 62 mm.
- A sleeve's front edge is at its origin and it runs back 144 mm towards −Y. `Rail` is a metre long and gets squeezed to fit.

`hard-hat.glb`, `sombrero.glb`, `sou-wester.glb`, `captains-cap.glb` and `duck.glb` are one object each, upright with the front towards Blender +Y and centred on the physical size in [cargo kinds](../crates/tango_core/src/cargo/kinds). Chompy's height on each is in `worn` in [fittings.rs](../crates/tango_game/src/parts/rover_view/fittings.rs).

Export with normals. Only the base colour of each material is used. In the [playtester](PLAYTEST.md#typed-commands), try `fit sombrero` and `watch rover 2.2 60`.

## Edit a house

Saltgrass's board gables and garrison huts are [house-gable.glb](../crates/tango_game/assets/models/house-gable.glb) and [house-quonset.glb](../crates/tango_game/assets/models/house-quonset.glb), each a whole house inside and out. The store on the Quay is [house-store.glb](../crates/tango_game/assets/models/house-store.glb), built the same way by `store.py`: a shop and a back room under a flat that is not fitted out, with only the shop door hung. Its counter, shelves, chiller, window stands, storeroom and the goods set out on its stoop are built in, by `fittings.py`; the stock is only to look at. `Stand.Counter` is where a shopkeeper would stand. The store's plot has a boardwalk across its front (`STOOP` in [plots.rs](../crates/tango_core/src/world/plots.rs)). Import one into an empty scene. The floor is at Z 0 and the front door faces Blender −Y. The footprint can sit anywhere about the origin: Tango centres it on the lot. Built for villagers, the doors are 1.1 × 2.4 m and the rooms 3 m high.

The same file says what is solid, so what you move is where the rover stops. The [importer](../crates/house_import/src/main.rs) reads these markers from the scene root. Apply rotation to collision boxes and floors before export.

- Boxes named `Solid.*` are walls where the name starts with `Wall`, `End`, `Entry` or `Knee`, and furniture otherwise. One that starts more than 0.3 m up, or a box named `Vault.*`, is overhead (the loft, the roof, a lintel) and can be gone under. Keep each an unrotated box.
- `Floor.*` boxes are the floor, with their tops at Z 0. The room's is `Floor.Main` and the entry's `Floor.Entry`.
- `Door.Outer` and `Door.Inner` are empties on the hinges. [house-door.glb](../crates/tango_game/assets/models/house-door.glb) hangs there, along +X from its hinge, and swings in for whoever comes up to it.
- `Stand.*` empties are where somebody at home can stand and work, facing along the empty's +Y.
- `Pane.*` empties, scaled to the glass, are the windows. `Flue` is the top of the stovepipe, where the smoke comes out.
- `Prop.*` empties are where furniture goes, turned the way it stands. `Prop.Sofa|Settle` is a sofa in some houses and a settle in others. `none` among the names leaves the spot empty in some houses. Each house picks its own, the same every time.

What is built in stays in the house: walls, roof, loft and stair, stove, counter and sink, shelves, curtains and the entry's coats and boots. Anything that can differ between houses is its own file, `prop-NAME.glb` in [models](../crates/tango_game/assets/models/), for `Prop.Name`. A prop stands on the floor under its middle at the origin, or hangs on its wall there. Its back is towards Blender +Y and you use it from −Y. It has its own `Solid.*` boxes. `Sit.*` and `Lie.*` empties on it face the way the sitter looks, and a `Sit.*` is on the seat at its height. Anything raised, such as the loft's bed, can be gone under.

Housemates take a seat, then somewhere to stand, then another seat, and so on. Nobody lies down yet. For every way a house can be furnished, the tests check that furniture stands on the floor clear of the walls and of each other, that a stand is clear of the furniture, and that every seat has room for knees.

Each house paints its own `Paint`, `Trim`, `Tin`, `Door`, `Stencil` and `Skirting` materials, and the `Sofa` and `Quilt` fabrics of its furniture. `Glass` and `Lamp` light up in the evening while somebody is in. Blender's `.001` suffixes are fine.

The houses and props are built by the scripts in [tools/blender/houses](../tools/blender/houses/): `gable.py`, `quonset.py`, `store.py` with `fittings.py`, and `props.py`, with the helpers in `houselib.py`. The importer discovers lowercase `prop-NAME.glb` exports automatically. Reference them with `Prop.Name` in the building. Register a new building once in [houses.rs](../crates/houses.rs), then place it on a lot. Rebuild everything with `blender --background --python tools/blender/houses/build.py`, or add `-- target/preview` to try the result first. Open `build.py` in Blender's Text Editor and run it there to keep the scenes, with the first of each spot's furniture shown in the houses.

The default Blender build runs the importer after export. For manual exports into the game models folder, run `cargo run --locked -p house_import -- update`. Commit the changed `.layout.ron` files and generated `props.rs` with the models. Only changed outputs are rewritten. Use `cargo run --locked -p house_import -- verify` to check for stale outputs without writing them. Core tests use these layouts without loading any GLBs.

`TANGO_MODELS` previews only the look. The walls and floors are built into the simulation, so rebuild to walk and drive into an edited house, then run `cargo test -p tango_core homes`. Try `at 2585.6 2492 0`, `cam chase` and `keys W 3.5` in the [playtester](PLAYTEST.md#typed-commands) to drive into Line House, and `watch NAME` for whoever is at home.

## Edit a head

Each kind of resident has `head-KIND.glb` and `head-KIND-young.glb` in [models](../crates/tango_game/assets/models/), for `dragon`, `canine`, `bear`, `hare` and `fish`. Blender +Y faces the nose, +Z points up and one unit is half a head width. Keep the five object names.

- `Skull` holds the upper head with its teeth, nose, cheek tufts and horns. Hair, hats and ears fit a cranium of radius 1 centred at (0, −0.14, 0.15), so reshape the face in front of it freely.
- `Jaw` turns about its own origin. Leave the back of it tucked inside the cheek so no gap opens.
- `Fang` appears on residents who show one tooth.
- `Eye` is the patch the right eye is drawn on, and Tango mirrors it. `Mouth` carries the lip line. After moving a feature, move its patch to lie just clear of the skin, and leave the UVs alone.

Tango colours each material by name. `Coat` also reads three colour attributes, in this order. Blender may rename them on import.

| Attribute | Red | Green | Blue |
|---|---|---|---|
| 1 | Pale fur | Mask | Blaze |
| 2 | Stripes | Spots | Blush |
| 3 | Gills | | |

Paint in Vertex Paint mode to move a marking. A resident uses the one marking they have. Export as for the ear below, with UVs and **all** vertex colours included, even where a material does not use them. Preview with the original filename. Try `watch Marit 2.2 30`, then `goal Pim` and `strip Pim 14 2 20` for an open mouth.

## Edit hair

Import `hair-sweep.glb`, `hair-shag.glb`, `hair-long.glb`, `hair-crest.glb` or `hair-bare.glb` alongside a head for fit. Each cut is one mesh. In Edit Mode hover over a lock and press L to select it. Keep the object origin at the head origin. Export just the hair with normals, material and **all vertex colours**. Blender may call the two attributes Color and Color.001. Their channels use linear values in the following order.

| Attribute | Red | Green | Blue |
|---|---|---|---|
| Dye | Shade to base colour | Highlight strength | Distance from root (0) to tip (1) |
| Swing | Fringe (1) or back (0) | Freedom to swing | Left (0) to right (1) |

Keep Swing constant along each lock. Tango anchors roots, presses hair under hats and mirrors the parting for some villagers. Try `strip Maro 10 1.8 30` for the shag and `strip Sorrel 10 2 80` for long hair.

## Edit an animated ear

Import one ear from [models](../crates/tango_game/assets/models/) into a clean Blender scene. Choose `canine-ear.glb`, `dragon-ear.glb`, `hare-ear.glb` or `bear-ear.glb`. Edit the single mesh in Edit Mode. The origin is the ear root. Blender +X points outwards, +Y faces the nose and +Z points to the tip. One unit is half a head width. Leave some geometry below the pivot to meet the scalp and several loops through the middle for bending. Tango mirrors the other ear and fits both to the head and hat.

Keep the material names. Tango fills `Coat` with the villager’s fur colour, `Tip` with dark fur, `Bowl` with warm skin and `Down` with pale fur. The dragon, hare and bear also use `Hollow` for the deeper fold and `Rim` for the light edge. The [character importer](../crates/tango_game/src/parts/faces/authored.rs) reads indexed triangles, normals and material names directly from the mesh. Apply object transforms before export. Scene transforms, textures and armatures are ignored.

Use the GLB settings above and save under the original name in `target/preview/`. Launch with `TANGO_MODELS=target/preview` and look for the corresponding villagers outdoors. In [the playtester](PLAYTEST.md#typed-commands), try `watch Marit 2.3 15` for a folded ear or `strip Pim 7 3.1 45` for a beanie in motion. Try `strip Yrsa 8 2 35` for dragon ears, Inga for a hare or Ibuki for a bear. If the resident is indoors, pick another from the people report. Relaunch after each export.

## Edit the outboard

Import the four GLBs from [models](../crates/tango_game/assets/models/) separately. To assemble them in Blender with the motor lying on its back, set these object locations in metres.

| File | X | Y | Z |
|---|---:|---:|---:|
| outboard.glb | 0 | 0 | 0 |
| clamps.glb | 0 | 0.200 | 0 |
| tiller.glb | 0.043 | 0.301 | 0.090 |
| propeller.glb | 0 | −0.420 | −0.125 |

The clamps and tiller hinge around Blender X. The screw spins around Z. Keep the origins in place as you edit. **Clear the assembly locations before exporting** each selected part to its own GLB. Tango supplies those offsets in [the engine view](../crates/tango_game/src/parts/things/kinds/engine.rs).

In the [playtester](PLAYTEST.md#typed-commands), try `watch eskils-engine 1.4 90` to check the loose motor. Then use `boat over` and `watch eskils-engine 1.7 -80` to see it tipped up on the stern before launch.

## Edit supper

Import each [model](../crates/tango_game/assets/models/) separately and use the GLB settings above. The cookpot uses metres. The hand-held dishes scale with the diner, so one Blender unit is one resident height.

- Keep the foot of `cookpot.glb` at Z −0.120 and the middle of its grip near Z 0.10. The stew rises from −0.095 to 0.035.
- `bowl.glb` rests on the palm at the origin, with the rim at Z 0.034. `spoon.glb` pivots in the other palm and extends towards −Y. To check the fit, place `spoonful.glb` at Y −0.100 and reset its location before exporting.
- `stew.glb` serves both pot and bowl. Keep the surface at Z 0 with radius 0.140. If changing the inner wall profiles, adjust the fill widths in [cookpot.rs](../crates/tango_game/src/parts/things/kinds/cookpot.rs) and [bowl.rs](../crates/tango_game/src/parts/people_view/bowl.rs).

Use the [outdoor supper playtest](PLAYTEST.md#typed-commands) and try `watch cookpot 0.78 65` once the pot reaches the table.

## Edit a folding umbrella

Import [umbrella.glb](../crates/tango_game/assets/models/umbrella.glb) into an empty Blender scene. Set **Furled** to zero on both the cloth and the frame to see the open umbrella. The crown sits at Z 0.38 m, the open tips at radius 0.62 m and the crook reaches Z −0.64 m. Keep the shaft along Z through the origin.

Edit the relative shape keys in Edit Mode. Check each pose with just that key at one on both objects. **Opening** is halfway up, **Inverted** is wind damage and **Furled** must fit inside a 55 mm radius along the shaft. Reset to Furled before exporting. Enable **Shape Keys** and **Shape Key Normals**, with **Apply Modifiers** off. Material names starting with `Wax ` fade when the cloth blocks the driver's view.
Keep `Wax Tangerine`, `Wax Cream` and `Wax Patch` for the two panel colours and the repair. Villagers reuse the model with their own dyes on those three materials.

In the [playtester](PLAYTEST.md#typed-commands), use `cam chase`, `bring umbrella-rover`, `watch umbrella-rover 1.6 80`, then `keys CLICK 0.2 SPACE 2` to fetch it. Repeat the keys to open it and use `watch umbrella-rover 2 80` to see the canopy. Use `watch off` before driving.

For another deforming prop, see [umbrella.rs](../crates/tango_game/src/parts/things/kinds/umbrella.rs). Mark its morph nodes when the scene loads and call `models::shape_keys` with the names and values to change. Key order can differ between parts.

## Edit a canine tail

Try [curl-tail.glb](../crates/tango_game/assets/models/curl-tail.glb) for Maro’s short brush or [plume-tail.glb](../crates/tango_game/assets/models/plume-tail.glb) for Pim’s long one. The root sits at the origin and the last joint ends at Blender Y = −5. Keep loops along the length so it can curl. The tip past the joint swings with it.

Export one mesh with normals and all vertex colours. On the first colour attribute red gives pale fur, green mixes in the paw colour and blue shades the roots of the locks. Check the curl while moving with `strip Maro 8 4 115` and the sweep at speed with `strip Pim 6 3 90`.

## Edit fish fins

Use the ear export settings for `paddle-fin.glb` (Pia and Odde) and `swift-fin.glb` (Kit and Faro). The cheek fin grows along Blender +Z and bends like an ear. Edit `fish-crest.glb` in place over the fish skull. Keep the material names. `Root` takes the body colour, `Web` the lighter membrane, `Ray` and `Edge` the dark ribs and outline, `Flash` the facial marking and `Pearl` the light spots. Check the hair clearance with `strip Pia 8 1.4 35` and the crest from the side with `watch Kit 1.4 80`.

## Edit a fish tail

Import [paddle-tail.glb](../crates/tango_game/assets/models/paddle-tail.glb) for the short tail or [swift-tail.glb](../crates/tango_game/assets/models/swift-tail.glb) for the long one. Use the same single-mesh export settings as the canine ear. Keep the root inside the seat at the origin. In Blender the tail runs along −Y, with Z up. The last joint ends at Y = −6 or −8 respectively. Keep several loops along the length for bending. The fan beyond that moves with the last bone. Ground clearance assumes a fan extending about 2 units above and below its centre.

Keep the material names to use the resident’s colours. Back takes spots or stripes, Belly the pale underside, Ribbon the face marking, Ink the paw colour. Ray and Foam mix in increasing amounts of the belly colour. Preview with the original filename in the override directory. Try `strip Kit 8 4 90` and `strip Odde 8 5 90` in the playtester.

## Edit the spring leg

The leg is four GLBs in [models](../crates/tango_game/assets/models/): `spring-leg.glb` (barrel), `spring-leg-coil.glb`, `spring-leg-slide.glb` (rod) and `spring-leg-foot.glb`. Each has plain material colours and no textures, and lies with its foot towards Blender −Y. Set the coil at Y 0.085 to assemble them, and clear that before exporting. The sole is at Y −0.2. Tango stretches the coil along Y and slides the rod and foot by up to 0.34 m, so leave enough rod inside the barrel. In the [playtester](PLAYTEST.md#typed-commands), try `watch leg-a 0.8 60`.

## Edit rigid cargo

Import one GLB at a time. Keep the centre at the origin and the long axis along Blender Y. Leave the colour attribute active and export **Vertex Colors → Active**. Use the preview directory above with the original filename.

| File | Physical size in metres (Blender X × Y × Z) | Playtester view |
|---|---|---|
| football.glb | 0.22 diameter | `watch saltgrass-ball 0.65 60` |
| sandbag.glb | 0.26 × 0.40 × 0.14 | `watch sandbag-b 0.85 65` |
| timber.glb | 0.28 × 1.80 × 0.06 | `watch timber-b 2 65` |

Give timber both a front and a back. Different boards show different faces and ends. For another single rigid model, copy [ball.rs](../crates/tango_game/src/parts/things/kinds/ball.rs) into the corresponding cargo view and change the filename.

## Edit a paint tin or picking basket

Import `paint-tin.glb` or `basket.glb` separately. Keep the shell centred at the origin with Blender Z up. The tin stands 170 mm high. The basket rim is 95 mm above its centre, with the hoop above that.

Keep the movable surface as a separate object named `Contents`, with transforms applied and its origin at zero. Tango moves it according to the weight inside. To preview full, move the paint to Z 67 mm or the berries to Z 95 mm. **Reset the location before exporting**. Keep the material name `Tint` on the handle wrap or on the paint, including the drips and whale. Each instance gets its own colour in the game.

Try `watch paint-pink 0.5 15` in the [playtester](PLAYTEST.md#typed-commands). For the basket, follow Hedda on a berry trip using the instructions there.

## Edit the rover's cargo bed

Import [flatbed.glb](../crates/tango_game/assets/models/flatbed.glb), [rear-deck.glb](../crates/tango_game/assets/models/rear-deck.glb), [open-platform.glb](../crates/tango_game/assets/models/open-platform.glb) or [ladder-frame.glb](../crates/tango_game/assets/models/ladder-frame.glb). Work in Edit Mode with +Y towards the nose. Keep all object origins at zero and export normals and material base colours.

| Model | Length | Board surface (Blender Z) | Rail top |
|---|---|---|---|
| Flatbed | 590 mm | −15 mm | 45 mm |
| Rear deck | 460 mm | −15 mm | 45 mm |
| Open platform | 460 mm | 10 mm | None |

Keep the side rails on `Deck`. The rails are 16 mm thick across a 400 mm wide bed. `Front` and `Rear` stand across the ends. Tango leaves them off where two beds meet. The 460 mm ladder frame has a `Frame` mesh and shows `Stubs` only when loose. The open platform is one mesh.

In the [playtester](PLAYTEST.md#typed-commands), try `watch rover 2 55`, then `fit ladder-frame` and `fit rear-deck` to check the join and `unfit flatbed` to see the front rail on the extension.

## Edit a wheel

Open `wheel-road.glb`, `wheel-bush.glb`, `wheel-paddle.glb` or `wheel-swivel.glb` from [models](../crates/tango_game/assets/models/). The axle runs along Blender X with the cap facing +X. Keep the axle centre at the origin, tread radius 1 and sidewalls at X ±0.5. The game scales the same mesh to the dimensions of the loose part, rover or trailer and turns the cap outwards.

Export unparented meshes with flat material base colours. Tango computes face normals and uses the triangles for workshop picking. Preview with `TANGO_MODELS` as above and relaunch after editing. In the [playtest mailbox](PLAYTEST.md#mailbox), use `outfit BushWheel` to try the big tyres or `fit swivel-a` for a steering hub.

## Edit a rover powertrain

Import `runabout.glb` in metres. The opening between the rails and crossmembers takes a 240 × 250 × 160 mm module. Place the origin of `motor-stock.glb`, `motor-rally.glb` or `motor-clockwork.glb` at Blender (0, 0, −0.010) for a fit check. Both large faces need to be grabbable. Check that the module slides straight through the opening along Z in either direction.

Import `motor-key.glb` at the same position as the clockwork case. The key spins about Blender Z inside the underside bezel. Return each origin to zero before exporting each file separately with normals, unparented meshes and material base colours. The workshop picks the same surfaces the game draws.

Use `fit wind-up-motor`, `cam chase` and `keys S 3` in the [playtester](PLAYTEST.md#typed-commands) to wind the spring. Try `fit rally-motor` or `watch stock-motor 0.6 30` after the swap.

## Sheep and dry stone walls

The `sheep-*.glb` files are one grown sheep in pieces, in metres. `sheep-body.glb` and `sheep-wool.glb` stand on the ground at the origin with the nose towards Blender +Y. The others turn about their own origins: the neck runs along +Y from the shoulders, the head along +Y from the nape, a leg hangs down from the hip and the bell hangs from its loop. To assemble a standing one, put the neck and its wool at (0, 0.25, 0.52) turned 49° up about X, and the legs at X ±0.105, Y 0.21 and −0.24, Z 0.295. Tango shrinks the two wool files after shearing and lets them grow back. Lambs are the same model at half the size with a bigger head.

`drystone-a.glb` and `drystone-b.glb` are 1.7 m lengths of wall along Blender Y, with the ground at Z 0 and the footing down to −0.4. Export the active vertex colours. In the [playtester](PLAYTEST.md#typed-commands), try `watch sheep 6` and `cinema sheep`.

## Edit the trailer and hitch

Import [trailer.glb](../crates/tango_game/assets/models/trailer.glb) in metres. Blender +Y faces the rover. Keep the deck at Z 0.085 and the rail tops at Z 0.235. The lamp lenses sit at X ±0.172, Y −0.369, Z 0.008 and −0.018. The game adds the lights, suspension, wheels and cable.

For a fit check, slide `drawbar.glb` from (0, 0.31, −0.14) to (0, 0.68, −0.14). Its origin is the ball centre. Put `towball.glb` 80 mm ahead of that point and 115 mm above it. Return each model to the origin before exporting each file separately with unparented meshes, material base colours and normals. Try `trailer empty`, `cam chase` and `keys W 2` in the [playtester](PLAYTEST.md#typed-commands).

## Edit the floats and pulsejets

Import [float.glb](../crates/tango_game/assets/models/float.glb) in metres. Keep the ends at Blender Y ±0.34 and the straps at Y ±0.052. The valve faces up.

Import [pulsejet.glb](../crates/tango_game/assets/models/pulsejet.glb) and [pulsejet-exhaust.glb](../crates/tango_game/assets/models/pulsejet-exhaust.glb) together at the origin. The intake faces +Y. The two shells meet at Y 0.138 with a 53 mm radius. The raised mounts land at Y 0.268 and 0.174. Keep the nozzle centred at Y −0.4 so the flame comes out of the mouth.

Export each file separately with unparented meshes and Principled BSDF base colours. Only the exhaust glows with heat. In the [playtester](PLAYTEST.md#typed-commands), try `fit float-a left`, `fit float-b right`, `fit jet-a tail`, then `watch rover 2 55`. Use `cam chase` and `keys W SHIFT 2` to fire it.

## Edit the runabout body

Import [runabout.glb](../crates/tango_game/assets/models/runabout.glb) in metres. Blender +Y faces forward. The frame is 400 mm wide and 720 mm long. Keep these points aligned when reshaping it. Coordinates below are Blender millimetres.

| Fitting | X | Y | Z |
| --- | ---: | ---: | ---: |
| Chompy socket centres | −140, 0, 140 | 300 | 110 |
| Driver camera | 162 | 423 | 65 |
| Headlamp discs, radius 33 | ±122 | 379 | 8 |
| Bottom of bumper loop | ±166 | 354 | −125 |

Place [tail-lamps.glb](../crates/tango_game/assets/models/tail-lamps.glb) at Y −360 mm to check the fit. Its origin travels with the last frame. The brake and reverse lights sit at local X ±148 mm, Y −9 mm and Z 18 and −8 mm respectively. Reset the offset before exporting it separately.

Export unparented meshes with normals and Principled BSDF base colours. Tango supplies the illuminated surfaces, wheel arches, removable steps and suspension. Preview both files with `TANGO_MODELS` above. Try `watch rover 1.3 25` and `outfit LadderFrame` in the [playtester](PLAYTEST.md#typed-commands).
