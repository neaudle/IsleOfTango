# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The cannery gable: a steep board house, door on the gable end behind an
# arctic entry, a kitchen and living room, and a sleeping loft under the roof.
import bpy, math, sys
from mathutils import Vector, Matrix
exec(open(LIB).read())

sc = fresh_scene("house-gable")
root = coll("house-gable", sc.collection)
hidden = coll("house-gable-solids", root)
b = Builder()

W, D, T, H, RISE = 3.1, 3.3, 0.2, 3.0, 3.3      # half width, half depth, wall, eaves, gable rise
SLOPE = RISE / W
EW, ED, ET, EH0, EH1 = 1.25, 5.1, 0.15, 2.95, 2.72   # entry half width, front face y, wall, back/front height
DOOR = (0.55, 2.4)
solids = []

def box_solid(name, lo, hi):
    solids.append((name, Vector(lo), Vector(hi)))

# --- Main walls --------------------------------------------------------------
gable = [(0, 0), (2 * W, 0), (2 * W, H), (W, H + RISE), (0, H)]
win = lambda c, w, v0, v1: (c - w / 2, v0, c + w / 2, v1)
front = Wall((-W, -D, 0), (1, 0, 0), (0, -1, 0), gable,
             [(W - DOOR[0], 0, W + DOOR[0], DOOR[1]), win(1.0, 1.0, 1.0, 2.3), win(2 * W - 1.0, 1.0, 1.0, 2.3), win(W, 0.8, 3.65, 4.55)], T)
back = Wall((W, D, 0), (-1, 0, 0), (0, 1, 0), gable,
            [win(W + 1.4, 1.5, 1.2, 2.1), win(W, 0.8, 3.65, 4.55)], T)
side = [(0, 0), (2 * (D - T), 0), (2 * (D - T), H), (0, H)]
right = Wall((W, -(D - T), 0), (0, 1, 0), (1, 0, 0), side, [win(4.6, 1.0, 1.0, 2.3)], T)
left = Wall((-W, D - T, 0), (0, -1, 0), (-1, 0, 0), side, [win(3.6, 1.0, 1.0, 2.3), win(1.2, 1.0, 1.0, 2.3)], T)

for i, w in enumerate([front, back, right, left]):
    w.build(b, "Walls", "Paint", "Lining")
    w.clad(b, "Cladding", "Paint")
    for h in w.holes:
        if h[1] > 0.01:
            w.window(b, "Windows", h, bars=(1, 1) if h[2] - h[0] > 1.2 else (0, 1))
    for lo, hi in w.solids("wall", v_top=H):
        box_solid(f"Solid.Wall{i}", lo, hi)
    # Wainscot inside, below a rail.
    for (u0, v0, u1, v1), poly in w.cells():
        if v0 < 1.0:
            top = min(1.0, v1)
            w.slab(b, "Lining", (u0, v0), (u1, top), w.t, w.t + 0.012, "LiningLow")
    w.slab(b, "Lining", (0.0, 0.98), (w.outline[1][0], 1.04), w.t, w.t + 0.03, "Trim")

# Door jamb trim outside and in, with the paint worn off at tail height.
for w in (front,):
    u0, v0, u1, v1 = w.holes[0]
    for lo, hi in [((u0 - 0.1, 0), (u0, v1 + 0.1)), ((u1, 0), (u1 + 0.1, v1 + 0.1)), ((u0 - 0.1, v1), (u1 + 0.1, v1 + 0.12))]:
        w.slab(b, "Trim", lo, hi, w.t, w.t + 0.03, "Trim")
    for uu in (u0 - 0.1, u1 + 0.02):
        w.slab(b, "Trim", (uu, 0.55), (uu + 0.08, 1.15), w.t + 0.03, w.t + 0.034, "Wood")

