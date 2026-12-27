# What a haul looks like on the lane: the loads islanders carry between a
# workplace and the room that keeps its material, and the workshop's hand
# cart. Original work.
#
# Run in Blender (headless is fine). It writes into BLENDER_MCP_OUTPUT (or
# the current directory) the files the game loads from
# crates/sim_preview/assets/models/tango/loads/:
#   load_sack.glb    a tied sack of salt, slumped over a shoulder
#   load_bars.glb    reclaimed steel: bar, angle and pipe wired in a bundle
#   load_coil.glb    a coil of tarred rope
#   load_bolt.glb    a bolt of cloth, tied twice
#   load_ream.glb    paper stock in a wrapper and string
#   load_crate.glb   a small parts crate with rope handles
#   load_basket.glb  a lidded gathering basket
#   load_driftwood.glb  bleached driftwood, lashed twice; origin under its middle
#   hand_cart.glb    the cart without its wheels; origin on the axle
#   cart_wheel.glb   one wheel about its hub, axle along X
#   cart_stone.glb   a heap of cut basalt for the cart's bed
#
# Blender axes: +Z up, the carrier faces -Y (glTF +Z). A shoulder load's
# origin is the middle of its underside; an armful's is its middle.
import math
import os
import random

import bmesh
import bpy
from mathutils import Matrix, Vector

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")

COLORS = {
    "burlap": (0.60, 0.50, 0.34, 1.0),
    "burlap_dark": (0.42, 0.34, 0.22, 1.0),
    "stripe": (0.13, 0.30, 0.42, 1.0),
    "twine": (0.30, 0.22, 0.13, 1.0),
    "steel": (0.42, 0.44, 0.45, 1.0),
    "rust": (0.45, 0.22, 0.11, 1.0),
    "rust_dark": (0.27, 0.13, 0.08, 1.0),
    "tar": (0.075, 0.06, 0.05, 1.0),
    "tar_light": (0.16, 0.12, 0.09, 1.0),
    "canvas": (0.80, 0.76, 0.66, 1.0),
    "canvas_edge": (0.62, 0.57, 0.47, 1.0),
    "paper": (0.90, 0.87, 0.78, 1.0),
    "wrapper": (0.56, 0.40, 0.25, 1.0),
    "wood": (0.58, 0.44, 0.28, 1.0),
    "wood_dark": (0.36, 0.26, 0.16, 1.0),
    "wood_pale": (0.72, 0.60, 0.42, 1.0),
    "paint": (0.14, 0.40, 0.40, 1.0),
    "paint_worn": (0.32, 0.47, 0.44, 1.0),
    "iron": (0.10, 0.10, 0.11, 1.0),
    "wicker": (0.62, 0.47, 0.26, 1.0),
    "wicker_dark": (0.42, 0.30, 0.16, 1.0),
    "drift": (0.78, 0.74, 0.66, 1.0),
    "drift_grey": (0.60, 0.58, 0.54, 1.0),
    "drift_dark": (0.44, 0.38, 0.31, 1.0),
    "basalt": (0.17, 0.18, 0.20, 1.0),
    "basalt_cut": (0.27, 0.28, 0.31, 1.0),
}
METAL = {"steel": 0.85, "iron": 0.6, "rust": 0.2}
ROUGH = {"steel": 0.5, "iron": 0.6, "tar": 0.55}


def material(name):
    mat = bpy.data.materials.get(name)
    if mat:
        return mat
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = COLORS[name]
    bsdf.inputs["Roughness"].default_value = ROUGH.get(name, 0.9)
    bsdf.inputs["Metallic"].default_value = METAL.get(name, 0.0)
    return mat


