# Builds Tanny, the raven-like Sunbeam Icon
# (crates/sim_preview/assets/models/tango/cast/tanny.glb), and prints the
# `Design` block for crates/sim_preview/src/cast_data.rs and the mesh indices
# crates/sim_preview/src/sunbeam.rs loads its moving parts from.
#
#   blender --background --python assets/blender-tanny.py
#
# Output goes to $BLENDER_MCP_OUTPUT (or the working directory): tanny.glb and
# tanny-sheet.png, a turnaround to judge the shapes by.
#
# The six pieces every rigid design has come first in the file, in name order
# (arm_n, arm_p, body, head, leg_n, leg_p), each with its origin at its joint.
# After them come the parts only Tanny has, which the game hangs from the head
# and the back itself and moves on their own:
#
#   x_blade  one solar blade of the crest, lying along -z from its root
#   x_eyes_* what the visor display can show (both sides in one mesh)
#   x_jaw    the lower beak, origin at its hinge
#   x_panel  one solar panel of the back fan, reaching along +x from its mount
#
# Materials are named "hex:RRGGBB". Shapes are written in figure space:
# metres, x to the figure's left as seen from the front, y up, z forward.
import bpy, bmesh, math, os, json, struct
from mathutils import Vector
from mathutils.bvhtree import BVHTree

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")

SHELL = 0x0e1f21    # the visor and beak: near black, green in the light
FRAME = 0x293a43    # joints and hydraulics
STEEL = 0x828e88
ROBE = 0x203734
ROBE_IN = 0x14282a
MINT = 0x9beac0
JADE = 0x279e80
CORAL = 0xe07161
SOLAR = 0x252254
CELL = 0x494498
BUSBAR = 0x9aa4e6
BOOT = 0x102426

HIP = (0.15, 1.16, 0.0)
SHOULDER = (0.43, 1.86, 0.0)
NECK = (0.0, 2.14, 0.05)
HINGE = (0.0, 2.15, 0.13)
CROWN = (0.0, 2.50, -0.02)
BIG = (NECK, 1.16)          # how much larger than drawn the head is built
MOUNT = (0.13, 1.60, -0.27)  # where a side of the back fan is rooted
EYE = (0.19, 0.287, 0.17)   # on the slope of the brow: x, y and z from the neck joint
EYE_OUT = (0.77, 0.64)      # which way that slope faces: out and up


def to_b(p):
    return Vector((p[0], -p[2], p[1]))


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def grown(p, grow):
    about, k = grow
    return tuple(about[i] + (p[i] - about[i]) * k for i in range(3))