# Corner boards and the rakes of the gables.
for x, y in [(-W, -D), (W, -D), (W, D), (-W, D)]:
    sx, sy = (1 if x > 0 else -1), (1 if y > 0 else -1)
    b.box("Trim", (x - (0.04 if sx > 0 else 0.0) if False else min(x, x + sx * 0.04), min(y, y - sy * 0.16), -0.05),
          (max(x, x + sx * 0.04), max(y, y - sy * 0.16), H), "Trim")
    b.box("Trim", (min(x, x - sx * 0.16), min(y, y + sy * 0.04), -0.05), (max(x, x - sx * 0.16), max(y, y + sy * 0.04), H), "Trim")
OV = (0.38, 0.42)
def rake(y0, y1):
    for s in (-1, 1):
        a = Vector((s * (W + OV[0]), 0, H - OV[0] * SLOPE))
        c = Vector((0, 0, H + RISE))
        n = (c - a).normalized()
        up = Vector((-n.z * s, 0, n.x * s)) if s < 0 else Vector((-n.z, 0, n.x))
        up = Vector((0, 0, 1)) - n * n.z
        up.normalize()
        for y in (y0, y1):
            p = [a + Vector((0, y, 0)), c + Vector((0, y, 0)), c + Vector((0, y, 0)) + up * 0.22, a + Vector((0, y, 0)) + up * 0.22]
            b.poly("Trim", p, "Trim")
            b.poly("Trim", list(reversed([q + Vector((0, 0.05 * (1 if y > 0 else -1), 0)) for q in p])), "Trim")

# --- Roof ----------------------------------------------------------------------
def roof_side(s, y0, y1, thick=0.1, rib=0.24):
    a = Vector((s * (W + OV[0]), 0, H - OV[0] * SLOPE)); c = Vector((0, 0, H + RISE + 0.02))
    n = Vector((s * RISE, 0, W)).normalized() * 1  # outward normal of this slope
    n = Vector((s * SLOPE, 0, 1)).normalized()
    quad = lambda off, ya, yb: [a + n * off + Vector((0, ya, 0)), a + n * off + Vector((0, yb, 0)), c + n * off + Vector((0, yb, 0)), c + n * off + Vector((0, ya, 0))]
    top = quad(thick, y0, y1); bot = quad(0, y0, y1)
    if s < 0:
        top = list(reversed(top))
    else:
        bot = list(reversed(bot))
    b.poly("Roof", top, "Tin"); b.poly("RoofUnder", bot, "LiningLow")
    b.poly("Roof", [bot[0], top[0], top[-1], bot[-1]] if False else [a + Vector((0, y0, 0)), a + Vector((0, y1, 0)), a + n * thick + Vector((0, y1, 0)), a + n * thick + Vector((0, y0, 0))], "Tin")
    y = y0 + rib / 2
    while y < y1:
        p0 = a + n * thick + Vector((0, y, 0)); p1 = c + n * thick + Vector((0, y, 0))
        d = (p1 - p0).normalized()
        rot = Matrix((d, Vector((0, 1, 0)), n)).transposed()
        b.xbox("Roof", (p0 + p1) / 2 + n * 0.015, ((p1 - p0).length / 2, 0.018, 0.015), "Tin", rot)
        y += rib
roof_side(-1, -D - OV[1], D + OV[1]); roof_side(1, -D - OV[1], D + OV[1])
b.xbox("Roof", (0, 0, H + RISE + 0.1), (0.16, D + OV[1] + 0.02, 0.05), "Tin")
rake(-D - OV[1], D + OV[1])
# Fascia along the eaves.
for s in (-1, 1):
    x = s * (W + OV[0]); z = H - OV[0] * SLOPE
    b.box("Trim", (min(x, x + s * 0.04), -D - OV[1], z - 0.2), (max(x, x + s * 0.04), D + OV[1], z + 0.08), "Trim")

# --- Floors, loft and skirt --------------------------------------------------
def boards(group, x0, x1, y0, y1, z, along="y", w=0.16):
    n = 0; p = x0 if along == "y" else y0
    end = x1 if along == "y" else y1
    while p < end - 1e-3:
        q = min(p + w, end)
        m = "Floor" if n % 3 else "Wood"
        if along == "y":
            b.box(group, (p + 0.0015, y0, z - 0.03), (q - 0.0015, y1, z), m, skip=("z-",))
        else:
            b.box(group, (x0, p + 0.0015, z - 0.03), (x1, q - 0.0015, z), m, skip=("z-",))
        p = q; n += 1
    b.box(group, (x0, y0, z - 0.2), (x1, y1, z - 0.028), "DarkWood")