class Part:
    """Geometry gathered by material, turned into one object each."""

    def __init__(self, name):
        self.name = name
        self.meshes = {}

    def bm(self, mat):
        return self.meshes.setdefault(mat, bmesh.new())

    def take(self, mat, tmp, matrix=Matrix.Identity(4)):
        tmp.transform(matrix)
        me = bpy.data.meshes.new("tmp")
        tmp.to_mesh(me)
        tmp.free()
        self.bm(mat).from_mesh(me)
        bpy.data.meshes.remove(me)

    def box(self, mat, size, at, rot=(0, 0, 0), bevel=0.0):
        tmp = bmesh.new()
        bmesh.ops.create_cube(tmp, size=1.0)
        bmesh.ops.scale(tmp, vec=size, verts=tmp.verts)
        if bevel:
            bmesh.ops.bevel(tmp, geom=tmp.edges[:], offset=bevel, segments=1, affect="EDGES")
        m = Matrix.Translation(at) @ Matrix.Rotation(rot[2], 4, "Z") @ Matrix.Rotation(rot[1], 4, "Y") @ Matrix.Rotation(rot[0], 4, "X")
        self.take(mat, tmp, m)

    def rod(self, mat, a, b, r, sides=8, r2=None):
        a, b = Vector(a), Vector(b)
        tmp = bmesh.new()
        bmesh.ops.create_cone(tmp, cap_ends=True, segments=sides, radius1=r, radius2=r if r2 is None else r2, depth=(b - a).length)
        q = Vector((0, 0, 1)).rotation_difference((b - a).normalized())
        self.take(mat, tmp, Matrix.Translation((a + b) / 2) @ q.to_matrix().to_4x4())

    def ring(self, mat, at, axis, major, minor, seg=20, sides=7, squash=(1, 1, 1)):
        tmp = bmesh.new()
        for i in range(seg):
            a0, a1 = 2 * math.pi * i / seg, 2 * math.pi * (i + 1) / seg
            ring0, ring1 = [], []
            for a, ring in ((a0, ring0), (a1, ring1)):
                for j in range(sides):
                    b = 2 * math.pi * j / sides
                    rr = major + minor * math.cos(b)
                    ring.append(tmp.verts.new((rr * math.cos(a) * squash[0], rr * math.sin(a) * squash[1], minor * math.sin(b) * squash[2])))
            for j in range(sides):
                k = (j + 1) % sides
                tmp.faces.new((ring0[j], ring1[j], ring1[k], ring0[k]))
        bmesh.ops.remove_doubles(tmp, verts=tmp.verts[:], dist=1e-5)
        q = Vector((0, 0, 1)).rotation_difference(Vector(axis).normalized())
        self.take(mat, tmp, Matrix.Translation(at) @ q.to_matrix().to_4x4())

    def blob(self, mat, size, at, sag=0.0, power=2.6, rot=(0, 0, 0), u=14, v=8, pinch=0.0):
        """A stuffed shape: a superellipsoid whose ends droop by `sag`."""
        tmp = bmesh.new()
        bmesh.ops.create_uvsphere(tmp, u_segments=u, v_segments=v, radius=1.0)
        e = 2.0 / power
        for vert in tmp.verts:
            p = vert.co
            f = lambda c: math.copysign(abs(c) ** e, c)
            x, y, z = f(p.x) * size[0] / 2, f(p.y) * size[1] / 2, f(p.z) * size[2] / 2
            t = y / (size[1] / 2)
            x *= 1.0 - pinch * t * t
            z -= sag * t * t
            vert.co = Vector((x, y, z))
        m = Matrix.Translation(at) @ Matrix.Rotation(rot[2], 4, "Z") @ Matrix.Rotation(rot[1], 4, "Y") @ Matrix.Rotation(rot[0], 4, "X")
        self.take(mat, tmp, m)

    def objects(self):
        made = []
        for mat, bm in self.meshes.items():
            me = bpy.data.meshes.new(f"{self.name}_{mat}")
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
            bm.to_mesh(me)
            bm.free()
            ob = bpy.data.objects.new(f"{self.name}_{mat}", me)
            bpy.context.scene.collection.objects.link(ob)
            me.materials.append(material(mat))
            for poly in me.polygons:
                poly.use_smooth = False
            made.append(ob)
        return made


