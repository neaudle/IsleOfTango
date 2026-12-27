# The island bicycle: a step-through roadster with a fish crate on the
# front, a rack on the back and tyres fat enough for gravel. Original work.
#
# Run in Blender (headless is fine). It writes four files into
# BLENDER_MCP_OUTPUT (or the current directory), which the game loads from
# crates/sim_preview/assets/models/tango/transport/:
#   bicycle_frame.glb  frame, saddle, rack, rear mudguard, chain case
#   bicycle_fork.glb   fork, stem, bars, front mudguard, crate, lamp;
#                      its origin is the bottom of the head tube and it
#                      turns about its own +Y (the steering axis, upright)
#   bicycle_wheel.glb  one wheel about its hub, axle along X
#   bicycle_crank.glb  chainring, cranks and pedals about the bottom bracket
#
# Blender axes: +Z up, the bicycle points along -Y (glTF +Z), origin on the
# ground under the bottom bracket. Materials named `.../slot:paint` are
# given the owner's colour by the game.
import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")

REAR = Vector((0.0, 0.46, 0.34))
FRONT = Vector((0.0, -0.62, 0.34))
BB = Vector((0.0, 0.02, 0.29))
SEAT = Vector((0.0, 0.20, 0.74))
SADDLE = Vector((0.0, 0.25, 0.915))
HEAD_TOP = Vector((0.0, -0.36, 0.86))
HEAD_BOT = Vector((0.0, -0.41, 0.70))
R = 0.34

COLORS = {
    "paint/slot:paint": (0.10, 0.36, 0.38, 1.0),
    "steel": (0.55, 0.57, 0.56, 1.0),
    "dark": (0.035, 0.035, 0.04, 1.0),
    "tyre": (0.06, 0.055, 0.05, 1.0),
    "tan": (0.50, 0.33, 0.18, 1.0),
    "wood": (0.62, 0.50, 0.33, 1.0),
    "lamp": (0.95, 0.85, 0.55, 1.0),
    "rust": (0.42, 0.22, 0.12, 1.0),
}
ROUGH = {"steel": 0.45, "tyre": 0.95, "dark": 0.6, "wood": 0.9, "tan": 0.8, "rust": 0.9}


def material(name):
    mat = bpy.data.materials.get(name)
    if mat:
        return mat
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = COLORS[name]
    bsdf.inputs["Roughness"].default_value = ROUGH.get(name, 0.55)
    bsdf.inputs["Metallic"].default_value = 0.8 if name == "steel" else 0.0
    if name == "lamp":
        bsdf.inputs["Emission Color"].default_value = COLORS[name]
        bsdf.inputs["Emission Strength"].default_value = 0.6
    return mat


