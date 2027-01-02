# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The village store: two storeys of painted boards, gable to the street. The shop
# is downstairs behind a glazed front under a striped awning, with a back room behind
# it and a stair up to the flat, which is not fitted out. The harbour's only shop:
# groceries and dry goods, and the chandlery and hardware a fishing village runs on.
# The fittings and their stock are in fittings.py; what is on the shelves is only to look at.
import bpy, math, sys
from mathutils import Vector, Matrix
exec(open(LIB).read())

sc = fresh_scene("house-store")
root = coll("house-store", sc.collection)
hidden = coll("house-store-solids", root)
b = Builder()

W, D, T = 3.6, 3.4, 0.2          # half width, half depth, wall
H1 = 3.0                          # the upstairs floor, and the top of the shop's walls
H, RISE = 5.6, 2.5                # eaves, gable rise
SLOPE = RISE / W
DOOR = (0.55, 2.4)
PART = 1.0                        # the partition between the shop and the back room, y
PT = 0.15
solids = []

def box_solid(name, lo, hi):
    solids.append((name, Vector(lo), Vector(hi)))

win = lambda c, w, v0, v1: (c - w / 2, v0, c + w / 2, v1)

# --- Walls ----------------------------------------------------------------------
gable = [(0, 0), (2 * W, 0), (2 * W, H), (W, H + RISE), (0, H)]
# The shopfront: a door in the middle, a wide window either side down to a low
# stall board, and two windows upstairs with a small one in the gable.
SHOP_WIN = [(0.45, 0.55, 2.75, 2.45), (2 * W - 2.75, 0.55, 2 * W - 0.45, 2.45)]
front = Wall((-W, -D, 0), (1, 0, 0), (0, -1, 0), gable,
             [(W - DOOR[0], 0, W + DOOR[0], DOOR[1])] + SHOP_WIN + [win(1.6, 1.0, 3.75, 5.05), win(2 * W - 1.6, 1.0, 3.75, 5.05), win(W, 0.6, 6.0, 6.8)], T)
back = Wall((W, D, 0), (-1, 0, 0), (0, 1, 0), gable,
            [win(W - 1.3, 1.0, 3.75, 5.05), win(W + 1.3, 1.0, 3.75, 5.05)], T)
side = [(0, 0), (2 * (D - T), 0), (2 * (D - T), H), (0, H)]
# The shop's side windows are by the front; the flat's up over them. The back room has one to the right.
right = Wall((W, -(D - T), 0), (0, 1, 0), (1, 0, 0), side, [win(1.3, 1.1, 0.9, 2.3), win(5.4, 0.8, 1.2, 2.1), win(1.6, 1.0, 3.75, 5.0), win(4.6, 1.0, 3.75, 5.0)], T)
left = Wall((-W, D - T, 0), (0, -1, 0), (-1, 0, 0), side, [win(2 * (D - T) - 1.3, 1.1, 0.9, 2.3), win(2.6, 1.0, 3.75, 5.0)], T)
WALLS = [front, back, right, left]

for i, w in enumerate(WALLS):
    w.build(b, "Walls", "Paint", "Lining")
    w.clad(b, "Cladding", "Paint")
    for h in w.holes:
        if h[1] > 0.01:
            wide = h[2] - h[0] > 1.6
            w.window(b, "Windows", h, bars=(2, 1) if wide else ((1, 1) if h[2] - h[0] > 0.9 else (0, 1)))
    for lo, hi in w.solids("wall", v_top=H):
        box_solid(f"Solid.Wall{i}", lo, hi)
    # Inside, the shop is lined to the ceiling with a wainscot below a rail.
    for (u0, v0, u1, v1), poly in w.cells():
        if v0 < 1.0:
            w.slab(b, "Lining", (u0, v0), (u1, min(1.0, v1)), w.t, w.t + 0.012, "LiningLow")
    w.slab(b, "Lining", (0.0, 0.98), (w.outline[1][0], 1.04), w.t, w.t + 0.03, "Trim")
    # A belt board round the building where the upstairs begins.
    w.slab(b, "Trim", (-0.02, H1 - 0.06), (w.outline[1][0] + 0.02, H1 + 0.14), -0.05, 0.0, "Trim")

# The stall boards under the shop windows, panelled, and the door's trim.
for (u0, v0, u1, v1) in SHOP_WIN:
    front.slab(b, "Trim", (u0 - 0.1, 0.02), (u1 + 0.1, v0 - 0.12), -0.06, 0.0, "Door")
    front.slab(b, "Trim", (u0 - 0.1, 0.0), (u1 + 0.1, 0.08), -0.08, 0.0, "Trim")
