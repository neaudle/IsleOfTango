# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Export a scene to GLB: its meshes, collision boxes and markers, not its previews.
import bpy

def export(scene_name, path, keep=lambda o: True):
    sc = bpy.data.scenes[scene_name]
    layer = sc.view_layers[0]
    n = 0
    for o in sc.objects:
        take = o.type in ("MESH", "EMPTY") and ".preview" not in o.name and keep(o)
        if take:
            o.hide_viewport = False
            o.hide_set(False, view_layer=layer)
            n += 1
        o.select_set(take, view_layer=layer)
    with bpy.context.temp_override(scene=sc, view_layer=layer):
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, use_active_scene=True, export_yup=True,
            export_apply=True, export_normals=True, export_materials="EXPORT", export_cameras=False, export_lights=False,
            export_texcoords=False, export_extras=False)
    print("exported", n, "to", path)