boards("Floor", -W + T, W - T, -D + T, D - T, 0.0)
boards("Floor", -EW + ET, EW - ET, -ED + ET, -D, 0.0)
LOFT = (0.15, D - T, H)  # from y, to y, floor top
boards("Loft", -W + T, W - T, LOFT[0], LOFT[1], LOFT[2] + 0.02, along="x")
for x in (-2.0, -1.0, 0.0, 1.0, 2.0):
    b.box("Loft", (x - 0.06, LOFT[0], H - 0.26), (x + 0.06, LOFT[1], H - 0.18), "Joist")
b.box("Loft", (-W + T, LOFT[0] - 0.06, H - 0.3), (W - T, LOFT[0] + 0.06, H - 0.18), "Joist")
box_solid("Vault.Loft", (-W + T, LOFT[0], H - 0.3), (W - T, LOFT[1], H + 0.02))
# A rail along the loft's edge, open at the top of the stair.
RAIL_X = (-2.2, 2.1)
for x in [RAIL_X[0] + i * (RAIL_X[1] - RAIL_X[0]) / 8 for i in range(9)]:
    b.box("Loft", (x - 0.03, LOFT[0] + 0.0, H + 0.02), (x + 0.03, LOFT[0] + 0.06, H + 0.9), "Wood")
b.box("Loft", (RAIL_X[0] - 0.03, LOFT[0] - 0.01, H + 0.88), (RAIL_X[1] + 0.03, LOFT[0] + 0.07, H + 0.95), "Wood")
# Skirt of upright boards down to the ground.
for (x0, y0, x1, y1) in [(-W, -D, W, D), (-EW, -ED, EW, -D)]:
    b.box("Skirt", (x0 + 0.03, y0 + 0.03, -1.8), (x1 - 0.03, y1 - 0.03, -0.2), "Skirting", skip=("z+", "z-"))
    b.box("Skirt", (x0 - 0.03, y0 - 0.03, -0.22), (x1 + 0.03, y1 + 0.03, -0.02), "Trim", skip=("z-",))

# --- Arctic entry -----------------------------------------------------------
L = ED - D
top = lambda y: EH0 - (-D - y) / L * (EH0 - EH1)
ef = Wall((-EW, -ED, 0), (1, 0, 0), (0, -1, 0), [(0, 0), (2 * EW, 0), (2 * EW, EH1), (0, EH1)], [(EW - DOOR[0], 0, EW + DOOR[0], DOOR[1])], ET)
el = Wall((-EW, -D, 0), (0, -1, 0), (-1, 0, 0), [(0, 0), (L - ET, 0), (L - ET, top(-ED + ET)), (0, EH0)], [win(0.85, 0.6, 1.3, 2.1)], ET)
er = Wall((EW, -ED + ET, 0), (0, 1, 0), (1, 0, 0), [(0, 0), (L - ET, 0), (L - ET, EH0), (0, top(-ED + ET))], [], ET)
for i, w in enumerate([ef, el, er]):
    w.build(b, "Walls", "Paint", "Lining")
    w.clad(b, "Cladding", "Paint")
    for h in w.holes:
        if h[1] > 0.01:
            w.window(b, "Windows", h, bars=(0, 0))
    for lo, hi in w.solids("entry"):
        box_solid(f"Solid.Entry{i}", lo, hi)
u0, v0, u1, v1 = ef.holes[0]
for lo, hi in [((u0 - 0.1, 0), (u0, v1 + 0.1)), ((u1, 0), (u1 + 0.1, v1 + 0.1)), ((u0 - 0.1, v1), (u1 + 0.1, v1 + 0.14))]:
    ef.slab(b, "Trim", lo, hi, -0.04, 0.0, "Trim")
    ef.slab(b, "Trim", lo, hi, ef.t, ef.t + 0.03, "Trim")