u0, v0, u1, v1 = front.holes[0]
for lo, hi in [((u0 - 0.12, 0), (u0, v1 + 0.12)), ((u1, 0), (u1 + 0.12, v1 + 0.12)), ((u0 - 0.12, v1), (u1 + 0.12, v1 + 0.14))]:
    front.slab(b, "Trim", lo, hi, -0.05, 0.0, "Trim")
    front.slab(b, "Trim", lo, hi, front.t, front.t + 0.03, "Trim")
# Worn paint either side of the door, where the crates go in and out.
for uu in (u0 - 0.12, u1 + 0.04):
    front.slab(b, "Trim", (uu, 0.35), (uu + 0.08, 1.0), -0.056, -0.05, "Wood")

# Corner boards.
for x, y in [(-W, -D), (W, -D), (W, D), (-W, D)]:
    sx, sy = (1 if x > 0 else -1), (1 if y > 0 else -1)
    b.box("Trim", (min(x, x + sx * 0.04), min(y, y - sy * 0.16), -0.05), (max(x, x + sx * 0.04), max(y, y - sy * 0.16), H), "Trim")
    b.box("Trim", (min(x, x - sx * 0.16), min(y, y + sy * 0.04), -0.05), (max(x, x - sx * 0.16), max(y, y + sy * 0.04), H), "Trim")

# --- The awning ------------------------------------------------------------------------
# No big board: the game hangs the store's small name board over the door, as every house has,
# and it is the windows and what stands out front that say it is a shop.
# The awning runs out over the windows and the door on iron arms, in stripes.
AW = (-W + 0.3, W - 0.3)               # from x, to x
AT, OUT, DROP = 2.62, 1.35, 0.35        # top at the wall, how far out, how far it falls
STRIPE = 0.3
a0 = Vector((0, -D - 0.02, AT)); a1 = Vector((0, -D - OUT, AT - DROP))
x = AW[0]; k = 0
while x < AW[1] - 1e-3:
    x1 = min(x + STRIPE, AW[1])
    m = "Awning" if k % 2 == 0 else "Canvas"
    top = [Vector((x, a0.y, a0.z)), Vector((x1, a0.y, a0.z)), Vector((x1, a1.y, a1.z)), Vector((x, a1.y, a1.z))]
    b.poly("Awning", top, m)
    b.poly("Awning", list(reversed([p - Vector((0, 0, 0.012)) for p in top])), m)
    # The valance hangs off the front edge, scalloped by the stripes.
    b.poly("Awning", [Vector((x, a1.y, a1.z - 0.18)), Vector((x1, a1.y, a1.z - 0.18)), Vector((x1, a1.y, a1.z)), Vector((x, a1.y, a1.z))], m)
    b.poly("Awning", [Vector((x1, a1.y + 0.01, a1.z - 0.18)), Vector((x, a1.y + 0.01, a1.z - 0.18)), Vector((x, a1.y + 0.01, a1.z)), Vector((x1, a1.y + 0.01, a1.z))], m)
    x = x1; k += 1
# Its roller box against the wall, and the arms.
b.box("Awning", (AW[0] - 0.05, -D - 0.16, AT - 0.06), (AW[1] + 0.05, -D, AT + 0.04), "Paint")
for xx in (AW[0] + 0.08, 0.0 - DOOR[0] - 0.25, DOOR[0] + 0.25, AW[1] - 0.08):
    p0 = Vector((xx, -D - 0.02, 1.9)); p1 = Vector((xx, a1.y + 0.05, a1.z - 0.02))
    d = (p1 - p0)
    rot = Matrix((Vector((1, 0, 0)), d.normalized(), Vector((1, 0, 0)).cross(d.normalized()))).transposed()
    b.xbox("Awning", (p0 + p1) / 2, (0.015, d.length / 2, 0.015), "Iron", rot)
    b.box("Awning", (xx - 0.04, -D - 0.03, 1.85), (xx + 0.04, -D, 1.97), "Iron")

# --- Roof ----------------------------------------------------------------------------
OV = (0.38, 0.42)
def roof_side(s, y0, y1, thick=0.1, rib=0.24):
    a = Vector((s * (W + OV[0]), 0, H - OV[0] * SLOPE)); c = Vector((0, 0, H + RISE + 0.02))
    n = Vector((s * SLOPE, 0, 1)).normalized()
    quad = lambda off: [a + n * off + Vector((0, y0, 0)), a + n * off + Vector((0, y1, 0)), c + n * off + Vector((0, y1, 0)), c + n * off + Vector((0, y0, 0))]
    top = quad(thick); bot = quad(0)
    if s < 0:
        top = list(reversed(top))
    else:
        bot = list(reversed(bot))
    b.poly("Roof", top, "Tin"); b.poly("RoofUnder", bot, "LiningLow")
    b.poly("Roof", [a + Vector((0, y0, 0)), a + Vector((0, y1, 0)), a + n * thick + Vector((0, y1, 0)), a + n * thick + Vector((0, y0, 0))], "Tin")
    y = y0 + rib / 2
    while y < y1:
        p0 = a + n * thick + Vector((0, y, 0)); p1 = c + n * thick + Vector((0, y, 0))
        d = (p1 - p0).normalized()
        rot = Matrix((d, Vector((0, 1, 0)), n)).transposed()
        b.xbox("Roof", (p0 + p1) / 2 + n * 0.015, ((p1 - p0).length / 2, 0.018, 0.015), "Tin", rot)
        y += rib
