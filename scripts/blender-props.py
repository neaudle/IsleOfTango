"""Build the Tango prop models in Blender and export them as GLB.

Run inside Blender (5.x) with ROOT set to the repository checkout, e.g. from
the Python console or the Blender MCP:

    ROOT = "<repo>"; BATCH = "home"
    exec(open(ROOT + "/scripts/blender-props.py").read())

Everything is built from boxes, extruded outlines and lathed rings made in
this file: no imported, generated or textured parts. Each batch gets its own
scene (`TangoHome`, `TangoFood`, `TangoHousehold`, `TangoWorkshop`,
`TangoKeepsakes`, `TangoTools`, `TangoSmokehouse`, `TangoWeather`,
`TangoTide`), is exported to
crates/sim_preview/assets/models/tango/<folder>/<name>.glb (FOLDERS names
the folder when it is not the batch), rendered to
docs/visual/blender-props/<batch>.png and saved, scene only, to
assets/blend/<batch>.blend.
Later batches add a function to BATCHES and reuse Model, the palette and the
export. Blender is Z up with the front on -Y; the export turns that into Y up
with the front on +Z.
"""

import colorsys
import math

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

MAX_SATURATION = 0.36
ROUGHNESS = 0.9

# style.rs (WOOD, CREAM, SLATE, ROCK, exterior TRIM), furniture.rs (oak, teal,
# iron, quilt red, pane) and props.rs timber. Anything above S 0.36 is pulled
# down to it in `srgb`, which is why WOOD, CREAM and TRIM come out quieter.
PALETTE = {
    "oak": 0x74503D,
    "wood": 0xA6714A,
    "timber": 0xA17454,
    "teal": 0x527975,
    "iron": 0x394146,
    "slate": 0x2F4558,
    "cream": 0xF6E2BE,
    "trim": 0xECE4D2,
    "rock": 0x67655F,
    "lead": 0x657076,
    "pane": 0x56737A,
    "red": 0x956055,
    "ochre": 0xB89A5C,
    "gutskin": 0xD6CCB4,
    "stage": 0xBDB9AC,
    # Batch 2, food. Berry and beet are the accents; one per model.
    "crust": 0xA8703F,
    "dough": 0xD9BF8C,
    "smoked": 0xA87A46,
    "kelp": 0x4D5638,
    "sacking": 0xB5A27C,
    "stoneware": 0x8A7D68,
    "salt": 0xEFEBE2,
    "berry": 0x5E3A5E,
    "beet": 0x7A3348,
    # Batch 3, household goods.
    "driftwood": 0xA89F8E,
    "tar": 0x3A332E,
    # Batch 4, workshop. The red-oxide paint of the Reach bench's old block vise.
    "oxide": 0xA34F36,
    # Batch 5, keepsakes and bags.
    "glass": 0x5F8F86,
    "urchin": 0xA9AE8A,
    "bone": 0xDCD3BF,
    # Batch 9, tide staff. Cast concrete, between rock and stage.
    "concrete": 0x8E8B82,
}


def srgb(c):
    r, g, b = ((c >> 16) & 255) / 255, ((c >> 8) & 255) / 255, (c & 255) / 255
    h, l, s = colorsys.rgb_to_hls(r, g, b)
    return colorsys.hls_to_rgb(h, l, min(s, MAX_SATURATION))


def linear(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def material(key):
    name = "tango_" + key
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    rgb = srgb(PALETTE[key])
    lin = [linear(v) for v in rgb] + [1.0]
    node = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    node.inputs["Base Color"].default_value = lin
    node.inputs["Metallic"].default_value = 0.0
    node.inputs["Roughness"].default_value = ROUGHNESS
    mat.diffuse_color = lin
    mat.roughness = ROUGHNESS
    mat.metallic = 0.0
    return mat


class Model:
    """One prop: a single mesh with a few flat-colour material slots."""

    def __init__(self, name):
        self.name = name
        self.bm = bmesh.new()
        self.mats = []

    def slot(self, key):
        if key not in self.mats:
            self.mats.append(key)
        return self.mats.index(key)

    def _face(self, verts, key, smooth=False):
        f = self.bm.faces.new(verts)
        f.material_index = self.slot(key)
        f.smooth = smooth
        return f

    def box(self, key, c, s, rot=(0, 0, 0), taper=(1, 1)):
        """A box centred on c with size s; taper scales the top face in x, y."""
        m = Matrix.Translation(c) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4()
        v = {}
        for i in (-1, 1):
            for j in (-1, 1):
                for k in (-1, 1):
                    tx, ty = taper if k > 0 else (1, 1)
                    p = Vector((i * s[0] / 2 * tx, j * s[1] / 2 * ty, k * s[2] / 2))
                    v[i, j, k] = self.bm.verts.new(m @ p)
        for axis in range(3):
            for side in (-1, 1):
                ring = []
                for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                    idx = [a, b]
                    idx.insert(axis, side)
                    ring.append(v[tuple(idx)])
                self._face(ring, key)

    def bar(self, key, p0, p1, thick):
        """A square bar from p0 to p1."""
        p0, p1 = Vector(p0), Vector(p1)
        d = p1 - p0
        q = Vector((1, 0, 0)).rotation_difference(d.normalized())
        self.box(key, (p0 + p1) / 2, (d.length, thick, thick), rot=[math.degrees(a) for a in q.to_euler()])

    def outline(self, key, pts, x0, x1):
        """A (y, z) outline extruded from x0 to x1."""
        a = [self.bm.verts.new((x0, y, z)) for y, z in pts]
        b = [self.bm.verts.new((x1, y, z)) for y, z in pts]
        self._face(a, key)
        self._face(b, key)
        n = len(pts)
        for i in range(n):
            self._face([a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]], key)

    def slab(self, key, pts, z0, z1, inset=1.0):
        """An (x, y) outline extruded up from z0 to z1; inset scales the top
        outline toward its centre, for a rounded back."""
        cx = sum(p[0] for p in pts) / len(pts)
        cy = sum(p[1] for p in pts) / len(pts)
        a = [self.bm.verts.new((x, y, z0)) for x, y in pts]
        b = [self.bm.verts.new((cx + (x - cx) * inset, cy + (y - cy) * inset, z1)) for x, y in pts]
        self._face(a, key)
        self._face(b, key)
        n = len(pts)
        for i in range(n):
            self._face([a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]], key)

    def prism(self, key, pts, y0, y1, ends=None):
        """An (x, z) outline extruded from y0 to y1; `ends` colours the caps."""
        a = [self.bm.verts.new((x, y0, z)) for x, z in pts]
        b = [self.bm.verts.new((x, y1, z)) for x, z in pts]
        self._face(a, ends or key)
        self._face(b, ends or key)
        n = len(pts)
        for i in range(n):
            self._face([a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]], key)

    def lathe(self, key, c, profile, n, caps=(None, None), smooth=True, stretch=(1, 1)):
        """Rings of (radius, z) turned round the vertical through c; stretch
        scales the rings in x and y for an oval."""
        rings = []
        for r, z in profile:
            rings.append(
                [
                    self.bm.verts.new(
                        (
                            c[0] + stretch[0] * r * math.cos(math.tau * (i + 0.5) / n),
                            c[1] + stretch[1] * r * math.sin(math.tau * (i + 0.5) / n),
                            c[2] + z,
                        )
                    )
                    for i in range(n)
                ]
            )
        for lo, hi in zip(rings, rings[1:]):
            for i in range(n):
                self._face([lo[i], lo[(i + 1) % n], hi[(i + 1) % n], hi[i]], key, smooth)
        for ring, cap in zip((rings[0], rings[-1]), caps):
            if cap:
                self._face(ring, cap)

    def finish(self, collection, at):
        bm = self.bm
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        lo = Vector([min(v.co[i] for v in bm.verts) for i in range(3)])
        hi = Vector([max(v.co[i] for v in bm.verts) for i in range(3)])
        # Origin at the floor centre of the bounding box.
        shift = Vector(((lo.x + hi.x) / -2, (lo.y + hi.y) / -2, -lo.z))
        bmesh.ops.translate(bm, verts=bm.verts, vec=shift)
        tris = sum(len(f.verts) - 2 for f in bm.faces)
        mesh = bpy.data.meshes.new(self.name)
        bm.to_mesh(mesh)
        bm.free()
        for key in self.mats:
            mesh.materials.append(material(key))
        obj = bpy.data.objects.new(self.name, mesh)
        obj.location = at
        collection.objects.link(obj)
        size = hi - lo
        return {
            "name": self.name,
            "object": obj,
            "size": (round(size.x, 3), round(size.y, 3), round(size.z, 3)),
            "triangles": tris,
            "materials": list(self.mats),
            "shift": tuple(round(v, 3) for v in shift),
        }


# --- Batch 1: home fixtures -------------------------------------------------


def home_door():
    # interior.rs: the standard door gap is 3 m in a 3.8 m wall, 0.5 m through.
    m = Model("home_door")
    for s in (-1, 1):
        m.box("oak", (s * 1.38, 0, 1.9), (0.24, 0.5, 3.8))
    m.box("oak", (0, 0, 3.66), (2.52, 0.5, 0.28))
    m.box("slate", (0, 0, 0.06), (2.52, 0.5, 0.12))
    m.box("rock", (0, -0.52, 0.07), (2.9, 0.54, 0.14))
    for i in range(6):
        x = (i - 2.5) * 0.42
        m.box(("wood", "timber")[i % 2], (x, -0.02 - 0.012 * (i % 2), 1.82), (0.42, 0.1, 3.4))
    for z in (0.75, 2.85):
        m.box("oak", (0, -0.12, z), (2.44, 0.1, 0.22))
        m.box("iron", (-1.0, -0.185, z), (0.5, 0.04, 0.1))
    m.box("iron", (0.98, -0.11, 1.8), (0.16, 0.08, 0.44))
    m.box("iron", (0.98, -0.2, 1.8), (0.1, 0.12, 0.1))
    return m


def home_window():
    # A 0.56 m frame with a shutter folded back on each side: 1.0 m in all, so
    # scaling X by the pane width fits any pane of Wall::windows.
    m = Model("home_window")
    m.box("trim", (0, 0, 0.05), (0.66, 0.25, 0.1))
    for s in (-1, 1):
        m.box("trim", (s * 0.24, 0.02, 0.61), (0.08, 0.14, 1.02))
        m.box("teal", (s * 0.4, 0.0, 0.64), (0.2, 0.08, 1.04))
        for z in (0.32, 0.96):
            m.box("oak", (s * 0.4, -0.03, z), (0.2, 0.1, 0.1))
    m.box("trim", (0, 0.02, 1.16), (0.56, 0.14, 0.08))
    m.box("trim", (0, 0.02, 0.61), (0.08, 0.12, 1.02))
    m.box("pane", (0, 0.04, 0.61), (0.4, 0.08, 1.02))
    return m


def home_loft_stair():
    # The loft floor (z = 4.0 in the room files) leaves a 2.4 x 8 m opening;
    # this climbs 4.0 m in 3.6 m, 2.0 m wide, foot at the front.
    m = Model("home_loft_stair")
    rise, run, foot = 4.0, 3.6, 0.42
    for s in (-1, 1):
        x = s * 0.93
        m.outline(
            "oak",
            [(-run / 2, 0), (-run / 2 + foot, 0), (run / 2, rise), (run / 2 - foot, rise)],
            x - 0.07,
            x + 0.07,
        )
    steps = 13
    for i in range(1, steps):
        z = rise * i / steps
        y = -run / 2 + foot / 2 + (run - foot) * z / rise
        m.box(("wood", "timber")[i % 2], (0, y, z - 0.05), (1.74, 0.36, 0.1))
    return m


def home_chimney():
    # smoke.rs draws the home flue 0.56 wide under a 0.88 cap.
    m = Model("home_chimney")
    m.box("lead", (0, 0, 0.08), (0.9, 0.9, 0.16), taper=(0.84, 0.84))
    m.box("iron", (0, 0, 0.58), (0.66, 0.66, 0.84), taper=(0.86, 0.86))
    m.box("iron", (0, 0, 1.06), (0.7, 0.7, 0.12))
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.box("iron", (sx * 0.27, sy * 0.27, 1.19), (0.09, 0.09, 0.14))
    m.box("slate", (0, 0, 1.3), (0.9, 0.9, 0.08))
    m.box("slate", (0, 0, 1.37), (0.9, 0.9, 0.06), taper=(0.3, 0.3))
    return m


def pantry_cupboard():
    m = Model("pantry_cupboard")
    m.box("oak", (0, 0.04, 0.07), (1.5, 0.58, 0.14))
    m.box("oak", (0, 0.055, 1.1), (1.52, 0.59, 1.92))
    m.box("oak", (0, 0, 2.13), (1.6, 0.7, 0.14))
    for s in (-1, 1):
        m.box("timber", (s * 0.37, -0.27, 1.1), (0.7, 0.08, 1.78))
        for z, h in ((1.52, 0.72), (0.62, 0.72)):
            m.box("wood", (s * 0.37, -0.29, z), (0.48, 0.08, h))
        m.box("cream", (s * 0.09, -0.305, 1.08), (0.09, 0.09, 0.09))
    return m


def storage_cabinet():
    m = Model("storage_cabinet")
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.box("oak", (sx * 0.62, sy * 0.25 + 0.04, 0.09), (0.12, 0.12, 0.18))
    m.box("oak", (0, 0.04, 1.0), (1.36, 0.62, 1.64))
    m.box("oak", (0, 0, 1.86), (1.4, 0.7, 0.08))
    for s in (-1, 1):
        m.box("teal", (s * 0.33, -0.29, 1.0), (0.64, 0.08, 1.52))
        for z in (0.52, 1.48):
            m.box("iron", (s * 0.54, -0.325, z), (0.22, 0.05, 0.1))
    m.box("iron", (0.02, -0.33, 1.0), (0.34, 0.05, 0.12))
    m.box("iron", (-0.1, -0.325, 0.92), (0.12, 0.05, 0.16))
    return m


