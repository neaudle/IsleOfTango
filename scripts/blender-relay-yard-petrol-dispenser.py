"""Original Reach Relay Yard petrol dispenser for Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-relay-yard-petrol-dispenser.py -- \
        crates/sim_preview/assets/models/tango/transport/relay_yard_petrol_dispenser.glb

A compact, weathered hand-crank petrol cabinet for a roadside motorcycle and
ATV pull-off. It is a faded red-oxide steel cabinet on a cracked concrete pad,
with a cream cap and a milk-glass globe on top, a round litre dial, a side crank,
a rubber hose that loops down and back up into a nozzle holster, a drip tray, a
padlocked door hasp and a slate tally board on which riders chalk the litres
they take. Wear shows as rust at the feet and seams, primer-grey chips and a
sun-faded front panel.

Units are metres. The model is built in Blender's Z-up frame with the pump
front (dial, tray and slate) facing -Y, which the glTF exporter turns into
+Y up and front facing +Z. The origin is on the ground at the centre of the
concrete pad. Pad 0.78 x 0.62 m; overall 0.79 x 0.62 m and 1.48 m to the
globe finial, so the crank (+X) and the hose loop (-X) stay over the pad and
a bike or ATV can pull up alongside on either side.
Everything is made here from primitives; nothing is imported.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector


def srgb(hex_rgb):
    def lin(c):
        c /= 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return tuple(lin((hex_rgb >> s) & 0xFF) for s in (16, 8, 0))


# name, colour, roughness, metallic (kept 0: project props are matte, see
# crates/sim_preview/src/tango_models.rs)
PAINTS = {
    "paint": ("Faded red-oxide cabinet paint", 0x9a4a35, 0.78, 0.0),
    "paint_sun": ("Sun-bleached front panel", 0xb46a52, 0.85, 0.0),
    "cream": ("Cream cap enamel", 0xe0d0a2, 0.6, 0.0),
    "globe": ("Milk-glass globe", 0xf1e6c8, 0.25, 0.0),
    "rust": ("Rust bloom", 0x6a3820, 0.95, 0.0),
    "primer": ("Primer chips", 0x80847c, 0.9, 0.0),
    "steel": ("Worn steel", 0x5e6562, 0.5, 0.0),
    "brass": ("Rubbed brass", 0xb28b40, 0.45, 0.0),
    "rubber": ("Cracked hose rubber", 0x242726, 0.85, 0.0),
    "concrete": ("Oil-stained concrete pad", 0x9a978f, 0.95, 0.0),
    "oil": ("Oil stain", 0x4d4a44, 0.6, 0.0),
    "dial": ("Litre dial face", 0xede2c2, 0.4, 0.0),
    "ink": ("Dial ink and needle", 0x1f2222, 0.6, 0.0),
    "slate": ("Slate tally board", 0x363c3d, 0.8, 0.0),
    "chalk": ("Chalk tallies", 0xe4e0d2, 0.95, 0.0),
    "wood": ("Weathered crank grip", 0x8d6a44, 0.85, 0.0),
    "amber": ("Amber price lens", 0xe09a30, 0.3, 0.0),
}


class Builder:
    def __init__(self):
        self.bm = bmesh.new()
        self.keys = list(PAINTS)
        self.mat_layer = None

    def _tag(self, geom, key):
        idx = self.keys.index(key)
        for f in {f for e in geom if isinstance(e, bmesh.types.BMVert) for f in e.link_faces}:
            f.material_index = idx

    def _place(self, verts, matrix):
        bmesh.ops.transform(self.bm, matrix=matrix, verts=verts)

    def box(self, center, size, key, rot=None, bevel=0.0):
        """Axis-aligned box (optionally rotated by a 3x3/4x4 matrix about its centre)."""
        res = bmesh.ops.create_cube(self.bm, size=1.0)
        verts = res["verts"]
        bmesh.ops.scale(self.bm, vec=Vector(size), verts=verts)
        if bevel > 0:
            edges = list({e for v in verts for e in v.link_edges})
            out = bmesh.ops.bevel(self.bm, geom=edges + verts, offset=bevel, segments=1,
                                  affect="EDGES", profile=0.5)
            verts = self._connected([v for f in out["faces"] for v in f.verts])
        if rot is not None:
            self._place(verts, rot.to_4x4())
        self._place(verts, Matrix.Translation(center))
        self._tag(verts, key)
        return verts

    def _connected(self, seeds):
        seen, stack = set(), [v for v in seeds if v.is_valid]
        while stack:
            v = stack.pop()
            if v in seen:
                continue
            seen.add(v)
            for e in v.link_edges:
                stack.append(e.other_vert(v))
        return list(seen)

    def cyl(self, center, radius, depth, key, axis="Z", segs=16, r2=None, rot=None):
        res = bmesh.ops.create_cone(self.bm, cap_ends=True, cap_tris=False, segments=segs,
                                    radius1=radius, radius2=radius if r2 is None else r2,
                                    depth=depth)
        verts = res["verts"]
        if axis == "X":
            self._place(verts, Matrix.Rotation(math.pi / 2, 4, "Y"))
        elif axis == "Y":
            self._place(verts, Matrix.Rotation(math.pi / 2, 4, "X"))
        if rot is not None:
            self._place(verts, rot.to_4x4())
        self._place(verts, Matrix.Translation(center))
        self._tag(verts, key)
        return verts

    def sphere(self, center, radius, key, scale=(1, 1, 1), segs=16, rings=10):
        res = bmesh.ops.create_uvsphere(self.bm, u_segments=segs, v_segments=rings,
                                        radius=radius)
        verts = res["verts"]
        bmesh.ops.scale(self.bm, vec=Vector(scale), verts=verts)
        self._place(verts, Matrix.Translation(center))
        self._tag(verts, key)
        return verts

    def tube(self, points, radius, key, segs=8):
        """Sweep a ring along a polyline (parallel-transported frame), capped."""
        pts = [Vector(p) for p in points]
        rings = []
        normal = None
        for i, p in enumerate(pts):
            if i == 0:
                t = (pts[1] - pts[0]).normalized()
            elif i == len(pts) - 1:
                t = (pts[-1] - pts[-2]).normalized()
            else:
                t = ((pts[i + 1] - pts[i]).normalized() + (pts[i] - pts[i - 1]).normalized()).normalized()
            if normal is None:
                up = Vector((0, 0, 1)) if abs(t.z) < 0.9 else Vector((1, 0, 0))
                normal = t.cross(up).normalized()
            else:
                normal = (normal - t * normal.dot(t)).normalized()
            binormal = t.cross(normal)
            ring = []
            for k in range(segs):
                a = 2 * math.pi * k / segs
                ring.append(self.bm.verts.new(p + radius * (math.cos(a) * normal + math.sin(a) * binormal)))
            rings.append(ring)
        faces = []
        for r0, r1 in zip(rings, rings[1:]):
            for k in range(segs):
                faces.append(self.bm.faces.new((r0[k], r0[(k + 1) % segs], r1[(k + 1) % segs], r1[k])))
        faces.append(self.bm.faces.new(list(reversed(rings[0]))))
        faces.append(self.bm.faces.new(rings[-1]))
        idx = self.keys.index(key)
        for f in faces:
            f.material_index = idx
        return [v for r in rings for v in r]


def build(b):
    # --- Concrete pad, slightly chipped at one front corner, with an oil stain.
    b.box((0, 0, 0.06), (0.78, 0.62, 0.12), "concrete", bevel=0.012)
    b.box((0.33, -0.27, 0.105), (0.10, 0.06, 0.03), "oil")  # chipped corner shows darker
    b.box((-0.05, -0.22, 0.1205), (0.30, 0.14, 0.002), "oil")  # drip stain in front of the tray

    # --- Cabinet body on four short feet; front faces -Y.
    W, D, Z0, Z1 = 0.44, 0.34, 0.17, 1.22
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.box((sx * 0.18, sy * 0.13, 0.145), (0.06, 0.06, 0.05), "rust")
    b.box((0, 0, (Z0 + Z1) / 2), (W, D, Z1 - Z0), "paint", bevel=0.015)
    # Plinth skirt, rusting where rain and fuel collect.
    b.box((0, 0, Z0 + 0.035), (W + 0.012, D + 0.012, 0.07), "rust", bevel=0.006)
    # Sun-faded front door panel with a hinge side and a padlocked hasp.
    fy = -D / 2 - 0.004
    b.box((0, fy, 0.56), (0.34, 0.01, 0.62), "paint_sun", bevel=0.004)
    for hz in (0.33, 0.79):
        b.cyl((-0.175, fy - 0.004, hz), 0.009, 0.07, "steel", segs=8)
    b.box((0.155, fy - 0.01, 0.62), (0.03, 0.01, 0.06), "steel")          # hasp
    b.box((0.155, fy - 0.03, 0.585), (0.034, 0.016, 0.04), "brass", bevel=0.003)  # padlock body
    b.cyl((0.155, fy - 0.03, 0.613), 0.011, 0.006, "steel", axis="Y", segs=10)     # shackle
    # Louvre slits across the lower door, for vapour.
    for i in range(4):
        b.box((0, fy - 0.007, 0.30 + i * 0.035), (0.24, 0.008, 0.012), "ink")
    # Paint chips and rust runs.
    b.box((-0.12, fy - 0.006, 0.84), (0.05, 0.002, 0.03), "primer")
    b.box((0.09, fy - 0.006, 0.27), (0.035, 0.002, 0.05), "primer")
    b.box((0.215 + 0.0035, -0.06, 0.45), (0.002, 0.07, 0.04), "primer")
    for x, h in ((-0.14, 0.12), (0.05, 0.08), (0.12, 0.15)):
        b.box((x, fy - 0.006, 0.25 + h / 2 - 0.02), (0.012, 0.002, h), "rust")
    b.box((-W / 2 - 0.003, 0.10, 0.30), (0.002, 0.05, 0.16), "rust")
    b.box((W / 2 + 0.003, 0.08, 0.28), (0.002, 0.08, 0.12), "rust")

    # --- Meter head: a deeper box above the door with a round litre dial.
    b.box((0, -0.005, 1.04), (W + 0.02, D + 0.02, 0.26), "paint", bevel=0.012)
    b.box((0, -D / 2 - 0.016, 1.04), (0.28, 0.006, 0.22), "cream", bevel=0.003)
    dy = -D / 2 - 0.022
    b.cyl((0, dy, 1.045), 0.092, 0.012, "brass", axis="Y", segs=24)     # bezel
    b.cyl((0, dy - 0.007, 1.045), 0.08, 0.004, "dial", axis="Y", segs=24)
    for k in range(10):  # tick marks around the dial
        a = math.radians(-135 + k * 30)
        b.box((0.066 * math.sin(a), dy - 0.010, 1.045 + 0.066 * math.cos(a)),
              (0.004, 0.002, 0.016), "ink", rot=Matrix.Rotation(-a, 3, "Y"))
    needle = Matrix.Rotation(math.radians(-40), 3, "Y")
    b.box((0.025 * math.sin(math.radians(40)), dy - 0.012, 1.045 + 0.025 * math.cos(math.radians(40))),
          (0.005, 0.002, 0.06), "ink", rot=needle)
    b.cyl((0, dy - 0.013, 1.045), 0.008, 0.004, "brass", axis="Y", segs=10)
    # Small amber price lens under the dial.
    b.box((0, dy - 0.003, 0.945), (0.09, 0.006, 0.022), "amber")

    # --- Cream cap with a drip edge, and the milk-glass globe.
    b.box((0, -0.005, 1.195), (0.52, 0.42, 0.03), "cream", bevel=0.008)
    b.box((0, -0.005, 1.22), (0.40, 0.30, 0.02), "cream", bevel=0.006)
    b.cyl((0, -0.005, 1.245), 0.05, 0.03, "steel", segs=14)
    b.sphere((0, -0.005, 1.36), 0.11, "globe", scale=(1.0, 0.75, 1.0), segs=20, rings=12)
    b.cyl((0, -0.005, 1.47), 0.035, 0.016, "steel", segs=12)
    b.box((-0.035, -0.09, 1.33), (0.04, 0.004, 0.03), "rust")  # old bird-spot on the globe band
    # Rust along the cap seam.
    b.box((0, -0.215 - 0.001, 1.183), (0.40, 0.002, 0.008), "rust")

    # --- Hand crank on the +X side.
    hx = W / 2 + 0.01
    b.cyl((hx + 0.02, 0.0, 0.86), 0.05, 0.04, "steel", axis="X", segs=16)      # gear housing
    b.cyl((hx + 0.05, 0.0, 0.86), 0.016, 0.04, "steel", axis="X", segs=10)     # shaft
    arm = Matrix.Rotation(math.radians(-28), 3, "X")
    arm_len = 0.2
    end = Vector((hx + 0.075, 0, 0.86)) + arm @ Vector((0, 0, -arm_len))
    b.box(Vector((hx + 0.075, 0, 0.86)) + arm @ Vector((0, 0, -arm_len / 2)),
          (0.016, 0.03, arm_len + 0.03), "steel", rot=arm)
    b.cyl(end + Vector((0.045, 0, 0)), 0.018, 0.08, "wood", axis="X", segs=10)
    b.cyl(end + Vector((0.088, 0, 0)), 0.021, 0.012, "steel", axis="X", segs=10)
    # A rag tied to the crank arm, from wiping hands.
    b.box(end + Vector((0.0, 0.0, 0.055)), (0.03, 0.05, 0.07), "cream",
          rot=Matrix.Rotation(math.radians(12), 3, "Y"))

    # --- Hose outlet high on the rear of the -X side; the hose hangs in a U
    # along the side wall (clear of the pad) and rises into the holstered nozzle.
    ox = -W / 2 - 0.01
    b.cyl((ox - 0.015, 0.09, 0.95), 0.03, 0.04, "brass", axis="X", segs=12)  # swivel
    p0, c1 = Vector((ox - 0.03, 0.09, 0.95)), Vector((-0.37, 0.13, 0.08))
    c2, p3 = Vector((-0.37, -0.15, 0.08)), Vector((-0.30, -0.10, 0.655))
    hose = []
    for i in range(29):
        t = i / 28
        u = 1 - t
        hose.append(u ** 3 * p0 + 3 * u * u * t * c1 + 3 * u * t * t * c2 + t ** 3 * p3)
    b.tube(hose, 0.016, "rubber", segs=10)
    # Worn brass ferrule where the hose meets the nozzle.
    b.cyl(p3 + Vector((0, 0, 0.01)), 0.02, 0.025, "brass", segs=10)
    # Holster bracket bolted to the cabinet side, carrying the nozzle head.
    b.box((-W / 2 - 0.045, -0.10, 0.765), (0.09, 0.06, 0.012), "steel")
    b.box((-W / 2 - 0.005, -0.10, 0.74), (0.012, 0.08, 0.06), "steel")
    # Nozzle: vertical grip, valve head resting on the bracket, spout forward.
    nz = Vector((-0.30, -0.10, 0.71))
    b.cyl(nz, 0.022, 0.09, "steel", segs=10)                                       # grip
    b.box(nz + Vector((0, -0.005, 0.07)), (0.05, 0.07, 0.05), "steel", bevel=0.005)  # valve head
    b.cyl(nz + Vector((0, -0.09, 0.075)), 0.011, 0.12, "brass", axis="Y", segs=10,
          r2=0.009)                                                                  # spout
    b.box(nz + Vector((0, -0.035, -0.03)), (0.008, 0.05, 0.008), "steel")           # trigger guard
    b.box(nz + Vector((0, -0.03, 0.01)), (0.014, 0.014, 0.055), "ink")              # trigger

    # --- Drip tray in front, and a dented funnel left on the pad.
    b.box((-0.05, -0.245, 0.135), (0.30, 0.12, 0.03), "steel")
    b.box((-0.05, -0.245, 0.1505), (0.27, 0.095, 0.002), "oil")
    b.cyl((0.27, -0.2, 0.165), 0.065, 0.07, "steel", r2=0.012, segs=12,
          rot=Matrix.Rotation(math.radians(8), 3, "X"))  # funnel cone
    b.cyl((0.27, -0.2, 0.215), 0.01, 0.04, "steel", segs=8)

    # --- Slate tally board hung on the back face's side hook (+X side, rear half).
    sl = Matrix.Rotation(math.radians(90), 3, "Z")
    b.box((W / 2 + 0.008, 0.10, 0.55), (0.16, 0.01, 0.2), "wood", rot=sl)
    b.box((W / 2 + 0.014, 0.10, 0.55), (0.14, 0.004, 0.18), "slate", rot=sl)
    for row, count in enumerate((5, 5, 3)):
        for k in range(count):
            zz = 0.60 - row * 0.05
            yy = 0.06 + k * 0.014
            b.box((W / 2 + 0.017, yy, zz), (0.002, 0.003, 0.03), "chalk")
        if count == 5:
            b.box((W / 2 + 0.017, 0.088, 0.60 - row * 0.05), (0.002, 0.075, 0.003), "chalk",
                  rot=Matrix.Rotation(math.radians(30), 3, "X"))
    b.cyl((W / 2 + 0.005, 0.10, 0.66), 0.006, 0.02, "steel", axis="X", segs=6)   # hanging nail


def make_object(name):
    b = Builder()
    build(b)
    bm = b.bm
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for key in b.keys:
        label, hex_rgb, rough, metal = PAINTS[key]
        mat = bpy.data.materials.new(f"Relay pump {label.lower()}")
        mat.use_nodes = True
        pbr = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        pbr.inputs["Base Color"].default_value = (*srgb(hex_rgb), 1.0)
        pbr.inputs["Roughness"].default_value = rough
        pbr.inputs["Metallic"].default_value = metal
        mat.diffuse_color = (*srgb(hex_rgb), 1.0)
        mesh.materials.append(mat)
    for f in mesh.polygons:
        f.use_smooth = False
    mesh.validate()
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    return obj


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    out = Path(argv[0])
    # Run with --factory-startup: the default objects are cleared from a
    # throwaway session, never from someone's open file.
    scene = bpy.context.scene
    for o in list(scene.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    obj = make_object("relay_yard_petrol_dispenser")
    scene.collection.objects.link(obj)
    for o in scene.objects:
        o.select_set(o is obj)
    bpy.context.view_layer.objects.active = obj
    out.parent.mkdir(parents=True, exist_ok=True)
    res = bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB",
                                    use_selection=True, use_active_scene=True,
                                    export_yup=True, export_apply=True)
    if "FINISHED" not in res:
        raise RuntimeError("glTF export failed")


main()