class Part:
    def __init__(self, name, pivot=(0, 0, 0), grow=None):
        self.name, self.pivot, self.grow = name, pivot, grow
        self.bm = bmesh.new()
        self.mats = []

    def slot(self, tint):
        name = "hex:%06x" % tint
        if name not in self.mats:
            self.mats.append(name)
        return self.mats.index(name)

    def put(self, verts, faces, tint, smooth=False, fix=True):
        vs = [self.bm.verts.new(to_b(v)) for v in verts]
        made = []
        for f in faces:
            try:
                made.append(self.bm.faces.new([vs[i] for i in f]))
            except ValueError:
                pass
        if fix:
            bmesh.ops.recalc_face_normals(self.bm, faces=made)
        k = self.slot(tint)
        for f in made:
            f.material_index, f.smooth = k, smooth
        return made

    def hull(self, points, tint, smooth=False):
        vs = [self.bm.verts.new(to_b(p)) for p in points]
        got = bmesh.ops.convex_hull(self.bm, input=vs, use_existing_faces=False)
        faces = [g for g in got["geom"] if isinstance(g, bmesh.types.BMFace)]
        for v in got.get("geom_interior", []) + got.get("geom_unused", []):
            if isinstance(v, bmesh.types.BMVert) and v.is_valid and not v.link_faces:
                self.bm.verts.remove(v)
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        k = self.slot(tint)
        for f in faces:
            f.material_index, f.smooth = k, smooth
        return faces

    def box(self, lo, hi, tint):
        self.hull([(x, y, z) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])], tint)

    def loft(self, rings, tint, smooth=False, caps=True):
        n = len(rings[0])
        verts = [p for ring in rings for p in ring]
        faces = []
        for r in range(len(rings) - 1):
            for i in range(n):
                j = (i + 1) % n
                faces.append((r * n + i, r * n + j, (r + 1) * n + j, (r + 1) * n + i))
        if caps:
            faces.append(tuple(range(n)))
            faces.append(tuple((len(rings) - 1) * n + i for i in range(n)))
        return self.put(verts, faces, tint, smooth)

    def tube(self, path, r, tint, sides=5):
        rings = []
        for k, p in enumerate(path):
            a = Vector(path[max(k - 1, 0)])
            b = Vector(path[min(k + 1, len(path) - 1)])
            t = (b - a).normalized()
            up = Vector((0, 1, 0)) if abs(t.y) < 0.9 else Vector((1, 0, 0))
            u = t.cross(up).normalized()
            v = t.cross(u)
            rings.append([tuple(Vector(p) + r * (math.cos(q) * u + math.sin(q) * v))
                          for q in (math.tau * i / sides for i in range(sides))])
        self.loft(rings, tint)

    def rod(self, a, b, r, tint, sides=8):
        self.tube([a, b], r, tint, sides)

    def build(self):
        mesh = bpy.data.meshes.new("tanny-" + self.name)
        if self.grow:
            # The head and what hangs from it are drawn a little large.
            about, k = to_b(self.grow[0]), self.grow[1]
            for v in self.bm.verts:
                v.co = about + (v.co - about) * k
            self.pivot = grown(self.pivot, self.grow)
        origin = to_b(self.pivot)
        for v in self.bm.verts:
            v.co -= origin
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=0.0002)
        self.bm.to_mesh(mesh)
        # Materials in name order, so the paint list is the same every run.
        order = sorted(range(len(self.mats)), key=lambda i: self.mats[i])
        for i in order:
            name = self.mats[i]
            m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
            c = int(name[4:], 16)
            rgb = [(((c >> s) & 255) / 255) ** 2.2 for s in (16, 8, 0)]
            m.diffuse_color = (*rgb, 1)
            m.use_nodes = True
            bsdf = m.node_tree.nodes.get("Principled BSDF")
            if bsdf:
                bsdf.inputs["Base Color"].default_value = (*rgb, 1)
            mesh.materials.append(m)
        remap = {old: new for new, old in enumerate(order)}
        for poly in mesh.polygons:
            poly.material_index = remap[poly.material_index]
        obj = bpy.data.objects.new("tanny-" + self.name, mesh)
        obj.location = origin
        bpy.context.scene.collection.objects.link(obj)
        self.paints = [int(self.mats[i][4:], 16) for i in order]
        used = {p.material_index for p in mesh.polygons}
        assert used == set(range(len(order))), (self.name, used)
        self.tris = sum(len(p.vertices) - 2 for p in mesh.polygons)
        return obj


# ---------------------------------------------------------------- the head --

def section(z, w, top, bot):
    """The visor's outline at `z`: a ridge, sloped brow, flat cheeks, chin."""
    h = top - bot
    half = [(0.0, top), (0.60 * w, top - 0.07 * h), (0.96 * w, top - 0.34 * h),
            (w, bot + 0.26 * h), (0.72 * w, bot)]
    pts = half + [(-x, y) for x, y in reversed(half[1:])]
    return [add(NECK, (x, y, z)) for x, y in pts]


VISOR = [(-0.27, 0.10, 0.24, 0.05), (-0.22, 0.19, 0.33, 0.01), (-0.06, 0.255, 0.385, -0.02),
         (0.14, 0.25, 0.37, -0.01), (0.31, 0.185, 0.315, 0.03), (0.47, 0.125, 0.245, 0.05),
         (0.61, 0.075, 0.165, 0.05), (0.71, 0.04, 0.085, 0.02), (0.765, 0.014, 0.02, -0.035)]