def wash_stand():
    m = Model("wash_stand")
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.box("oak", (sx * 0.44, sy * 0.23, 0.36), (0.09, 0.09, 0.72))
    m.box("timber", (0, 0, 0.76), (0.98, 0.56, 0.08))
    m.box("oak", (0, 0, 0.24), (0.88, 0.46, 0.08))
    m.box("oak", (0, 0.24, 0.9), (0.98, 0.08, 0.2))
    m.lathe(
        "cream",
        (-0.08, -0.02, 0.8),
        [(0.15, 0), (0.25, 0.14), (0.2, 0.14), (0.17, 0.09)],
        8,
        caps=("cream", "pane"),
    )
    m.lathe("cream", (0.22, 0.0, 0.28), [(0.09, 0), (0.12, 0.14), (0.07, 0.26)], 6, caps=("cream", "cream"))
    # A towel folded over the front edge, right of the basin.
    m.box("red", (0.33, -0.295, 0.66), (0.22, 0.03, 0.3))
    m.box("red", (0.33, -0.2, 0.812), (0.22, 0.22, 0.025))
    return m


def linen_line():
    m = Model("linen_line")
    for s in (-1, 1):
        m.box("oak", (s * 1.44, 0, 1.0), (0.12, 0.12, 2.0))
        m.box("oak", (s * 1.44, 0, 0.05), (0.12, 0.3, 0.1))
    # The line itself is rope: a hand-sized detail, so 0.04 m thick.
    nodes = [(-1.4, 0, 1.9), (-1.12, 0, 1.8), (1.12, 0, 1.8), (1.4, 0, 1.9)]
    for a, b in zip(nodes, nodes[1:]):
        m.bar("rock", a, b, 0.04)
    for key, x0, width, drop in (("cream", -0.98, 1.0, 1.05), ("teal", 0.22, 0.72, 0.8)):
        strip = width / 3
        for i in range(3):
            x = x0 + (i + 0.5) * strip
            m.box(key, (x, 0, 1.83 - drop / 2), (strip + 0.01, 0.03, drop), rot=(0, 0, (-9, 9, -9)[i]))
        for px in (x0 + 0.12, x0 + width - 0.12):
            m.box("timber", (px, 0, 1.82), (0.05, 0.07, 0.12))
    return m


def peg_rail():
    m = Model("peg_rail")
    m.box("oak", (0, 0.11, 1.72), (1.6, 0.08, 0.2))
    m.box("oak", (0, 0.04, 1.86), (1.6, 0.22, 0.08))
    for x in (-0.6, -0.2, 0.2, 0.6):
        m.box("timber", (x, -0.01, 1.72), (0.08, 0.16, 0.08))
    # Rain cape (gut-skin kamleika): pale, hooded, with a darker hem.
    m.box("gutskin", (-0.42, -0.02, 1.26), (0.62, 0.17, 0.86), taper=(0.5, 0.7))
    m.box("gutskin", (-0.42, -0.02, 1.71), (0.26, 0.17, 0.22), taper=(0.6, 0.8))
    m.box("timber", (-0.42, -0.02, 0.8), (0.64, 0.18, 0.08))
    # Fogbank oilskin: longer, ochre, sleeves hanging at the sides.
    m.box("ochre", (0.4, -0.02, 1.14), (0.5, 0.17, 1.14), taper=(0.62, 0.7))
    for s in (-1, 1):
        m.box("ochre", (0.4 + s * 0.27, -0.02, 1.26), (0.13, 0.13, 0.8), rot=(0, s * 8, 0))
    m.box("slate", (0.4, -0.02, 1.72), (0.3, 0.18, 0.1))
    # Sea boots on the floor under the coats.
    for x in (-0.14, 0.06):
        m.box("slate", (x, -0.01, 0.06), (0.15, 0.28, 0.12))
        m.box("slate", (x, 0.05, 0.3), (0.15, 0.16, 0.36))
    return m


# --- Batch 2: food -----------------------------------------------------------

# An 8-sided lathe ring of radius r spans 2 r cos(22.5 deg) across its flats
# and corners alike, so R(w) is the radius that spans w.
def R(w, n=8):
    return w / 2 / math.cos(math.pi / n)


def fish(m, x0, x1, y, w, z0, z1, roll=0.0):
    """A whole smoked fish lying on its side: a lens of a body and a forked
    tail, rolled by `roll` degrees about its length."""
    bm = m.bm
    first = len(bm.verts)
    L = x1 - x0
    body_end = x0 + L * 0.8
    h = w / 2
    body = [
        (x0, y),
        (x0 + L * 0.08, y - h * 0.7),
        (x0 + L * 0.3, y - h),
        (x0 + L * 0.62, y - h * 0.8),
        (body_end, y - h * 0.3),
        (body_end, y + h * 0.3),
        (x0 + L * 0.62, y + h * 0.8),
        (x0 + L * 0.3, y + h),
        (x0 + L * 0.08, y + h * 0.7),
    ]
    m.slab("smoked", body, z0, z1, inset=0.7)
    tail = [(body_end - 0.01, y - h * 0.2), (x1, y - h * 0.9), (x1 - L * 0.06, y), (x1, y + h * 0.9), (body_end - 0.01, y + h * 0.2)]
    m.slab("smoked", tail, z0, z0 + (z1 - z0) * 0.5)
    if roll:
        bm.verts.ensure_lookup_table()
        bmesh.ops.rotate(
            bm,
            verts=bm.verts[first:],
            cent=((x0 + x1) / 2, y, (z0 + z1) / 2),
            matrix=Matrix.Rotation(math.radians(roll), 3, "X"),
        )


def smoked_fish():
    # content/items/groceries/0166-smoked-fish.toml: two fish on a paper, the
    # second shingled against the first.
    m = Model("smoked_fish")
    m.box("trim", (0, 0, 0.006), (0.5, 0.2, 0.012))
    fish(m, -0.24, 0.2, -0.05, 0.088, 0.012, 0.058)
    fish(m, 0.24, -0.2, 0.038, 0.09, 0.036, 0.089, roll=-24)
    return m


def dried_kelp():
    # 0167-dried-kelp.toml: folded fronds in a bundle tied twice with twine.
    m = Model("dried_kelp")
    for y, z, w in ((-0.055, 0.025, 0.07), (0.0, 0.022, 0.075), (0.055, 0.025, 0.07)):
        m.box("kelp", (0, y, z), (0.5, w, 0.044), taper=(1.0, 0.8))
    for y in (-0.03, 0.03):
        m.box("kelp", (0.01, y, 0.068), (0.46, 0.07, 0.044), taper=(0.96, 0.8))
    m.box("kelp", (-0.01, 0, 0.108), (0.4, 0.07, 0.04), taper=(0.9, 0.7))
    for x in (-0.13, 0.13):
        m.box("gutskin", (x, 0, 0.065), (0.035, 0.2, 0.13), taper=(1.0, 0.72))
    m.box("gutskin", (0.13, 0, 0.14), (0.06, 0.04, 0.02))
    return m


def berry_preserve():
    # 0168-berry-preserve.toml: a jar of crowberry preserve under a tied cloth.
    m = Model("berry_preserve")
    r = R(0.14)
    m.lathe("berry", (0, 0, 0), [(r * 0.86, 0), (r * 0.93, 0.015), (r * 0.93, 0.14), (r * 0.8, 0.152)], 8, caps=("berry", None))
    m.lathe("cream", (0, 0, 0), [(r * 0.9, 0.128), (r * 0.9, 0.172), (r * 0.62, 0.2)], 8, caps=(None, "cream"))
    m.lathe("timber", (0, 0, 0), [(r, 0.152), (r, 0.166)], 8, caps=("timber", "timber"))
    return m


def rye_flour():
    # 0169-rye-flour.toml: a sack gathered and tied at the neck.
    m = Model("rye_flour")
    r = 0.24
    stretch = (R(0.45) / r, R(0.35) / r)
    m.lathe(
        "sacking",
        (0, 0, 0),
        [(0.2, 0), (0.24, 0.06), (0.235, 0.3), (0.19, 0.42), (0.08, 0.5)],
        8,
        caps=("sacking", None),
        stretch=stretch,
    )
    m.lathe("timber", (0, 0, 0), [(0.09, 0.48), (0.09, 0.53)], 8, caps=(None, "timber"), stretch=stretch)
    m.lathe("sacking", (0, 0, 0), [(0.06, 0.53), (0.14, 0.6)], 8, caps=(None, "sacking"), stretch=stretch)
    return m


def coarse_salt():
    # 0170-coarse-salt.toml: a stoneware crock, glazed at the shoulder,
    # heaped with salt.
    m = Model("coarse_salt")
    r = R(0.25)
    m.lathe("stoneware", (0, 0, 0), [(r * 0.8, 0), (r * 0.95, 0.03), (r, 0.17)], 8, caps=("stoneware", None))
    m.lathe("slate", (0, 0, 0), [(r, 0.17), (r * 0.88, 0.245), (r * 0.93, 0.27)], 8)
    m.lathe("salt", (0, 0, 0), [(r * 0.93, 0.27), (r * 0.6, 0.29), (r * 0.2, 0.3)], 8, caps=(None, "salt"))
    return m


def meal_bowl():
    # A turned bowl of soup, chowder or porridge.
    m = Model("meal_bowl")
    r = R(0.3)
    m.lathe(
        "wood",
        (0, 0, 0),
        [(r * 0.42, 0), (r * 0.46, 0.02), (r * 0.8, 0.06), (r, 0.12), (r * 0.9, 0.12), (r * 0.85, 0.1)],
        8,
        caps=("wood", "cream"),
    )
    for x, y, a in ((-0.03, 0.02, 30), (0.04, -0.02, -20)):
        m.box("kelp", (x, y, 0.103), (0.07, 0.02, 0.008), rot=(0, 0, a))
    return m


def meal_loaf():
    # A scored loaf on a bread board.
    m = Model("meal_loaf")
    m.box("timber", (0, 0, 0.0125), (0.35, 0.2, 0.025))
    m.box("crust", (0, 0, 0.065), (0.27, 0.15, 0.08), taper=(1.03, 1.03))
    m.box("crust", (0, 0, 0.138), (0.278, 0.155, 0.066), taper=(0.82, 0.55))
    for x in (-0.07, 0, 0.07):
        m.box("dough", (x, 0, 0.174), (0.025, 0.075, 0.012), rot=(0, 0, 30))
    return m


def meal_pie():
    # A lattice pie in an enamel dish; the filling shows beet red.
    m = Model("meal_pie")
    r = R(0.35)
    m.lathe("lead", (0, 0, 0), [(r * 0.72, 0), (r * 0.92, 0.045), (r, 0.05)], 8, caps=("lead", None))
    m.lathe("crust", (0, 0, 0), [(r, 0.05), (r * 0.94, 0.068), (r * 0.76, 0.066)], 8)
    m.lathe("beet", (0, 0, 0), [(r * 0.78, 0.062)], 8, caps=("beet", None))
    for t in (-0.05, 0.05):
        m.box("crust", (t, 0, 0.072), (0.035, 0.27, 0.016))
        m.box("crust", (0, t, 0.072), (0.27, 0.035, 0.016))
    return m


def meal_flatbread():
    # A round flatbread on a paddle board, dotted with berry or beet.
    m = Model("meal_flatbread")
    m.box("oak", (-0.055, 0, 0.0125), (0.34, 0.3, 0.025))
    m.box("oak", (0.17, 0, 0.0125), (0.11, 0.08, 0.025))
    m.lathe(
        "dough",
        (-0.055, 0, 0.025),
        [(R(0.29), 0), (R(0.29), 0.018), (R(0.26), 0.03)],
        8,
        caps=("dough", "dough"),
        stretch=(1, 0.9),
    )
    for x, y in ((-0.12, 0.05), (-0.02, 0.07), (0.03, -0.04), (-0.08, -0.06), (-0.05, 0.0)):
        m.box("berry", (x - 0.0, y, 0.0545), (0.036, 0.036, 0.011), rot=(0, 0, 25))
    return m


def meal_skillet():
    # An iron skillet of fried fish and beet, the handle rising to the right.
    m = Model("meal_skillet")
    r = R(0.3)
    m.lathe("iron", (0, 0, 0), [(r * 0.8, 0), (r, 0.065), (r * 0.9, 0.065), (r * 0.84, 0.03)], 8, caps=("iron", "oak"))
    for y, a in ((-0.04, 12), (0.045, -8)):
        m.box("cream", (-0.01, y, 0.045), (0.16, 0.065, 0.03), rot=(0, 0, a), taper=(0.9, 0.8))
    for x, y in ((0.08, 0.0), (-0.1, 0.01)):
        m.box("beet", (x, y, 0.045), (0.035, 0.035, 0.03), rot=(0, 0, 20))
    m.bar("iron", (0.13, 0, 0.05), (0.347, 0, 0.088), 0.03)
    return m