roof_side(-1, -D - OV[1], D + OV[1]); roof_side(1, -D - OV[1], D + OV[1])
b.xbox("Roof", (0, 0, H + RISE + 0.1), (0.16, D + OV[1] + 0.02, 0.05), "Tin")
# Rakes along the gables, and the fascia along the eaves.
for y in (-D - OV[1], D + OV[1]):
    for s in (-1, 1):
        a = Vector((s * (W + OV[0]), y, H - OV[0] * SLOPE)); c = Vector((0, y, H + RISE))
        up = Vector((0, 0, 1)) - (c - a).normalized() * (c - a).normalized().z
        up.normalize()
        p = [a, c, c + up * 0.22, a + up * 0.22]
        b.poly("Trim", p, "Trim")
        b.poly("Trim", list(reversed([q + Vector((0, 0.05 * (1 if y > 0 else -1), 0)) for q in p])), "Trim")
for s in (-1, 1):
    x = s * (W + OV[0]); z = H - OV[0] * SLOPE
    b.box("Trim", (min(x, x + s * 0.04), -D - OV[1], z - 0.2), (max(x, x + s * 0.04), D + OV[1], z + 0.08), "Trim")
# The flat's stovepipe, up through the back of the roof.
FX, FY = 2.2, 2.4
b.cyl("Roof", (FX, FY, H1 + 0.2), (0, 0, 1), 0.085, H + RISE - 0.6 - H1, "Iron", n=12)
b.cyl("Roof", (FX, FY, H + RISE - 0.45), (0, 0, 1), 0.15, 0.07, "Iron", n=12)

# --- Floors and the ceiling -------------------------------------------------------------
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

IW, ID = W - T, D - T
boards("Floor", -IW, IW, -ID, PART, 0.0)
boards("Floor", -IW, IW, PART + PT, ID, 0.0)
# The threshold, worn pale in the middle.
b.box("Floor", (-DOOR[0], -D, -0.03), (DOOR[0], -ID, 0.005), "Wood")
# The shop's ceiling, on joists running across.
b.box("Ceiling", (-IW, -ID, H1 - 0.2), (IW, ID, H1 - 0.18), "Lining", skip=("z+",))
for y in [-ID + 0.5 + k * 0.9 for k in range(8)]:
    if y > ID - 0.2:
        break
    b.box("Ceiling", (-IW, y - 0.06, H1 - 0.36), (IW, y + 0.06, H1 - 0.2), "Joist")
b.box("Ceiling", (-IW, -ID, H1 - 0.2), (IW, ID, H1 + 0.02), "DarkWood", skip=("z-",))
box_solid("Vault.Upstairs", (-IW, -ID, H1 - 0.36), (IW, ID, H - 0.05))
# A bare bulb on its flex over the middle of the shop, not yet wired to anything.
b.cyl("Lamps", (0.0, -0.8, H1 - 0.2), (0, 0, -1), 0.008, 0.55, "Iron", n=6, caps=False)
b.cyl("Lamps", (0.0, -0.8, H1 - 0.75), (0, 0, -1), 0.05, 0.12, "Lamp", n=12, r2=0.03)
# Skirt of upright boards down to the ground.
b.box("Skirt", (-W + 0.03, -D + 0.03, -1.8), (W - 0.03, D - 0.03, -0.2), "Skirting", skip=("z+", "z-"))
b.box("Skirt", (-W - 0.03, -D - 0.03, -0.22), (W + 0.03, D + 0.03, -0.02), "Trim", skip=("z-",))

# --- The partition and the back room -----------------------------------------------------
# The way through to the back is wide, for whatever is carried in and out, and has no door.
BACK = (0.8, 2.3)
part = Wall((-IW, PART, 0), (1, 0, 0), (0, -1, 0), [(0, 0), (2 * IW, 0), (2 * IW, H1 - 0.2), (0, H1 - 0.2)], [(IW - BACK[0], 0, IW + BACK[0], BACK[1])], PT)
part.build(b, "Walls", "Lining", "Lining")
for lo, hi in part.solids("part"):
    box_solid("Solid.WallPart", lo, hi)