def build_head():
    head = Part("head", NECK, BIG)
    rings = [section(*s) for s in VISOR]
    faces = head.loft(rings, SHELL)
    # The hook of the beak, turned down past the lower jaw.
    tip = section(0.765, 0.014, 0.02, -0.035)
    head.hull(tip + [add(NECK, (0, -0.105, 0.735)), add(NECK, (0, -0.05, 0.70))], SHELL)
    # A mint lip round the lower edge of the visor: the line the face is drawn with.
    for s in (-1, 1):
        path = [add(NECK, (s * 0.72 * w * 1.0 + s * 0.012, bot - 0.004, z)) for z, w, top, bot in VISOR[1:8]]
        head.tube(path, 0.011, MINT, 4)
        ridge = [add(NECK, (s * (w + 0.004), bot + 0.26 * (top - bot), z)) for z, w, top, bot in VISOR[1:7]]
        head.tube(ridge, 0.006, JADE, 4)
    # The palate, seen when the beak opens.
    head.hull([add(NECK, (s * x, y, z)) for s in (-1, 1)
               for x, y, z in ((0.13, 0.008, 0.16), (0.10, 0.045, 0.40), (0.035, 0.045, 0.62), (0.13, -0.004, 0.16),
                               (0.10, 0.034, 0.40), (0.035, 0.036, 0.62))], 0x8e3f3a)
    # Throat and the back of the jaw.
    head.hull([add(NECK, (s * x, y, z)) for s in (-1, 1)
               for x, y, z in ((0.15, 0.06, -0.20), (0.17, 0.02, 0.10), (0.11, -0.13, -0.12), (0.12, -0.11, 0.08))], FRAME)
    # The helmet: a coral cap with a mint brim, set back on the skull.
    cap = [(-0.275, 0.10, 0.262, 0.20), (-0.22, 0.175, 0.35, 0.27), (-0.10, 0.222, 0.40, 0.318),
           (-0.02, 0.215, 0.402, 0.33), (0.045, 0.17, 0.396, 0.345)]
    crown = []
    for z, w, top, edge in cap:
        crown.append([add(NECK, p) for p in ((-w, edge, z), (-0.62 * w, top - 0.02, z), (0, top, z),
                                             (0.62 * w, top - 0.02, z), (w, edge, z), (0.6 * w, edge - 0.03, z),
                                             (-0.6 * w, edge - 0.03, z))])
    head.loft(crown, CORAL)
    for s in (-1, 1):
        head.tube([add(NECK, (s * (w + 0.006), edge - 0.004, z)) for z, w, top, edge in cap], 0.014, MINT, 4)
    head.tube([add(NECK, (x, 0.345 + (0.17 - abs(x)) * 0.3, 0.057)) for x in (-0.17, -0.09, 0, 0.09, 0.17)], 0.014, MINT, 4)
    # Lappets: narrow solar panels hung from the helmet down beside the neck.
    for s in (-1, 1):
        for k, (z, drop, lean) in enumerate(((-0.02, 0.50, 0.10), (-0.14, 0.58, 0.16), (-0.24, 0.46, 0.2))):
            x0 = s * (0.262 - 0.02 * k)
            top_y, w = 0.17 - 0.012 * k, 0.05
            a = add(NECK, (x0, top_y, z))
            b = add(NECK, (x0 + s * lean * 0.45, top_y - drop, z - lean * 0.5))
            head.hull([add(a, (0, 0, w)), add(a, (0, 0, -w)), add(a, (s * 0.014, 0, w)), add(a, (s * 0.014, 0, -w)),
                       add(b, (0, 0.05, w * 0.9)), add(b, (0, 0, 0)), add(b, (0, 0.05, -w * 0.9)),
                       add(b, (s * 0.014, 0.05, w * 0.9)), add(b, (s * 0.014, 0, 0)), add(b, (s * 0.014, 0.05, -w * 0.9))], CELL)
            for t in (0.25, 0.5, 0.75):
                m = tuple(a[i] + (b[i] - a[i]) * t for i in range(3))
                head.box(add(m, (s * 0.012 - 0.004, -0.004, -w * 0.8)), add(m, (s * 0.012 + 0.008 * s + 0.004, 0.004, w * 0.8)), BUSBAR)
            head.tube([add(a, (s * 0.008, 0, w)), add(b, (s * 0.008, 0.05, w * 0.9)), add(b, (s * 0.008, 0, 0))], 0.006, JADE, 4)
    # The crest's socket.
    head.hull([add(CROWN, (x, y, z)) for x in (-0.07, 0.07) for y in (-0.03, 0.035) for z in (-0.09, 0.07)], FRAME)
    polys = [[tuple(v.co) for v in f.verts] for f in faces]
    return head, polys


def build_jaw():
    jaw = Part("x_jaw", HINGE, BIG)
    rows = [(-0.02, 0.150, -0.012, -0.11), (0.14, 0.135, -0.012, -0.105), (0.30, 0.105, 0.012, -0.075),
            (0.45, 0.065, 0.025, -0.035), (0.565, 0.022, 0.03, 0.0)]
    rings = []
    for z, w, top, bot in rows:
        rings.append([add(NECK, p) for p in ((-w, top, z), (w, top, z), (0.55 * w, bot, z), (-0.55 * w, bot, z))])
    jaw.loft(rings, SHELL)
    for s in (-1, 1):
        jaw.tube([add(NECK, (s * (w + 0.004), top - 0.004, z)) for z, w, top, bot in rows], 0.008, MINT, 4)
    # The tongue: a coral blade that never tasted anything.
    jaw.hull([add(NECK, (s * x, y, z)) for s in (-1, 1)
              for x, y, z in ((0.085, -0.004, 0.10), (0.06, 0.022, 0.32), (0.02, 0.034, 0.47),
                              (0.085, -0.012, 0.10), (0.06, 0.012, 0.32), (0.02, 0.026, 0.47))], CORAL)
    return jaw