def meal_cakes():
    # Fish cakes or fritters: three browned rounds on a stoneware plate, one
    # leaning on the others, with a sprig of kelp.
    m = Model("meal_cakes")
    r = R(0.3)
    m.lathe("stoneware", (0, 0, 0), [(r * 0.62, 0), (r * 0.94, 0.016), (r, 0.024)], 8, caps=("stoneware", "trim"))
    rc = R(0.11, 6)
    for x, y, z, tilt in ((-0.055, -0.04, 0.024, 0), (0.06, -0.03, 0.024, 0), (0.0, 0.055, 0.03, -14)):
        before = set(m.bm.verts)
        m.lathe("crust", (0, 0, 0), [(rc, 0), (rc, 0.026), (rc * 0.72, 0.036)], 6, caps=(None, "dough"), smooth=False)
        new = [v for v in m.bm.verts if v not in before]
        if tilt:
            bmesh.ops.rotate(m.bm, verts=new, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(tilt), 3, "X"))
        bmesh.ops.translate(m.bm, verts=new, vec=(x, y, z))
    m.box("kelp", (0.085, 0.07, 0.03), (0.08, 0.022, 0.01), rot=(0, 0, -35))
    return m


def meal_roll():
    # A kelp-wrapped roll on a board, two cut rounds stood beside it showing
    # the pale filling and a heart of beet.
    m = Model("meal_roll")
    m.box("timber", (0, 0, 0.0125), (0.36, 0.16, 0.025))
    before = set(m.bm.verts)
    m.lathe("kelp", (0, 0, 0), [(R(0.075), 0), (R(0.075), 0.2)], 8, caps=("cream", "cream"), smooth=True)
    new = [v for v in m.bm.verts if v not in before]
    bmesh.ops.rotate(m.bm, verts=new, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(90), 3, "Y"))
    bmesh.ops.translate(m.bm, verts=new, vec=(-0.155, -0.01, 0.025 + 0.075 / 2))
    for x in (0.095, 0.142):
        m.lathe("kelp", (x, 0.02, 0.025), [(R(0.07), 0), (R(0.07), 0.03)], 8, caps=(None, "cream"))
        m.box("beet", (x, 0.02, 0.0575), (0.024, 0.024, 0.008), rot=(0, 0, 22))
    return m


def meal_greens():
    # Wilted greens or a kelp salad: a heap of leaves on a turned wooden
    # plate, with beet and berry through it.
    m = Model("meal_greens")
    r = R(0.3)
    m.lathe("wood", (0, 0, 0), [(r * 0.6, 0), (r * 0.94, 0.018), (r, 0.026)], 8, caps=("wood", "oak"))
    m.lathe("kelp", (0, 0, 0.026), [(R(0.2, 6), 0), (R(0.13, 6), 0.045), (R(0.04, 6), 0.065)], 6, caps=(None, "kelp"), smooth=False)
    for x, y, a in ((-0.07, -0.05, 25), (0.075, -0.04, -40), (0.02, 0.08, 80)):
        m.box("kelp", (x, y, 0.045), (0.11, 0.045, 0.014), rot=(0, 0, a), taper=(0.6, 0.5))
    for x, y in ((-0.03, -0.075), (0.05, 0.04)):
        m.box("beet", (x, y, 0.06), (0.03, 0.03, 0.022), rot=(0, 0, 30))
    return m


def meal_bake():
    # A berry or shellfish bake in a lead tray with lugs, the crust risen in
    # knobs and slashed twice to show the filling.
    m = Model("meal_bake")
    m.box("lead", (0, 0, 0.022), (0.32, 0.22, 0.044), taper=(1.06, 1.06))
    for s in (-1, 1):
        m.box("lead", (s * 0.19, 0, 0.038), (0.05, 0.09, 0.012))
    m.box("crust", (0, 0, 0.05), (0.31, 0.21, 0.024), taper=(0.92, 0.9))
    for x in (-0.05, 0.05):
        m.box("berry", (x, 0, 0.062), (0.022, 0.15, 0.006), rot=(0, 0, 12))
    for x, y in ((-0.1, 0.05), (0.1, -0.05), (0.0, 0.06), (-0.01, -0.06)):
        m.box("crust", (x, y, 0.066), (0.06, 0.05, 0.02), rot=(0, 0, 20), taper=(0.6, 0.6))
    return m


def meal_noodles():
    # Kelp noodles: a deep teal-glazed bowl of broth, the dark noodles heaped
    # in the middle with two strands lifted over, chopsticks across the rim.
    m = Model("meal_noodles")
    r = R(0.24)
    m.lathe(
        "teal",
        (0, 0, 0),
        [(r * 0.5, 0), (r * 0.86, 0.06), (r, 0.11), (r * 0.9, 0.11)],
        8,
        caps=("teal", "dough"),
    )
    m.lathe("kelp", (0, 0, 0.1), [(R(0.15, 6), 0), (R(0.08, 6), 0.02)], 6, caps=(None, "kelp"), smooth=False)
    for y, a in ((-0.035, 14), (0.0, -10), (0.03, 22)):
        m.box("kelp", (0.0, y, 0.123), (0.15, 0.012, 0.01), rot=(0, 0, a))
    for y in (0.045, 0.075):
        m.bar("timber", (-0.17, y, 0.117), (0.17, y - 0.03, 0.117), 0.012)
    return m


def meal_pancakes():
    # Sweet kelp pancakes: three stacked, each a little off the one below, on
    # a stoneware plate with a pool of berry on top.
    m = Model("meal_pancakes")
    r = R(0.28)
    m.lathe("stoneware", (0, 0, 0), [(r * 0.62, 0), (r * 0.94, 0.016), (r, 0.022)], 8, caps=("stoneware", "trim"))
    rp = R(0.19)
    z = 0.022
    for x, y in ((0.0, 0.0), (0.012, -0.008), (-0.006, 0.01)):
        m.lathe("dough", (x, y, z), [(rp, 0), (rp * 0.95, 0.024)], 8, caps=(None, "crust"))
        z += 0.024
    m.lathe("berry", (-0.012, 0.012, z - 0.002), [(R(0.1, 6), 0), (R(0.08, 6), 0.008)], 6, caps=(None, "berry"), smooth=False)
    m.box("berry", (0.07, -0.055, z - 0.02), (0.025, 0.018, 0.04), rot=(0, 0, -40))
    return m


def meal_platter():
    # A shared platter, fish and shellfish or a heap of steamed shells: an
    # oval pewter platter with a whole fish down one side and dark shells by it.
    m = Model("meal_platter")
    r = 0.15
    m.lathe("lead", (0, 0, 0), [(r * 0.85, 0), (r, 0.018), (r * 0.9, 0.024)], 8, caps=("lead", "lead"), stretch=(R(0.42) / r, R(0.26) / r))
    fish(m, -0.17, 0.14, -0.045, 0.085, 0.022, 0.06)
    for x, y, a in ((-0.1, 0.06, 20), (-0.03, 0.065, -15), (0.04, 0.06, 35), (0.11, 0.04, -30)):
        m.box("iron", (x, y, 0.036), (0.06, 0.04, 0.03), rot=(0, 0, a), taper=(0.75, 0.45))
    return m


def meal_strips():
    # A small plate of toast with berry compote, or of crisped, smoked or
    # glazed kelp strips: a slice of toast and four ribbons fanned beside it.
    m = Model("meal_strips")
    r = R(0.24)
    m.lathe("stoneware", (0, 0, 0), [(r * 0.62, 0), (r * 0.94, 0.014), (r, 0.02)], 8, caps=("stoneware", "trim"))
    m.box("crust", (-0.045, 0.0, 0.032), (0.1, 0.11, 0.024), rot=(0, 0, 12))
    m.box("berry", (-0.045, 0.0, 0.047), (0.08, 0.09, 0.006), rot=(0, 0, 12))
    for x, length, a in ((0.035, 0.15, 84), (0.058, 0.15, 95), (0.08, 0.13, 86), (0.1, 0.1, 97)):
        m.box("kelp", (x, 0.0, 0.025), (length, 0.016, 0.01), rot=(0, 0, a))
    return m


def meal_frittata():
    # A beet green frittata in a small iron pan: the egg set golden and
    # domed, beet greens and a few beet pieces through the top, a short
    # wooden handle on an iron shank out to +X.
    m = Model("meal_frittata")
    r = R(0.22)
    m.lathe("iron", (0, 0, 0), [(r * 0.84, 0), (r, 0.05), (r * 0.92, 0.05)], 8, caps=("iron", None))
    m.lathe("dough", (0, 0, 0), [(r * 0.92, 0.04), (r * 0.86, 0.056)], 8, caps=(None, "ochre"))
    for x, y, a in ((-0.045, 0.035, 30), (0.04, 0.04, -50), (-0.01, -0.05, 75)):
        m.box("kelp", (x, y, 0.058), (0.06, 0.024, 0.008), rot=(0, 0, a), taper=(0.6, 0.6))
    for x, y in ((0.05, -0.025), (-0.055, -0.02)):
        m.box("beet", (x, y, 0.06), (0.024, 0.024, 0.012), rot=(0, 0, 20))
    m.bar("iron", (0.095, 0, 0.042), (0.16, 0, 0.052), 0.018)
    m.bar("timber", (0.15, 0, 0.05), (0.3, 0, 0.066), 0.026)
    return m


def meal_pickles():
    # Brine-pickled roots: a squat stoneware crock with a slate glaze band,
    # brine at the mouth with a beet round and two pale roots standing in it,
    # its six-sided wooden lid set down to +X.
    m = Model("meal_pickles")
    r = R(0.17)
    m.lathe(
        "stoneware",
        (0, 0, 0),
        [(r * 0.82, 0), (r, 0.06), (r * 0.96, 0.13), (r * 0.8, 0.16)],
        8,
        caps=("stoneware", None),
    )
    m.lathe("slate", (0, 0, 0), [(r * 0.8, 0.16), (r * 0.84, 0.18), (r * 0.76, 0.18)], 8, caps=(None, "pane"))
    m.box("beet", (-0.02, 0.012, 0.19), (0.05, 0.05, 0.03), rot=(0, 18, 20), taper=(0.8, 0.8))
    for x, y, a in ((0.025, -0.01, -12), (0.0, -0.03, 10)):
        m.box("dough", (x, y, 0.2), (0.02, 0.02, 0.07), rot=(a, -a, 0), taper=(0.6, 0.6))
    m.lathe("timber", (0.16, 0.03, 0), [(R(0.13, 6), 0), (R(0.13, 6), 0.018)], 6, caps=(None, "timber"), smooth=False)
    return m


def meal_pilaf():
    # Beet and shellfish pilaf: a wide slate-glazed bowl heaped with grain
    # stained pink by the beet, two dark shells and beet dice on the heap and a
    # sprig of kelp.
    m = Model("meal_pilaf")
    r = R(0.28)
    m.lathe(
        "slate",
        (0, 0, 0),
        [(r * 0.5, 0), (r * 0.86, 0.045), (r, 0.075), (r * 0.9, 0.075)],
        8,
        caps=("slate", None),
    )
    m.lathe("dough", (0, 0, 0.065), [(r * 0.9, 0), (R(0.16, 6), 0.035), (R(0.06, 6), 0.05)], 6, caps=(None, "beet"), smooth=False)
    for x, y, a in ((-0.055, -0.03, 25), (0.05, 0.035, -40)):
        m.box("iron", (x, y, 0.105), (0.055, 0.038, 0.026), rot=(0, 15, a), taper=(0.75, 0.45))
    for x, y in ((0.045, -0.05), (-0.04, 0.05)):
        m.box("beet", (x, y, 0.1), (0.022, 0.022, 0.018), rot=(0, 0, 30))
    m.box("kelp", (0.005, 0.0, 0.122), (0.06, 0.016, 0.008), rot=(0, 0, 60))
    return m


# --- Batch 3: household goods -----------------------------------------------
# Hand-sized things, so parts go below 0.08 m; nothing is thinner than 0.01 m.
# Round parts are lathed with 8 or 12 sides; a lathe's flat sides face the
# axes, so R(width, n) gives the ring radius for a wanted width.


def cooking_pot():
    # 0157-cooking-pot.toml, "Iron cooking pot": 0.45 over the handles.
    m = Model("cooking_pot")
    r = R(0.37, 8)
    m.lathe("iron", (0, 0, 0), [(r * 0.7, 0), (r * 0.96, 0.06), (r, 0.16), (r * 0.92, 0.245)], 8, caps=("iron", None))
    # Lid: a lip band and a low dome, creased where they meet.
    m.lathe("lead", (0, 0, 0), [(r, 0.245), (r, 0.268)], 8)
    m.lathe("lead", (0, 0, 0), [(r, 0.268), (r * 0.5, 0.31)], 8, caps=(None, "lead"))
    m.box("oak", (0, 0, 0.33), (0.07, 0.07, 0.04), taper=(0.8, 0.8))
    for s in (-1, 1):
        m.box("iron", (s * 0.2, 0, 0.2), (0.05, 0.11, 0.03))
    return m


def straw_broom():
    # 0158-straw-broom.toml: standing on its straw, handle up.
    m = Model("straw_broom")
    m.box("timber", (0, 0, 0.96), (0.04, 0.04, 1.08))
    # Three straw bundles fanned out from the binding.
    m.box("ochre", (0, 0, 0.22), (0.13, 0.12, 0.44), taper=(0.6, 0.6))
    for s in (-1, 1):
        m.prism(
            "ochre",
            [(s * 0.06, 0.012), (s * 0.175, 0), (s * 0.175, 0.06), (s * 0.045, 0.43), (s * 0.01, 0.43)],
            -0.05,
            0.05,
        )
    for z in (0.3, 0.4):
        w = 0.19 if z < 0.35 else 0.12
        m.box("red", (0, 0, z), (w, 0.11, 0.035))
    m.box("oak", (0, 0, 0.47), (0.08, 0.07, 0.08), taper=(0.6, 0.7))
    return m


