"""Original Reach Relay Yard generator housing for Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-relay-yard-generator.py -- \
        crates/sim_preview/assets/models/tango/infrastructure/relay_yard_generator.glb

The island grid's one diesel set, the "Relay Yard Generator" in
sim_core::power. It is a skid-mounted, weathered ochre enamel housing on a
concrete plinth: a louvred intake grille on the front, two padlocked service
doors with a chalked running-hours tally, a round fan guard on the radiator
end, a muffler and soot-blackened exhaust stack with a rain flap, two armoured
feeder conduits (café and Workshop) dropping into the plinth, and storm wires
from the roof lugs to plinth anchors against the Aleutian wind. Wear shows as
a sun-bleached roof band, rust runs under the grille and seams, primer chips,
and oil and soot stains on the concrete.

The housing matches the footprint the Preview drew in blocks
(crates/sim_preview/src/power.rs): plinth 10 x 6 m, housing 7 m wide and
4.2 m deep up to 3.9 m, the stack at x = -3, z = +0.5 rising to 6.9 m, and the
grille centred at x = +1.1 on the front face.

Pilot lamp mount: the live pilot lamp stays a separate unlit entity
(lights.rs Glow::GeneratorPilot) at (-1.65, 3.35, 2.2) from the origin, about
0.85 x 0.75 x 0.85 m. This model leaves that volume empty and frames it with a
backing plate, a rain hood, side cheeks and a gusseted shelf, so the lamp
reads as a fitting on the housing when it is lit and as an empty socket when
the supply is out.

Units are metres. Built in Blender's Z-up frame with the front (grille, doors
and pilot lamp) facing -Y; the glTF exporter turns that into +Y up and the
front facing +Z. The origin is on the ground at the centre of the plinth.
Overall 10.0 x 6.9 x 6.0 m (width x height x depth, Bevy axes).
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
# crates/sim_preview/src/tango_models.rs). The enamel keeps the ochre the
# Preview's placeholder block used, so the yard still reads the same.
PAINTS = {
    "enamel": ("Ochre housing enamel", 0x9a672f, 0.8, 0.0),
    "enamel_sun": ("Sun-bleached roof band", 0xb98f55, 0.88, 0.0),
    "door": ("Repainted service doors", 0x8c5f2c, 0.75, 0.0),
    "steel": ("Grey-blue steel", 0x34434a, 0.6, 0.0),
    "louvre": ("Dark grille louvres", 0x22292c, 0.7, 0.0),
    "rust": ("Rust bloom", 0x6a3820, 0.95, 0.0),
    "primer": ("Primer chips", 0x80847c, 0.9, 0.0),
    "soot": ("Exhaust soot", 0x1b1b1a, 0.95, 0.0),
    "galv": ("Weathered galvanised wire and conduit", 0x8a918d, 0.55, 0.0),
    "concrete": ("Oil-stained concrete plinth", 0x797e7a, 0.95, 0.0),
    "oil": ("Oil stain", 0x45433e, 0.6, 0.0),
    "brass": ("Rubbed brass", 0xb28b40, 0.45, 0.0),
    "cream": ("Cream enamel tags", 0xe0d0a2, 0.6, 0.0),
    "green": ("Workshop feeder tag", 0x4f7a55, 0.7, 0.0),
    "chalk": ("Chalk tally", 0xe4e0d2, 0.95, 0.0),
    "red": ("Fuel cap and extinguisher red", 0xa3302a, 0.6, 0.0),
    "wood": ("Weathered step timber", 0x7d6446, 0.9, 0.0),
    "lens": ("Unlit pilot socket", 0x2c3a33, 0.4, 0.0),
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




# Housing extents (Blender frame: front is -Y, up is Z).
HX, HY = 3.5, 2.1          # half width, half depth
Z_SKID, Z_BODY, Z_TOP = 0.6, 0.85, 3.9
FRONT = -HY
# The live pilot lamp's centre and size from power.rs, in this frame.
PILOT = Vector((-1.65, -2.2, 3.35))
PILOT_SIZE = Vector((0.85, 0.85, 0.75))


def build(b):
    # --- Concrete plinth with a chamfered top edge, oil and soot stains.
    b.box((0, 0, 0.3), (10.0, 6.0, 0.6), "concrete", bevel=0.05)
    b.box((-1.9, -2.55, 0.601), (1.6, 0.7, 0.004), "oil")      # where the doors are worked
    b.box((1.6, -2.45, 0.601), (0.9, 0.45, 0.004), "oil")
    b.box((-3.0, -0.2, 0.601), (1.3, 1.5, 0.004), "soot")     # soot fall under the stack
    b.box((4.955, -1.8, 0.35), (0.08, 0.5, 0.25), "oil")        # broken corner on the +X edge
    # Plinth anchors for the storm wires, two each end.
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.box((sx * 4.55, sy * 1.9, 0.66), (0.3, 0.3, 0.12), "steel")
            b.cyl((sx * 4.55, sy * 1.9, 0.76), 0.06, 0.08, "rust", axis="Y", segs=8)

    # --- Steel skid, rusting along the bottom flange.
    b.box((0, 0, (Z_SKID + Z_BODY) / 2), (7.4, 4.5, Z_BODY - Z_SKID), "steel", bevel=0.02)
    b.box((0, -2.252, 0.64), (7.4, 0.004, 0.06), "rust")
    b.box((0, 2.252, 0.64), (7.4, 0.004, 0.06), "rust")
    for x in (-3.2, 0, 3.2):  # forklift pockets
        b.box((x, -2.256, 0.73), (0.5, 0.01, 0.14), "louvre")

    # --- Housing: enamel body, sun-bleached roof band and a cap with eaves.
    b.box((0, 0, (Z_BODY + Z_TOP) / 2), (2 * HX, 2 * HY, Z_TOP - Z_BODY), "enamel", bevel=0.03)
    for y in (FRONT - 0.003, HY + 0.003):
        b.box((0, y, 3.62), (2 * HX - 0.06, 0.004, 0.5), "enamel_sun")
    for x in (-HX - 0.003, HX + 0.003):
        b.box((x, 0, 3.62), (0.004, 2 * HY - 0.06, 0.5), "enamel_sun")
    b.box((0, 0, Z_TOP + 0.06), (7.3, 4.5, 0.12), "enamel_sun", bevel=0.02)
    b.box((0, 0, Z_TOP + 0.15), (6.6, 3.6, 0.08), "enamel", bevel=0.02)  # raised roof panel
    b.box((0, FRONT - 0.2, Z_TOP + 0.004), (7.3, 0.12, 0.01), "rust")      # drip edge
    # Lifting lugs on the roof corners, each the top of a storm wire.
    lugs = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            at = Vector((sx * 3.4, sy * 1.9, Z_TOP + 0.26))
            b.box(at, (0.08, 0.22, 0.2), "steel")
            lugs.append(at)
            # Wire down and outward to the plinth anchor at the same end.
            b.tube([at + Vector((sx * 0.05, 0, 0)), Vector((sx * 4.55, sy * 1.9, 0.78))],
                   0.025, "galv", segs=6)
            # Turnbuckle near the anchor.
            t = 0.88
            mid = at.lerp(Vector((sx * 4.55, sy * 1.9, 0.78)), t)
            b.box(mid, (0.09, 0.09, 0.09), "rust")

    # Vertical panel seams with rust weeping from the screws.
    for x in (-2.0, -0.5, 3.1):
        b.box((x, FRONT - 0.006, 2.35), (0.04, 0.006, 3.0), "steel")
    b.box((-0.5, FRONT - 0.009, 1.2), (0.03, 0.004, 0.5), "rust")
    for y in (-0.7, 0.7):
        b.box((-HX - 0.006, y, 2.35), (0.006, 0.04, 3.0), "steel")
        b.box((HX + 0.006, y * 1.4, 2.35), (0.006, 0.04, 3.0), "steel")
    for x in (-1.75, 0.0, 1.75):
        b.box((x, HY + 0.006, 2.35), (0.04, 0.006, 3.0), "steel")

    # --- Intake grille: recessed frame and angled louvres, x -0.75 .. 2.95.
    gx, gw = 1.1, 3.7
    b.box((gx, FRONT - 0.03, 2.22), (gw + 0.16, 0.06, 2.1), "steel", bevel=0.01)
    b.box((gx, FRONT - 0.035, 2.22), (gw - 0.04, 0.06, 1.9), "louvre")
    tilt = Matrix.Rotation(math.radians(-38), 3, "X")
    for row in range(9):
        z = 1.38 + row * 0.205
        b.box((gx, FRONT - 0.1, z), (gw - 0.06, 0.22, 0.04), "steel", rot=tilt)
    for x in (gx - 0.62, gx + 0.62):  # louvre stiffeners
        b.box((x, FRONT - 0.17, 2.22), (0.05, 0.05, 1.9), "steel")
    # Rust runs under the grille where rain drives through it.
    for x, h in ((-0.4, 0.3), (0.5, 0.18), (1.3, 0.34), (2.1, 0.22), (2.7, 0.4)):
        b.box((x, FRONT - 0.006, 1.17 - h / 2), (0.05, 0.004, h), "rust")
    b.box((gx, FRONT - 0.006, 1.16), (gw, 0.004, 0.03), "rust")

    # --- Two service doors under the pilot lamp, x -3.3 .. -0.85.
    for i, x in enumerate((-2.7, -1.45)):
        b.box((x, FRONT - 0.02, 1.92), (1.18, 0.03, 1.9), "door", bevel=0.01)
        hinge_x = x - 0.56 if i == 0 else x + 0.56
        for z in (1.2, 2.65):
            b.cyl((hinge_x, FRONT - 0.04, z), 0.03, 0.18, "steel", segs=8)
        # Vent slots in the lower door.
        for k in range(3):
            b.box((x, FRONT - 0.04, 1.2 + k * 0.1), (0.7, 0.01, 0.035), "louvre")
        b.box((x, FRONT - 0.037, 2.55), (0.9, 0.004, 0.02), "rust")  # weep from the top rail
    # Handles, hasp and padlock where the doors meet.
    b.box((-2.06, FRONT - 0.07, 2.0), (0.05, 0.06, 0.32), "steel")
    b.box((-2.09, FRONT - 0.06, 1.75), (0.1, 0.02, 0.06), "steel")
    b.box((-2.06, FRONT - 0.11, 1.66), (0.1, 0.05, 0.12), "brass", bevel=0.01)
    b.box((-2.09, FRONT - 0.04, 2.0), (0.12, 0.012, 0.6), "primer")  # paint worn by hands
    # Brass rating plate and a chalked running-hours tally on the left door.
    b.box((-2.75, FRONT - 0.04, 2.55), (0.42, 0.01, 0.24), "brass")
    b.box((-2.75, FRONT - 0.046, 2.58), (0.32, 0.004, 0.02), "louvre")
    b.box((-2.75, FRONT - 0.046, 2.52), (0.26, 0.004, 0.02), "louvre")
    for row in range(3):
        count = (5, 5, 3)[row]
        for k in range(count):
            if k < 4:
                b.box((-3.05 + k * 0.07 + row * 0.38, FRONT - 0.04, 2.15),
                      (0.015, 0.004, 0.18), "chalk")
            else:
                b.box((-2.945 + row * 0.38, FRONT - 0.04, 2.15), (0.3, 0.004, 0.015), "chalk",
                      rot=Matrix.Rotation(math.radians(35), 3, "Y"))
    b.box((-1.3, FRONT - 0.04, 1.02), (0.4, 0.004, 0.05), "primer")
    # Timber step in front of the doors, worn pale on top.
    b.box((-2.07, -2.55, 0.72), (1.4, 0.5, 0.24), "wood", bevel=0.02)
    b.box((-2.07, -2.55, 0.845), (1.3, 0.4, 0.01), "primer")

    # --- Pilot lamp mount. The lamp volume itself stays empty.
    lx, ly, lz = PILOT
    w, d, h = PILOT_SIZE
    plate_y = FRONT - 0.025
    b.box((lx, plate_y, lz), (w + 0.3, 0.05, h + 0.3), "steel", bevel=0.01)
    b.cyl((lx, plate_y - 0.03, lz), 0.22, 0.02, "lens", axis="Y", segs=16)
    front = ly - d / 2  # the lamp's outer face
    depth = FRONT - front + 0.12
    # Rain hood above, cheeks either side of the upper half, shelf below.
    b.box((lx, FRONT - depth / 2, lz + h / 2 + 0.05), (w + 0.3, depth, 0.05), "steel")
    b.box((lx, front - 0.1, lz + h / 2 + 0.0), (w + 0.3, 0.03, 0.1), "steel")
    for sx in (-1, 1):
        b.box((lx + sx * (w / 2 + 0.12), FRONT - depth / 2, lz + h / 4),
              (0.04, depth, h / 2 + 0.1), "steel")
    b.box((lx, FRONT - depth / 2, lz - h / 2 - 0.04), (w + 0.2, depth, 0.05), "steel")
    for sx in (-1, 1):
        gus = Matrix.Rotation(math.radians(45), 3, "X")
        b.box((lx + sx * 0.3, FRONT - 0.2, lz - h / 2 - 0.2), (0.04, 0.05, 0.4), "steel", rot=gus)
    b.box((lx, FRONT - depth / 2 + 0.02, lz + h / 2 + 0.03), (w + 0.2, depth, 0.008), "rust")
    # Conduit from the lamp mount to a junction box over the left door,
    # kept clear of the grille frame on the other side.
    jx = lx - w / 2 - 0.4
    b.tube([(lx - w / 2 - 0.28, FRONT - 0.06, lz + 0.1),
            (jx, FRONT - 0.06, lz + 0.1),
            (jx, FRONT - 0.06, 3.05)], 0.035, "galv", segs=6)
    b.box((jx, FRONT - 0.08, 3.0), (0.26, 0.1, 0.2), "steel")

    # --- Radiator end (+X): round fan guard on a louvred panel.
    fz = 2.35
    b.box((HX + 0.03, 0, fz), (0.06, 3.4, 2.7), "louvre")
    b.cyl((HX + 0.06, 0, fz), 1.25, 0.06, "steel", axis="X", segs=24)
    b.cyl((HX + 0.075, 0, fz), 1.15, 0.06, "louvre", axis="X", segs=24)
    for r in (0.35, 0.7, 1.05):
        ring = []
        for k in range(25):
            a = 2 * math.pi * k / 24
            ring.append((HX + 0.12, r * math.cos(a), fz + r * math.sin(a)))
        b.tube(ring, 0.018, "steel", segs=4)
    for k in range(4):
        rot = Matrix.Rotation(math.radians(45 * k), 3, "X")
        b.box((HX + 0.12, 0, fz), (0.03, 2.3, 0.04), "steel", rot=rot)
    b.cyl((HX + 0.13, 0, fz), 0.16, 0.05, "steel", axis="X", segs=12)
    b.box((HX + 0.006, 0.6, 1.05), (0.004, 0.5, 0.4), "rust")
    b.box((HX + 0.006, -1.3, 3.5), (0.004, 0.25, 0.12), "primer")

    # --- Exhaust end (-X): stack through the roof, muffler, rain flap, soot.
    sx_, sy_ = -3.0, -0.5
    b.cyl((sx_, sy_, Z_TOP + 0.75), 0.4, 1.1, "steel", segs=14)              # muffler drum
    b.cyl((sx_, sy_, Z_TOP + 0.75), 0.415, 0.06, "rust", segs=14)            # clamp band
    b.cyl((sx_, sy_, 5.8), 0.2, 1.3, "rust", segs=12)
    b.cyl((sx_, sy_, 6.5), 0.205, 0.4, "soot", segs=12)
    b.cyl((sx_, sy_, 5.3), 0.24, 0.05, "steel", segs=12)                    # pipe collar
    flap = Matrix.Rotation(math.radians(-24), 3, "X")
    b.cyl((sx_, sy_ + 0.05, 6.78), 0.24, 0.03, "soot", segs=12, rot=flap)    # rain flap, ajar
    b.box((sx_, sy_ + 0.22, 6.75), (0.08, 0.06, 0.06), "steel")              # flap hinge
    b.box((-2.6, FRONT + 0.6, Z_TOP + 0.121), (1.1, 1.2, 0.004), "soot")    # soot on the roof
    # Stay bars from the muffler to the roof.
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.4
        top = Vector((sx_ + 0.2 * math.cos(a), sy_ + 0.2 * math.sin(a), 5.6))
        foot = Vector((sx_ + 0.9 * math.cos(a), sy_ + 0.9 * math.sin(a), Z_TOP + 0.13))
        b.tube([top, foot], 0.022, "steel", segs=5)

    # --- Feeder conduits on the -X end: café (cream tag) and Workshop (green).
    for y, tag in ((-1.2, "cream"), (-0.6, "green")):
        b.box((-HX - 0.12, y, 1.6), (0.24, 0.42, 0.5), "steel", bevel=0.01)
        # Straight drop past the skid into a sleeve in the plinth.
        b.tube([(-HX - 0.12, y, 1.35), (-HX - 0.12, y, 0.6)], 0.07, "galv", segs=8)
        b.cyl((-HX - 0.12, y, 0.63), 0.11, 0.06, "rust", segs=8)
        b.box((-HX - 0.25, y, 1.6), (0.004, 0.24, 0.1), tag)
    # Fire extinguisher in a bracket by the feeder boxes.
    b.cyl((-HX - 0.15, 0.6, 1.5), 0.12, 0.6, "red", segs=10)
    b.cyl((-HX - 0.15, 0.6, 1.85), 0.04, 0.1, "louvre", segs=6)
    b.box((-HX - 0.03, 0.6, 1.5), (0.04, 0.3, 0.08), "steel")

    # --- Back (+Y): day-tank fill cap, fuel gauge and a drip under it.
    b.box((2.2, HY + 0.12, 1.6), (0.6, 0.24, 0.5), "steel", bevel=0.01)
    b.cyl((2.2, HY + 0.3, 1.7), 0.1, 0.14, "red", axis="Y", segs=10)
    b.cyl((1.6, HY + 0.02, 2.1), 0.13, 0.03, "brass", axis="Y", segs=12)
    b.cyl((1.6, HY + 0.035, 2.1), 0.1, 0.01, "cream", axis="Y", segs=12)
    b.box((2.2, HY + 0.006, 1.15), (0.08, 0.004, 0.4), "oil")
    b.box((2.2, 2.55, 0.601), (0.9, 0.6, 0.004), "oil")
    b.box((-1.0, HY + 0.006, 3.0), (0.3, 0.004, 0.1), "primer")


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
        mat = bpy.data.materials.new(f"Relay generator {label.lower()}")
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
    return bpy.data.objects.new(name, mesh)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    out = Path(argv[0])
    # Run with --factory-startup: the default objects are cleared from a
    # throwaway session, never from someone's open file.
    scene = bpy.context.scene
    for o in list(scene.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    obj = make_object("relay_yard_generator")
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