def sack():
    p = Part("sack")
    # Slumped over the shoulder: the ends hang lower than the middle.
    p.blob("burlap", (0.40, 0.80, 0.25), (0, 0, 0.135), sag=0.095, power=3.0, pinch=0.12)
    # The stencilled band and the seam.
    p.blob("stripe", (0.412, 0.12, 0.262), (0, -0.13, 0.132), sag=0.002, power=3.4, u=14, v=6)
    p.blob("burlap_dark", (0.03, 0.81, 0.255), (0, 0, 0.136), sag=0.096, power=3.0, u=8, v=8)
    # Tied ears at the mouth, and the twine round them.
    for side in (-1, 1):
        p.rod("burlap", (side * 0.10, 0.345, 0.045), (side * 0.19, 0.44, 0.085), 0.035, 6, 0.05)
        p.ring("twine", (side * 0.112, 0.36, 0.05), (side * 0.7, 0.72, 0.3), 0.036, 0.009, 8, 4)
    # A stitched patch: this sack has been round more than once.
    p.box("burlap_dark", (0.12, 0.11, 0.012), (0.09, 0.15, 0.245), (0.16, 0.22, 0.3))
    return p.objects()


def bars():
    p = Part("bars")
    rnd = random.Random(7)
    # Flat bar, angle, rod and pipe of different lengths, ends not in line.
    p.box("steel", (0.06, 1.95, 0.012), (-0.04, 0.02, 0.012))
    p.box("rust", (0.05, 1.7, 0.012), (0.03, -0.1, 0.012), (0, 0, 0.012))
    p.box("rust_dark", (0.055, 1.82, 0.006), (-0.005, 0.07, 0.03), (0, 0, -0.008))
    p.box("rust", (0.006, 1.82, 0.05), (-0.03, 0.07, 0.055), (0, 0, -0.008))
    p.rod("steel", (0.035, -0.93, 0.05), (0.03, 0.86, 0.05), 0.016, 8)
    p.rod("rust_dark", (0.0, -0.78, 0.082), (0.01, 1.02, 0.08), 0.011, 6)
    p.rod("rust", (0.058, -0.99, 0.022), (0.062, 0.7, 0.024), 0.022, 8)
    p.rod("iron", (0.058, -0.992, 0.022), (0.058, -0.97, 0.022), 0.015, 8)
    for y in (-0.52, 0.5):
        p.ring("iron", (0.008, y, 0.045), (0, 1, 0), 0.062, 0.005, 10, 4, squash=(1.0, 0.8, 1))
        p.rod("iron", (0.05, y, 0.1), (0.075, y + 0.02, 0.125), 0.004, 4)
    # A rag folded under where it sits on the shoulder.
    p.blob("canvas_edge", (0.17, 0.26, 0.03), (0.005, 0.0, 0.004), power=4.0, u=10, v=4)
    # Drawn stouter than life so the bundle reads from across the street.
    made = p.objects()
    for o in made:
        o.scale = (1.7, 1.0, 1.7)
    return made


def coil():
    p = Part("coil")
    rnd = random.Random(3)
    for k in range(6):
        z = -0.075 + 0.03 * k
        p.ring("tar" if k % 2 else "tar_light", (rnd.uniform(-0.008, 0.008), rnd.uniform(-0.008, 0.008), z), (rnd.uniform(-0.05, 0.05), rnd.uniform(-0.05, 0.05), 1), 0.2 + rnd.uniform(-0.012, 0.012), 0.021, 18, 6)
    # Lashings in three places and the bitter end hanging.
    for a in (0.5, 2.6, 4.7):
        c = Vector((0.2 * math.cos(a), 0.2 * math.sin(a), 0))
        p.ring("twine", c, (-math.sin(a), math.cos(a), 0), 0.098, 0.008, 10, 4, squash=(0.42, 1.0, 1))
    p.rod("tar_light", (0.2, 0.02, -0.07), (0.235, 0.03, -0.22), 0.02, 6, 0.024)
    return p.objects()