def wash_basin():
    # 0159-wash-basin.toml, "Tin wash basin": a rolled rim and water in it.
    m = Model("wash_basin")
    r = R(0.6, 12)
    m.lathe("lead", (0, 0, 0), [(r * 0.68, 0), (r * 0.74, 0.02), (r, 0.19)], 12, caps=("lead", None))
    m.lathe("lead", (0, 0, 0), [(r, 0.19), (r, 0.22)], 12)
    m.lathe("lead", (0, 0, 0), [(r, 0.22), (r * 0.9, 0.22)], 12, smooth=False)
    m.lathe("lead", (0, 0, 0), [(r * 0.9, 0.22), (r * 0.74, 0.1)], 12, caps=(None, "pane"))
    return m


def mending_kit():
    # 0160-mending-kit.toml, "Needle and awl roll": the box it is kept in,
    # with a spool of thread, an awl and a folded patch on the lid.
    m = Model("mending_kit")
    m.box("oak", (0, 0, 0.04), (0.33, 0.23, 0.08))
    m.box("timber", (0, 0, 0.09), (0.35, 0.25, 0.02))
    m.box("iron", (0, -0.12, 0.07), (0.05, 0.02, 0.04))
    c = (-0.09, 0.02, 0.1)
    m.lathe("cream", c, [(0.04, 0), (0.04, 0.01)], 6, caps=(None, "cream"), smooth=False)
    m.lathe("red", c, [(0.03, 0.01), (0.03, 0.04)], 6, smooth=False)
    m.lathe("cream", c, [(0.04, 0.04), (0.04, 0.05)], 6, caps=("cream", "cream"), smooth=False)
    m.box("teal", (0.08, 0.04, 0.11), (0.12, 0.1, 0.02))
    m.box("oak", (0.02, -0.07, 0.11), (0.07, 0.025, 0.02))
    m.box("iron", (0.1, -0.07, 0.108), (0.09, 0.012, 0.012))
    return m


def whetstone():
    # 0161-whetstone.toml, "River whetstone": the stone bedded in its block.
    m = Model("whetstone")
    m.box("oak", (0, 0, 0.025), (0.3, 0.1, 0.05))
    for s in (-1, 1):
        m.box("timber", (s * 0.13, 0, 0.065), (0.04, 0.1, 0.03))
    m.box("rock", (0, 0, 0.06), (0.22, 0.075, 0.02))
    m.box("rock", (0, 0, 0.085), (0.22, 0.075, 0.03), taper=(0.94, 0.72))
    return m


def stove_wood():
    # 0165-stove-wood.toml, "Split stove wood": four rows of split driftwood,
    # ends to the front. Weathered grey outside, paler where it was split.
    m = Model("stove_wood")
    h = 0.15
    k = 0
    for row, (count, width) in enumerate(((4, 0.9), (4, 0.84), (3, 0.64), (2, 0.42))):
        z = row * h
        w = width / count
        for i in range(count):
            x = -width / 2 + i * w
            g = 0.008 if 0 < i else 0
            e = 0.008 if i < count - 1 else 0
            lean = ((i * 7 + row * 3) % 5 - 2) * 0.012
            long = 0.5 if (row, i) in ((0, 1), (2, 2)) else 0.46 if (i + row) % 3 == 0 else 0.42
            y = 0 if long == 0.5 else ((i * 5 + row * 2) % 4 - 1.5) * 0.012
            kind = (i * 2 + row) % 3
            if kind == 0:  # half log, flat side down
                pts = [(x + g, z), (x + w - e, z), (x + w * 0.8 + lean, z + h), (x + w * 0.24 + lean, z + h)]
            elif kind == 1:  # wedge
                pts = [(x + g, z), (x + w - e, z), (x + w / 2 + lean, z + h)]
            else:  # quarter, leaning on its neighbour
                pts = [(x + g, z), (x + w - e, z), (x + w * 0.86, z + h * 0.62), (x + w * 0.2 + lean, z + h)]
            m.prism(("driftwood", "rock")[k % 2], pts, y - long / 2, y + long / 2, ends=("gutskin", "timber", "gutskin")[k % 3])
            k += 1
    return m


def lye_soap():
    # 0162-lye-soap.toml: two bars on a small dish.
    m = Model("lye_soap")
    m.box("teal", (0, 0, 0.006), (0.12, 0.07, 0.012))
    m.box("teal", (0, 0, 0.022), (0.17, 0.1, 0.02), taper=(0.2 / 0.17, 1.2))
    m.box("cream", (-0.03, 0.005, 0.045), (0.1, 0.065, 0.026), rot=(0, 0, 8), taper=(0.9, 0.86))
    m.box("gutskin", (0.035, -0.008, 0.058), (0.095, 0.06, 0.026), rot=(0, -14, -24), taper=(0.9, 0.86))
    return m


def tarred_twine():
    # 0163-tarred-twine.toml: three turns of dark cord, tied, one end loose.
    m = Model("tarred_twine")
    r = R(0.3, 8)
    for i in range(3):
        z = i * 0.047
        m.lathe(
            "tar",
            (0, 0, z),
            [(r * 0.84, 0), (r, 0.0235), (r * 0.84, 0.047)],
            8,
            caps=("tar" if i == 0 else None, None),
        )
    m.lathe("tar", (0, 0, 0), [(r * 0.84, 0.141), (r * 0.4, 0.09)], 8, caps=(None, "tar"))
    m.box("ochre", (0, -0.118, 0.075), (0.045, 0.05, 0.15))
    return m


def tool_oil():
    # 0164-tool-oil.toml: a thumb oiler; the spout leans to the front.
    m = Model("tool_oil")
    r = R(0.15, 8)
    m.lathe("lead", (0, 0, 0), [(r * 0.94, 0), (r, 0.012), (r, 0.11)], 8, caps=("lead", None))
    m.lathe("lead", (0, 0, 0), [(r, 0.11), (r * 0.62, 0.15), (r * 0.3, 0.165)], 8)
    m.lathe("ochre", (0, 0, 0), [(r * 0.34, 0.16), (r * 0.34, 0.185)], 8, caps=(None, "ochre"))
    m.bar("ochre", (0, 0, 0.18), (0, -0.06, 0.275), 0.016)
    m.box("red", (0, -r * math.cos(math.pi / 8) + 0.002, 0.06), (0.05, 0.012, 0.045))
    return m


# --- Batch 4: workshop ------------------------------------------------------
# Bench-top tools for the Reach repair bench, at true size.


def cylinder_y(m, key, c, r, y0, y1, n=6, caps=None):
    """An n-sided bar along y from y0 to y1 through (c[0], c[2])."""
    before = set(m.bm.verts)
    m.lathe(key, (0, 0, 0), [(r, 0), (r, y1 - y0)], n, caps=(caps, caps), smooth=False)
    new = [v for v in m.bm.verts if v not in before]
    # Turn the vertical lathe onto -y, then move its start face to y0.
    bmesh.ops.rotate(m.bm, verts=new, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(-90), 3, "X"))
    bmesh.ops.translate(m.bm, verts=new, vec=(c[0], y0, c[2]))


def bench_vise():
    # The Reach repair bench vise: cast body in worn red-oxide paint on a
    # swivel base, a 0.14 m jaw gap (the paddle blade the bench holds is
    # 0.14 m thick) with bare steel jaw plates, the anvil at the back and the
    # screw, hub and a short tilted T-handle to the front (-Y, +Z in Bevy).
    m = Model("bench_vise")
    # Swivel base: a tapered foot with bolt lugs and a turned ring.
    m.box("oxide", (0, 0.06, 0.025), (0.44, 0.34, 0.05), taper=(0.92, 0.9))
    m.box("oxide", (0, 0.06, 0.015), (0.58, 0.12, 0.03))
    m.lathe("iron", (0, 0.06, 0.05), [(R(0.3, 6), 0), (R(0.3, 6), 0.03)], 6, caps=(None, "iron"), smooth=False)
    # Fixed (rear) jaw: body, head, steel plate and anvil.
    m.box("oxide", (0, 0.17, 0.205), (0.3, 0.24, 0.25), taper=(0.92, 0.85))
    m.box("oxide", (0, 0.15, 0.395), (0.6, 0.12, 0.13), taper=(0.97, 1))
    m.box("lead", (0, 0.08, 0.405), (0.56, 0.02, 0.11))
    m.box("oxide", (0, 0.275, 0.395), (0.2, 0.13, 0.11))
    m.box("lead", (0, 0.275, 0.454), (0.19, 0.12, 0.012))
    # Sliding jaw: head, plate, leg and the bare slide running into the body.
    m.box("oxide", (0, -0.15, 0.39), (0.6, 0.12, 0.14), taper=(0.97, 1))
    m.box("lead", (0, -0.08, 0.405), (0.56, 0.02, 0.11))
    m.box("oxide", (0, -0.16, 0.24), (0.24, 0.14, 0.18), taper=(1.15, 1))
    m.box("iron", (0, -0.01, 0.22), (0.16, 0.18, 0.11))
    # Worn paint: bare cast iron where hands and work rub.
    m.box("lead", (-0.19, -0.212, 0.42), (0.1, 0.006, 0.05))
    m.box("lead", (0.235, -0.212, 0.35), (0.07, 0.006, 0.04))
    # Screw, hub and a short T-handle slid to one side and hanging tilted.
    m.box("lead", (0, -0.27, 0.23), (0.04, 0.08, 0.04))
    cylinder_y(m, "iron", (0, 0, 0.23), 0.04, -0.31, -0.35, caps="iron")
    m.bar("lead", (-0.21, -0.33, 0.165), (0.13, -0.33, 0.29), 0.022)
    m.box("iron", (-0.22, -0.33, 0.16), (0.045, 0.045, 0.045))
    m.box("iron", (0.14, -0.33, 0.295), (0.045, 0.045, 0.045))
    return m


# --- Batch 5: keepsakes and bags --------------------------------------------
# Personal things: two bags, a postcard and seven beach and hill trinkets.
# Hand-sized, so parts go below 0.08 m; nothing is thinner than 0.01 m.
# The organic ones are fitted to their documented size at the end.


def cord(m, key, pts, thick):
    """A three-sided cord along a polyline, open at its ends."""
    for p0, p1 in zip(pts, pts[1:]):
        p0, p1 = Vector(p0), Vector(p1)
        d = (p1 - p0).normalized()
        up = Vector((0, 0, 1)) if abs(d.z) < 0.9 else Vector((1, 0, 0))
        u = d.cross(up).normalized()
        w = d.cross(u)
        rings = []
        for p in (p0, p1):
            rings.append(
                [
                    m.bm.verts.new(p + (u * math.cos(a) + w * math.sin(a)) * thick * 0.6)
                    for a in (math.tau * k / 3 + math.pi / 2 for k in range(3))
                ]
            )
        a, b = rings
        for i in range(3):
            m._face([a[i], a[(i + 1) % 3], b[(i + 1) % 3], b[i]], key)


def new_faces(m, before):
    return [f for f in m.bm.faces if f not in before]


def fit(m, size):
    """Scale the whole model so its bounding box is exactly `size`."""
    lo = Vector([min(v.co[i] for v in m.bm.verts) for i in range(3)])
    hi = Vector([max(v.co[i] for v in m.bm.verts) for i in range(3)])
    for v in m.bm.verts:
        for i in range(3):
            v.co[i] = lo[i] + (v.co[i] - lo[i]) * size[i] / (hi[i] - lo[i])


def backpack():
    # content/containers/personal/0008-eva-backpack.toml: a canvas pack with
    # a rounded flap buckled down by two leather straps, a front pocket, a
    # carry loop and two shoulder straps on the back (+Y).
    m = Model("backpack")
    m.box("teal", (0, 0, 0.27), (0.45, 0.22, 0.54), taper=(0.86, 0.82))
    # Flap: over the top and a third of the way down the front.
    m.prism(
        "slate",
        [(-0.205, 0.53), (0.205, 0.53), (0.205, 0.555), (-0.205, 0.555)],
        -0.115,
        0.1,
    )
    m.outline("slate", [(-0.115, 0.555), (-0.115, 0.36), (-0.135, 0.36), (-0.135, 0.545)], -0.2, 0.2)
    m.box("teal", (0, -0.13, 0.15), (0.3, 0.05, 0.18), taper=(0.95, 0.8))
    for s in (-1, 1):
        m.box("oak", (s * 0.09, -0.14, 0.4), (0.04, 0.015, 0.2))
        m.box("lead", (s * 0.09, -0.15, 0.31), (0.05, 0.012, 0.04))
        m.prism("oak", [(s * 0.12 - 0.025, 0.5), (s * 0.12 + 0.025, 0.5), (s * 0.12 + 0.025, 0.06), (s * 0.12 - 0.025, 0.06)], 0.09, 0.13)
    cord(m, "oak", [(-0.065, 0.02, 0.53), (-0.04, 0.02, 0.585), (0.04, 0.02, 0.585), (0.065, 0.02, 0.53)], 0.026)
    fit(m, (0.45, 0.3, 0.6))
    return m


def tote():
    # content/containers/personal/0009-bea-tote.toml: a canvas shopping bag
    # with a red band, two leather handles and a loaf showing at the top.
    m = Model("tote")
    m.box("gutskin", (0, 0, 0.17), (0.42, 0.13, 0.34), taper=(1.07, 1.12))
    # Band a third of the way up, following the flare.
    m.box("red", (0, 0, 0.21), (0.43 * 1.045, 0.133 * 1.085, 0.05), taper=(1.01, 1.02))
    m.box("tar", (0, 0, 0.342), (0.4, 0.11, 0.012))
    m.box("crust", (0.07, 0.01, 0.37), (0.17, 0.07, 0.08), rot=(0, -20, 8))
    m.box("kelp", (-0.1, -0.01, 0.37), (0.04, 0.04, 0.09), rot=(0, 15, 0))
    for y in (-0.072, 0.072):
        cord(m, "oak", [(-0.12, y, 0.33), (-0.09, y, 0.46), (0.0, y, 0.49), (0.09, y, 0.46), (0.12, y, 0.33)], 0.022)
    fit(m, (0.45, 0.15, 0.5))
    return m