for x, y in [(-EW, -ED), (EW, -ED)]:
    b.box("Trim", (x - 0.05, y - 0.05, -0.05), (x + 0.05, y + 0.12, EH1), "Trim")
# Its shed roof, falling to the front, and a drip hood over the door.
a0, a1 = Vector((0, -D + 0.02, EH0 + 0.04)), Vector((0, -ED - 0.3, EH1 - 0.03))
for yy in [-ED - 0.3 + i * 0.24 for i in range(int((ED + 0.3 - D) / 0.24) + 1)]:
    pass
b.poly("Roof", [Vector((-EW - 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a0.y, a0.z + 0.1)), Vector((-EW - 0.25, a0.y, a0.z + 0.1))], "Tin")
b.poly("RoofUnder", [Vector((-EW - 0.25, a0.y, a0.z)), Vector((EW + 0.25, a0.y, a0.z)), Vector((EW + 0.25, a1.y, a1.z)), Vector((-EW - 0.25, a1.y, a1.z))], "LiningLow")
for s in (-1, 1):
    x = s * (EW + 0.25)
    b.poly("Roof", [Vector((x, a1.y, a1.z)), Vector((x, a0.y, a0.z)), Vector((x, a0.y, a0.z + 0.1)), Vector((x, a1.y, a1.z + 0.1))][:: s], "Tin")
b.poly("Roof", [Vector((-EW - 0.25, a1.y, a1.z)), Vector((-EW - 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z))], "Trim")
d = (a0 - a1).normalized(); nn = Vector((0, -d.z, d.y)) * -1
for x in [-EW - 0.13 + i * 0.24 for i in range(12)]:
    if x > EW + 0.2:
        break
    c = Vector((x, 0, 0)) + (a0 + a1) / 2 + Vector((0, 0, 0.115))
    rot = Matrix((Vector((1, 0, 0)), d, Vector((0, -d.z, d.y)) if d.y > 0 else Vector((0, d.z, -d.y)))).transposed()
    b.xbox("Roof", c, (0.018, (a0 - a1).length / 2, 0.015), "Tin", Matrix((Vector((1, 0, 0)), d, d.cross(Vector((1, 0, 0))) * -1)).transposed())

# --- Door leaves (exported separately as house-door.glb) ----------------------
def door_leaf(bb, group):
    w, h, t = 2 * DOOR[0] - 0.02, DOOR[1] - 0.02, 0.05
    # Hinge at the origin, leaf along +X, outer face towards -Y.
    bb.box(group, (0, -t / 2, 0.01), (w, t / 2, h), "Door")
    for (x0, z0, x1, z1) in [(0.12, 0.15, w - 0.12, 0.95), (0.12, 1.15, w - 0.12, 1.55)]:
        bb.box(group, (x0, -t / 2 - 0.015, z0), (x1, -t / 2, z1), "Door")
    bb.box(group, (0.18, -t / 2 - 0.016, 1.68), (w - 0.18, -t / 2 - 0.005, 2.2), "Glass")
    for x in (w - 0.12,):
        bb.cyl(group, (x, -t / 2, 1.05), (0, -1, 0), 0.035, 0.07, "Steel", n=10)
        bb.cyl(group, (x, t / 2, 1.05), (0, 1, 0), 0.035, 0.07, "Steel", n=10)
    for z in (0.3, h - 0.3):
        bb.box(group, (-0.02, -t / 2 - 0.01, z - 0.08), (0.05, t / 2 + 0.01, z + 0.08), "Iron")

doors = coll("house-door", root)
db = Builder(); door_leaf(db, "DoorLeaf"); leaf = db.finish(doors)["DoorLeaf"]
hinges = [("Door.Outer", (-DOOR[0] + 0.01, -ED + ET / 2, 0)), ("Door.Inner", (-DOOR[0] + 0.01, -D + T / 2, 0))]