class Part:
    """Geometry gathered by material, turned into one object each."""

    def __init__(self, name, origin=Vector((0, 0, 0)), basis=Matrix.Identity(3)):
        self.name = name
        self.origin = origin
        # Columns are the part's own axes in the bicycle's frame.
        self.inv = basis.inverted()
        self.meshes = {}

    def bm(self, mat):
        if mat not in self.meshes:
            self.meshes[mat] = bmesh.new()
        return self.meshes[mat]

    def add(self, mat, build, matrix):
        bm = self.bm(mat)
        before = set(bm.verts)
        build(bm)
        new = [v for v in bm.verts if v not in before]
        bmesh.ops.transform(bm, matrix=matrix, verts=new)

    def tube(self, mat, a, b, r, sides=10):
        a, b = Vector(a), Vector(b)
        axis = b - a
        length = axis.length
        if length < 1e-6:
            return
        rot = Vector((0, 0, 1)).rotation_difference(axis).to_matrix().to_4x4()
        m = Matrix.Translation((a + b) / 2) @ rot
        self.add(mat, lambda bm: bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r, radius2=r, depth=length), m)

    def ball(self, mat, at, r):
        self.add(mat, lambda bm: bmesh.ops.create_uvsphere(bm, u_segments=10, v_segments=6, radius=r), Matrix.Translation(Vector(at)))

    def line(self, mat, points, r, sides=10):
        points = [Vector(p) for p in points]
        for a, b in zip(points, points[1:]):
            self.tube(mat, a, b, r, sides)
        for p in points[1:-1]:
            self.ball(mat, p, r)

    def box(self, mat, at, size, rot=Matrix.Identity(4)):
        m = Matrix.Translation(Vector(at)) @ rot @ Matrix.Diagonal((size[0], size[1], size[2], 1.0))
        self.add(mat, lambda bm: bmesh.ops.create_cube(bm, size=1.0), m)

    def ring(self, mat, centre, radius, r, start=0.0, end=math.tau, steps=28, sides=8, axis="X", width=None):
        """A torus arc about `axis` through `centre`; `width` flattens it into a band."""
        bm = self.bm(mat)
        closed = abs((end - start) - math.tau) < 1e-6
        n = steps if closed else steps + 1
        rows = []
        for i in range(n):
            a = start + (end - start) * i / steps
            # In the YZ plane: forward is -Y at angle 0, up at 90 degrees.
            radial = Vector((0, -math.cos(a), math.sin(a)))
            row = []
            for j in range(sides):
                b = math.tau * j / sides
                across = (width / 2 if width else r) * math.cos(b)
                out = r * math.sin(b)
                p = Vector(centre) + radial * (radius + out) + Vector((across, 0, 0))
                row.append(bm.verts.new(p))
            rows.append(row)
        for i in range(len(rows) - (0 if closed else 1)):
            a, b = rows[i], rows[(i + 1) % len(rows)]
            for j in range(sides):
                k = (j + 1) % sides
                bm.faces.new((a[j], a[k], b[k], b[j]))
        if not closed:
            bm.faces.new(rows[0][::-1])
            bm.faces.new(rows[-1])

    def finish(self):
        objects = []
        for mat, bm in self.meshes.items():
            for v in bm.verts:
                v.co = self.inv @ (v.co - self.origin)
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
            mesh = bpy.data.meshes.new(f"{self.name}_{mat.split('/')[0]}")
            bm.to_mesh(mesh)
            bm.free()
            mesh.materials.append(material(mat))
            for poly in mesh.polygons:
                poly.use_smooth = True
            obj = bpy.data.objects.new(mesh.name, mesh)
            bpy.context.scene.collection.objects.link(obj)
            objects.append(obj)
        return objects


def bezier(p0, p1, p2, n=8):
    p0, p1, p2 = Vector(p0), Vector(p1), Vector(p2)
    return [(1 - t) ** 2 * p0 + 2 * (1 - t) * t * p1 + t * t * p2 for t in [i / n for i in range(n + 1)]]


def frame():
    p = Part("frame")
    paint = "paint/slot:paint"
    # Head tube, down tube, seat tube.
    p.tube(paint, HEAD_BOT, HEAD_TOP, 0.024)
    p.tube(paint, HEAD_BOT + Vector((0, 0.012, 0.03)), BB, 0.021)
    p.tube(paint, BB, SEAT, 0.019)
    # The step-through: a low tube that sweeps down from the head to the seat tube.
    low = BB.lerp(SEAT, 0.42)
    p.line(paint, bezier(HEAD_BOT + Vector((0, 0.02, 0.10)), Vector((0, -0.16, 0.50)), low), 0.018)
    # Stays, both sides.
    for x in (-0.06, 0.06):
        side = Vector((x, 0, 0))
        p.tube(paint, BB + side * 0.6, REAR + side, 0.011, 8)
        p.tube(paint, SEAT + side * 0.5, REAR + side, 0.010, 8)
    p.tube(paint, BB + Vector((-0.05, 0, 0)), BB + Vector((0.05, 0, 0)), 0.03)
    # Seat post and a wide sprung saddle, scuffed tan.
    p.tube("steel", SEAT, SADDLE - Vector((0, 0.01, 0.045)), 0.012, 8)
    p.add(
        "tan",
        lambda bm: bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=8, radius=1.0),
        Matrix.Translation(SADDLE + Vector((0, 0.02, 0))) @ Matrix.Diagonal((0.105, 0.15, 0.035, 1.0)),
    )
    p.add(
        "tan",
        lambda bm: bmesh.ops.create_uvsphere(bm, u_segments=10, v_segments=6, radius=1.0),
        Matrix.Translation(SADDLE + Vector((0, -0.12, 0.004))) @ Matrix.Diagonal((0.035, 0.07, 0.026, 1.0)),
    )
    for x in (-0.05, 0.05):
        p.tube("steel", SADDLE + Vector((x, 0.10, -0.03)), SADDLE + Vector((x, 0.10, -0.085)), 0.014, 8)
    # Rear mudguard, rack and the struts that hold it.
    p.ring("steel", REAR, R + 0.03, 0.004, math.radians(25), math.radians(195), 18, 6, width=0.07)
    top = 0.735
    for x in (-0.075, 0.075):
        p.line("dark", [(x, 0.22, top), (x, 0.72, top)], 0.006, 6)
        p.tube("dark", (x, 0.66, top), REAR + Vector((x, 0, 0)), 0.005, 6)
        p.tube("dark", (x, 0.30, top), REAR + Vector((x, 0, 0)), 0.005, 6)
    for y in (0.22, 0.38, 0.55, 0.72):
        p.tube("dark", (-0.075, y, top), (0.075, y, top), 0.006, 6)
    p.tube("dark", (0, 0.22, top), SEAT + Vector((0, 0.01, -0.03)), 0.006, 6)
    # Chain case on the right (the rider's right is -X when facing -Y).
    p.box("steel", BB.lerp(REAR, 0.5) + Vector((-0.085, 0, 0.012)), (0.012, 0.50, 0.11), Matrix.Rotation(math.atan2(REAR.z - BB.z, REAR.y - BB.y), 4, "X"))
    # A stand tucked up along the left stay.
    p.tube("steel", BB + Vector((0.07, 0.10, -0.01)), BB + Vector((0.09, 0.40, 0.02)), 0.008, 6)
    # A red reflector under the rack.
    p.box("rust", (0, 0.74, top - 0.03), (0.06, 0.012, 0.035))
    return p.finish()


