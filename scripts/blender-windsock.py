"""Build Tango's original articulated Kittiwake windsock in Blender.

Run from BlenderMCP with OUT set to the target directory, or use:
blender -b --factory-startup -P scripts/blender-windsock.py -- OUTPUT_DIRECTORY

Three separately exported sleeves share +X as downstream and pivot about the
upwind seam. Preview supplies the wind motion; exports contain no baked loop.
"""
import math
from pathlib import Path
import sys

import bpy


def make_sleeves(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    out.mkdir(parents=True, exist_ok=True)
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango windsock export")
    bpy.context.scene.collection.children.link(collection)
    meshes, materials = [], []

    def paint(name, rgb):
        material = bpy.data.materials.new(name)
        materials.append(material)
        material.diffuse_color = (*rgb, 1.0)
        material.use_nodes = True
        bsdf = material.node_tree.nodes.get("Principled BSDF")
        bsdf.inputs["Base Color"].default_value = material.diffuse_color
        bsdf.inputs["Roughness"].default_value = 0.96
        bsdf.inputs["Metallic"].default_value = 0
        return material

    def sleeve(index, cloth, hem, lining):
        a, b = ((0.54, 0.445), (0.446, 0.34), (0.342, 0.22))[index]
        # A rolled first/last edge, an inner wall, and three faceted cloth rings.
        # 5 cm overlap covers the hinge as the cloth bends.
        rings = [
            (-0.058, a), (-0.025, a + 0.016), (0.055, a),
            (0.48, (a + b) * 0.5 + 0.015), (0.96, b + 0.011),
            (1.02, b), (1.02, b - 0.031), (-0.058, a - 0.031),
        ]
        n = 12
        vertices = []
        for j, (x, radius) in enumerate(rings):
            for i in range(n):
                theta = math.tau * i / n
                fold = 1 + (0.045 if j in (2, 3, 4) else 0.012) * math.cos(3 * theta + j * 0.6)
                vertices.append((x, math.cos(theta) * radius * fold, math.sin(theta) * radius * fold))
        faces = []
        for j in range(len(rings)):
            k = (j + 1) % len(rings)
            for i in range(n):
                next_i = (i + 1) % n
                faces.append((j * n + i, j * n + next_i, k * n + next_i, k * n + i))
        name = f"kittiwake_windsock_{index + 1}"
        mesh = bpy.data.meshes.new(name)
        meshes.append(mesh)
        mesh.from_pydata(vertices, [], faces)
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        collection.objects.link(obj)
        for mat in (cloth, hem, lining):
            mesh.materials.append(mat)
        for face in mesh.polygons:
            j = face.index // n
            face.material_index = 2 if j == 6 else 1 if j in (0, 4, 5, 7) else 0
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        try:
            result = bpy.ops.export_scene.gltf(
                filepath=str(out / (name + ".glb")),
                export_format="GLB",
                export_yup=True,
                use_selection=True,
                use_active_scene=True,
                export_cameras=False,
                export_lights=False,
            )
            if "FINISHED" not in result:
                raise RuntimeError(f"Could not export {name}")
        finally:
            bpy.data.objects.remove(obj, do_unlink=True)

    try:
        red = paint("Sun-faded signal orange", (0.79, 0.114, 0.034))
        white = paint("Pale sailcloth", (0.92, 0.83, 0.63))
        seam = paint("Waxed terracotta stitching", (0.38, 0.068, 0.030))
        pale_seam = paint("Waxed pale stitching", (0.60, 0.47, 0.29))
        lining = paint("Fabric interior", (0.24, 0.074, 0.043))
        for obj in selected:
            obj.select_set(False)
        for index in range(3):
            sleeve(index, white if index == 1 else red, pale_seam if index == 1 else seam, lining)
    finally:
        for obj in list(collection.objects):
            bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.collections.remove(collection)
        for mesh in meshes:
            bpy.data.meshes.remove(mesh)
        for material in materials:
            bpy.data.materials.remove(material)
        for obj in selected:
            obj.select_set(True)
        bpy.context.view_layer.objects.active = active


make_sleeves(Path(globals()["OUT"] if "OUT" in globals() else sys.argv[sys.argv.index("--") + 1]))