# --- Furniture ------------------------------------------------------------------
IW = W - T; ID = D - T
# Cookstove with its flue up through the loft and the roof.
SX, SY = 1.35, 2.62
b.box("Stove", (SX - 0.45, SY - 0.33, 0.12), (SX + 0.45, SY + 0.33, 0.85), "Iron")
b.box("Stove", (SX - 0.4, SY - 0.345, 0.2), (SX + 0.05, SY - 0.33, 0.7), "Enamel")
b.box("Stove", (SX + 0.1, SY - 0.345, 0.45), (SX + 0.4, SY - 0.33, 0.7), "Enamel")
b.box("Stove", (SX - 0.48, SY - 0.36, 0.85), (SX + 0.48, SY + 0.36, 0.9), "Iron")
b.box("Stove", (SX - 0.45, SY + 0.2, 0.9), (SX + 0.45, SY + 0.36, 1.35), "Iron")
for dx in (-0.4, 0.4):
    for dy in (-0.28, 0.28):
        b.box("Stove", (SX + dx - 0.04, SY + dy - 0.04, 0), (SX + dx + 0.04, SY + dy + 0.04, 0.13), "Iron")
for dx in (-0.22, 0.18):
    b.cyl("Stove", (SX + dx, SY - 0.05, 0.9), (0, 0, 1), 0.13, 0.01, "Steel", n=16)
b.cyl("Stove", (SX - 0.22, SY - 0.05, 0.91), (0, 0, 1), 0.11, 0.16, "Pot", n=14, r2=0.1)
b.cyl("Stove", (SX + 0.18, SY - 0.05, 0.91), (0, 0, 1), 0.09, 0.11, "Enamel", n=14, r2=0.06)
b.box("Stove", (SX - 0.5, SY - 0.42, 0.55), (SX + 0.5, SY - 0.4, 0.58), "Steel")
b.cyl("Stove", (SX + 0.25, SY + 0.28, 1.35), (0, 0, 1), 0.085, 5.8 - 1.35, "Iron", n=12)
b.cyl("Stove", (SX + 0.25, SY + 0.28, 5.75), (0, 0, 1), 0.15, 0.07, "Iron", n=12)
box_solid("Solid.Stove", (SX - 0.5, SY - 0.4, 0), (SX + 0.5, SY + 0.4, 1.35))
# A wood box and a rag rug in front of the stove.
b.box("Stove", (SX + 0.62, SY - 0.2, 0), (SX + 1.1, SY + 0.35, 0.45), "DarkWood")
for i in range(5):
    b.cyl("Stove", (SX + 0.66, SY - 0.15 + i * 0.1, 0.5), (1, 0, 0), 0.045, 0.4, "Wood", n=7)
box_solid("Solid.Woodbox", (SX + 0.62, SY - 0.2, 0), (SX + 1.1, SY + 0.35, 0.55))

# Counter and sink along the back wall, under the wide kitchen window.
CX0, CX1, CY = -IW, -0.3, ID - 0.62
b.box("Kitchen", (CX0, CY, 0.0), (CX1, ID, 0.1), "DarkWood")
b.box("Kitchen", (CX0, CY + 0.04, 0.1), (CX1, ID, 1.0), "Wood")
b.box("Kitchen", (CX0 - 0.0, CY - 0.03, 1.0), (CX1 + 0.03, ID, 1.05), "Counter")
for i, x in enumerate([CX0 + 0.05 + k * 0.62 for k in range(4)]):
    if x + 0.56 > CX1:
        break
    b.box("Kitchen", (x, CY + 0.02, 0.15), (x + 0.56, CY + 0.04, 0.95), "Trim" if i % 2 else "Door")
    b.box("Kitchen", (x + 0.44, CY - 0.0, 0.8), (x + 0.5, CY + 0.02, 0.86), "Steel")
