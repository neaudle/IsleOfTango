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