def build_blade():
    """One blade of the crest, root at the origin, lying back along -z."""
    blade = Part("x_blade", (0, 0, 0), ((0, 0, 0), BIG[1]))
    length, w, t = 0.80, 0.062, 0.008
    outline = [(0.0, 0.028), (0.10, w), (0.55, w * 0.85), (length, 0.006)]
    top = [(x, t, -z) for z, x in outline] + [(-x, t, -z) for z, x in reversed(outline)]
    bot = [(x, -t, z) for x, _, z in top]
    blade.hull(top + bot, SOLAR)
    for z in (0.16, 0.28, 0.40, 0.52, 0.64):
        half = w * (0.92 if z < 0.55 else 0.92 - (z - 0.55) * 1.9)
        blade.box((-half, t - 0.001, -z - 0.006), (half, t + 0.004, -z + 0.006), BUSBAR)
    for s in (-1, 1):
        blade.tube([(s * x, 0, -z) for z, x in outline], 0.008, JADE, 4)
    blade.box((-0.012, -0.012, -0.03), (0.012, 0.012, 0.03), FRAME)
    return blade


def build_panel():
    """One panel of the back fan: a stalk and a tapered solar leaf along +x."""
    panel = Part("x_panel")
    panel.rod((0, 0, 0), (0.22, 0, -0.02), 0.016, FRAME, 6)
    a, b, t = 0.18, 0.74, 0.012
    outline = [(a, -0.075), (a, 0.075), (b, 0.15), (b + 0.03, 0.0), (b, -0.15)]
    panel.hull([(x, y, z) for x, y in outline for z in (-0.02 - t, -0.02 + t)], SOLAR)
    for k in range(5):
        x = a + 0.06 + k * 0.105
        half = 0.075 + (x - a) / (b - a) * 0.075 - 0.012
        for z in (-0.02 - t - 0.003, -0.02 + t + 0.003):
            panel.box((x - 0.006, -half, min(z, z + 0.002) - 0.001), (x + 0.006, half, max(z, z + 0.002) + 0.001), BUSBAR)
    edge = [(a, -0.075, -0.02), (a, 0.075, -0.02), (b, 0.15, -0.02), (b + 0.03, 0.0, -0.02), (b, -0.15, -0.02), (a, -0.075, -0.02)]
    panel.tube(edge, 0.009, CELL, 4)
    return panel


def glyph(kind, u, v):
    """What the display shows at (u forward, v up) for a face: MINT, CORAL or None."""
    R = 0.068
    r = math.hypot(u / 1.15, v)
    ring = 0.64 * R <= r <= R
    pupil = math.hypot(u - 0.012, v) <= 0.34 * R
    if kind == "open":
        return CORAL if pupil else MINT if ring else None
    if kind == "wide":
        if math.hypot(u - 0.008, v) <= 0.22 * R:
            return CORAL
        return MINT if 0.9 * R <= math.hypot(u / 1.08, v) <= 1.2 * R else None
    if kind == "happy":   # an arch: the eye shut in a smile
        return MINT if 0.72 * R <= math.hypot(u / 1.2, (v + 0.3 * R) / 1.1) <= 1.08 * R and v > -0.08 * R else None
    if kind == "stern":   # the ring cut level by a lid that slopes down to the beak
        lid = 0.3 * R - 0.42 * u
        if lid <= v < lid + 0.3 * R and abs(u) <= 1.25 * R:
            return MINT
        if v >= lid:
            return None
        return CORAL if math.hypot(u - 0.012, v + 0.1 * R) <= 0.34 * R else MINT if ring else None
    if kind == "soft":    # half shut from above: at ease
        if 0 <= v < 0.28 * R and abs(u) <= 1.15 * R:
            return MINT
        if v >= 0:
            return None
        return CORAL if math.hypot(u - 0.012, v + 0.08 * R) <= 0.34 * R else MINT if ring else None
    if kind == "shut":
        return MINT if abs(v) <= 0.15 * R and abs(u) <= 1.15 * R else None
    raise KeyError(kind)