SINK = -1.4
b.box("Kitchen", (SINK - 0.35, CY + 0.08, 0.86), (SINK + 0.35, ID - 0.08, 1.052), "Steel")
b.cyl("Kitchen", (SINK, ID - 0.05, 1.05), (0, 0, 1), 0.02, 0.32, "Steel", n=8)
b.cyl("Kitchen", (SINK, ID - 0.05, 1.37), (0, -1, 0), 0.018, 0.2, "Steel", n=8)
# Sill things: jars and a plant.
for i, x in enumerate([-2.05, -1.9, -0.85, -0.72]):
    b.cyl("Kitchen", (x, ID + 0.05, 1.2), (0, 0, 1), 0.05, 0.1 + 0.03 * (i % 2), ["Enamel", "Glass", "Pot", "Enamel"][i], n=10)
b.cyl("Kitchen", (-0.95, ID + 0.06, 1.2), (0, 0, 1), 0.06, 0.09, "Pot", n=10)
b.cyl("Kitchen", (-0.95, ID + 0.06, 1.29), (0, 0, 1), 0.08, 0.12, "Plant", n=8, r2=0.02)
box_solid("Solid.Counter", (CX0, CY - 0.03, 0), (CX1 + 0.03, ID, 1.05))
# Open shelves on the left wall above the counter's end.
for z in (1.45, 1.85):
    b.box("Kitchen", (-IW, 1.9, z), (-IW + 0.28, ID - 0.65, z + 0.03), "Wood")
    for k in range(4):
        y = 2.0 + k * 0.17
        b.cyl("Kitchen", (-IW + 0.14, y, z + 0.03), (0, 0, 1), 0.06, 0.12 + 0.04 * ((k + int(z * 10)) % 2), ["Enamel", "Pot", "Counter", "RugB"][k], n=10)

# A rubber mat inside the door.
def rug(x0, y0, x1, y1, m, border):
    b.box("Rugs", (x0, y0, 0.0), (x1, y1, 0.012), border, skip=("z-",))
    b.box("Rugs", (x0 + 0.12, y0 + 0.12, 0.012), (x1 - 0.12, y1 - 0.12, 0.016), m, skip=("z-",))
rug(-0.45, -5.0 + 0.1, 0.45, -3.4, "Mat", "Rubber")

# The stair to the loft: steep treads along the right wall.
ST = (2.25, IW, -2.4, LOFT[0])
n = 12
for i in range(n):
    y = ST[2] + (ST[3] - ST[2]) * (i + 0.5) / n
    z = H * (i + 1) / n
    b.box("Stair", (ST[0] + 0.05, y - 0.11, z - 0.04), (ST[1] - 0.02, y + 0.09, z), "Wood")
a = Vector((ST[0], ST[2], 0)); c = Vector((ST[0], ST[3], H + 0.05))
d = (c - a).normalized(); rot = Matrix((Vector((1, 0, 0)), d, Vector((1, 0, 0)).cross(d))).transposed()
for sx in (ST[0] + 0.03, ST[1] - 0.03):
    b.xbox("Stair", (a + c) / 2 + Vector((sx - ST[0], 0, 0)), (0.03, (c - a).length / 2, 0.12), "DarkWood", rot)
box_solid("Solid.Stair", (ST[0], ST[2], 0), (ST[1], ST[3], 1.2))
box_solid("Vault.Stair", (ST[0], ST[2] + 0.9, 1.2), (ST[1], ST[3], H))

# Coats on pegs, boots and a bench in the entry.
EIW = EW - ET
b.box("Entry", (-EIW, -ED + ET + 0.35, 0.46), (-EIW + 0.4, -D - 0.1, 0.52), "Wood")
for y in (-ED + ET + 0.45, -D - 0.2):
    b.box("Entry", (-EIW + 0.05, y - 0.03, 0), (-EIW + 0.35, y + 0.03, 0.46), "DarkWood")