def fork():
    axis = (HEAD_TOP - HEAD_BOT).normalized()
    forward = Vector((0, -1, 0))
    forward = (forward - axis * forward.dot(axis)).normalized()
    right = axis.cross(forward)
    # The part's own +Y is the steering axis in Blender; exported, glTF's
    # up. Its -Y... the exporter maps Blender Z to glTF Y, so the part is
    # built with Blender Z along the steering axis and -Y forward.
    basis = Matrix((right, -forward, axis)).transposed()
    p = Part("fork", HEAD_BOT, basis)
    paint = "paint/slot:paint"
    crown = HEAD_BOT - axis * 0.03
    p.tube(paint, crown + Vector((-0.055, 0, 0)), crown + Vector((0.055, 0, 0)), 0.016, 8)
    for x in (-0.052, 0.052):
        side = Vector((x, 0, 0))
        p.line(paint, bezier(crown + side, crown.lerp(FRONT, 0.6) + side + Vector((0, 0.035, 0)), FRONT + side, 6), 0.012, 8)
    # Steerer showing above the head tube, stem and swept bars.
    stem = HEAD_TOP + axis * 0.15
    p.tube("steel", HEAD_TOP, stem, 0.013, 8)
    p.tube("steel", stem, stem + forward * 0.05, 0.013, 8)
    mid = stem + forward * 0.05
    for s in (-1, 1):
        grip = mid + Vector((s * 0.28, 0.20, 0.035))
        pts = bezier(mid, mid + Vector((s * 0.26, -0.02, 0.02)), grip, 7)
        p.line("steel", pts, 0.011, 8)
        p.tube("dark", grip, grip + Vector((s * 0.015, 0.10, 0.0)), 0.016, 8)
        # Brake lever.
        p.tube("steel", grip + Vector((0, -0.01, -0.02)), grip + Vector((s * 0.01, 0.09, -0.035)), 0.005, 6)
    # Front mudguard.
    p.ring("steel", FRONT, R + 0.03, 0.004, math.radians(50), math.radians(205), 16, 6, width=0.07)
    # A fish crate lashed to a bracket over the wheel.
    base = FRONT + Vector((0, -0.02, R + 0.085))
    w, dth, h = 0.36, 0.27, 0.19
    c = base + Vector((0, -0.04, h / 2))
    slat = 0.012
    p.box("wood", c + Vector((0, 0, -h / 2 + slat / 2)), (w, dth, slat))
    for z in (-0.055, 0.0, 0.055):
        p.box("wood", c + Vector((0, -dth / 2, z + 0.02)), (w, slat, 0.042))
        p.box("wood", c + Vector((0, dth / 2, z + 0.02)), (w, slat, 0.042))
        p.box("wood", c + Vector((-w / 2, 0, z + 0.02)), (slat, dth, 0.042))
        p.box("wood", c + Vector((w / 2, 0, z + 0.02)), (slat, dth, 0.042))
    for x in (-w / 2, w / 2):
        for y in (-dth / 2, dth / 2):
            p.box("wood", c + Vector((x, y, 0)), (0.022, 0.022, h))
    for x in (-0.06, 0.06):
        p.tube("dark", base + Vector((x, 0.04, 0)), FRONT + Vector((x * 0.9, 0, 0)), 0.005, 6)
    p.tube("dark", base + Vector((0, 0.10, 0.0)), crown, 0.006, 6)
    # A lamp on the bracket, under the crate.
    lamp = FRONT + Vector((0, -0.20, R + 0.10))
    p.tube("steel", lamp + Vector((0, 0.05, 0)), lamp, 0.035, 10)
    p.tube("lamp", lamp, lamp + Vector((0, -0.006, 0)), 0.031, 10)
    return p.finish()


