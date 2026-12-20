"""Original Lantern Bay depot truck for Isle of Tango, authored with Blender MCP.

Set OUT (a .glb path) in BlenderMCP, or run
    blender -b -P scripts/blender-depot-truck.py -- OUT
A small teal cab-over truck with a cream roof and an open stake bed, about
4.4 m long and 2.1 m wide. Metres, origin on the road under the middle of the
truck, forward +Z and up +Y in the exported glTF. The bed floor top is at
1.06 m and its inside (|x| < 0.95, -2.10 < z < -0.03) is left empty: the
preview spawns its own cargo crates there (src/freight.rs).

Every part is written in Bevy axes (x right, y up, z forward) and converted to
Blender's Z-up, -Y-forward frame on the way in, so the glTF export lands back
on the Bevy axes.
"""
import math
import sys
from pathlib import Path

import bpy


def srgb(hex_rgb):
    def lin(c):
        c /= 255.0
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return tuple(lin((hex_rgb >> s) & 0xFF) for s in (16, 8, 0))


PAINTS = [
    ("Depot teal paint", 0x326866),
    ("Cream roof and livery", 0xe7d6a9),
    ("Cab glass", 0x2c4347),
    ("Tyre rubber", 0x262928),
    ("Bed planks", 0xaf7842),
    ("Chassis and trim", 0x3b3f3e),
    ("Lamp glass", 0xf4ead0),
    ("Tail lamp", 0xa8432f),
    ("Amber roof lantern", 0xe0a030),
]
TEAL, CREAM, GLASS, RUBBER, WOOD, DARK, LAMP, TAIL, AMBER = range(len(PAINTS))