box_solid("Solid.EntryBench", (-EIW, -ED + ET + 0.35, 0), (-EIW + 0.4, -D - 0.1, 0.52))
b.box("Entry", (EIW - 0.04, -ED + ET + 0.2, 1.75), (EIW, -D - 0.1, 1.85), "Wood")
for i, (y, m) in enumerate([(-4.55, "Coat"), (-4.05, "CoatB"), (-3.65, "Canvas")]):
    b.cyl("Entry", (EIW - 0.06, y, 1.8), (-1, 0, 0), 0.015, 0.08, "Steel", n=6)
    b.xbox("Entry", (EIW - 0.16, y, 1.35), (0.1, 0.19, 0.42), m, Matrix.Rotation(0.06 * (i - 1), 3, "Z"))
    b.xbox("Entry", (EIW - 0.14, y, 1.7), (0.08, 0.12, 0.08), m)
for y in (-4.3, -4.12, -3.75, -3.57):
    b.box("Entry", (EIW - 0.35, y - 0.06, 0), (EIW - 0.05, y + 0.06, 0.1), "Rubber")
    b.box("Entry", (EIW - 0.12, y - 0.06, 0.1), (EIW - 0.03, y + 0.06, 0.38), "Rubber")
b.cyl("Entry", (-EIW + 0.2, -D - 0.35, 0), (0, 0, 1), 0.12, 0.4, "Galv", n=12)
b.cyl("Entry", (-EIW + 0.2, -D - 0.35, 0.4), (0, 0, 1), 0.015, 0.5, "DarkWood", n=6)
box_solid("Solid.Coats", (EIW - 0.4, -ED + ET + 0.2, 0), (EIW, -D - 0.1, 0.4))

# Ceiling lamp over the table, and the flue light of the stove.
b.cyl("Lamps", (-1.5, 0.8, 2.85), (0, 0, -1), 0.012, 0.6, "Iron", n=6, caps=False)
b.cyl("Lamps", (-1.5, 0.8, 2.25), (0, 0, -1), 0.06, 0.2, "Lamp", n=14, r2=0.24)

# --- Lived-in clutter ---------------------------------------------------------
# Curtains either side of each main window, on the inside.
for w in [front, back, right, left]:
    for h in w.holes:
        if h[1] < 0.01 or h[3] > H:
            continue
        u0, v0, u1, v1 = h
        w.slab(b, "Clutter", (u0 - 0.2, v1 + 0.12), (u1 + 0.2, v1 + 0.16), w.t + 0.06, w.t + 0.09, "Iron")
        for a, c in [(u0 - 0.22, u0 + 0.06), (u1 - 0.06, u1 + 0.22)]:
            w.slab(b, "Clutter", (a, v0 - 0.15), (c, v1 + 0.12), w.t + 0.07, w.t + 0.11, "Quilt" if w is back else "Cushion")
# Pans hung on a rail over the stove, a towel on its bar.
b.box("Clutter", (SX - 0.5, ID - 0.06, 1.7), (SX + 0.2, ID - 0.02, 1.73), "Iron")
for k, x in enumerate((SX - 0.4, SX - 0.15, SX + 0.08)):
    b.cyl("Clutter", (x, ID - 0.12, 1.32 - 0.04 * k), (0, 1, 0), 0.11 - 0.015 * k, 0.03, "Iron", n=12)
    b.box("Clutter", (x - 0.015, ID - 0.11, 1.4 - 0.04 * k), (x + 0.015, ID - 0.09, 1.7), "Iron")
b.box("Clutter", (SX - 0.25, SY - 0.43, 0.32), (SX + 0.05, SY - 0.41, 0.58), "QuiltB")
# A dish rack by the sink.
for k in range(4):
    b.xbox("Clutter", (-1.85 + k * 0.05, CY + 0.3, 1.16), (0.01, 0.1, 0.1), "Enamel")

objs = b.finish(root)

# --- Markers for the game --------------------------------------------------------
for k in range(8):
    z0 = H + 0.02 + k * 0.42
    if z0 > H + RISE:
        break
    hx = W + OV[0] - max(z0 - (H - OV[0] * SLOPE), 0) / SLOPE
    box_solid(f"Vault.Roof{k}", (-hx, -D - OV[1], z0), (hx, D + OV[1], min(z0 + 0.42, H + RISE + 0.15)))