def postcard():
    # content/things/kinds/0003-postcard.toml: a card lying address side up,
    # with a stamp in the back right corner and three address lines.
    m = Model("postcard")
    m.box("trim", (0, 0, 0.005), (0.15, 0.1, 0.01))
    m.box("red", (0.051, 0.027, 0.0052), (0.03, 0.035, 0.0104))
    for y in (-0.012, -0.026, -0.04):
        m.box("lead", (0.032, y, 0.0052), (0.07, 0.01, 0.0104))
    m.box("slate", (-0.035, 0.0, 0.0052), (0.012, 0.08, 0.0104))
    return m


def glass_float():
    # content/items/trinkets/0157-glass-float.toml: a sea-green glass ball in
    # a tarred net: a band round the shoulder, four cords up to a ring and a
    # loop on top.
    m = Model("glass_float")
    r = R(0.29)
    m.lathe("glass", (0, 0, 0), [(r * 0.45, 0), (r * 0.92, 0.07), (r * 0.92, 0.22), (r * 0.45, 0.29)], 8, caps=("glass", None))
    m.lathe("tar", (0, 0, 0), [(r, 0.195), (r * 0.97, 0.232)], 8, smooth=False)
    for k in range(4):
        a = math.tau * k / 4
        c, s = math.cos(a), math.sin(a)
        cord(m, "tar", [(r * 0.96 * c, r * 0.96 * s, 0.228), (r * 0.5 * c, r * 0.5 * s, 0.297)], 0.012)
    m.lathe("tar", (0, 0, 0), [(r * 0.52, 0.288), (r * 0.4, 0.302)], 8, caps=(None, "tar"), smooth=False)
    cord(m, "tar", [(-0.025, 0, 0.298), (0, 0, 0.326), (0.025, 0, 0.298)], 0.012)
    fit(m, (0.3, 0.3, 0.32))
    return m


def driftwood_burl():
    # 0158-driftwood-burl.toml: a knobbly lump of grey driftwood, worn smooth,
    # with three darker knots.
    m = Model("driftwood_burl")
    before = set(m.bm.verts)
    m.lathe("driftwood", (0, 0, 0), [(0.11, 0), (0.16, 0.05), (0.15, 0.13), (0.08, 0.2)], 8, caps=("driftwood", "driftwood"), smooth=False, stretch=(1.0, 0.72))
    for i, v in enumerate(v for v in m.bm.verts if v not in before):
        k = 1 + 0.14 * math.sin(i * 2.3 + 0.7) * math.cos(i * 1.1)
        v.co.x *= k
        v.co.y *= k
        v.co.z += 0.012 * math.sin(i * 3.7)
    m.box("timber", (0.1, -0.08, 0.1), (0.05, 0.05, 0.05), rot=(20, 10, 30), taper=(0.6, 0.6))
    m.box("timber", (-0.11, -0.05, 0.14), (0.045, 0.045, 0.04), rot=(-10, 25, 10), taper=(0.6, 0.6))
    m.box("rock", (0.02, -0.01, 0.19), (0.05, 0.04, 0.03), rot=(0, 0, 20), taper=(0.6, 0.6))
    fit(m, (0.35, 0.25, 0.2))
    return m


def urchin_test():
    # 0159-urchin-test.toml: the bare shell of a green sea urchin, a low dome
    # in five pale and five darker bands.
    m = Model("urchin_test")
    r = R(0.12, 10)
    before = set(m.bm.faces)
    m.lathe("urchin", (0, 0, 0), [(r * 0.7, 0), (r * 0.95, 0.014), (r, 0.03), (r * 0.82, 0.052), (r * 0.42, 0.066)], 10, caps=("urchin", None))
    # Faces run band by band round the ring: every other column is darker.
    for i, f in enumerate(new_faces(m, before)[:40]):
        if i % 2:
            f.material_index = m.slot("kelp")
    m.lathe("berry", (0, 0, 0), [(r * 0.42, 0.066), (r * 0.18, 0.07)], 10, caps=(None, "berry"))
    fit(m, (0.12, 0.12, 0.07))
    return m


def chiton_plate():
    # 0160-chiton-plate.toml: one butterfly-shaped shell plate of a gumboot
    # chiton, domed, with a ridge down the middle.
    m = Model("chiton_plate")
    pts = [(-0.03, -0.012), (-0.022, -0.02), (0.0, -0.014), (0.022, -0.02), (0.03, -0.012), (0.026, 0.016), (0.0, 0.02), (-0.026, 0.016)]
    m.slab("salt", pts, 0, 0.012, inset=0.62)
    m.box("gutskin", (0, 0.002, 0.0115), (0.01, 0.03, 0.007), taper=(0.6, 0.9))
    fit(m, (0.06, 0.04, 0.015))
    return m


def ptarmigan_feather():
    # 0161-ptarmigan-feather.toml: a white winter wing feather lying flat,
    # curved, with a notch in its vane, a pale shaft and the bare quill.
    m = Model("ptarmigan_feather")
    vane = [(-0.045, 0.002), (-0.03, -0.014), (0.01, -0.02), (0.05, -0.017), (0.072, -0.008), (0.075, 0.002), (0.06, 0.012), (0.03, 0.017), (0.018, 0.011), (0.008, 0.02), (-0.025, 0.016)]
    m.slab("salt", vane, 0, 0.01)
    m.bar("gutskin", (-0.075, 0.003, 0.0052), (0.07, -0.002, 0.0052), 0.0104)
    fit(m, (0.15, 0.04, 0.0104))
    return m


def agate_pebble():
    # 0162-agate-pebble.toml: a smooth oval pebble in red, cream and ochre bands.
    m = Model("agate_pebble")
    r = R(0.06)
    st = (1.0, 0.05 / 0.06)
    rings = [(0.62, 0.0), (0.9, 0.008), (1.0, 0.018), (0.94, 0.027), (0.74, 0.035), (0.4, 0.04)]
    keys = ("red", "dough", "red", "ochre", "red")
    for i, key in enumerate(keys):
        (a, z0), (b, z1) = rings[i], rings[i + 1]
        m.lathe(key, (0, 0, 0), [(r * a, z0), (r * b, z1)], 8, caps=("red" if i == 0 else None, "red" if i == 4 else None), stretch=st)
    fit(m, (0.06, 0.05, 0.04))
    return m


def whale_vertebra():
    # 0163-whale-vertebra.toml: a weathered whale vertebra on the edge of its
    # disc, the end faces to front and back, wings out to the sides and the
    # spine leaning back.
    m = Model("whale_vertebra")
    cylinder_y(m, "bone", (0, 0, 0.09), R(0.18), -0.15, -0.01, n=8, caps="gutskin")
    for s in (-1, 1):
        m.box("bone", (s * 0.135, -0.08, 0.08), (0.13, 0.06, 0.05), rot=(0, s * -8, 0), taper=(1, 0.7))
        m.box("bone", (s * 0.04, -0.06, 0.195), (0.03, 0.07, 0.05))
    m.box("bone", (0, -0.06, 0.225), (0.11, 0.07, 0.03))
    m.bar("bone", (0, -0.05, 0.225), (0, 0.14, 0.25), 0.035)
    m.box("stoneware", (0, -0.152, 0.09), (0.06, 0.012, 0.06))
    fit(m, (0.4, 0.3, 0.25))
    return m


# --- Batch 6: work tools ----------------------------------------------------
# Tools for the main workplaces (content/items/tools/): the Reach co-op
# fishery, the Bay kelp shed, the Reach harbour, the Reach hall yard, the Bay
# forge and the Bay ferry. Hand-tool parts go below 0.08 m but never below
# 0.01 m. Each is fitted to its documented size at the end.


def rod(m, key, p0, p1, r, n=6, caps=None, smooth=False):
    """An n-sided round bar from p0 to p1."""
    p0, p1 = Vector(p0), Vector(p1)
    d = p1 - p0
    before = set(m.bm.verts)
    m.lathe(key, (0, 0, 0), [(r, 0), (r, d.length)], n, caps=(caps, caps), smooth=smooth)
    new = [v for v in m.bm.verts if v not in before]
    q = Vector((0, 0, 1)).rotation_difference(d.normalized())
    bmesh.ops.rotate(m.bm, verts=new, cent=(0, 0, 0), matrix=q.to_matrix())
    bmesh.ops.translate(m.bm, verts=new, vec=p0)


def groundfish_net():
    # 0005-groundfish-net.toml (Reach co-op): a folded heap of tarred-green
    # netting with a float line of cork floats over the top and lead sinkers
    # along the foot rope.
    m = Model("groundfish_net")
    before = set(m.bm.verts)
    m.lathe("kelp", (0, 0, 0), [(0.45, 0), (0.44, 0.1), (0.33, 0.2), (0.12, 0.26)], 8, caps=("kelp", "kelp"), smooth=False, stretch=(1, 0.75))
    for i, v in enumerate(v for v in m.bm.verts if v not in before):
        if v.co.z > 0.01:
            k = 1 + 0.1 * math.sin(i * 2.1 + 0.4)
            v.co.x *= k
            v.co.y *= k
            v.co.z += 0.02 * math.sin(i * 3.3)
    # A loose fold hanging over the front edge.
    m.box("kelp", (0.12, -0.26, 0.09), (0.34, 0.1, 0.16), rot=(18, 0, -8), taper=(0.8, 0.6))
    # Float line across the heap with five cork floats.
    line = [(-0.42, -0.08, 0.1), (-0.24, -0.04, 0.22), (0.0, 0.0, 0.27), (0.24, 0.06, 0.22), (0.42, 0.1, 0.1)]
    cord(m, "sacking", line, 0.018)
    for x, y, z in ((-0.33, -0.06, 0.17), (-0.12, -0.02, 0.26), (0.12, 0.03, 0.26), (0.33, 0.08, 0.17)):
        m.box("ochre", (x, y, z), (0.09, 0.06, 0.05), rot=(0, 0, 10), taper=(0.75, 0.75))
    # Lead sinkers along the foot of the heap at the front.
    for x in (-0.3, -0.1, 0.32):
        m.box("lead", (x, -0.3 + abs(x) * 0.1, 0.02), (0.06, 0.035, 0.035))
    fit(m, (0.9, 0.7, 0.3))
    return m


def fish_basket():
    # 0031-fish-basket.toml (Reach co-op): a flared wicker creel with an oak
    # rim and bands, rope handles at the ends and two fish showing.
    m = Model("fish_basket")
    m.box("ochre", (0, 0, 0.17), (0.5, 0.36, 0.34), taper=(1.08, 1.1))
    for z, s in ((0.11, 1.03), (0.24, 1.06)):
        m.box("oak", (0, 0, z), (0.5 * s + 0.012, 0.36 * s + 0.012, 0.025))
    m.box("oak", (0, 0, 0.34), (0.56, 0.41, 0.03))
    m.box("tar", (0, 0, 0.35), (0.5, 0.35, 0.012))
    # Two fish lying across the top, heads and tails over the rim.
    for x, y, a in ((-0.06, -0.05, 12), (0.07, 0.07, -8)):
        m.box("lead", (x, y, 0.375), (0.38, 0.09, 0.05), rot=(0, 0, a), taper=(0.6, 0.5))
        tx = x + 0.21 * math.cos(math.radians(a))
        ty = y + 0.21 * math.sin(math.radians(a))
        m.box("lead", (tx, ty, 0.38), (0.05, 0.1, 0.012), rot=(0, 0, a))
    for s in (-1, 1):
        cord(m, "sacking", [(s * 0.27, -0.07, 0.3), (s * 0.3, 0, 0.36), (s * 0.27, 0.07, 0.3)], 0.02)
    fit(m, (0.6, 0.45, 0.4))
    return m


def gaff_pole():
    # 0030-gaff-pole.toml (Reach co-op): a long ash pole with an iron hook
    # curving out at the top, a tarred grip near the butt and a rope wrist
    # loop.
    m = Model("gaff_pole")
    rod(m, "timber", (0, 0, 0.02), (0, 0, 1.98), 0.02, caps="timber")
    rod(m, "iron", (0, 0, 0.0), (0, 0, 0.03), 0.022, caps="iron")
    rod(m, "iron", (0, 0, 1.92), (0, 0, 2.03), 0.024, caps="iron")
    hook = [(0, 0, 2.02), (0.02, 0, 2.12), (0.07, 0, 2.18), (0.115, 0, 2.15), (0.12, 0, 2.07), (0.095, 0, 2.03)]
    cord(m, "lead", hook, 0.018)
    m.box("lead", (0.09, 0, 2.03), (0.02, 0.012, 0.03), rot=(0, 30, 0), taper=(0.3, 0.6))
    rod(m, "tar", (0, 0, 0.35), (0, 0, 0.6), 0.024, caps="tar")
    cord(m, "sacking", [(0, -0.02, 0.5), (-0.01, -0.06, 0.4), (0, -0.075, 0.32), (0.01, -0.05, 0.3), (0, -0.02, 0.38)], 0.014)
    fit(m, (0.15, 0.1, 2.2))
    return m