def build_eyes(kind, visor):
    """A face of the display: lit cells laid on the slope of each brow."""
    tree = BVHTree.FromPolygons([v for poly in visor for v in poly],
                                [list(range(sum(len(p) for p in visor[:i]), sum(len(p) for p in visor[:i + 1])))
                                 for i in range(len(visor))])
    eyes = Part("x_eyes_" + kind, NECK, BIG)
    cells, reach = 30, 0.09
    step = 2 * reach / cells
    for s in (-1, 1):
        out = Vector((s * EYE_OUT[0], EYE_OUT[1], 0)).normalized()
        rise = Vector((-s * EYE_OUT[1], EYE_OUT[0], 0)).normalized()

        def on(u, v, lift):
            at = Vector(add(NECK, (s * EYE[0], EYE[1], EYE[2] + u))) + rise * v + out * 0.4
            start, aim = to_b(at), to_b(-out)
            hit, normal, _, _ = tree.ray_cast(start, aim)
            if hit is None:
                hit, normal = start + aim * 0.4, -aim
            if normal.dot(aim) > 0:
                normal = -normal
            q = hit + normal * lift
            return (q.x, q.z, -q.y)

        for i in range(cells):
            for j in range(cells):
                u, v = -reach + (i + 0.5) * step, -reach + (j + 0.5) * step
                tint = glyph(kind, u, v)
                if tint is None:
                    continue
                lift = 0.006 if tint == MINT else 0.008
                h = step * 0.5
                pts = [on(u - h, v - h, lift), on(u + h, v - h, lift), on(u + h, v + h, lift), on(u - h, v + h, lift)]
                # Wound to face out of the visor, whichever side it is on.
                facing = Vector((0, 0, 0))
                for k in range(4):
                    facing += Vector(pts[k]).cross(Vector(pts[(k + 1) % 4]))
                if facing.dot(out) < 0:
                    pts.reverse()
                eyes.put(pts, [(0, 1, 2, 3)], tint, fix=False)
    return eyes


# ---------------------------------------------------------------- the body --

def robe_ring(y, a, b, gap, n=22, inner=1.0, dz=0.0):
    pts = []
    for i in range(n + 1):
        q = gap + (math.tau - 2 * gap) * i / n
        pts.append((a * inner * math.sin(q), y, b * inner * math.cos(q) + dz))
    return pts


ROBE_ROWS = [  # y, half width, half depth, half angle of the front opening, lean
    (1.97, 0.30, 0.17, 0.02, 0.0), (1.86, 0.37, 0.215, 0.02, 0.0), (1.62, 0.36, 0.24, 0.02, 0.01),
    (1.34, 0.325, 0.235, 0.03, 0.01), (1.10, 0.37, 0.27, 0.16, 0.0), (0.80, 0.45, 0.33, 0.33, -0.02),
    (0.52, 0.53, 0.39, 0.44, -0.04), (0.30, 0.59, 0.44, 0.50, -0.06)]