def bolt():
    p = Part("bolt")
    p.rod("canvas", (0, -0.5, 0.085), (0, 0.5, 0.085), 0.085, 12)
    for y in (-0.5, 0.5):
        s = 1 if y > 0 else -1
        p.rod("canvas_edge", (0, y, 0.085), (0, y + s * 0.004, 0.085), 0.07, 12)
        p.rod("canvas", (0, y, 0.085), (0, y + s * 0.007, 0.085), 0.05, 12)
        p.rod("wood_dark", (0, y, 0.085), (0, y + s * 0.03, 0.085), 0.018, 8)
    # The loose end of the cloth, and two ties.
    p.box("canvas", (0.012, 0.98, 0.07), (0.088, 0, 0.06), (0, 0.25, 0))
    for y in (-0.27, 0.29):
        p.ring("twine", (0, y, 0.085), (0, 1, 0), 0.09, 0.007, 12, 4)
    return p.objects()


def ream():
    p = Part("ream")
    p.box("wrapper", (0.34, 0.46, 0.15), (0, 0, 0), bevel=0.008)
    # Paper showing where the wrapper is torn at a corner and at both ends.
    for y in (-0.232, 0.232):
        p.box("paper", (0.3, 0.004, 0.11), (0, y, 0))
    for k in range(5):
        p.box("wrapper", (0.3, 0.006, 0.004), (0, -0.234, -0.045 + k * 0.022))
    p.box("paper", (0.09, 0.1, 0.012), (0.126, -0.18, 0.071), (0, 0, 0.5))
    for x in (-0.07, 0.07):
        p.ring("twine", (x, 0, 0), (1, 0, 0), 0.5, 0.006, 4, 4, squash=(0.47, 0.158, 1))
    p.ring("twine", (0, 0.06, 0), (0, 1, 0), 0.5, 0.006, 4, 4, squash=(0.35, 0.158, 1))
    return p.objects()


def crate():
    p = Part("crate")
    w, d, h = 0.44, 0.32, 0.26
    p.box("wood", (w - 0.02, d - 0.02, 0.012), (0, 0, -h / 2 + 0.006))
    for z, mat in ((-0.085, "wood"), (0.0, "wood_pale"), (0.085, "wood")):
        for y in (-d / 2, d / 2):
            p.box(mat, (w, 0.012, 0.075), (0, y, z))
        for x in (-w / 2, w / 2):
            p.box(mat, (0.012, d, 0.075), (x, 0, z))
    for x in (-1, 1):
        for y in (-1, 1):
            p.box("wood_dark", (0.03, 0.03, h + 0.01), (x * (w / 2 - 0.004), y * (d / 2 - 0.004), 0))
    # The lid, nailed on a little askew, and the stencil of what is in it.
    p.box("wood_pale", (w + 0.012, d + 0.012, 0.014), (0.004, 0, h / 2 + 0.006), (0, 0, 0.03))
    p.box("paint", (0.13, 0.004, 0.05), (-0.06, -d / 2 - 0.007, 0.0))
    p.box("paint", (0.035, 0.004, 0.05), (0.06, -d / 2 - 0.007, 0.0))
    for x in (-1, 1):
        p.ring("twine", (x * (w / 2 + 0.012), 0, 0.03), (1, 0, 0), 0.06, 0.009, 10, 4, squash=(1, 0.75, 1))
    return p.objects()


def basket():
    p = Part("basket")
    for k in range(7):
        z = -0.11 + 0.034 * k
        r = 0.13 + 0.006 * k
        p.ring("wicker" if k % 2 else "wicker_dark", (0, 0, z), (0, 0, 1), r, 0.019, 14, 5, squash=(1.25, 0.9, 1))
    p.blob("wicker_dark", (0.38, 0.27, 0.03), (0, 0, -0.125), power=3.0, u=12, v=4)
    # A cloth over what was gathered, and the lichen showing at one side.
    p.blob("canvas", (0.4, 0.29, 0.07), (0, 0, 0.115), power=2.4, u=12, v=6)
    p.blob("paint_worn", (0.1, 0.09, 0.05), (0.14, -0.06, 0.125), power=2.0, u=8, v=5)
    p.ring("wicker_dark", (0, 0, 0.12), (0, 1, 0), 0.19, 0.012, 14, 4, squash=(1.02, 1, 0.78))
    return p.objects()


