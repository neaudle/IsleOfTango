"""Build Tango's original worn stone chisel (Reach workshop basalt cut).

Run from BlenderMCP with OUT set to the target directory, or use:
blender -b --factory-startup -P scripts/blender-stone-chisel.py -- OUTPUT_DIRECTORY

It writes workshop/stone_chisel.glb under OUTPUT_DIRECTORY. The chisel is
built from primitives only: an octagonal forged-steel bar with a mushroomed
striking head, a leather grip bound with tarred twine, and a flat edge honed
bright. 320 mm long, matching content/items/tools/0034-stone-chisel.toml.

Orientation in the exported glTF (Y up): the origin sits in the middle of the
leather grip, where the resident's fist closes (`Grip` socket in
src/hand_objects.rs). The cutting edge points +Z (to z = +0.22 m), the struck
head points -Z (to z = -0.10 m), the blade's width runs along X and its thin
side along Y, as in the placeholder the Preview draws today.
"""
import math
from pathlib import Path
import sys

import bmesh
import bpy

# Stations down the tool, glTF z in metres, with the ring's half-width (x)
# and half-thickness (y). Blender authoring axis: glTF z = -Blender y,
# glTF y = Blender z.
STEEL = [
    (-0.100, 0.007, 0.007),  # domed crown, struck flat
    (-0.097, 0.0145, 0.0145),
    (-0.091, 0.0185, 0.0180),  # mushroomed lip, burred by years of mallet blows
    (-0.084, 0.0125, 0.0125),
    (0.168, 0.0115, 0.0115),  # octagonal shank runs through the grip
    (0.190, 0.0150, 0.0075),  # the forged taper flattens and spreads
    (0.212, 0.0215, 0.0032),
    (0.220, 0.0230, 0.0008),  # the edge
]
GRIP = [(-0.074, 0.0150), (-0.040, 0.0165), (0.030, 0.0168), (0.068, 0.0152)]
BANDS = [(-0.078, -0.068), (0.062, 0.073)]
TWINE_R = 0.0170


def octagon(half_x, half_y, phase=math.pi / 8):
    return [
        (half_x * math.cos(phase + i * math.tau / 8), half_y * math.sin(phase + i * math.tau / 8))
        for i in range(8)
    ]


def loft(bm, stations, caps=True, jitter=None):
    rings = []
    for index, (z, hx, hy) in enumerate(stations):
        ring = []
        for k, (x, y) in enumerate(octagon(hx, hy)):
            j = jitter(index, k) if jitter else 1.0
            ring.append(bm.verts.new((x * j, -z, y * j)))
        rings.append(ring)
    sides = []
    for a, b in zip(rings, rings[1:]):
        row = []
        for k in range(8):
            # Wind outward: from the struck end toward the edge.
            row.append(bm.faces.new((a[k], a[(k + 1) % 8], b[(k + 1) % 8], b[k])))
        sides.append(row)
    ends = []
    if caps:
        ends.append(bm.faces.new(list(reversed(rings[0]))))
        ends.append(bm.faces.new(rings[-1]))
    return rings, sides, ends


def paint(name, rgb, roughness):
    material = bpy.data.materials.new(name)
    material.diffuse_color = (*rgb, 1.0)
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = material.diffuse_color
    bsdf.inputs["Roughness"].default_value = roughness
    # Project convention: props stay non-metallic so the flat Preview light
    # reads them by colour (tango_models checks metallicFactor == 0).
    bsdf.inputs["Metallic"].default_value = 0.0
    return material


def build(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    target = Path(out) / "workshop" / "stone_chisel.glb"
    target.parent.mkdir(parents=True, exist_ok=True)
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango stone chisel export")
    bpy.context.scene.collection.children.link(collection)

    steel = paint("chisel_forged_steel", (0.20, 0.22, 0.23), 0.7)
    honed = paint("chisel_honed_edge", (0.74, 0.77, 0.75), 0.35)
    burr = paint("chisel_burred_head", (0.33, 0.30, 0.27), 0.85)
    leather = paint("chisel_leather_grip", (0.42, 0.25, 0.13), 0.9)
    twine = paint("chisel_tarred_twine", (0.12, 0.10, 0.08), 0.95)
    materials = [steel, honed, burr, leather, twine]

    bm = bmesh.new()

    # Uneven mushroom lip: the burr spreads further where blows landed off-centre.
    lip = [1.06, 0.93, 1.0, 1.09, 0.95, 1.02, 0.9, 1.04]
    _, sides, ends = loft(
        bm, STEEL, jitter=lambda i, k: lip[k] if i in (1, 2) else 1.0
    )
    for face in bm.faces:
        face.material_index = 0
    for row in sides[:3]:
        for face in row:
            face.material_index = 2
    ends[0].material_index = 2
    for row in sides[-2:]:
        for face in row:
            face.material_index = 1
    ends[-1].material_index = 1
    # One corner of the edge is chipped back a few millimetres.
    edge_ring = [v for v in bm.verts if abs(-v.co.y - 0.220) < 1e-6]
    corner = max(edge_ring, key=lambda v: v.co.x)
    corner.co.y += 0.004

    before = set(bm.faces)
    loft(bm, [(z, r, r) for z, r in GRIP])
    for face in set(bm.faces) - before:
        face.material_index = 3
    for start, end in BANDS:
        before = set(bm.faces)
        loft(bm, [(start, TWINE_R, TWINE_R), (end, TWINE_R, TWINE_R)], caps=False)
        for face in set(bm.faces) - before:
            face.material_index = 4

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    mesh = bpy.data.meshes.new("stone_chisel")
    bm.to_mesh(mesh)
    bm.free()
    for material in materials:
        mesh.materials.append(material)
    for poly in mesh.polygons:
        poly.use_smooth = False
    obj = bpy.data.objects.new("stone_chisel", mesh)
    collection.objects.link(obj)

    for other in bpy.context.selected_objects:
        other.select_set(False)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    try:
        bpy.ops.export_scene.gltf(
            filepath=str(target),
            export_format="GLB",
            use_selection=True,
            export_yup=True,
            export_apply=True,
            export_materials="EXPORT",
            export_animations=False,
        )
    finally:
        bpy.data.objects.remove(obj)
        bpy.data.meshes.remove(mesh)
        for material in materials:
            bpy.data.materials.remove(material)
        bpy.data.collections.remove(collection)
        for other in selected:
            if other.name in bpy.data.objects:
                other.select_set(True)
        if active and active.name in bpy.data.objects:
            bpy.context.view_layer.objects.active = active
    return target


if __name__ == "__main__":
    out = globals().get("OUT")
    if out is None and "--" in sys.argv:
        out = sys.argv[sys.argv.index("--") + 1]
    if out is None:
        raise SystemExit("set OUT or pass an output directory after --")
    print(build(out))