def kelp_knife():
    # 0006-kelp-knife.toml (Bay kelp shed): a hook-knife lying flat, an oak
    # handle with a lead bolster and pins, and a curved blade ending in a hook.
    m = Model("kelp_knife")
    m.slab("oak", [(-0.2, -0.012), (-0.19, -0.016), (-0.06, -0.015), (-0.05, -0.013), (-0.05, 0.013), (-0.06, 0.015), (-0.19, 0.016), (-0.2, 0.012)], 0, 0.028, inset=0.93)
    for x in (-0.16, -0.1):
        m.box("lead", (x, 0, 0.0275), (0.012, 0.012, 0.005))
    m.box("lead", (-0.04, 0, 0.0135), (0.022, 0.034, 0.027))
    blade = [(-0.03, -0.011), (0.08, -0.014), (0.15, -0.006), (0.19, 0.012), (0.2, 0.036), (0.185, 0.06), (0.165, 0.064), (0.175, 0.04), (0.16, 0.02), (0.1, 0.012), (-0.03, 0.009)]
    m.slab("lead", blade, 0.009, 0.019)
    m.box("salt", (0.06, -0.0115, 0.014), (0.13, 0.006, 0.0102))
    fit(m, (0.4, 0.08, 0.03))
    return m


def drying_rack():
    # 0072-drying-rack.toml (Bay kelp shed): a pole A-frame with a ridge pole
    # and two side rails hung with kelp fronds drying.
    m = Model("drying_rack")
    for x in (-0.84, 0.84):
        for s in (-1, 1):
            m.bar("driftwood", (x, s * 0.27, 0.0), (x, s * 0.02, 1.58), 0.045)
        m.bar("driftwood", (x, -0.19, 0.5), (x, 0.19, 0.5), 0.035)
    m.bar("timber", (-0.9, 0, 1.53), (0.9, 0, 1.53), 0.05)
    for s in (-1, 1):
        m.bar("timber", (-0.9, s * 0.17, 1.0), (0.9, s * 0.17, 1.0), 0.04)
    # Fronds draped over the ridge and rails.
    for x, y, z, length, a in ((-0.5, 0, 1.53, 0.7, 0), (0.05, 0, 1.53, 0.55, 0), (0.5, 0, 1.53, 0.75, 0), (-0.25, -0.17, 1.0, 0.5, 8), (0.3, -0.17, 1.0, 0.6, -6), (-0.35, 0.17, 1.0, 0.45, -8), (0.6, 0.17, 1.0, 0.5, 6)):
        side = 1 if y >= 0 else -1
        off = 0.035 if y == 0 else 0.03
        m.box("kelp", (x, y + side * off, z - length / 2), (0.1, 0.012, length), rot=(a * side, 0, 0), taper=(1.6, 1))
        if y == 0:
            m.box("kelp", (x, -off, z - length * 0.4), (0.09, 0.012, length * 0.8), taper=(1.6, 1))
    fit(m, (1.8, 0.6, 1.6))
    return m


def clam_rake():
    # 0055-clam-rake.toml (Reach harbour): standing on its iron head, curved
    # tines raking forward, an ash handle and a T-grip at the top.
    m = Model("clam_rake")
    m.box("iron", (0, 0, 0.12), (0.4, 0.04, 0.04))
    m.box("iron", (0, 0, 0.17), (0.08, 0.035, 0.07), taper=(0.5, 0.9))
    for k in range(7):
        x = -0.18 + k * 0.06
        cord(m, "lead", [(x, 0, 0.12), (x, -0.04, 0.05), (x, -0.085, 0.006)], 0.016)
    rod(m, "timber", (0, 0, 0.19), (0, 0, 1.56), 0.018, caps="timber")
    rod(m, "oak", (-0.11, 0, 1.575), (0.11, 0, 1.575), 0.02, caps="oak")
    rod(m, "tar", (0, 0, 0.75), (0, 0, 0.85), 0.021, caps="tar")
    fit(m, (0.4, 0.1, 1.6))
    return m


def shell_bucket():
    # 0058-shell-bucket.toml (Reach harbour): a staved wooden bucket with two
    # iron hoops, a rope bail and a heap of clam shells at the top.
    m = Model("shell_bucket")
    r = R(0.3)
    m.lathe("wood", (0, 0, 0), [(r * 0.84, 0), (r * 0.94, 0.27)], 8, caps=("wood", None), smooth=False)
    m.lathe("wood", (0, 0, 0), [(r * 0.94, 0.27), (r * 0.86, 0.27)], 8, smooth=False)
    for z in (0.04, 0.21):
        k = 0.84 + 0.1 * z / 0.27
        m.lathe("iron", (0, 0, 0), [(r * k + 0.012, z - 0.016), (r * k + 0.014, z + 0.016)], 8, smooth=False)
    m.lathe("salt", (0, 0, 0), [(r * 0.86, 0.25), (r * 0.6, 0.3), (0.02, 0.32)], 8, smooth=False)
    for x, y, a in ((-0.06, -0.04, 20), (0.06, 0.03, -30), (0.0, 0.08, 60), (0.07, -0.07, 5)):
        m.box("gutskin", (x, y, 0.305), (0.06, 0.045, 0.015), rot=(10, -8, a), taper=(0.6, 0.6))
    for s in (-1, 1):
        m.box("iron", (s * (r * 0.94 + 0.01), 0, 0.25), (0.02, 0.04, 0.05))
    cord(m, "sacking", [(-0.17, 0, 0.26), (-0.14, 0, 0.35), (-0.06, 0, 0.395), (0.06, 0, 0.395), (0.14, 0, 0.35), (0.17, 0, 0.26)], 0.016)
    fit(m, (0.35, 0.35, 0.4))
    return m


def wheel_barrow():
    # 0053-wheel-barrow.toml (Reach hall yard): a plank tray on two shafts,
    # the iron-shod wheel at +X, handles and legs at -X, a load of soil in it.
    m = Model("wheel_barrow")
    m.box("wood", (0.05, 0, 0.52), (0.78, 0.52, 0.3), taper=(1.22, 1.28))
    # Open top: a dark inside, an oak rim round it and a mound of soil.
    m.box("tar", (0.05, 0, 0.668), (0.92, 0.62, 0.012))
    for s in (-1, 1):
        m.box("oak", (0.05, s * 0.325, 0.67), (0.97, 0.03, 0.03))
        m.box("oak", (0.05 + s * 0.47, 0, 0.67), (0.03, 0.68, 0.03))
    m.box("rock", (0.02, 0.02, 0.68), (0.6, 0.42, 0.06), rot=(0, 0, 6), taper=(0.55, 0.45))
    for s in (-1, 1):
        m.bar("oak", (0.56, s * 0.2, 0.2), (-0.75, s * 0.24, 0.48), 0.05)
        m.bar("oak", (-0.36, s * 0.22, 0.0), (-0.36, s * 0.22, 0.42), 0.045)
        m.bar("iron", (0.56, s * 0.2, 0.2), (0.3, s * 0.2, 0.4), 0.025)
    cylinder_y(m, "wood", (0.56, 0, 0.2), R(0.4), -0.04, 0.04, n=8, caps="wood")
    cylinder_y(m, "iron", (0.56, 0, 0.2), R(0.4) + 0.01, -0.03, 0.03, n=8)
    cylinder_y(m, "iron", (0.56, 0, 0.2), 0.035, -0.22, 0.22, n=6, caps="iron")
    fit(m, (1.5, 0.7, 0.7))
    return m


def garden_fork():
    # 0051-garden-fork.toml (Reach hall yard): four square iron tines and a
    # strapped neck on an ash shaft, with an oak D-grip at the top.
    m = Model("garden_fork")
    m.box("iron", (0, 0, 0.3), (0.22, 0.03, 0.03))
    for k in range(4):
        x = -0.1 + k * 0.2 / 3
        cord(m, "lead", [(x, 0, 0.3), (x * 1.04, -0.015, 0.14), (x * 1.04, -0.03, 0.005)], 0.016)
    m.box("iron", (0, 0, 0.37), (0.05, 0.035, 0.12), taper=(0.6, 0.8))
    rod(m, "timber", (0, 0, 0.42), (0, 0, 1.0), 0.018, caps="timber")
    for s in (-1, 1):
        m.bar("oak", (s * 0.012, 0, 0.98), (s * 0.06, 0, 1.18), 0.022)
    m.bar("oak", (-0.07, 0, 1.18), (0.07, 0, 1.18), 0.026)
    # Treads on the shoulders, wider than the head.
    m.box("iron", (0, 0, 0.32), (0.25, 0.06, 0.012))
    fit(m, (0.25, 0.08, 1.2))
    return m


def anvil_stand():
    # 0083-anvil-stand.toml (Bay forge): a small anvil with its horn to +X on
    # an iron-banded log stump, the hardy hole in the heel.
    m = Model("anvil_stand")
    r = R(0.45)
    m.lathe("timber", (0, 0, 0), [(r, 0), (r * 0.95, 0.56)], 8, caps=("timber", "oak"), smooth=False)
    m.lathe("iron", (0, 0, 0), [(r * 0.96 + 0.012, 0.47), (r * 0.955 + 0.012, 0.52)], 8, smooth=False)
    m.box("iron", (-0.05, 0, 0.6), (0.3, 0.2, 0.08), taper=(0.75, 0.7))
    m.box("iron", (-0.05, 0, 0.68), (0.2, 0.12, 0.08), taper=(1.5, 1.2))
    m.box("iron", (-0.08, 0, 0.775), (0.42, 0.15, 0.11))
    m.slab("iron", [(0.13, -0.06), (0.4, -0.01), (0.4, 0.01), (0.13, 0.06)], 0.73, 0.83, inset=0.9)
    m.box("lead", (-0.08, 0, 0.833), (0.4, 0.13, 0.012))
    m.box("tar", (-0.24, 0, 0.834), (0.03, 0.03, 0.012))
    fit(m, (0.8, 0.45, 0.85))
    return m


def bellows():
    # 0084-bellows.toml (Bay forge): pear-shaped oak boards with a pleated
    # leather side between them, an iron nozzle to -X and grips at +X.
    m = Model("bellows")
    pear = [(-0.25, -0.05), (-0.15, -0.17), (0.05, -0.25), (0.2, -0.2), (0.25, 0.0), (0.2, 0.2), (0.05, 0.25), (-0.15, 0.17), (-0.25, 0.05)]
    m.slab("timber", pear, 0, 0.03)
    m.slab("tar", [(x * 0.94, y * 0.94) for x, y in pear], 0.03, 0.12, inset=0.82)
    m.slab("tar", [(x * 0.77, y * 0.77) for x, y in pear], 0.12, 0.21, inset=1.2)
    m.slab("timber", pear, 0.21, 0.24)
    m.box("ochre", (-0.24, 0, 0.12), (0.04, 0.1, 0.24))
    before = set(m.bm.verts)
    m.lathe("lead", (0, 0, 0), [(0.045, 0), (0.016, 0.2)], 6, caps=(None, "tar"), smooth=False)
    new = [v for v in m.bm.verts if v not in before]
    bmesh.ops.rotate(m.bm, verts=new, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(-90), 3, "Y"))
    bmesh.ops.translate(m.bm, verts=new, vec=(-0.25, 0, 0.12))
    for z, h in ((0.015, 0.03), (0.225, 0.03)):
        m.box("timber", (0.33, 0, z), (0.17, 0.08, h), taper=(1, 0.8))
    m.box("oak", (0.4, 0, 0.28), (0.03, 0.08, 0.04))
    m.bar("oak", (0.39, 0, 0.24), (0.4, 0, 0.28), 0.02)
    fit(m, (0.9, 0.5, 0.3))
    return m


def signal_lamp():
    # 0092-signal-lamp.toml (Bay ferry): a lantern with a lit glass drum
    # behind four guard bars, a red shutter turned to the front, a vented roof
    # and a carry ring.
    m = Model("signal_lamp")
    r = R(0.3)
    m.box("iron", (0, 0, 0.03), (0.24, 0.24, 0.06), taper=(0.92, 0.92))
    m.lathe("cream", (0, 0, 0), [(r * 0.66, 0.06), (r * 0.7, 0.2), (r * 0.66, 0.3)], 8, smooth=False)
    for k in range(4):
        a = math.tau * (k + 0.5) / 4
        p = (r * 0.73 * math.cos(a), r * 0.73 * math.sin(a))
        m.box("iron", (p[0], p[1], 0.18), (0.016, 0.016, 0.24))
    m.prism("red", [(-0.06, 0.09), (0.06, 0.09), (0.06, 0.27), (-0.06, 0.27)], -r * 0.735 - 0.012, -r * 0.735)
    m.lathe("iron", (0, 0, 0), [(r * 0.75, 0.3), (r, 0.33), (r * 0.42, 0.39)], 8, caps=("iron", None), smooth=False)
    m.lathe("iron", (0, 0, 0), [(0.035, 0.39), (0.035, 0.43), (0.05, 0.43), (0.05, 0.45)], 6, caps=(None, "iron"), smooth=False)
    cord(m, "iron", [(-0.06, 0, 0.42), (-0.045, 0, 0.48), (0, 0, 0.5), (0.045, 0, 0.48), (0.06, 0, 0.42)], 0.014)
    fit(m, (0.3, 0.3, 0.5))
    return m


# Batch 7, the Kittiwake smokehouse smoker. Blender coordinates (front -Y);
# the anchors in docs/visual/blender-props/README.md are these numbers after
# `finish` moves the origin to the floor centre of the bounding box.
SMOKER_HINGE = (-0.6, -0.545)
SMOKER_DOOR_OPEN = 100  # degrees the loading door stands open from shut
SMOKER_RACKS = (0.94, 1.28, 1.62)  # rack rod heights over the floor