WHEEL_R = 0.34
BED_Z = 0.12  # the bed's floor above the axle
BED = (0.72, 1.15)


def driftwood():
    p = Part("driftwood")
    rnd = random.Random(11)
    # Crooked sticks the sea has rounded, laid the same way and lashed.
    # Drawn stout so the bundle reads from across a road.
    spots = [(-0.11, 0.05), (0.0, 0.055), (0.11, 0.05), (-0.055, 0.145), (0.06, 0.15), (0.0, 0.235)]
    for k, (x, z) in enumerate(spots):
        mat = ("drift", "drift_grey", "drift", "drift_dark", "drift", "drift_grey")[k]
        half = rnd.uniform(0.42, 0.56)
        r = rnd.uniform(0.042, 0.056)
        pts = []
        for j in range(5):
            t = j / 4
            pts.append((x + rnd.uniform(-0.03, 0.03), -half + 2 * half * t + rnd.uniform(-0.02, 0.02), z + rnd.uniform(-0.018, 0.018)))
        for j in range(4):
            r0 = r * (1.0 - 0.1 * j)
            p.rod(mat, pts[j], pts[j + 1], r0, 7, r0 * 0.9)
        if k in (3, 5):
            # A stub where a branch broke off.
            a = pts[2]
            p.rod(mat, a, (a[0] + 0.09 * (1 if k == 3 else -1), a[1] + 0.1, a[2] + 0.09), r * 0.6, 6, r * 0.35)
    for y in (-0.27, 0.25):
        p.ring("tar", (0, y, 0.135), (0, 1, 0), 0.185, 0.013, 12, 5, squash=(1.0, 1.0, 0.86))
        p.rod("tar_light", (0.15, y, 0.24), (0.21, y + 0.03, 0.3), 0.011, 5)
    return p.objects()


def cart():
    p = Part("cart")
    w, l = BED
    # The axle is the origin; the bed sits on two bearers over it, a little
    # behind its middle so the cart rests forward on its prop.
    p.rod("iron", (-w / 2 - 0.09, 0, 0), (w / 2 + 0.09, 0, 0), 0.022, 8)
    for x in (-0.22, 0.22):
        p.box("wood_dark", (0.06, 0.5, BED_Z - 0.03), (x, 0, (BED_Z - 0.03) / 2 + 0.01))
    yc = -0.06
    for k in range(5):
        x = -w / 2 + w / 10 + k * w / 5
        p.box("wood" if k % 2 else "wood_pale", (w / 5 - 0.008, l, 0.024), (x, yc, BED_Z))
    # Low boards on three sides, the paint worn off the top edges.
    for x in (-1, 1):
        p.box("paint", (0.022, l, 0.17), (x * (w / 2 + 0.006), yc, BED_Z + 0.09))
        p.box("paint_worn", (0.026, l, 0.022), (x * (w / 2 + 0.006), yc, BED_Z + 0.185))
        for y in (-0.42, 0.0, 0.42):
            p.box("wood_dark", (0.03, 0.045, 0.2), (x * (w / 2 + 0.03), yc + y, BED_Z + 0.09))
    p.box("paint", (w, 0.022, 0.17), (0, yc - l / 2, BED_Z + 0.09))
    p.box("paint_worn", (w, 0.026, 0.022), (0, yc - l / 2, BED_Z + 0.185))
    # Two shafts back to the push bar, and the prop under the front.
    bar = Vector((0, 1.08, 0.52))
    for x in (-1, 1):
        p.rod("wood_pale", (x * 0.3, yc + l / 2 - 0.25, BED_Z + 0.02), (x * 0.27, bar.y, bar.z), 0.024, 8)
    p.rod("wood_dark", (-0.36, bar.y, bar.z), (0.36, bar.y, bar.z), 0.022, 8)
    for x in (-1, 1):
        p.ring("twine", (x * 0.27, bar.y, bar.z), (1, 0, 0), 0.026, 0.008, 8, 4)
    p.rod("wood_dark", (0, yc - l / 2 + 0.12, BED_Z), (0, yc - l / 2 + 0.06, -WHEEL_R + 0.03), 0.026, 6)
    p.box("iron", (0.1, 0.07, 0.02), (0, yc - l / 2 + 0.06, -WHEEL_R + 0.02))
    # A rope coiled on the tail board hook and a tin plate with the number.
    p.ring("tar_light", (w / 2 + 0.03, yc + 0.3, BED_Z + 0.07), (1, 0, 0), 0.07, 0.014, 12, 5)
    p.box("canvas", (0.14, 0.006, 0.07), (0.12, yc - l / 2 - 0.014, BED_Z + 0.09))
    return p.objects()