def build_body():
    body = Part("body")
    n = 22
    outer = [robe_ring(y, a, b, g, n, 1.0, dz) for y, a, b, g, dz in ROBE_ROWS]
    inner = [robe_ring(y, a, b, g, n, 0.93, dz) for y, a, b, g, dz in ROBE_ROWS]
    rows = len(outer)
    verts = [p for ring in outer for p in ring] + [p for ring in inner for p in ring]
    off = rows * (n + 1)
    out_faces, in_faces, edge = [], [], []
    for r in range(rows - 1):
        for i in range(n):
            a, b, c, d = r * (n + 1) + i, r * (n + 1) + i + 1, (r + 1) * (n + 1) + i + 1, (r + 1) * (n + 1) + i
            out_faces.append((a, b, c, d))
            in_faces.append((off + d, off + c, off + b, off + a))
        for i in (0, n):
            a, d = r * (n + 1) + i, (r + 1) * (n + 1) + i
            edge.append((a, d, off + d, off + a))
    for i in range(n):
        a, b = (rows - 1) * (n + 1) + i, (rows - 1) * (n + 1) + i + 1
        edge.append((a, b, off + b, off + a))
        edge.append((i, i + 1, off + i + 1, off + i))
    vs = [body.bm.verts.new(to_b(v)) for v in verts]
    made = []
    for faces, tint, smooth in ((out_faces, ROBE, True), (in_faces, ROBE_IN, True), (edge, ROBE, False)):
        k = body.slot(tint)
        for f in faces:
            try:
                face = body.bm.faces.new([vs[i] for i in f])
            except ValueError:
                continue
            face.material_index, face.smooth = k, smooth
            made.append(face)
    bmesh.ops.recalc_face_normals(body.bm, faces=made)
    # Mint piping along the hem and both edges of the opening.
    body.tube([add(p, (0, -0.005, 0)) for p in outer[-1]], 0.016, MINT, 4)
    for i in (0, n):
        body.tube([ring[i] for ring in outer[3:]], 0.013, MINT, 4)
    # A jade placket from collar to waist, with the stop button and a row of lamps.
    front = lambda y: next(b + dz + (b2 + dz2 - b - dz) * (y1 - y) / (y1 - y2)
                           for (y1, _, b, _, dz), (y2, _, b2, _, dz2) in zip(ROBE_ROWS, ROBE_ROWS[1:]) if y2 <= y <= y1)
    for y0, y1, w in ((1.34, 1.62, 0.085), (1.62, 1.92, 0.105)):
        body.hull([(s * w, y, front(y) + d) for s in (-1, 1) for y in (y0, y1) for d in (-0.03, 0.012)], JADE)
    body.hull([(0.075 * math.cos(q), 1.71 + 0.075 * math.sin(q), front(1.71) + d)
               for q in (math.tau * i / 10 for i in range(10)) for d in (0.0, 0.03)], 0xd9c15a)
    body.hull([(0.05 * math.cos(q), 1.71 + 0.05 * math.sin(q), front(1.71) + d)
               for q in (math.tau * i / 10 for i in range(10)) for d in (0.02, 0.05)], 0xb8322c)
    for k in range(4):
        y = 1.40 + k * 0.045
        body.box((-0.05, y, front(y) + 0.008), (0.05, y + 0.022, front(y) + 0.02), MINT)
    # The collar: two broad mint lapels standing off the shoulders.
    for s in (-1, 1):
        body.hull([(s * 0.035, 1.93, 0.215), (s * 0.30, 2.02, 0.10), (s * 0.34, 1.96, -0.10), (s * 0.13, 1.99, -0.22),
                   (s * 0.045, 1.74, 0.262), (s * 0.24, 1.86, 0.245), (s * 0.37, 1.90, 0.02), (s * 0.20, 1.92, -0.235),
                   (s * 0.02, 1.97, -0.24)], MINT)
        # Shoulder housings the arms turn in.
        body.hull([(s * (0.40 + dx), 1.86 + dy, dz) for dx, dy, dz in
                   ((0.0, 0.11, 0.0), (0.09, 0.05, 0.0), (0.0, 0.03, 0.12), (0.0, 0.03, -0.12), (-0.09, 0.06, 0.0),
                    (0.08, -0.08, 0.09), (0.08, -0.08, -0.09), (-0.06, -0.08, 0.1), (-0.06, -0.08, -0.1))], FRAME)
    # The frame under the coat, glimpsed through the opening, and the pelvis the legs hang from.
    body.hull([(s * x, y, z) for s in (-1, 1) for x, y, z in
               ((0.20, 1.30, 0.12), (0.22, 1.30, -0.12), (0.26, 1.08, 0.13), (0.27, 1.08, -0.15), (0.14, 0.98, 0.10), (0.14, 0.98, -0.12))], FRAME)
    body.hull([(0.06 * math.cos(q), 1.17 + 0.06 * math.sin(q), 0.125 + d)
               for q in (math.tau * i / 8 for i in range(8)) for d in (0.0, 0.03)], STEEL)
    # The neck: three collars of a hydraulic column.
    for k, (y, r) in enumerate(((1.97, 0.115), (2.03, 0.10), (2.09, 0.09))):
        body.hull([(r * math.cos(q), y + d, 0.03 + 0.012 * k + r * 0.9 * math.sin(q))
                   for q in (math.tau * i / 10 for i in range(10)) for d in (0.0, 0.05)], FRAME if k != 1 else STEEL)
    # Mounts for the solar fan, either side of the spine.
    for s in (-1, 1):
        body.hull([(s * (0.13 + dx), 1.60 + dy, -0.235 + dz) for dx in (-0.045, 0.045) for dy in (-0.16, 0.16) for dz in (-0.05, 0.03)], FRAME)
    return body