def smoking_cabinet():
    # content/rooms/kittiwake/0080-kitt-smokehouse.toml and the duties
    # 0122-kitt-smokehouse-smoke to 0125-kitt-smokehouse-racks: a weathered
    # plank smoking cabinet on a stone firebox, its loading door standing open
    # on three rack levels (two hung with fish, the lowest free to load), a
    # louvred smoke vent on the ridge and the stoke hole glowing below.
    m = Model("smoking_cabinet")
    # Stone firebox, with the stoke hole, embers and its iron door swung open.
    m.box("rock", (0, 0, 0.25), (1.4, 1.1, 0.5), taper=(0.97, 0.97))
    m.box("tar", (0, -0.545, 0.23), (0.44, 0.02, 0.28))
    m.box("red", (0, -0.55, 0.14), (0.34, 0.02, 0.08))
    for x in (-0.24, 0.24):
        m.box("iron", (x, -0.56, 0.23), (0.05, 0.03, 0.34))
    m.box("iron", (0, -0.56, 0.4), (0.53, 0.03, 0.05))
    m.box("iron", (0.255, -0.69, 0.23), (0.025, 0.24, 0.27))
    # Cabinet walls: weathered vertical boards outside, sooted liners inside.
    for s in (-1, 1):
        for k in range(4):
            y = -0.375 + k * 0.25
            m.box(("driftwood", "timber")[(k + (s > 0)) % 2], (s * 0.62, y, 1.2), (0.06, 0.25, 1.4))
        m.box("tar", (s * 0.58, 0, 1.2), (0.02, 0.98, 1.36))
    m.box("timber", (0, 0.475, 1.2), (1.3, 0.05, 1.4))
    m.box("tar", (0, 0.44, 1.2), (1.16, 0.02, 1.36))
    for z in (0.62, 1.78):
        m.box("oak", (0, 0.5, z), (1.36, 0.04, 0.1))
    # Drip slats over the firebox and the front frame round the opening.
    for k in range(3):
        m.box("oak", (0, -0.3 + k * 0.3, 0.53), (1.16, 0.14, 0.04))
    for x in (-0.6, 0.6):
        m.box("oak", (x, -0.5, 1.2), (0.12, 0.1, 1.4))
    m.box("oak", (0, -0.5, 1.83), (1.32, 0.1, 0.14))
    m.box("oak", (0, -0.5, 0.56), (1.32, 0.1, 0.08))
    m.box("tar", (0, -0.556, 1.86), (1.1, 0.012, 0.1), taper=(0.7, 1))
    # Racks: cleats on the side liners carrying two iron rods a level.
    for z in SMOKER_RACKS:
        for s in (-1, 1):
            m.box("oak", (s * 0.545, 0, z - 0.04), (0.05, 0.9, 0.05))
        for y in (-0.22, 0.18):
            m.box("iron", (0, y, z), (1.08, 0.03, 0.03))
    # Split fish hung tail-up from the front rods of the top two levels.
    for z in SMOKER_RACKS[1:]:
        for k in range(4):
            x = -0.36 + k * 0.24
            m.box("smoked", (x, -0.22, z - 0.165), (0.13, 0.03, 0.28), taper=(0.3, 1))
    # A 25 degree roof of tarred boards with plank gables and a soot-stained ridge.
    rise = 0.62 * math.tan(math.radians(25))
    for s in (-1, 1):
        m.box("slate", (0, s * 0.31, 1.9 + rise / 2 + 0.03), (1.52, 0.7, 0.06), rot=(-s * 25, 0, 0))
    m.outline("timber", [(-0.55, 1.9), (0.55, 1.9), (0.0, 1.9 + rise * 0.55 / 0.62)], -0.62, 0.62)
    # Louvred vent on the ridge: plank box, dark slats, a pitched iron cap.
    m.box("tar", (0, 0, 2.16), (0.46, 0.46, 0.08))
    m.box("timber", (0, 0, 2.31), (0.34, 0.34, 0.3))
    for z in (2.26, 2.37):
        for s in (-1, 1):
            m.box("tar", (0, s * 0.172, z), (0.26, 0.012, 0.05))
            m.box("tar", (s * 0.172, 0, z), (0.012, 0.26, 0.05))
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.box("iron", (sx * 0.14, sy * 0.14, 2.5), (0.04, 0.04, 0.08))
    m.box("iron", (0, 0, 2.56), (0.52, 0.52, 0.06), taper=(0.25, 0.25))
    # The loading door: three boards, two ledges inside, strap hinges and a
    # latch, built shut across the opening and swung open on its hinge.
    before = set(m.bm.verts)
    hx, hy = SMOKER_HINGE
    for k in range(3):
        m.box(("wood", "driftwood", "timber")[k], (hx + 0.19 + k * 0.38, hy - 0.03, 1.19), (0.38, 0.05, 1.24))
    for z in (0.78, 1.6):
        m.box("oak", (hx + 0.57, hy + 0.01, z), (1.04, 0.04, 0.12))
        m.box("iron", (hx + 0.25, hy - 0.06, z), (0.5, 0.012, 0.07))
    m.box("iron", (hx + 1.08, hy - 0.07, 1.19), (0.05, 0.04, 0.16))
    door = [v for v in m.bm.verts if v not in before]
    bmesh.ops.rotate(
        m.bm,
        verts=door,
        cent=(hx, hy, 0),
        matrix=Matrix.Rotation(math.radians(-SMOKER_DOOR_OPEN), 3, "Z"),
    )
    m.box("iron", (0.62, -0.565, 1.19), (0.05, 0.03, 0.08))
    return m


# Batch 8, the Kittiwake weather hut recording console. Blender coordinates
# (front -Y); the anchors in docs/visual/blender-props/README.md are these
# numbers after `finish` moves the origin to the floor centre of the box.
CONSOLE_DESK = 0.83  # writing surface height over the floor
# (centre x, centre z, face radius) of the three gauges on the back board.
CONSOLE_GAUGES = ((-0.3, 1.47, 0.2), (-0.6, 1.06, 0.12), (0.0, 1.06, 0.12))


def plate(m, key, c, w, h, deg=0.0):
    """A flat w x h quad facing -Y, centred on c and turned `deg` degrees
    counter-clockwise as seen from the front: ticks, hands and ruled lines
    that a box would only spend hidden faces on."""
    a = math.radians(deg)
    u = Vector((math.cos(a), 0, math.sin(a)))
    v = Vector((-math.sin(a), 0, math.cos(a)))
    c = Vector(c)
    pts = [c + u * (i * w / 2) + v * (j * h / 2) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    m._face([m.bm.verts.new(p) for p in pts], key)


def dial(m, c, r, needle, n=16, ticks=4, hand=None):
    """A gauge facing -Y: a brass bezel round a cream face with ticks, a dark
    needle at `needle` degrees (0 is 3 o'clock, counter-clockwise as seen from
    the front) and, for the barometer, a red set hand."""
    x, y, z = c

    def ring(key, radius, y0, y1, cap):
        a = [m.bm.verts.new((x + radius * math.cos(math.tau * i / n), y0, z + radius * math.sin(math.tau * i / n))) for i in range(n)]
        b = [m.bm.verts.new((x + radius * math.cos(math.tau * i / n), y1, z + radius * math.sin(math.tau * i / n))) for i in range(n)]
        # Only the front cap: the back sits flat on the board or the bezel.
        m._face(a, cap)
        for i in range(n):
            m._face([a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]], key)

    ring("ochre", r + 0.03, y - 0.03, y, "ochre")
    ring("ochre", r, y - 0.04, y - 0.03, "cream")
    for k in range(ticks):
        a = math.tau * k / ticks + math.pi / 2
        plate(m, "tar", (x + 0.82 * r * math.cos(a), y - 0.042, z + 0.82 * r * math.sin(a)), 0.045 * r / 0.12, 0.014, math.degrees(a))
    for key, deg, length, back in (("red", hand, 0.7, -0.044), ("tar", needle, 0.8, -0.046)):
        if deg is None:
            continue
        a = math.radians(deg)
        mid = 0.5 * length * r
        plate(m, key, (x + mid * math.cos(a), y + back, z + mid * math.sin(a)), length * r, 0.018, deg)
    m.box("tar", (x, y - 0.05, z), (0.03, 0.012, 0.03))


