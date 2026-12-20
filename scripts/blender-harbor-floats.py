"""Original harbor floats for Isle of Tango, authored/exported with Blender MCP.

Set OUT in BlenderMCP or run blender -b -P scripts/blender-harbor-floats.py -- OUT.
The origin is the calm waterline. Surface flotation, roll and yaw are in Preview.
"""
import math
from pathlib import Path
import sys
import bpy


def export_floats(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("The active Blender scene is in edit mode.")
    out.mkdir(parents=True, exist_ok=True)
    prior = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    export = bpy.data.collections.new("Tango temporary harbor float export")
    bpy.context.scene.collection.children.link(export)
    materials, meshes = [], []

    def paint(name, color, metallic=0.):
        mat = bpy.data.materials.new(name)
        materials.append(mat)
        mat.diffuse_color = (*color, 1.)
        mat.use_nodes = True
        pbr = mat.node_tree.nodes.get("Principled BSDF")
        pbr.inputs["Base Color"].default_value = mat.diffuse_color
        pbr.inputs["Roughness"].default_value = 0.80
        pbr.inputs["Metallic"].default_value = metallic
        return mat

    try:
        for obj in prior:
            obj.select_set(False)
        cream = paint("Worn pale reflective collar", (0.85, 0.79, 0.61))
        rubber = paint("Dark rubber rub strip", (0.064, 0.074, 0.070))
        galvanized = paint("Dull galvanized eye", (0.39, 0.44, 0.43), 0.2)

        for label, rgb in (("orange", (0.80, 0.125, 0.028)), ("ochre", (0.79, 0.51, 0.063))):
            body = paint(label, rgb)
            n = 12
            rings = [
                (-.33, .13), (-.26, .34), (-.10, .48), (-.02, .52),
                (.09, .52), (.16, .47), (.32, .45), (.39, .43),
                (.63, .39), (.83, .28), (.98, .18), (1.04, .13)
            ]
            v, f, mids = [], [], []
            for z, r in rings:
                for i in range(n):
                    theta = math.tau * i / n
                    v.append((r * math.cos(theta), r * math.sin(theta), z))
            for k in range(len(rings)-1):
                for i in range(n):
                    j = (i + 1) % n
                    f.append((k*n+i, k*n+j, (k+1)*n+j, (k+1)*n+i))
                    mids.append(2 if k in (2,3,4) else 1 if k in (6,7) else 0)
            f += [tuple(reversed(range(n))), tuple(range((len(rings)-1)*n,len(rings)*n))]
            mids += [2,3]
            # A chunky closed lifting eye (vertical ring). It stays legible in
            # a harbor shot and doesn't depend on a texture or alpha blend.
            base = len(v)
            major, minor = 10, 6
            for i in range(major):
                a = math.tau*i/major
                for j in range(minor):
                    b = math.tau*j/minor
                    r = .17+.042*math.cos(b)
                    v.append((r*math.cos(a), -.042*math.sin(b), 1.17+r*math.sin(a)))
            for i in range(major):
                for j in range(minor):
                    ni, nj = (i+1)%major, (j+1)%minor
                    f.append((base+i*minor+j, base+ni*minor+j, base+ni*minor+nj, base+i*minor+nj))
                    mids.append(3)
            name = f"harbor_mooring_float_{label}"
            mesh = bpy.data.meshes.new(name)
            meshes.append(mesh)
            mesh.from_pydata(v, [], f)
            mesh.update()
            obj = bpy.data.objects.new(name, mesh)
            export.objects.link(obj)
            for mat in (body, cream, rubber, galvanized):
                mesh.materials.append(mat)
            for face, mid in zip(mesh.polygons,mids):
                face.material_index = mid
            obj.select_set(True)
            bpy.context.view_layer.objects.active = obj
            if "FINISHED" not in bpy.ops.export_scene.gltf(
                filepath=str(out/(name+".glb")), export_format="GLB",
                use_selection=True, use_active_scene=True, export_yup=True
            ):
                raise RuntimeError(f"Export failed for {name}")
            bpy.data.objects.remove(obj, do_unlink=True)
    finally:
        for obj in list(export.objects):
            bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.collections.remove(export)
        for mesh in meshes:
            bpy.data.meshes.remove(mesh)
        for mat in materials:
            bpy.data.materials.remove(mat)
        for obj in prior:
            obj.select_set(True)
        bpy.context.view_layer.objects.active=active


export_floats(Path(globals()["OUT"] if "OUT" in globals() else sys.argv[sys.argv.index("--")+1]))