def build_arm(s):
    arm = Part("arm_p" if s > 0 else "arm_n", (s * SHOULDER[0], SHOULDER[1], SHOULDER[2]))
    path = [(0.0, 0.0, 0.0, 0.105), (0.03, -0.26, 0.0, 0.105), (0.05, -0.50, 0.035, 0.115), (0.06, -0.72, 0.085, 0.145), (0.06, -0.80, 0.105, 0.165)]
    rings = []
    for x, y, z, r in path:
        c = (s * (SHOULDER[0] + x), SHOULDER[1] + y, z)
        rings.append([add(c, (r * math.cos(q), 0.03 * math.sin(q), r * 0.95 * math.sin(q))) for q in (math.tau * i / 10 for i in range(10))])
    arm.loft(rings, ROBE, smooth=True)
    cuff = rings[-1]
    arm.tube(cuff + [cuff[0]], 0.014, MINT, 4)
    wrist = (s * (SHOULDER[0] + 0.06), SHOULDER[1] - 0.80, 0.105)
    palm = add(wrist, (0, -0.10, 0.012))
    arm.hull([add(wrist, (dx, 0.04, dz)) for dx in (-0.05, 0.05) for dz in (-0.05, 0.05)]
             + [add(palm, (dx, 0, dz)) for dx in (-0.075, 0.075) for dz in (-0.045, 0.06)], FRAME)
    # Four long claws, blue toward their points.
    for k, (dx, dz) in enumerate(((-0.062, 0.035), (-0.02, 0.058), (0.025, 0.055), (0.065, 0.03))):
        root = add(palm, (dx, -0.005, dz))
        mid = add(root, (dx * 0.25, -0.12, 0.035))
        tip = add(mid, (dx * 0.1, -0.13, -0.015))
        arm.hull([add(root, (a, 0, b)) for a in (-0.02, 0.02) for b in (-0.02, 0.02)]
                 + [add(mid, (a, 0, b)) for a in (-0.017, 0.017) for b in (-0.017, 0.017)], FRAME)
        arm.hull([add(mid, (a, 0, b)) for a in (-0.017, 0.017) for b in (-0.017, 0.017)] + [tip], CELL)
    thumb = add(palm, (-s * 0.07, 0.03, 0.05))
    arm.hull([add(thumb, (a, 0.03, b)) for a in (-0.018, 0.018) for b in (-0.018, 0.018)] + [add(thumb, (-s * 0.03, -0.10, 0.06))], CELL)
    return arm