box_solid("Vault.EntryRoof", (-EW - 0.25, -ED - 0.3, EH1), (EW + 0.25, -D, EH0 + 0.15))
box_solid("Floor.Main", (-W, -D, -0.2), (W, D, 0.0))
box_solid("Floor.Entry", (-EW, -ED, -0.2), (EW, -D, 0.0))
for name, lo, hi in solids:
    solid(hidden, name, lo, hi)
marks = coll("house-gable-marks", root)
for name, loc in hinges:
    empty(marks, name, loc, 0.0, 0.4)
empty(marks, "Flue", (SX + 0.25, SY + 0.28, 5.85), 0.0, 0.3)
# Where residents go indoors: which way they face is the empty's +Y.
for name, loc, rz in [
    ("Stand.Stove", (SX, SY - 0.9, 0), 0.0),
    ("Stand.Sink", (SINK, CY - 0.5, 0), 0.0),
    ("Stand.Coats", (0.2, -4.2, 0), -math.pi / 2),
]:
    empty(marks, name, loc, rz, 0.35)
# The furniture and things that differ from house to house, each from its own file
# (props.py): where each goes and which way it faces, and which of them it can be.
# "none" leaves the spot empty.
LZ = H + 0.02
SLOTS = [
    ("Table", (-1.5, 0.475, 0), 0.0),
    ("Bench", (-1.5, -0.325, 0), 0.0),
    ("Bench", (-1.5, 1.275, 0), math.pi),
    ("Sofa|Settle", (-1.91, -2.655, 0), math.pi),
    ("Lampstand|RoundLamp", (-0.65, -ID + 0.25, 0), math.pi),
    ("SewingBox|Wool|none", (-2.35, -1.95, 0), math.pi),
    ("RagRug|BraidedRug", (-0.45, -1.3, 0), 0.0),
    ("Dresser", (IW - 0.275, 1.1, 0), -math.pi / 2),
    ("Radio|none", (IW - 0.3, 1.375, 1.1), -math.pi / 2),
    ("LowBed", (0.0, 2.025, LZ), 0.0),
    ("Trunk|none", (0.0, 0.625, LZ), 0.0),
    ("Nightstand", (1.275, ID - 0.25, LZ), 0.0),
    ("Plant|Wool|none", (0.9, -ID + 0.3, 0), 0.0),
    ("Books|none", (1.9, -2.75, 0), 0.0),
    ("Clock", (1.05, -ID, 2.6), math.pi),
    ("Photos|none", (-IW, -2.0, 1.65), math.pi / 2),
    ("Calendar|none", (0.7, ID, 1.65), 0.0),
    ("Kettle|none", (-0.75, CY + 0.3, 1.05), 0.0),
]
for slot, loc, rz in SLOTS:
    empty(marks, "Prop." + slot, loc, rz, 0.3, "SINGLE_ARROW")
# Window panes: the empty sits in the glass, +Y out of the house, scaled to the glass.
for w in [front, back, right, left, el]:
    for k, h in enumerate(w.holes):
        if h[1] < 0.01:
            continue
        u0, v0, u1, v1 = h
        c = w.at((u0 + u1) / 2, (v0 + v1) / 2, 0.11)
        ang = math.atan2(w.n.y, w.n.x) - math.pi / 2
        e = empty(marks, f"Pane.{len([o for o in marks.objects if o.name.startswith('Pane')])}", c, ang, 0.5, "CUBE")
        e.scale = ((u1 - u0) / 2, 0.02, (v1 - v0) / 2)

# Preview the doors in place (not exported with the house).
preview = coll("house-gable-preview", root)
for name, loc in hinges:
    inst = bpy.data.objects.new(name + ".preview", leaf.data)
    inst.location = loc
    preview.objects.link(inst)
leaf.hide_viewport = True; leaf.hide_render = True
# And the first of each slot's furniture, if props.py has been run.
for k, (slot, loc, rz) in enumerate(SLOTS):
    preview_prop(preview, f"Prop{k}", slot, loc, rz)

print("built", len(objs), "groups", len(solids), "solids", sum(len(o.data.polygons) for o in objs.values()), "faces")