class Soup:
    def __init__(self):
        self.v, self.f, self.m = [], [], []

    def add(self, verts, faces, mat, inside=None):
        """Every part is convex, so each face is turned to point away from the
        part's centre (or from `inside` for single panels)."""
        base = len(self.v)
        if inside is None:
            inside = [sum(c) / len(verts) for c in zip(*verts)]
        for face in faces:
            pts = [verts[i] for i in face]
            normal = [0.0, 0.0, 0.0]
            for k, a in enumerate(pts):
                b = pts[(k + 1) % len(pts)]
                normal[0] += (a[1] - b[1]) * (a[2] + b[2])
                normal[1] += (a[2] - b[2]) * (a[0] + b[0])
                normal[2] += (a[0] - b[0]) * (a[1] + b[1])
            mid = [sum(c) / len(pts) for c in zip(*pts)]
            if sum(n * (m - c) for n, m, c in zip(normal, mid, inside)) < 0:
                face = tuple(reversed(face))
            self.f.append(tuple(base + i for i in face))
            self.m.append(mat)
        # Bevy (x, y up, z forward) -> Blender (x, -z, y), a proper rotation.
        self.v += [(x, -z, y) for x, y, z in verts]

    def box(self, lo, hi, mat, skip=()):
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        verts = [
            (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
            (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1),
        ]
        faces = {
            "back": (0, 3, 2, 1), "front": (4, 5, 6, 7),
            "bottom": (0, 1, 5, 4), "top": (3, 7, 6, 2),
            "left": (0, 4, 7, 3), "right": (1, 2, 6, 5),
        }
        self.add(verts, [f for k, f in faces.items() if k not in skip], mat)

    def mirror(self, lo, hi, mat):
        """A box on the right side (+x) and its twin on the left."""
        self.box(lo, hi, mat)
        self.box((-hi[0], lo[1], lo[2]), (-lo[0], hi[1], hi[2]), mat)

    def prism_x(self, x0, x1, profile, mat, cap_mat=None):
        """Extrude a convex side profile [(z, y), ...] across x0..x1."""
        n = len(profile)
        verts = [(x0, y, z) for z, y in profile] + [(x1, y, z) for z, y in profile]
        sides = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
        self.add(verts, sides, mat)
        self.add(verts, [tuple(reversed(range(n))), tuple(range(n, 2 * n))],
                 mat if cap_mat is None else cap_mat)

    def quad_x(self, x, y0, y1, z0, z1, mat):
        verts = [(x, y0, z0), (x, y0, z1), (x, y1, z1), (x, y1, z0)]
        self.add(verts, [(0, 1, 2, 3)], mat, inside=(0.0, 1.2, 1.0))

    def wheel(self, cx, cz, side, radius=0.42, width=0.28, sides=8):
        """An eight-sided tyre with a flat face on the road, plus a cream hub."""
        x_out = cx + side * width / 2
        x_in = cx - side * width / 2
        r = radius / math.cos(math.pi / sides)  # apothem = radius: flat on y = 0
        ring = [
            (cz + r * math.sin(math.tau * (i + 0.5) / sides),
             radius - r * math.cos(math.tau * (i + 0.5) / sides))
            for i in range(sides)
        ]
        self.prism_x(min(x_in, x_out), max(x_in, x_out), ring, RUBBER)
        hub = 0.13
        h = 0.03 * side
        self.box(
            (min(x_out, x_out + h), radius - hub, cz - hub),
            (max(x_out, x_out + h), radius + hub, cz + hub),
            CREAM,
        )


def build(soup):
    # Chassis under everything.
    soup.box((-0.55, 0.40, -2.05), (0.55, 0.62, 1.95), DARK)

    # Wheels: front under the cab, rear under the bed. Outer tyre faces at
    # |x| = 1.02, so the 2.1 m width is set by the mirrors and bed rails.
    for side in (-1, 1):
        for cz in (1.32, -1.38):
            soup.wheel(side * 0.86, cz, side)

    # Cab-over body: flat back, near-vertical nose, raked windscreen. The
    # full-width shell starts above the front tyres; a narrower teal block
    # between them carries it down to the chassis, leaving open wheel wells.
    cab = [
        (0.02, 0.88), (2.16, 0.88), (2.18, 1.12),
        (2.06, 1.84), (0.02, 1.84),
    ]
    soup.prism_x(-0.98, 0.98, cab, TEAL)
    soup.box((-0.70, 0.58, 0.02), (0.70, 0.88, 2.14), TEAL)
    # Cream roof cap with a slight overhang, and a cream waist stripe.
    soup.box((-1.0, 1.84, -0.02), (1.0, 1.98, 2.10), CREAM)
    # The depot's amber lantern on the roof, front and centre.
    soup.box((-0.12, 1.98, 1.70), (0.12, 2.08, 1.90), AMBER)
    soup.mirror((0.98, 1.08, 0.04), (0.995, 1.16, 2.12), CREAM)
    soup.box((-0.98, 1.08, 2.165), (0.98, 1.16, 2.19), CREAM)

    # Windscreen on the raked face, a touch proud of the paint.
    (z0, y0), (z1, y1) = (2.163, 1.22), (2.07, 1.78)
    off = 0.012
    soup.add(
        [(-0.86, y0, z0 + off), (0.86, y0, z0 + off),
         (0.86, y1, z1 + off), (-0.86, y1, z1 + off)],
        [(0, 1, 2, 3)], GLASS, inside=(0.0, 1.2, 1.0),
    )
    for side in (-1, 1):
        x = side * 0.992
        # Door window over the front wheel, a quarter window behind it.
        soup.quad_x(x, 1.22, 1.74, 1.05, 1.98, GLASS)
        soup.quad_x(x, 1.22, 1.74, 0.20, 0.82, GLASS)
    # Door seam, mirror arm and head (out to the 2.1 m width), entry step
    # behind the front wheel, and a dark flare over each front wheel well.
    soup.mirror((0.98, 0.90, 0.95), (0.99, 1.80, 1.0), DARK)
    soup.mirror((0.98, 1.50, 2.0), (1.02, 1.54, 2.04), DARK)
    soup.mirror((1.0, 1.28, 1.98), (1.05, 1.62, 2.08), DARK)
    soup.mirror((0.70, 0.50, 0.25), (0.98, 0.56, 0.78), DARK)
    soup.mirror((0.70, 0.88, 0.84), (1.02, 0.94, 1.80), DARK)

    # Front: bumper, grille and headlamps.
    soup.box((-1.0, 0.42, 2.10), (1.0, 0.64, 2.20), DARK)
    soup.box((-0.40, 0.92, 2.15), (0.40, 1.05, 2.185), DARK)
    soup.mirror((0.55, 0.92, 2.15), (0.85, 1.05, 2.195), LAMP)

    # Open stake bed. Floor top at 1.06; the inside stays clear for cargo.
    soup.box((-1.02, 0.90, -2.20), (1.02, 1.06, 0.0), WOOD)
    # Plank seams on the floor, as thin dark strips on top.
    for x in (-0.51, 0.0, 0.51):
        soup.box((x - 0.012, 1.06, -2.10), (x + 0.012, 1.064, -0.04), DARK)
    # Side rails and tailgate in teal with cream top cappings, dark stakes.
    top = 1.42
    soup.mirror((0.95, 1.06, -2.18), (1.03, top, -0.02), TEAL)
    soup.mirror((0.945, top, -2.18), (1.035, top + 0.04, -0.02), CREAM)
    for z in (-2.14, -1.10, -0.06):
        soup.mirror((1.03, 0.90, z - 0.04), (1.04, top, z + 0.04), DARK)
    soup.box((-0.95, 1.06, -2.18), (0.95, top, -2.10), TEAL)
    soup.box((-0.95, top, -2.18), (0.95, top + 0.04, -2.10), CREAM)
    # Headboard against the cab back: a low board, so the crates stay visible.
    soup.box((-0.95, 1.06, -0.03), (0.95, 1.56, 0.01), DARK)

    # Rear: mud flaps behind the rear tyres, tail lamps on the tailgate.
    soup.mirror((0.70, 0.18, -1.92), (1.02, 0.90, -1.90), DARK)
    soup.mirror((0.76, 1.14, -2.20), (0.96, 1.26, -2.18), TAIL)


def export_truck(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("The active Blender scene is in edit mode.")
    prior = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango depot truck export")
    bpy.context.scene.collection.children.link(collection)
    materials = []
    for name, hex_rgb in PAINTS:
        mat = bpy.data.materials.new(name)
        mat.diffuse_color = (*srgb(hex_rgb), 1.0)
        mat.use_nodes = True
        pbr = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        pbr.inputs["Base Color"].default_value = mat.diffuse_color
        pbr.inputs["Roughness"].default_value = 0.3 if name.endswith("glass") else 0.8
        pbr.inputs["Metallic"].default_value = 0.0
        materials.append(mat)
    soup = Soup()
    build(soup)
    mesh = bpy.data.meshes.new("depot_truck")
    mesh.from_pydata(soup.v, [], soup.f)
    mesh.validate()
    mesh.update()
    for mat in materials:
        mesh.materials.append(mat)
    for face, mid in zip(mesh.polygons, soup.m):
        face.material_index = mid
        face.use_smooth = False
    obj = bpy.data.objects.new("depot_truck", mesh)
    collection.objects.link(obj)
    try:
        for o in prior:
            o.select_set(False)
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        if "FINISHED" not in bpy.ops.export_scene.gltf(
            filepath=str(out), export_format="GLB", use_selection=True,
            use_active_scene=True, export_yup=True,
        ):
            raise RuntimeError("Export failed for depot_truck")
    finally:
        obj.select_set(False)
        for o in prior:
            o.select_set(True)
        bpy.context.view_layer.objects.active = active
    # Left in the scene (in its own collection) for the caller to render or
    # save; KEEP=False removes it.
    if not globals().get("KEEP", False):
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.collections.remove(collection)
        bpy.data.meshes.remove(mesh)
        for mat in materials:
            bpy.data.materials.remove(mat)
    return obj


if __name__ == "__main__" or "OUT" in globals():
    export_truck(Path(globals()["OUT"] if "OUT" in globals() else sys.argv[sys.argv.index("--") + 1]))