u0, v0, u1, v1 = part.holes[0]
for lo, hi in [((u0 - 0.1, 0), (u0, v1 + 0.1)), ((u1, 0), (u1 + 0.1, v1 + 0.1)), ((u0 - 0.1, v1), (u1 + 0.1, v1 + 0.12))]:
    part.slab(b, "Trim", lo, hi, -0.03, 0.0, "Trim")
    part.slab(b, "Trim", lo, hi, part.t, part.t + 0.03, "Trim")
# The stair to the flat goes up the back wall, steep, to a hatch in the ceiling.
ST = (-IW, -0.9, ID - 0.8, ID)          # from x, to x, from y, to y
n = 13
for i in range(n):
    x = ST[1] - (ST[1] - ST[0]) * (i + 0.5) / n
    z = H1 * (i + 1) / n
    b.box("Stair", (x - 0.1, ST[2] + 0.05, z - 0.04), (x + 0.09, ST[3] - 0.02, z), "Wood")
a = Vector((ST[1], ST[2], 0)); c = Vector((ST[0], ST[2], H1 + 0.05))
d = (c - a).normalized(); rot = Matrix((d, Vector((0, 1, 0)), d.cross(Vector((0, 1, 0))) * -1)).transposed()
for sy in (ST[2] + 0.03, ST[3] - 0.03):
    b.xbox("Stair", (a + c) / 2 + Vector((0, sy - ST[2], 0)), ((c - a).length / 2, 0.03, 0.12), "DarkWood", rot)
# A handrail on the open side.
hr = Vector((0, 0, 0.9))
b.xbox("Stair", (a + c) / 2 + hr + Vector((0, 0.03, 0)), ((c - a).length / 2, 0.025, 0.025), "Wood", rot)
for t in (0.15, 0.5, 0.85):
    p = a + (c - a) * t
    b.box("Stair", (p.x - 0.025, ST[2] + 0.005, p.z), (p.x + 0.025, ST[2] + 0.055, p.z + 0.9), "Wood")
box_solid("Solid.Stair", (ST[0], ST[2], 0), (ST[1], ST[3], 1.2))
box_solid("Vault.Stair", (ST[0], ST[2], 1.2), (ST[1] - 0.9, ST[3], H1))
# The trap at its top.
b.box("Ceiling", (ST[0] + 0.05, ST[2] - 0.02, H1 - 0.2), (ST[0] + 1.0, ST[3], H1 - 0.16), "DarkWood")

exec(open(LIB.replace("houselib.py", "fittings.py")).read())

objs = b.finish(root)

# --- Markers for the game -----------------------------------------------------------------
for k in range(8):
    z0 = H + 0.02 + k * 0.42
    if z0 > H + RISE:
        break
    hx = W + OV[0] - max(z0 - (H - OV[0] * SLOPE), 0) / SLOPE
    box_solid(f"Vault.Roof{k}", (-hx, -D - OV[1], z0), (hx, D + OV[1], min(z0 + 0.42, H + RISE + 0.15)))
box_solid("Vault.Awning", (AW[0], -D - OUT, AT - DROP - 0.18), (AW[1], -D, AT + 0.04))
box_solid("Floor.Main", (-W, -D, -0.2), (W, PART + PT / 2, 0.0))
box_solid("Floor.Back", (-W, PART + PT / 2, -0.2), (W, D, 0.0))
for name, lo, hi in solids:
    solid(hidden, name, lo, hi)
marks = coll("house-store-marks", root)
# Only the shop door is hung. The back room is through an open doorway, so the view can follow in.
hinges = [("Door.Outer", (-DOOR[0] + 0.01, -D + T / 2, 0))]
for name, loc in hinges:
    empty(marks, name, loc, 0.0, 0.4)
empty(marks, "Flue", (FX, FY, H + RISE - 0.35), 0.0, 0.3)
# Where whoever keeps shop will stand, facing along the empty's +Y.
for name, loc, rz in STANDS:
    empty(marks, name, loc, rz, 0.35)
# Window panes: the empty sits in the glass, +Y out of the building, scaled to the glass.
for w in WALLS:
    for h in w.holes:
        if h[1] < 0.01:
            continue
        u0, v0, u1, v1 = h
        c = w.at((u0 + u1) / 2, (v0 + v1) / 2, 0.11)
        ang = math.atan2(w.n.y, w.n.x) - math.pi / 2
        e = empty(marks, f"Pane.{len([o for o in marks.objects if o.name.startswith('Pane')])}", c, ang, 0.5, "CUBE")
        e.scale = ((u1 - u0) / 2, 0.02, (v1 - v0) / 2)

# Preview the doors in place (not exported with the building).
preview = coll("house-store-preview", root)
door = bpy.data.objects.get("DoorLeaf")
if door:
    for name, loc in hinges:
        inst = bpy.data.objects.new(name + ".preview", door.data)
        inst.location = loc
        preview.objects.link(inst)

print("built", len(objs), "groups", len(solids), "solids", sum(len(o.data.polygons) for o in objs.values()), "faces")