def wheel():
    p = Part("wheel")
    p.ring("iron", (0, 0, 0), (1, 0, 0), WHEEL_R - 0.012, 0.014, 20, 5, squash=(1, 1, 1.6))
    p.ring("wood", (0, 0, 0), (1, 0, 0), WHEEL_R - 0.045, 0.026, 20, 4, squash=(1, 1, 0.8))
    p.rod("wood_dark", (-0.05, 0, 0), (0.05, 0, 0), 0.055, 10)
    p.rod("iron", (-0.06, 0, 0), (0.06, 0, 0), 0.028, 8)
    for k in range(8):
        a = 2 * math.pi * k / 8
        p.rod("wood_pale", (0, 0.05 * math.cos(a), 0.05 * math.sin(a)), (0, (WHEEL_R - 0.05) * math.cos(a), (WHEEL_R - 0.05) * math.sin(a)), 0.016, 5)
    # One spoke replaced with a paler one and a patch on the rim.
    p.box("paint_worn", (0.045, 0.12, 0.012), (0, 0, WHEEL_R - 0.002))
    return p.objects()


def stone():
    p = Part("stone")
    rnd = random.Random(11)
    # Cut blocks stacked two deep, split faces paler than the weathered ones.
    spots = [(-0.2, -0.4), (0.16, -0.38), (-0.17, -0.05), (0.2, -0.02), (-0.2, 0.3), (0.15, 0.32), (0.0, -0.22), (0.02, 0.14)]
    for k, (x, y) in enumerate(spots):
        top = k >= 6
        size = (rnd.uniform(0.24, 0.33), rnd.uniform(0.24, 0.34), rnd.uniform(0.13, 0.2))
        z = size[2] / 2 + (0.17 if top else 0.012)
        rot = (rnd.uniform(-0.08, 0.08), rnd.uniform(-0.08, 0.08), rnd.uniform(-0.4, 0.4))
        p.box("basalt_cut" if k % 3 == 0 else "basalt", size, (x, y, z), rot, bevel=0.012)
    for k in range(7):
        s = rnd.uniform(0.05, 0.09)
        p.box("basalt_cut", (s, s * 1.2, s * 0.7), (rnd.uniform(-0.28, 0.28), rnd.uniform(-0.5, 0.45), 0.03), (0.3, 0.2, rnd.uniform(0, 3)))
    return p.objects()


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
        "load_sack.glb": sack(),
        "load_bars.glb": bars(),
        "load_coil.glb": coil(),
        "load_bolt.glb": bolt(),
        "load_ream.glb": ream(),
        "load_crate.glb": crate(),
        "load_basket.glb": basket(),
        "load_driftwood.glb": driftwood(),
        "hand_cart.glb": cart(),
        "cart_wheel.glb": wheel(),
        "cart_stone.glb": stone(),
    }
    for name, objects in parts.items():
        export(name, objects)
    return parts


PARTS = main()