def wheel():
    # About the hub; the axle is along X.
    p = Part("wheel")
    o = Vector((0, 0, 0))
    p.ring("tyre", o, R - 0.028, 0.028, steps=28, sides=10)
    p.ring("steel", o, R - 0.058, 0.009, steps=28, sides=6, width=0.03)
    p.tube("steel", (-0.05, 0, 0), (0.05, 0, 0), 0.02, 8)
    for i in range(14):
        a = math.tau * i / 14
        side = 0.028 if i % 2 else -0.028
        rim = Vector((0, -math.cos(a), math.sin(a))) * (R - 0.062)
        # Laced a little off the radius, so a turning wheel reads as turning.
        b = a + 0.5
        hub = Vector((side, -math.cos(b) * 0.022, math.sin(b) * 0.022))
        p.tube("steel", hub, rim, 0.0028, 4)
    # A valve cap and a patch of mud, so the eye can follow one turn.
    p.box("rust", Vector((0, 0, R - 0.075)), (0.012, 0.012, 0.03))
    return p.finish()


def crank():
    p = Part("crank", BB)
    c = BB
    p.tube("steel", c + Vector((-0.072, 0, 0)), c + Vector((-0.066, 0, 0)), 0.092, 20)
    for s in (-1, 1):
        x = s * 0.085
        end = c + Vector((x, 0, s * -0.165))
        p.tube("steel", c + Vector((x, 0, 0)), end, 0.011, 6)
        p.box("dark", end + Vector((s * 0.05, 0, 0)), (0.09, 0.075, 0.018))
    p.tube("steel", c + Vector((-0.09, 0, 0)), c + Vector((0.09, 0, 0)), 0.012, 8)
    return p.finish()


def board():
    # A length of driftwood plank nailed to a post, lettered by hand.
    p = Part("board")
    p.tube("wood", (0, 0, 0), (0.02, 0.01, 1.25), 0.04, 7)
    lean = Matrix.Rotation(math.radians(-4), 4, "Y")
    p.box("wood", (0.01, -0.05, 1.02), (0.74, 0.03, 0.30), lean)
    p.box("rust", (-0.30, -0.068, 1.04), (0.02, 0.01, 0.02), lean)
    p.box("rust", (0.32, -0.068, 1.00), (0.02, 0.01, 0.02), lean)
    objects = p.finish()
    curve = bpy.data.curves.new("slow", "FONT")
    curve.body = "SLOW"
    curve.size = 0.24
    curve.extrude = 0.004
    curve.align_x = "CENTER"
    curve.align_y = "CENTER"
    text = bpy.data.objects.new("slow", curve)
    bpy.context.scene.collection.objects.link(text)
    text.location = (0.01, -0.068, 1.02)
    text.rotation_euler = (math.radians(90), math.radians(-4), 0)
    text.data.materials.append(material("dark"))
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(text.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    lettered = bpy.data.objects.new("board_letters", mesh)
    lettered.matrix_world = text.matrix_world
    bpy.context.scene.collection.objects.link(lettered)
    bpy.data.objects.remove(text, do_unlink=True)
    return objects + [lettered]


def export(name, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(OUT, name),
        export_format="GLB",
        use_selection=True,
        export_apply=True,
        export_yup=True,
    )


def main():
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    parts = {
        "bicycle_frame.glb": frame(),
        "bicycle_fork.glb": fork(),
        "bicycle_wheel.glb": wheel(),
        "bicycle_crank.glb": crank(),
        "bicycle_board.glb": board(),
    }
    for name, objects in parts.items():
        export(name, objects)
    return parts


PARTS = main()
