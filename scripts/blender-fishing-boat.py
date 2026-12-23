"""Build Tango's original Lantern Bay fishing boat: a 7 m open outboard boat
for the fishing berths and offshore fishing voyages.

Run from BlenderMCP with OUT set to the model root
(`crates/sim_preview/assets/models/tango`), or use:
blender -b --factory-startup -P scripts/blender-fishing-boat.py -- OUTPUT_DIRECTORY

It writes harbor/fishing_boat.glb under OUTPUT_DIRECTORY. Built from code
here: no imported, generated, paid or textured parts.

Frame (glTF/Bevy axes, metres, Y up), the skiff's convention:
- bow faces +Z, starboard is -X, port +X.
- origin: the keel line under the middle of the boat's length overall
  (outboard included), so the box is centred on x = 0 and z = 0 and the
  keel and outboard skeg sit on y = 0, as `skiff.glb` sits on its bottom.
- 2.56 m over the rubbing strakes, 6.99 m from the outboard cowling to the
  bow roller, 1.47 m to the top of the bow roller (stem head 1.40, line
  hauler sheave 1.42). The build prints the box it exported.
- before centring the hull runs from the transom at z = -2.95 to the stem
  (keel 3.0, raked stem head 3.29); the outboard hangs 0.55 m aft of the
  transom and the whole set is then shifted along Z so the box is centred.
  The open floor is at y = 0.42; the sheer is 0.93 m at the transom, dips
  to 0.87 m just aft of midships and sweeps up to 1.40 m at the stem.
- the load waterline is about y = 0.34 (top of the red bottom paint).
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy

COLOURS = {
    "topsides": (0xD9CFB5, 0.85),  # weathered cream paint
    "sheer_band": (0x4F7F7C, 0.85),  # the skiff's teal (PAINT[2])
    "bottom": (0x8F4A3A, 0.9),  # faded red bottom paint
    "inside": (0xB8AE98, 0.9),  # scuffed grey-cream inside
    "floor": (0x8A7B62, 0.95),  # worn plywood sole
    "wood": (0xD4C4A1, 0.9),  # gunwale cap, thwarts (the skiff's pale wood)
    "rubber": (0x2E2F2E, 0.8),  # rub rail, tyre fender, skeg
    "engine": (0x2E3133, 0.55),  # outboard cowling
    "engine_stripe": (0xE7D6A9, 0.6),
    "steel": (0x8D918C, 0.6),  # leg, cleats, hauler (painted, non-metallic)
    "rust": (0x8A4F2E, 0.95),
    "fuel_red": (0xB5412F, 0.7),
    "tote_blue": (0x3D6F8F, 0.8),
    "tote_orange": (0xC46A3A, 0.8),
    "tote_inside": (0x7A3F25, 0.85),
    "ice": (0xDCE3E0, 0.4),
    "buoy": (0xD9622B, 0.7),
    "rope": (0xD4C4A1, 0.95),
    "rope_green": (0x4F5A2E, 0.95),  # old groundline
    "fender": (0xE4E0D2, 0.8),
}

STERN = -2.95  # transom
BOW = 3.0  # stem at the keel line; the raked stem head reaches further
FLOOR = 0.42
WATERLINE = 0.34


def srgb(hex_value):
    out = []
    for shift in (16, 8, 0):
        c = ((hex_value >> shift) & 0xFF) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


def paint(name, hex_value, roughness):
    material = bpy.data.materials.new("fishing_boat_" + name)
    material.diffuse_color = (*srgb(hex_value), 1.0)
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = material.diffuse_color
    bsdf.inputs["Roughness"].default_value = roughness
    # Project convention: props stay non-metallic (tango_models checks it).
    bsdf.inputs["Metallic"].default_value = 0.0
    return material


def b(x, y, z):
    """Bevy/glTF (x, y up, z) -> Blender (x, -z, y)."""
    return (x, -z, y)


# ---------------------------------------------------------------- hull lines


def smooth(a, c, t):
    t = min(max((t - a) / (c - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def station(t):
    """Hull lines at t in [0, 1], transom to stem: (z, keel y, sheer y,
    half-beam at the sheer, deadrise)."""
    z = STERN + t * (BOW - STERN)
    keel = 0.62 * smooth(0.55, 1.0, t) ** 1.6
    # Sheer: lowest a little aft of midships, sweeping up to the bow.
    sheer = 0.93 - 0.06 * math.sin(math.pi * min(t / 0.7, 1.0)) + 0.47 * t**2.8
    if t < 0.42:
        beam = 1.06 + 0.16 * math.sin(t / 0.42 * math.pi / 2)
    else:
        u = (t - 0.42) / 0.58
        beam = 1.22 * max(math.cos(u * math.pi / 2), 0.0) ** 0.75
    deadrise = 0.16 + 0.3 * t**2
    return z, keel, sheer, beam, deadrise


def section_point(t, s, inset=0.0):
    """One point on the hull at station t and girth s (0 keel, 1 sheer):
    a quadratic curve from the keel through a bilge control point to a
    flared sheer, so the bottom is a rounded V and the sides flare out."""
    z, keel, sheer, beam, dead = station(t)
    p0 = (0.0, keel)
    p1 = (beam * 0.93, keel + dead)
    p2 = (beam, sheer)
    u = 1 - s
    x = u * u * p0[0] + 2 * u * s * p1[0] + s * s * p2[0]
    y = u * u * p0[1] + 2 * u * s * p1[1] + s * s * p2[1]
    # Raked, curved stem: the upper part of the bow reaches forward.
    rake = 0.38 * t**5 * ((y - keel) / max(sheer - keel, 1e-6)) ** 1.4
    if inset:
        x = max(x - inset, 0.0)
        y = y + inset * 0.6
    return (x, y, z + rake)


# Stations crowd toward the bow where the lines turn fastest.
T = [((i / 23) ** 0.85) for i in range(24)]
# Girth samples: the last row is the teal sheer strake.
S = [0.0, 0.12, 0.24, 0.36, 0.48, 0.6, 0.72, 0.83, 0.91, 1.0]


class Part:
    """One exported object: a bmesh plus the material names its faces use."""

    def __init__(self, name, smooth=False):
        self.name = name
        self.smooth = smooth
        self.bm = bmesh.new()
        self.slots = []

    def slot(self, material):
        if material not in self.slots:
            self.slots.append(material)
        return self.slots.index(material)

    def vert(self, p):
        return self.bm.verts.new(b(*p))

    def face(self, vs, material):
        f = self.bm.faces.new(vs)
        f.material_index = self.slot(material)
        return f

    def faces(self, verts, polys, material):
        vs = [self.vert(v) for v in verts]
        for poly in polys:
            self.face([vs[i] for i in poly], material)

    def box(self, lo, hi, material, yaw=0.0, roll=0.0):
        """Box between Bevy corners lo and hi, yawed about Y and rolled
        about Z around its centre."""
        c = [(lo[i] + hi[i]) / 2 for i in range(3)]
        h = [(hi[i] - lo[i]) / 2 for i in range(3)]
        cy, sy = math.cos(yaw), math.sin(yaw)
        cr, sr = math.cos(roll), math.sin(roll)
        verts = []
        for x in (-h[0], h[0]):
            for y in (-h[1], h[1]):
                for z in (-h[2], h[2]):
                    x1, y1 = x * cr - y * sr, x * sr + y * cr
                    x2, z2 = x1 * cy + z * sy, -x1 * sy + z * cy
                    verts.append((c[0] + x2, c[1] + y1, c[2] + z2))
        quads = [
            (0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1),
            (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3),
        ]
        self.faces(verts, quads, material)

    def tube(self, path, radius, material, sides=6, caps=True):
        """A faceted tube along a list of Bevy points."""
        rings = []
        for k, p in enumerate(path):
            a = path[max(k - 1, 0)]
            c = path[min(k + 1, len(path) - 1)]
            d = norm(tuple(c[i] - a[i] for i in range(3)))
            up = (0.0, 1.0, 0.0) if abs(d[1]) < 0.9 else (1.0, 0.0, 0.0)
            u = norm(cross(d, up))
            v = cross(u, d)
            ring = []
            for j in range(sides):
                ang = 2 * math.pi * j / sides
                ring.append(
                    self.vert(
                        tuple(
                            p[i] + radius * (math.cos(ang) * u[i] + math.sin(ang) * v[i])
                            for i in range(3)
                        )
                    )
                )
            rings.append(ring)
        for r0, r1 in zip(rings, rings[1:]):
            for j in range(sides):
                k = (j + 1) % sides
                self.face([r0[j], r0[k], r1[k], r1[j]], material)
        if caps:
            self.face(list(reversed(rings[0])), material)
            self.face(rings[-1], material)

    def ball(self, centre, radius, material, squash=1.0, rings=4, sides=8):
        top = self.vert((centre[0], centre[1] + radius * squash, centre[2]))
        bottom = self.vert((centre[0], centre[1] - radius * squash, centre[2]))
        layers = []
        for i in range(1, rings):
            phi = math.pi * i / rings
            y = math.cos(phi) * radius * squash
            r = math.sin(phi) * radius
            layers.append(
                [
                    self.vert(
                        (
                            centre[0] + r * math.cos(2 * math.pi * j / sides),
                            centre[1] + y,
                            centre[2] + r * math.sin(2 * math.pi * j / sides),
                        )
                    )
                    for j in range(sides)
                ]
            )
        for j in range(sides):
            k = (j + 1) % sides
            self.face([top, layers[0][k], layers[0][j]], material)
            self.face([bottom, layers[-1][j], layers[-1][k]], material)
        for l0, l1 in zip(layers, layers[1:]):
            for j in range(sides):
                k = (j + 1) % sides
                self.face([l0[j], l0[k], l1[k], l1[j]], material)

    def coil(self, centre, radius, material, turns=3, thickness=0.025):
        """A flat coil of line lying on a deck."""
        path = []
        for i in range(turns * 10 + 1):
            a = 2 * math.pi * i / 10
            r = radius * (1 - 0.12 * i / (turns * 10))
            path.append(
                (
                    centre[0] + r * math.cos(a),
                    centre[1] + thickness * (1 + 0.6 * (i % 10 == 0)),
                    centre[2] + r * math.sin(a),
                )
            )
        self.tube(path, thickness, material, sides=4)


def cross(a, c):
    return (a[1] * c[2] - a[2] * c[1], a[2] * c[0] - a[0] * c[2], a[0] * c[1] - a[1] * c[0])


def norm(v):
    length = math.sqrt(sum(x * x for x in v)) or 1.0
    return tuple(x / length for x in v)


def hull_shell(part, inset, outer):
    """Both sides of the hull as one girth-by-station grid, keel shared."""
    grid = []
    for t in T:
        row = []
        for s in S:
            row.append(section_point(t, s, inset))
        grid.append(row)
    verts = []
    for row in grid:
        right = [part.vert(row[0])]  # keel
        for p in row[1:]:
            right.append(part.vert(p))
        left = [right[0]] + [part.vert((-p[0], p[1], p[2])) for p in row[1:]]
        verts.append((left, right))
    for i in range(len(T) - 1):
        for side in (0, 1):
            a, c = verts[i][side], verts[i + 1][side]
            for j in range(len(S) - 1):
                quad = [a[j], a[j + 1], c[j + 1], c[j]]
                if (side == 0) == outer:
                    quad.reverse()
                mid_y = (grid[i][j][1] + grid[i + 1][j + 1][1]) / 2
                if not outer:
                    material = "inside"
                elif j == len(S) - 2:
                    material = "sheer_band"
                elif mid_y < WATERLINE:
                    material = "bottom"
                else:
                    material = "topsides"
                part.face(quad, material)
    return grid


def half_width_at(t, y, inset=0.0):
    """Hull half-width at height y on station t (by bisection on girth)."""
    lo, hi = 0.0, 1.0
    if section_point(t, 0.0, inset)[1] >= y:
        return 0.0, section_point(t, 0.0, inset)[2]
    if section_point(t, 1.0, inset)[1] <= y:
        p = section_point(t, 1.0, inset)
        return p[0], p[2]
    for _ in range(30):
        mid = (lo + hi) / 2
        if section_point(t, mid, inset)[1] < y:
            lo = mid
        else:
            hi = mid
    p = section_point(t, (lo + hi) / 2, inset)
    return p[0], p[2]


def build_hull():
    hull = Part("fishing_boat_hull", smooth=True)
    hull_shell(hull, 0.0, outer=True)
    hull_shell(hull, 0.05, outer=False)

    trim = Part("fishing_boat_trim")
    # Transom: outer face, inner face and the cap between them.
    outer = [section_point(0.0, s) for s in S]
    inner = [section_point(0.0, s, 0.05) for s in S]
    ring_o = [(-p[0], p[1], p[2]) for p in reversed(outer[1:])] + outer
    ring_i = [(-p[0], p[1], p[2] + 0.06) for p in reversed(inner[1:])] + [
        (p[0], p[1], p[2] + 0.06) for p in inner
    ]
    vo = [trim.vert(p) for p in ring_o]
    trim.face(vo, "topsides")
    vi = [trim.vert(p) for p in ring_i]
    trim.face(list(reversed(vi)), "inside")
    trim.box((-1.0, 0.89, STERN - 0.005), (1.0, 0.95, STERN + 0.06), "wood")
    # Gunwale cap: a wooden strip joining outer and inner sheer.
    cap_o = [section_point(t, 1.0) for t in T]
    cap_i = [section_point(t, 1.0, 0.07) for t in T]
    for sign in (1, -1):
        vs_o = [trim.vert((sign * p[0], p[1] + 0.015, p[2])) for p in cap_o]
        vs_i = [trim.vert((sign * p[0], p[1] + 0.015, p[2])) for p in cap_i]
        for i in range(len(T) - 1):
            quad = [vs_o[i], vs_o[i + 1], vs_i[i + 1], vs_i[i]]
            if sign < 0:
                quad.reverse()
            trim.face(quad, "wood")
        # Rubbing strake: a dark rubber tube just below the sheer.
        path = [(sign * (p[0] + 0.03), p[1] - 0.05, p[2]) for p in cap_o[:-1]]
        trim.tube(path, 0.035, "rubber", sides=5)
    # Stem band: a worn rubber strip up the cutwater.
    stem = [section_point(1.0, s) for s in S]
    trim.tube([(0.0, p[1], p[2] + 0.02) for p in stem], 0.03, "rubber", sides=4)
    return hull, trim


def build_decks(part):
    """Floor sole from the transom to the forward thwart, and a short
    foredeck closing the bow."""
    ts = [t for t in T if t < 0.8] + [0.8]
    left, right = [], []
    for t in ts:
        w, z = half_width_at(t, FLOOR, 0.05)
        right.append(part.vert((w, FLOOR, z)))
        left.append(part.vert((-w, FLOOR, z)))
    for i in range(len(ts) - 1):
        part.face([left[i], right[i], right[i + 1], left[i + 1]], "floor")
    # Seams between plywood sheets.
    for z in (-1.4, 0.2, 1.8):
        t = (z - STERN) / (BOW - STERN)
        w, _ = half_width_at(t, FLOOR, 0.05)
        part.box((-w + 0.02, FLOOR, z - 0.015), (w - 0.02, FLOOR + 0.01, z + 0.015), "wood")
    # Foredeck at 0.1 m under the sheer, from t = 0.84 to the stem.
    fts = [0.84 + 0.16 * i / 6 for i in range(7)]
    left, right = [], []
    for t in fts:
        _, _, sheer, _, _ = station(t)
        w, z = half_width_at(t, sheer - 0.1, 0.05)
        right.append(part.vert((w, sheer - 0.1, z)))
        left.append(part.vert((-w, sheer - 0.1, z)))
    for i in range(len(fts) - 1):
        part.face([left[i + 1], right[i + 1], right[i], left[i]], "floor")
    # Its aft edge: a bulkhead down to the floor.
    t = fts[0]
    _, _, sheer, _, _ = station(t)
    w, z = half_width_at(t, sheer - 0.1, 0.05)
    wf, zf = half_width_at(t, FLOOR, 0.05)
    part.faces(
        [(-w, sheer - 0.1, z), (w, sheer - 0.1, z), (wf, FLOOR, zf), (-wf, FLOOR, zf),
         (-w, sheer - 0.1, z + 0.02), (w, sheer - 0.1, z + 0.02),
         (wf, FLOOR, zf + 0.02), (-wf, FLOOR, zf + 0.02)],
        [(0, 1, 2, 3), (7, 6, 5, 4)],
        "inside",
    )
    return part


def build_fittings(part):
    # Thwarts: a midships bench and a stern seat over the fuel tank.
    for z0, z1, y in ((0.55, 0.85, 0.78), (-2.85, -2.5, 0.72)):
        t = ((z0 + z1) / 2 - STERN) / (BOW - STERN)
        w, _ = half_width_at(t, y, 0.05)
        part.box((-w, y - 0.04, z0), (w, y, z1), "wood")
        part.box((-0.06, FLOOR, (z0 + z1) / 2 - 0.05), (0.06, y - 0.04, (z0 + z1) / 2 + 0.05), "wood")

    # Bow roller and anchor at the stem head.
    _, _, sheer, _, _ = station(1.0)
    stem = section_point(1.0, 1.0)
    part.box((-0.07, sheer - 0.06, stem[2] - 0.45), (0.07, sheer - 0.0, stem[2] + 0.02), "steel")
    part.tube([(-0.06, sheer + 0.0, stem[2] + 0.06), (0.06, sheer + 0.0, stem[2] + 0.06)], 0.05, "rubber", sides=6)
    part.box((-0.03, sheer - 0.12, stem[2] - 0.05), (0.03, sheer + 0.02, stem[2] + 0.1), "rust")
    part.tube(
        [(0.0, sheer + 0.02, stem[2] - 0.05), (0.0, sheer - 0.02, stem[2] - 0.55), (0.0, sheer - 0.05, stem[2] - 0.75)],
        0.025,
        "steel",
        sides=4,
    )
    part.coil((0.0, station(0.9)[2] - 0.1, station(0.9)[0]), 0.18, "rope", turns=3)

    # Cleats: bow and both stern quarters.
    for x, z in ((0.0, 2.45), (0.85, -2.6), (-0.85, -2.6)):
        t = (z - STERN) / (BOW - STERN)
        y = station(t)[2] + 0.015 if x == 0.0 else section_point(t, 1.0)[1] + 0.015
        if x == 0.0:
            y = station(t)[2] - 0.1
        part.box((x - 0.03, y, z - 0.1), (x + 0.03, y + 0.06, z + 0.1), "steel")

    # Line hauler on the starboard rail, forward of midships: a post on the
    # gunwale, a drum, and a sheave hanging out over the side.
    z = 1.25
    t = (z - STERN) / (BOW - STERN)
    rail = section_point(t, 1.0)
    x = -(half_width_at(t, FLOOR, 0.05)[0] - 0.1)
    part.box((x - 0.05, FLOOR, z - 0.05), (x + 0.05, rail[1] + 0.2, z + 0.05), "steel")
    drum = rail[1] + 0.2
    part.tube([(x - 0.02, drum, z - 0.16), (x - 0.02, drum, z + 0.16)], 0.12, "steel", sides=8)
    part.tube([(x - 0.02, drum, z - 0.18), (x - 0.02, drum, z - 0.15)], 0.16, "rust", sides=8)
    sheave_x = -(rail[0] - 0.02)
    part.box((x - 0.04, drum + 0.06, z - 0.03), (sheave_x + 0.02, drum + 0.1, z + 0.03), "steel")
    part.tube([(sheave_x, drum + 0.08, z - 0.04), (sheave_x, drum + 0.08, z + 0.04)], 0.08, "rubber", sides=8)
    # Rail roller on the gunwale under the sheave, and the worn patch.
    part.tube([(-rail[0] - 0.01, rail[1] + 0.05, z - 0.3), (-rail[0] - 0.01, rail[1] + 0.05, z + 0.3)], 0.045, "steel", sides=6)
    # Bare patch rubbed through the paint where the line comes aboard.
    for zz in (z - 0.2, z + 0.02, z + 0.22):
        tt = (zz - STERN) / (BOW - STERN)
        p_hi = section_point(tt, 0.985)
        part.box((-p_hi[0] - 0.012, p_hi[1] - 0.07, zz - 0.09), (-p_hi[0] + 0.02, p_hi[1], zz + 0.09), "rust")

    # Fish totes amidships: a blue one holding ice and catch, an orange one
    # stacked empty, and a third blue tote aft.
    for (x0, z0, colour, h, full) in (
        (-0.05, -0.85, "tote_blue", 0.42, True),
        (-0.05, -0.85, "tote_orange", 0.12, False),
        (-0.1, -1.75, "tote_blue", 0.42, True),
    ):
        y0 = FLOOR if h > 0.2 else FLOOR + 0.42
        lo, hi = (x0 - 0.0, y0, z0 - 0.35), (x0 + 0.95, y0 + h, z0 + 0.35)
        if not full:
            lo, hi = (x0 + 0.05, y0, z0 - 0.3), (x0 + 0.9, y0 + h, z0 + 0.3)
        part.box(lo, hi, colour)
        if full:
            part.box((lo[0] + 0.04, hi[1] - 0.06, lo[2] + 0.04), (hi[0] - 0.04, hi[1] - 0.02, hi[2] - 0.04), "ice")
    # Second orange tote nested empty on the port side, a coil of old
    # groundline beside it.
    part.box((-0.9, FLOOR, -1.0), (-0.25, FLOOR + 0.35, -0.4), "tote_orange")
    part.box((-0.86, FLOOR + 0.33, -0.96), (-0.29, FLOOR + 0.355, -0.44), "tote_inside")
    part.coil((-0.55, FLOOR, -1.8), 0.28, "rope_green", turns=4)

    # Buoys tied off forward, ready to set.
    for x, z in ((0.42, 1.05), (0.05, 1.3), (0.3, 1.5)):
        part.ball((x, FLOOR + 0.17, z), 0.17, "buoy", squash=1.05)
        part.box((x - 0.02, FLOOR + 0.34, z - 0.02), (x + 0.02, FLOOR + 0.42, z + 0.02), "rope")

    # Fuel tank under the stern seat, with its hose to the engine.
    part.box((0.25, FLOOR, -2.85), (0.75, FLOOR + 0.28, -2.45), "fuel_red")
    part.box((0.45, FLOOR + 0.28, -2.8), (0.55, FLOOR + 0.31, -2.5), "rubber")
    part.tube(
        [(0.5, FLOOR + 0.2, -2.85), (0.4, 0.75, -2.92), (0.15, 0.98, -2.99)],
        0.02,
        "rubber",
        sides=4,
        caps=False,
    )

    # Two fenders hung over the port side and an old tyre on starboard.
    for z in (-1.3, 0.6):
        t = (z - STERN) / (BOW - STERN)
        side = section_point(t, 0.8)
        rail = section_point(t, 1.0)
        part.tube([(side[0] + 0.07, side[1], z), (side[0] + 0.07, side[1] + 0.32, z)], 0.08, "fender", sides=8)
        part.tube([(side[0] + 0.07, side[1] + 0.32, z), (rail[0] - 0.02, rail[1] + 0.02, z)], 0.012, "rope", sides=3, caps=False)
    t = (-0.4 - STERN) / (BOW - STERN)
    side = section_point(t, 0.86)
    ring = [
        (-side[0] - 0.035, side[1] + 0.17 * math.cos(a), -0.4 + 0.17 * math.sin(a))
        for a in [2 * math.pi * i / 8 for i in range(9)]
    ]
    part.tube(ring, 0.05, "rubber", sides=4, caps=False)

    # Rust streak down the transom under the engine bracket.
    part.box((-0.2, 0.55, STERN - 0.012), (-0.14, 0.88, STERN - 0.004), "rust")
    part.box((0.14, 0.62, STERN - 0.012), (0.18, 0.88, STERN - 0.004), "rust")


def build_outboard(part):
    """A tiller-steered outboard clamped on the transom, leg down so the
    skeg sits level with the keel."""
    z0 = STERN - 0.02
    part.box((-0.22, 0.82, z0 - 0.12), (0.22, 0.98, z0 + 0.03), "steel")  # clamp bracket
    # Cowling: a tapered, chamfered loft (eight-sided) from z0-0.1 aft.
    def cowl_ring(z, hw, y0, y1):
        c = 0.35
        return [
            (-hw, y0 + c * (y1 - y0) * 0.4, z), (-hw * (1 - c), y0, z),
            (hw * (1 - c), y0, z), (hw, y0 + c * (y1 - y0) * 0.4, z),
            (hw, y1 - c * (y1 - y0) * 0.5, z), (hw * (1 - c), y1, z),
            (-hw * (1 - c), y1, z), (-hw, y1 - c * (y1 - y0) * 0.5, z),
        ]
    rings = [
        cowl_ring(z0 - 0.1, 0.2, 0.92, 1.24),
        cowl_ring(z0 - 0.22, 0.24, 0.9, 1.34),
        cowl_ring(z0 - 0.42, 0.23, 0.92, 1.33),
        cowl_ring(-3.5, 0.17, 0.97, 1.22),
    ]
    vs = [[part.vert(p) for p in ring] for ring in rings]
    for i, (r0, r1) in enumerate(zip(vs, vs[1:])):
        for j in range(8):
            k = (j + 1) % 8
            colour = "engine_stripe" if (i == 1 and j in (3, 7)) else "engine"
            part.face([r0[j], r1[j], r1[k], r0[k]], colour)
    part.face(list(reversed(vs[0])), "engine")
    part.face(vs[-1], "engine")
    # Leg, anti-ventilation plate, gearcase, skeg and propeller.
    part.box((-0.07, 0.2, -3.33), (0.07, 0.92, -3.1), "engine")
    part.box((-0.17, 0.2, -3.42), (0.17, 0.23, -3.05), "engine")
    part.tube([(0.0, 0.12, -3.06), (0.0, 0.12, -3.2), (0.0, 0.12, -3.36)], 0.065, "engine", sides=6)
    part.box((-0.015, 0.0, -3.34), (0.015, 0.1, -3.18), "rubber")
    part.tube([(0.0, 0.12, -3.36), (0.0, 0.12, -3.42)], 0.035, "steel", sides=6)
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.4
        tip = (0.11 * math.cos(a), 0.12 + 0.11 * math.sin(a), -3.4)
        part.faces(
            [(0.0, 0.12, -3.37), tip, (0.06 * math.cos(a + 0.6), 0.12 + 0.06 * math.sin(a + 0.6), -3.42),
             (0.0, 0.12, -3.38), (tip[0], tip[1], tip[2] - 0.01),
             (0.06 * math.cos(a + 0.6), 0.12 + 0.06 * math.sin(a + 0.6), -3.43)],
            [(0, 1, 2), (5, 4, 3)],
            "steel",
        )
    # Tiller arm reaching forward over the stern seat, its grip worn pale.
    part.tube([(0.0, 1.0, z0 - 0.05), (0.18, 1.02, -2.55), (0.3, 1.03, -2.3)], 0.03, "engine", sides=5)
    part.tube([(0.3, 1.03, -2.3), (0.36, 1.035, -2.15)], 0.035, "rubber", sides=5)


def build(out):
    target = Path(out) / "harbor" / "fishing_boat.glb"
    target.parent.mkdir(parents=True, exist_ok=True)
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("fishing_boat_build")
    bpy.context.scene.collection.children.link(collection)
    materials = {name: paint(name, *spec) for name, spec in COLOURS.items()}

    hull, trim = build_hull()
    decks = build_decks(Part("fishing_boat_decks"))
    gear = Part("fishing_boat_gear")
    build_fittings(gear)
    engine = Part("fishing_boat_outboard")
    build_outboard(engine)

    # Cut the hull at the waterline so the bottom paint has a clean edge.
    bm = hull.bm
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.bisect_plane(
        bm,
        geom=bm.verts[:] + bm.edges[:] + bm.faces[:],
        plane_co=b(0.0, WATERLINE, 0.0),
        plane_no=(0.0, 0.0, 1.0),
    )
    top, bottom = hull.slot("topsides"), hull.slot("bottom")
    for f in bm.faces:
        if f.material_index in (top, bottom):
            f.material_index = bottom if f.calc_center_median().z < WATERLINE else top

    # Centre the length (outboard and bow roller included) on z = 0; the
    # keel stays on x = 0 and everything is kept inside the rubbing strakes.
    lo, hi = [1e9] * 3, [-1e9] * 3
    for part in (hull, trim, decks, gear, engine):
        for v in part.bm.verts:
            for i in range(3):
                lo[i], hi[i] = min(lo[i], v.co[i]), max(hi[i], v.co[i])
    shift = (0.0, -(lo[1] + hi[1]) / 2, -lo[2])
    assert abs(lo[0] + hi[0]) < 0.01, ("beam off centre", lo[0], hi[0])
    for part in (hull, trim, decks, gear, engine):
        for v in part.bm.verts:
            v.co.x += shift[0]
            v.co.y += shift[1]
            v.co.z += shift[2]
    print("fishing boat box (Bevy x, y, z):",
          [round(hi[0] - lo[0], 3), round(hi[2] - lo[2], 3), round(hi[1] - lo[1], 3)])

    objects, meshes = [], []
    for part in (hull, trim, decks, gear, engine):
        bm = part.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
        bm.normal_update()
        mesh = bpy.data.meshes.new(part.name)
        bm.to_mesh(mesh)
        bm.free()
        for name in part.slots:
            mesh.materials.append(materials[name])
        for poly in mesh.polygons:
            poly.use_smooth = part.smooth
        obj = bpy.data.objects.new(part.name, mesh)
        collection.objects.link(obj)
        objects.append(obj)
        meshes.append(mesh)

    for other in bpy.context.selected_objects:
        other.select_set(False)
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    keep = globals().get("KEEP")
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
        if not keep:
            for obj in objects:
                bpy.data.objects.remove(obj)
            for mesh in meshes:
                bpy.data.meshes.remove(mesh)
            for material in materials.values():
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