def weather_recording_console():
    # content/rooms/kittiwake/0081-kitt-weather-hut.toml and the duties
    # 0126-kitt-weather-hut-glass ("read the glass and the gauges", desk) and
    # 0138-kitt-weather-hut-instruments: one shared desk where the observer
    # reads three brass gauges, writes the log and keeps the old logbooks,
    # with a louvred instrument screen standing on its right-hand end.
    m = Model("weather_recording_console")
    d = CONSOLE_DESK
    # Cabinet: plinth, plank sides and back, and an open-fronted logbook shelf.
    m.box("oak", (0, 0.02, 0.05), (1.5, 0.62, 0.1))
    for s in (-1, 1):
        m.box("timber", (s * 0.72, 0, 0.45), (0.06, 0.66, 0.7))
    m.box("oak", (0, 0.31, 0.45), (1.38, 0.04, 0.7))
    m.box("wood", (0, 0, 0.12), (1.38, 0.6, 0.04))
    m.box("wood", (0, 0.02, 0.46), (1.38, 0.56, 0.04))
    m.box("oak", (0, -0.31, 0.46), (1.38, 0.04, 0.06))
    m.box("oak", (0, -0.3, 0.76), (1.5, 0.06, 0.08))
    # Logbooks: a full row of spines on the bottom shelf, a shorter row and
    # a lying stack on the middle one. Spines face the front.
    spines = ("slate", "red", "ochre", "teal", "oak", "kelp", "slate", "ochre", "red", "teal")
    x = -0.66
    for k in range(18):
        w = (0.08, 0.07, 0.09)[k % 3]
        h = (0.26, 0.24, 0.28, 0.25)[k % 4]
        lean = 8 if k == 17 else 0
        m.box(spines[k % len(spines)], (x + w / 2 + (0.03 if lean else 0), -0.06, 0.14 + h / 2), (w, 0.22, h), rot=(0, lean, 0))
        x += w + 0.008
        if x > 0.62:
            break
    x = -0.66
    for k in range(7):
        w = (0.09, 0.08, 0.07)[k % 3]
        h = (0.24, 0.26, 0.22)[k % 3]
        m.box(spines[(k + 3) % len(spines)], (x + w / 2, -0.04, 0.48 + h / 2), (w, 0.22, h))
        x += w + 0.008
    for k, key in enumerate(("teal", "red", "ochre")):
        m.box(key, (0.42, -0.04, 0.5 + k * 0.05), (0.34 - k * 0.03, 0.24, 0.05), rot=(0, 0, (k - 1) * 6))
    # Writing top, with the day's logbook open on it, a pencil and inkwell.
    m.box("timber", (0, -0.03, d - 0.025), (1.56, 0.72, 0.05))
    m.box("slate", (-0.28, -0.12, d + 0.008), (0.6, 0.36, 0.016))
    for s in (-1, 1):
        m.box("cream", (-0.28 + s * 0.14, -0.12, d + 0.03), (0.27, 0.32, 0.03), rot=(0, s * -4, 0))
    for k in range(4):
        # Ruled lines lying on the two pages, which dip 4 degrees to the spine.
        side, px = (k // 2) * 2 - 1, -0.42 + (k // 2) * 0.28
        slope = side * math.tan(math.radians(4))
        line = [(px + i * 0.09, -0.21 + (k % 2) * 0.1 + j * 0.006, d + 0.047 + slope * i * 0.09) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        m._face([m.bm.verts.new(p) for p in line], "lead")
    m.box("ochre", (0.08, -0.2, d + 0.01), (0.2, 0.016, 0.016), rot=(0, 0, 25))
    m.lathe("tar", (0.12, 0.06, d), [(0.04, 0), (0.035, 0.05), (0.015, 0.07)], 6, caps=("tar", "tar"), smooth=False)
    # Gauge board: a plank back rising off the desk under a slate hood, with
    # the barometer above two smaller dials (thermometer and wind) and an
    # upright mercury thermometer between them.
    m.box("oak", (-0.3, 0.28, 1.31), (0.96, 0.04, 0.96))
    for s in (-1, 1):
        m.box("timber", (-0.3 + s * 0.46, 0.27, 1.31), (0.06, 0.06, 0.96))
    m.box("slate", (-0.3, 0.2, 1.82), (1.04, 0.24, 0.05), rot=(-12, 0, 0))
    m.box("timber", (-0.3, 0.26, 1.78), (1.0, 0.08, 0.04))
    for (gx, gz, r), needle, hand in zip(CONSOLE_GAUGES, (118, 70, 200), (96, None, None)):
        dial(m, (gx, 0.26, gz), r, needle, n=16 if r > 0.15 else 12, ticks=8 if r > 0.15 else 4, hand=hand)
    m.box("cream", (-0.3, 0.245, 1.06), (0.07, 0.02, 0.34))
    m.box("salt", (-0.3, 0.232, 1.07), (0.024, 0.01, 0.28))
    m.box("red", (-0.3, 0.226, 1.01), (0.014, 0.01, 0.17))
    m.lathe("red", (-0.3, 0.226, 0.9), [(0.02, 0), (0.024, 0.02), (0.014, 0.036)], 6, caps=("red", "red"), smooth=False)
    # Instrument screen: a white louvred box on four legs at the right end,
    # louvres on the front and sides, a plank back and a pitched slate roof.
    sx, sy, sw, sd = 0.5, 0.08, 0.44, 0.42
    z0, z1 = d + 0.18, d + 0.78
    for ix in (-1, 1):
        for iy in (-1, 1):
            m.box("trim", (sx + ix * (sw / 2 - 0.02), sy + iy * (sd / 2 - 0.02), (d + z1) / 2), (0.04, 0.04, z1 - d))
    m.box("trim", (sx, sy, z0), (sw, sd, 0.03))
    m.box("trim", (sx, sy, z1), (sw + 0.02, sd + 0.02, 0.03))
    m.box("trim", (sx, sy + sd / 2 - 0.01, (z0 + z1) / 2), (sw - 0.04, 0.02, z1 - z0))
    for k in range(5):
        z = z0 + 0.08 + k * 0.11
        m.box("trim", (sx, sy - sd / 2 + 0.01, z), (sw - 0.06, 0.012, 0.1), rot=(35, 0, 0))
        for s in (-1, 1):
            m.box("trim", (sx + s * (sw / 2 - 0.01), sy, z), (0.012, sd - 0.06, 0.1), rot=(0, s * -35, 0))
    m.box("iron", (sx + sw / 2 - 0.05, sy - sd / 2 - 0.012, (z0 + z1) / 2), (0.02, 0.02, 0.06))
    for s in (-1, 1):
        m.box("slate", (sx + s * 0.13, sy, z1 + 0.09), (0.31, sd + 0.1, 0.03), rot=(0, s * 32, 0))
    m.prism("trim", [(sx - 0.22, z1 + 0.015), (sx + 0.22, z1 + 0.015), (sx, z1 + 0.15)], sy - sd / 2, sy + sd / 2)
    return m


# --- Batch 9: Kittiwake tide staff ------------------------------------------

# The board's zero mark over the ground and its readable length, so Game can
# turn a sim water level into a height on the model.
TIDE_ZERO = 0.55
TIDE_SPAN = 1.6


def tide_staff():
    # content/craft/duties/0129-kitt-weather-hut-tide.toml ("measured the tide
    # staff and wrote it down"): a weathered post in a cast concrete foot at
    # the Kittiwake strand waterline, carrying a white board painted with a
    # decimetre ladder. Bold blocks and bars rather than fine ticks or
    # numerals, so it reads as a gauge from street zoom.
    m = Model("tide_staff")
    # Cast foot: a low skirt under a tapered block, with marine growth where
    # the post enters it.
    m.box("concrete", (0, 0, 0.03), (0.64, 0.64, 0.06))
    m.box("concrete", (0, 0, 0.24), (0.56, 0.56, 0.36), taper=(0.78, 0.78))
    m.box("kelp", (0, 0, 0.5), (0.19, 0.19, 0.2))
    # Weathered post with a tarred, pitched cap.
    m.box("driftwood", (0, 0, 1.43), (0.16, 0.16, 2.0))
    m.box("tar", (0, 0, 2.465), (0.2, 0.2, 0.07), taper=(0.35, 0.35))
    # The painted board stands proud of the post's front (-Y), held by two
    # iron straps beyond its painted span. The bare post and its cap rise
    # above it so the staff reads as a post, not a sign.
    bw, bt = 0.26, 0.03
    by = -0.08 - bt / 2
    z0, z1 = TIDE_ZERO - 0.04, TIDE_ZERO + TIDE_SPAN + 0.04
    m.box("trim", (0, by, (z0 + z1) / 2), (bw, bt, z1 - z0))
    for z in (z0 - 0.025, z1 + 0.025):
        m.box("iron", (0, -0.005, z), (bw + 0.02, 0.2, 0.04))
    front = by - bt / 2 - 0.002

    def paint(key, x0, x1, za, zb, lift=0.0):
        # `lift` stands a mark off the ones it crosses, so they don't flicker.
        y = front - lift
        quad = [(x0, y, za), (x1, y, za), (x1, y, zb), (x0, y, zb)]
        m._face([m.bm.verts.new(p) for p in quad], key)

    # Decimetre ladder: a dark block on the left for the lower half of each
    # decimetre, a full-width dark bar at each half metre, a red one at the
    # metre, and a red tab on the right just above the metre bar.
    steps = round(TIDE_SPAN * 10)
    for k in range(steps):
        z = TIDE_ZERO + k * 0.1
        paint("tar", -bw / 2 + 0.02, -0.01, z, z + 0.05)
    for k in range(1, steps // 5 + 1):
        z = TIDE_ZERO + k * 0.5
        paint("red" if k % 2 == 0 else "tar", -bw / 2 + 0.02, bw / 2 - 0.02, z - 0.012, z + 0.012, lift=0.002)
    paint("red", 0.03, bw / 2 - 0.02, TIDE_ZERO + 1.04, TIDE_ZERO + 1.12)
    return m


# name -> (builder, place in the batch scene)
BATCHES = {
    "home": [
        (home_door, (-6.6, 5.0, 0)),
        (home_loft_stair, (-2.2, 5.6, 0)),
        (linen_line, (2.4, 5.0, 0)),
        (home_window, (-6.9, -0.4, 0)),
        (home_chimney, (-5.3, -0.4, 0)),
        (pantry_cupboard, (-3.3, -0.4, 0)),
        (storage_cabinet, (-1.0, -0.4, 0)),
        (wash_stand, (1.0, -0.4, 0)),
        (peg_rail, (3.1, -0.4, 0)),
    ],
    "food": [
        (smoked_fish, (-1.15, 0.55, 0)),
        (dried_kelp, (-0.5, 0.55, 0)),
        (berry_preserve, (0.0, 0.55, 0)),
        (rye_flour, (0.5, 0.6, 0)),
        (coarse_salt, (1.1, 0.55, 0)),
        (meal_bowl, (-1.15, -0.15, 0)),
        (meal_loaf, (-0.6, -0.15, 0)),
        (meal_pie, (-0.05, -0.15, 0)),
        (meal_flatbread, (0.55, -0.15, 0)),
        (meal_skillet, (1.2, -0.15, 0)),
        (meal_cakes, (-0.85, -0.7, 0)),
        (meal_roll, (-0.25, -0.7, 0)),
        (meal_greens, (0.3, -0.7, 0)),
        (meal_bake, (0.85, -0.7, 0)),
        (meal_noodles, (-0.85, -1.2, 0)),
        (meal_pancakes, (-0.25, -1.2, 0)),
        (meal_platter, (0.3, -1.2, 0)),
        (meal_strips, (0.85, -1.2, 0)),
        (meal_frittata, (-0.6, -1.7, 0)),
        (meal_pickles, (0.0, -1.7, 0)),
        (meal_pilaf, (0.55, -1.7, 0)),
    ],
    "household": [
        (straw_broom, (-1.25, 0.75, 0)),
        (stove_wood, (-0.35, 0.8, 0)),
        (wash_basin, (0.75, 0.75, 0)),
        (cooking_pot, (-1.2, -0.1, 0)),
        (mending_kit, (-0.6, -0.1, 0)),
        (tarred_twine, (-0.05, -0.1, 0)),
        (whetstone, (0.45, -0.1, 0)),
        (tool_oil, (0.85, -0.1, 0)),
        (lye_soap, (1.2, -0.1, 0)),
    ],
    "workshop": [
        (bench_vise, (0, 0, 0)),
    ],
    "keepsakes": [
        (backpack, (-0.75, 0.55, 0)),
        (tote, (-0.15, 0.55, 0)),
        (whale_vertebra, (0.45, 0.55, 0)),
        (glass_float, (0.95, 0.55, 0)),
        (driftwood_burl, (-0.75, -0.05, 0)),
        (urchin_test, (-0.35, -0.05, 0)),
        (postcard, (-0.1, -0.05, 0)),
        (ptarmigan_feather, (0.15, -0.05, 0)),
        (chiton_plate, (0.37, -0.05, 0)),
        (agate_pebble, (0.52, -0.05, 0)),
    ],
    "tools": [
        (drying_rack, (-1.55, 1.1, 0)),
        (gaff_pole, (-0.35, 1.1, 0)),
        (clam_rake, (0.05, 1.1, 0)),
        (garden_fork, (0.45, 1.1, 0)),
        (wheel_barrow, (1.45, 1.1, 0)),
        (groundfish_net, (-1.85, -0.3, 0)),
        (anvil_stand, (-0.9, -0.3, 0)),
        (bellows, (0.2, -0.1, 0)),
        (fish_basket, (1.05, -0.1, 0)),
        (shell_bucket, (1.7, -0.1, 0)),
        (signal_lamp, (2.2, -0.1, 0)),
        (kelp_knife, (0.2, -0.65, 0)),
    ],
    "smokehouse": [
        (smoking_cabinet, (0, 0, 0)),
    ],
    "weather": [
        (weather_recording_console, (0, 0, 0)),
    ],
    "tide": [
        (tide_staff, (0, 0, 0)),
    ],
}

# batch -> (camera ortho scale, point the camera looks at)
STAGES = {
    "home": (15.5, (-1.7, 2.3, 1.6)),
    "food": (4.1, (0.02, -0.55, 0.12)),
    "household": (3.7, (-0.05, 0.5, 0.42)),
    "workshop": (1.7, (0.0, 0.0, 0.2)),
    "keepsakes": (2.3, (0.08, 0.3, 0.15)),
    "tools": (5.7, (0.1, 0.45, 0.75)),
    "smokehouse": (5.6, (0.0, 0.0, 1.25)),
    "weather": (3.2, (0.0, 0.0, 0.95)),
    "tide": (4.8, (0.0, 0.0, 1.25)),
}

# batch -> GLB folder, where it differs from the batch name
FOLDERS = {"household": "goods", "tide": "weather"}


def build(root, batch):
    title = "Tango" + batch.capitalize()
    scene = bpy.data.scenes.get(title) or bpy.data.scenes.new(title)
    # Rebuild only what this script made before.
    for obj in list(scene.collection.all_objects):
        data = obj.data
        bpy.data.objects.remove(obj)
        if data and data.users == 0:
            getattr(bpy.data, {"MESH": "meshes", "CAMERA": "cameras", "LIGHT": "lights"}.get(data.id_type, "meshes")).remove(data)
    for col in list(scene.collection.children):
        bpy.data.collections.remove(col)
    models = bpy.data.collections.new(title)
    stage = bpy.data.collections.new(title + "Stage")
    scene.collection.children.link(models)
    scene.collection.children.link(stage)

    report = [fn().finish(models, at) for fn, at in BATCHES[batch]]

    # A plain stage for the render: floor, sun, fill and an orthographic camera.
    floor = bpy.data.meshes.new("stage_floor")
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=40)
    bm.to_mesh(floor)
    bm.free()
    floor.materials.append(material("stage"))
    stage.objects.link(bpy.data.objects.new("stage_floor", floor))
    for name, energy, rot in (("stage_sun", 2.6, (50, 0, -35)), ("stage_fill", 0.7, (60, 0, 140))):
        light = bpy.data.lights.new(name, "SUN")
        light.energy = energy
        light.angle = math.radians(12)
        obj = bpy.data.objects.new(name, light)
        obj.rotation_euler = [math.radians(a) for a in rot]
        stage.objects.link(obj)
    cam = bpy.data.cameras.new("stage_camera")
    cam.type = "ORTHO"
    ortho, target = STAGES[batch]
    cam.ortho_scale = ortho
    cam_obj = bpy.data.objects.new("stage_camera", cam)
    cam_obj.rotation_euler = (math.radians(66), 0, math.radians(-24))
    target = Vector(target)
    cam_obj.location = target + cam_obj.rotation_euler.to_matrix() @ Vector((0, 0, 40))
    stage.objects.link(cam_obj)
    scene.camera = cam_obj
    world = bpy.data.worlds.get("tango_stage") or bpy.data.worlds.new("tango_stage")
    world.use_nodes = True
    back = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    back.inputs[0].default_value = (0.78, 0.8, 0.8, 1)
    back.inputs[1].default_value = 0.55
    scene.world = world
    scene.render.resolution_x, scene.render.resolution_y = 1600, 900
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    try:
        scene.view_settings.view_transform = "Standard"
    except TypeError:
        pass
    return scene, report


def export(root, batch, scene, report):
    window = bpy.context.window
    before = window.scene
    window.scene = scene
    try:
        for row in report:
            obj = row["object"]
            place = obj.location.copy()
            obj.location = (0, 0, 0)
            for other in scene.objects:
                other.select_set(other == obj)
            bpy.context.view_layer.objects.active = obj
            # Location is the only transform, and it is zero for the export.
            bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
            bpy.ops.export_scene.gltf(
                filepath=f"{root}/crates/sim_preview/assets/models/tango/{FOLDERS.get(batch, batch)}/{row['name']}.glb",
                export_format="GLB",
                export_yup=True,
                use_selection=True,
                use_active_scene=True,
                export_apply=True,
                export_animations=False,
                export_cameras=False,
                export_lights=False,
            )
            obj.location = place
            obj.select_set(False)
        # Save the picture from the image, so no local path is stored in the
        # scene; the fill clears any path an earlier render left in its buffer.
        scene.render.filepath = "/" * 1000
        scene.render.filepath = "//"
        bpy.ops.render.render(scene=scene.name)
        bpy.data.images["Render Result"].save_render(f"{root}/docs/visual/blender-props/{batch}.png", scene=scene)
        # Only this scene and what it uses, uncompressed. The session's own
        # file, its other scenes and its interface (which carry local paths)
        # stay out of the saved source.
        bpy.data.libraries.write(f"{root}/assets/blend/{batch}.blend", {scene}, compress=False)
    finally:
        window.scene = before


def run(root, batch, write=True):
    scene, report = build(root, batch)
    if write:
        export(root, batch, scene, report)
    for row in report:
        print(row["name"], row["size"], row["triangles"], row["materials"], "shift", row["shift"])
    return scene, report


if "ROOT" in globals():
    run(ROOT, globals().get("BATCH", "home"), globals().get("WRITE", True))