def build_leg(s):
    leg = Part("leg_p" if s > 0 else "leg_n", (s * HIP[0], HIP[1], HIP[2]))
    x = s * HIP[0]
    ring = lambda c, rx, rz: [add(c, (rx * math.cos(q), 0, rz * math.sin(q))) for q in (math.tau * i / 8 for i in range(8))]
    leg.loft([ring((x, 1.18, 0.0), 0.10, 0.11), ring((x, 0.72, 0.05), 0.085, 0.095)], FRAME)
    leg.hull(ring((x, 0.74, 0.06), 0.105, 0.115) + ring((x, 0.60, 0.06), 0.10, 0.11), STEEL)
    leg.loft([ring((x, 0.64, 0.05), 0.085, 0.09), ring((x, 0.20, -0.02), 0.10, 0.115)], BOOT)
    # A heavy boot with a mint toe plate and three blunt talons.
    leg.hull([(x + s * dx, y, z) for dx, y, z in
              ((-0.115, 0.0, -0.17), (0.115, 0.0, -0.17), (-0.13, 0.0, 0.24), (0.13, 0.0, 0.24), (-0.10, 0.22, -0.15),
               (0.10, 0.22, -0.15), (-0.11, 0.20, 0.08), (0.11, 0.20, 0.08), (-0.12, 0.085, 0.27), (0.12, 0.085, 0.27))], BOOT)
    leg.hull([(x + s * dx, y, z) for dx, y, z in
              ((-0.125, 0.092, 0.275), (0.125, 0.092, 0.275), (-0.115, 0.205, 0.085), (0.115, 0.205, 0.085),
               (-0.135, 0.02, 0.29), (0.135, 0.02, 0.29), (-0.12, 0.215, 0.11), (0.12, 0.215, 0.11))], MINT)
    for dx in (-0.085, 0.0, 0.085):
        leg.hull([(x + dx + a, y, 0.27) for a in (-0.03, 0.03) for y in (0.0, 0.06)] + [(x + dx * 1.2, 0.0, 0.40), (x + dx * 1.2, 0.025, 0.37)], FRAME)
    return leg


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    head, visor = build_head()
    parts = [build_arm(-1), build_arm(1), build_body(), head, build_leg(-1), build_leg(1), build_blade()]
    kinds = ["happy", "open", "shut", "soft", "stern", "wide"]
    parts += [build_eyes(k, visor) for k in kinds] + [build_jaw(), build_panel()]
    objects = [p.build() for p in parts]
    names = [o.name for o in objects]
    assert names == sorted(names), names
    path = os.path.join(OUT, "tanny.glb")
    for o in bpy.data.objects:
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True,
                              export_apply=True, export_normals=True, export_materials="EXPORT")
    with open(path, "rb") as f:
        f.seek(12)
        size = struct.unpack("<I", f.read(4))[0]
        f.read(4)
        doc = json.loads(f.read(size))
    order = [m["name"] for m in doc["meshes"]]
    index = {name: i for i, name in enumerate(order)}
    print("MESHES", order)
    for p in parts:
        prims = doc["meshes"][index["tanny-" + p.name]]["primitives"]
        got = [int(doc["materials"][pr["material"]]["name"][4:], 16) for pr in prims]
        assert got == p.paints, (p.name, got, p.paints)

    def paints(p):
        return ", ".join("Hex(0x%06x)" % c for c in p.paints)

    def piece(role, p):
        return "            Piece { role: %s, mesh: %d, pivot: [%.3f, %.3f, %.3f], paint: &[%s] }," % (
            role, index["tanny-" + p.name], *p.pivot, paints(p))

    by = {p.name: p for p in parts}
    print("    Design {\n        key: \"tanny\",\n        triangles: %d," % sum(p.tris for p in parts))
    print("        top: 3.060,\n        hand: [0.060, -0.900, 0.117],\n        parts: &[")
    print(piece("Body", by["body"]))
    print(piece("Head", by["head"]))
    print(piece("Leg(-1.)", by["leg_n"]))
    print(piece("Leg(1.)", by["leg_p"]))
    print(piece("Arm(-1.)", by["arm_n"]))
    print(piece("Arm(1.)", by["arm_p"]))
    print("        ],\n    },")
    print("// sunbeam.rs")
    for name, p in (("NECK", NECK), ("HINGE", grown(HINGE, BIG)), ("CROWN", grown(CROWN, BIG)), ("MOUNT", MOUNT)):
        print("const %s: Vec3 = Vec3::new(%.3f, %.3f, %.3f);" % (name, *p))
    for p in parts:
        if p.name.startswith("x_"):
            print("    (\"%s\", %d, &[%s])," % (p.name[2:], index["tanny-" + p.name], ", ".join("0x%06x" % c for c in p.paints)))
    if os.environ.get("CAST_SHEET", "1") != "0":
        sheet(by)


def sheet(by):
    """A turnaround with the beak open, the crest up and the display lit."""
    scene = bpy.context.scene
    blade = bpy.data.objects["tanny-x_blade"]
    panel = bpy.data.objects["tanny-x_panel"]
    jaw = bpy.data.objects["tanny-x_jaw"]
    jaw.rotation_euler = (math.radians(float(os.environ.get("CAST_JAW", "16"))), 0, 0)
    for kind in ("happy", "shut", "soft", "stern", "wide"):
        bpy.data.objects["tanny-x_eyes_" + kind].hide_render = True
    for k, (yaw, lift) in enumerate(((-0.62, 0.50), (-0.3, 0.72), (0.0, 0.86), (0.3, 0.72), (0.62, 0.50))):
        o = blade if k == 0 else blade.copy()
        if k:
            scene.collection.objects.link(o)
        o.location = to_b(grown(CROWN, BIG))
        o.rotation_euler = (lift, 0, yaw)
    n = 0
    for s in (-1, 1):
        for roll in (-0.55, 0.0, 0.55):
            o = panel if n == 0 else panel.copy()
            if n:
                scene.collection.objects.link(o)
            n += 1
            o.location = to_b((s * MOUNT[0], MOUNT[1], MOUNT[2]))
            o.rotation_euler = (0, -roll if s > 0 else math.pi + roll, 0)
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.color = (0.62, 0.62, 0.58)
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.color_type = "MATERIAL"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.show_cavity = True
    scene.render.resolution_x, scene.render.resolution_y = 1100, 1000
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 4.0
    shots = os.environ.get("CAST_TURNS", "0.6,-1.57,3.14").split(",")
    for k, turn in enumerate(float(t) for t in shots):
        d = Vector((math.sin(turn), -math.cos(turn), 0.18))
        cam.location = Vector((0, 0, 1.6)) + d * 8
        cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = os.path.join(OUT, "tanny-sheet-%d.png" % k)
        bpy.ops.render.render(write_still=True)


main()
