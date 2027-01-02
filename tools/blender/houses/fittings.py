# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The store's fittings and what is on them, run inside store.py (its names: b, box_solid,
# W, D, IW, ID, PART, PT, H1, DOOR). Metres, Blender frame: floor at Z 0, the shop door to -Y.
#
# A clear way runs from the shop door straight through to the back room, for the rover.
# The counter is down the left with room behind it for whoever keeps shop. Tall shelves,
# made for villagers, go down the right and along the partition; the lowest shelves and
# the crates on the floor are what Chompy could reach. The stock is only to look at.
import random
rnd = random.Random(1947)

LABELS = ["LabelR", "LabelY", "LabelB", "LabelG", "LabelW"]
STANDS = []

# --- Goods ------------------------------------------------------------------------------
def tin(x, y, z, r=0.04, h=0.11, m=None):
    m = m or rnd.choice(LABELS)
    b.cyl("Goods", (x, y, z), (0, 0, 1), r, h, m, n=10)
    b.cyl("Goods", (x, y, z + h), (0, 0, 1), r * 0.96, 0.006, "Can", n=10)

def jar(x, y, z, r=0.045, h=0.13):
    b.cyl("Goods", (x, y, z), (0, 0, 1), r, h, rnd.choice(["Jar", "Jam", "Honey"]), n=10)
    b.cyl("Goods", (x, y, z + h), (0, 0, 1), r * 0.9, 0.025, rnd.choice(["LabelR", "LabelW", "Can"]), n=10)

def bottle(x, y, z, r=0.035, h=0.2, m=None):
    m = m or rnd.choice(["Bottle", "BottleB", "Oil"])
    b.cyl("Goods", (x, y, z), (0, 0, 1), r, h * 0.7, m, n=8)
    b.cyl("Goods", (x, y, z + h * 0.7), (0, 0, 1), r, h * 0.3, m, n=8, r2=r * 0.35)

def packet(x, y, z, w=0.13, d=0.06, h=0.2, m=None, along="x"):
    m = m or rnd.choice(LABELS + ["Carton"])
    (hx, hy) = (w / 2, d / 2) if along == "x" else (d / 2, w / 2)
    b.box("Goods", (x - hx, y - hy, z), (x + hx, y + hy, z + h), m)

def loaf(x, y, z):
    b.xbox("Goods", (x, y, z + 0.06), (0.11, 0.07, 0.06), "Bread", Matrix.Rotation(rnd.uniform(-0.3, 0.3), 3, "Z"))
    b.xbox("Goods", (x, y, z + 0.12), (0.09, 0.055, 0.02), "Crust", Matrix.Rotation(rnd.uniform(-0.3, 0.3), 3, "Z"))

def coil(x, y, z, r=0.14, m="Rope", turns=4):
    """A coil of rope laid flat: rings one on another."""
    for k in range(turns):
        b.cyl("Goods", (x, y, z + k * 0.028), (0, 0, 1), r - 0.01 * (k % 2), 0.026, m, n=14, caps=False)
        b.cyl("Goods", (x, y, z + k * 0.028), (0, 0, 1), r - 0.05, 0.026, m, n=14, caps=False)
    b.cyl("Goods", (x, y, z + turns * 0.028 - 0.002), (0, 0, 1), r - 0.005, 0.004, m, n=14)

def float_ball(x, y, z, r=0.09, m="Float"):
    b.cyl("Goods", (x, y, z), (0, 0, 1), r * 0.7, r * 0.5, m, n=12, r2=r)
    b.cyl("Goods", (x, y, z + r * 0.5), (0, 0, 1), r, r * 0.6, m, n=12)
    b.cyl("Goods", (x, y, z + r * 1.1), (0, 0, 1), r, r * 0.5, m, n=12, r2=r * 0.7)

def paint_tin(x, y, z, m=None):
    b.cyl("Goods", (x, y, z), (0, 0, 1), 0.075, 0.16, "Can", n=12)
    b.cyl("Goods", (x, y, z + 0.03), (0, 0, 1), 0.077, 0.09, m or rnd.choice(["LabelR", "LabelB", "LabelY", "LabelG"]), n=12, caps=False)

def crate(x0, y0, x1, y1, z, h, fill=None, tilt=0.0):
    """An open wooden crate, and what is heaped in it."""
    slat = 0.025
    for (a, c) in [((x0, y0), (x1, y0 + slat)), ((x0, y1 - slat), (x1, y1)), ((x0, y0), (x0 + slat, y1)), ((x1 - slat, y0), (x1, y1))]:
        b.box("Crates", (a[0], a[1], z), (c[0], c[1], z + h), "Wood")
    b.box("Crates", (x0, y0, z), (x1, y1, z + 0.02), "DarkWood")
    if fill:
        n = 0
        xx = x0 + 0.06
        while xx < x1 - 0.05:
            yy = y0 + 0.06
            while yy < y1 - 0.05:
                rr = 0.045 if fill != "Cabbage" else 0.075
                top = z + h - rr * 0.4 + tilt * (yy - y0)
                b.cyl("Goods", (xx + rnd.uniform(-0.01, 0.01), yy, top - rr), (0, 0, 1), rr * 0.8, rr * 1.2, fill, n=8, r2=rr)
                b.cyl("Goods", (xx, yy, top + rr * 0.2), (0, 0, 1), rr, rr * 0.6, fill, n=8, r2=rr * 0.6)
                yy += rr * 2.0
                n += 1
            xx += (0.045 if fill != "Cabbage" else 0.075) * 2.0

def stock(x0, x1, y, z, height, along="x", kinds=("tin", "jar", "packet", "bottle")):
    """Fill a shelf along x (or along y) at depth y (or x), its top at z, with a mix of goods."""
    p = x0 + 0.05
    while p < x1 - 0.06:
        kind = rnd.choice(kinds)
        at = (p, y) if along == "x" else (y, p)
        if kind == "tin":
            for k in range(2 if height > 0.3 else 1):
                tin(at[0], at[1], z + k * 0.115, m=None if k == 0 else None)
            p += 0.085
        elif kind == "jar":
            jar(*at, z)
            p += 0.095
        elif kind == "bottle":
            bottle(*at, z, h=min(0.24, height - 0.04))
            p += 0.08
        elif kind == "packet":
            packet(*at, z, h=min(rnd.uniform(0.15, 0.26), height - 0.04), along=along)
            p += 0.14
        elif kind == "paint":
            paint_tin(*at, z)
            p += 0.16
        elif kind == "coil":
            coil(*at, z, r=0.12)
            p += 0.26
        elif kind == "float":
            float_ball(*at, z, r=0.08)
            p += 0.18
        elif kind == "box":
            packet(*at, z, w=0.22, d=0.2, h=min(0.18, height - 0.04), m="Carton", along=along)
            p += 0.24
        p += rnd.uniform(0.0, 0.02)

def shelving(x0, x1, y0, y1, levels, along="x", back_at=None, name="Shelves"):
    """Free-standing shelves on the floor. `along` is the way the shelves run; `back_at` is the
    side of their depth against the wall (+1 or -1). Returns the height of each shelf's top."""
    top = levels[-1]
    t = 0.03
    if along == "x":
        for x in (x0, x1 - t):
            b.box("Fittings", (x, y0, 0), (x + t, y1, top + 0.05), "Wood")
        by = y1 - 0.012 if back_at > 0 else y0
        b.box("Fittings", (x0, by, 0), (x1, by + 0.012, top), "DarkWood")
        for z in levels:
            b.box("Fittings", (x0, y0, z - 0.025), (x1, y1, z), "Wood")
        b.box("Fittings", (x0, y0 if back_at > 0 else y1 - 0.04, 0), (x1, y0 + 0.04 if back_at > 0 else y1, 0.1), "DarkWood")
    else:
        for y in (y0, y1 - t):
            b.box("Fittings", (x0, y, 0), (x1, y + t, top + 0.05), "Wood")
        bx = x1 - 0.012 if back_at > 0 else x0
        b.box("Fittings", (bx, y0, 0), (bx + 0.012, y1, top), "DarkWood")
        for z in levels:
            b.box("Fittings", (x0, y0, z - 0.025), (x1, y1, z), "Wood")
        b.box("Fittings", (x0 if back_at > 0 else x1 - 0.04, y0, 0), (x0 + 0.04 if back_at > 0 else x1, y1, 0.1), "DarkWood")
    box_solid(f"Solid.{name}", (x0, y0, 0), (x1, y1, top + 0.05))
    return levels

# --- The counter, down the left ---------------------------------------------------------------
CX, CY = (-2.3, -1.7), (-2.6, 0.0)       # across, front to back
b.box("Counter", (CX[0], CY[0], 0), (CX[1], CY[1], 0.08), "DarkWood")
b.box("Counter", (CX[0] + 0.03, CY[0], 0.08), (CX[1], CY[1], 0.9), "Paint")
# Panels down its front, to the aisle.
y = CY[0] + 0.08
while y < CY[1] - 0.3:
    b.box("Counter", (CX[1], y, 0.18), (CX[1] + 0.015, y + 0.5, 0.8), "Trim")
    y += 0.62
b.box("Counter", (CX[0] - 0.02, CY[0] - 0.03, 0.9), (CX[1] + 0.04, CY[1] + 0.02, 0.95), "Counter")
box_solid("Solid.Counter", (CX[0], CY[0] - 0.03, 0), (CX[1] + 0.04, CY[1] + 0.02, 0.95))
# On it: the till, the scales, jars of sweets, a roll of brown paper and a bell.
TOP = 0.95
b.box("Counter", (-2.2, -1.25, TOP), (-1.85, -0.85, TOP + 0.16), "Iron")
b.xbox("Counter", (-2.02, -1.05, TOP + 0.22), (0.15, 0.17, 0.06), "Enamel", Matrix.Rotation(-0.35, 3, "Y"))
for k in range(5):
    b.box("Counter", (-2.07 + (k % 3) * 0.05, -1.19 + (k // 3) * 0.07, TOP + 0.27), (-2.04 + (k % 3) * 0.05, -1.15 + (k // 3) * 0.07, TOP + 0.285), "LabelW")
b.cyl("Counter", (-2.0, -2.05, TOP), (0, 0, 1), 0.09, 0.05, "Steel", n=14)
b.box("Counter", (-2.05, -2.1, TOP + 0.05), (-1.95, -2.0, TOP + 0.25), "Steel")
b.cyl("Counter", (-2.0, -2.05, TOP + 0.25), (0, 0, 1), 0.14, 0.02, "Steel", n=16)
b.cyl("Counter", (-2.0, -2.32, TOP + 0.18), (0, -1, 0), 0.08, 0.02, "Enamel", n=16)
for k, yy in enumerate((-0.55, -0.42, -0.29)):
    b.cyl("Counter", (-1.9, yy, TOP), (0, 0, 1), 0.055, 0.2, "Jar", n=12)
    b.cyl("Counter", (-1.9, yy, TOP + 0.02), (0, 0, 1), 0.05, 0.11, ["Sweets", "SweetsB", "LabelY"][k], n=12)
    b.cyl("Counter", (-1.9, yy, TOP + 0.2), (0, 0, 1), 0.04, 0.03, "Can", n=10)
b.cyl("Counter", (-2.2, -0.15, TOP + 0.08), (0, 1, 0), 0.07, 0.3, "Carton", n=12)
b.box("Counter", (-2.28, -0.18, TOP), (-2.12, 0.18, TOP + 0.02), "Iron")
b.cyl("Counter", (-1.85, -1.55, TOP), (0, 0, 1), 0.035, 0.03, "Steel", n=10, r2=0.02)
b.cyl("Counter", (-1.85, -1.55, TOP + 0.03), (0, 0, 1), 0.006, 0.03, "Steel", n=6)
# Whoever keeps shop stands behind it, facing the aisle.
STANDS.append(("Stand.Counter", (-2.72, -1.05, 0), -math.pi / 2))

# Shelves on the wall behind the counter, beside the window.
lv = shelving(-3.4, -3.08, -1.15, 0.95, [0.35, 0.8, 1.25, 1.7, 2.15], along="y", back_at=-1, name="BackShelves")
for i, z in enumerate(lv[:-1]):
    stock(-1.15, 0.95, -3.24, z, lv[i + 1] - z - 0.03, along="y", kinds=("tin", "jar", "packet", "bottle"))
stock(-1.15, 0.95, -3.24, lv[-1], 0.3, along="y", kinds=("box",))

# --- The right wall ----------------------------------------------------------------------------
# Down low, the chandlery and hardware: rope, floats, paint, boxes of fixings. Groceries above.
lv = shelving(2.95, 3.4, -1.25, 0.55, [0.12, 0.55, 1.0, 1.45, 1.9, 2.3], along="y", back_at=1, name="RightShelves")
low = [("coil", "float"), ("paint", "box"), ("tin", "packet", "bottle"), ("tin", "jar", "packet"), ("packet", "bottle", "jar")]
for i, z in enumerate(lv[:-1]):
    stock(-1.25, 0.55, 3.2, z, lv[i + 1] - z - 0.03, along="y", kinds=low[i])
stock(-1.25, 0.55, 3.2, lv[-1], 0.3, along="y", kinds=("box",))
# Under the side window, the greengrocery: crates tipped towards the aisle.
b.box("Crates", (2.85, -2.62, 0), (3.4, -1.28, 0.42), "DarkWood")
box_solid("Solid.Produce", (2.85, -2.62, 0), (3.4, -1.28, 0.75))
for (ya, yb, fill) in [(-2.6, -2.17, "Apple"), (-2.15, -1.73, "Potato"), (-1.71, -1.3, "Cabbage")]:
    crate(2.88, ya, 3.38, yb, 0.42, 0.2, fill)

# --- Along the partition --------------------------------------------------------------------------
# To the right of the way through: the chiller, lit inside, then more shelves to the corner.
KX, KY = (0.95, 1.95), (0.38, PART)
b.box("Chiller", (KX[0], KY[0], 0), (KX[1], KY[1], 0.12), "Iron")
for x0, x1 in [(KX[0], KX[0] + 0.05), (KX[1] - 0.05, KX[1])]:
    b.box("Chiller", (x0, KY[0], 0.12), (x1, KY[1], 1.9), "Enamel")
b.box("Chiller", (KX[0], KY[1] - 0.04, 0.12), (KX[1], KY[1], 1.9), "Enamel")
b.box("Chiller", (KX[0], KY[0], 1.7), (KX[1], KY[1], 1.9), "Enamel")
b.box("Chiller", (KX[0] + 0.05, KY[0] + 0.02, 1.66), (KX[1] - 0.05, KY[0] + 0.05, 1.7), "Lamp")
for k in range(8):
    b.box("Chiller", (KX[0] + 0.1 + k * 0.1, KY[0] - 0.005, 1.74), (KX[0] + 0.14 + k * 0.1, KY[0], 1.86), "Iron")
for z in (0.35, 0.75, 1.15):
    b.box("Chiller", (KX[0] + 0.05, KY[0] + 0.05, z - 0.02), (KX[1] - 0.05, KY[1] - 0.04, z), "Steel")
    # Milk and butter, cheese and fish in paper.
    p = KX[0] + 0.12
    while p < KX[1] - 0.1:
        r = rnd.random()
        if r < 0.45:
            bottle(p, KY[0] + 0.2, z, r=0.035, h=0.24, m="Milk"); p += 0.085
        elif r < 0.75:
            packet(p, KY[0] + 0.2, z, w=0.12, d=0.08, h=0.06, m=rnd.choice(["Butter", "LabelW"])); p += 0.14
        else:
            b.xbox("Goods", (p + 0.06, KY[0] + 0.22, z + 0.04), (0.11, 0.07, 0.04), "Paper", Matrix.Rotation(rnd.uniform(-0.3, 0.3), 3, "Z")); p += 0.25
box_solid("Solid.Chiller", (KX[0], KY[0], 0), (KX[1], KY[1], 1.9))

lv = shelving(2.0, 3.4, 0.6, PART, [0.12, 0.55, 1.0, 1.45, 1.9, 2.3], along="x", back_at=1, name="CornerShelves")
for i, z in enumerate(lv[:-1]):
    stock(2.0, 3.4, 0.8, z, lv[i + 1] - z - 0.03, kinds=low[min(i, len(low) - 1)] if i < 2 else ("tin", "packet", "jar", "bottle"))
stock(2.0, 3.4, 0.8, lv[-1], 0.3, kinds=("box",))

# To the left of it, narrow shelves of household things, clear of the way round the counter.
lv = shelving(-1.65, -0.95, 0.68, PART, [0.12, 0.5, 0.9, 1.3, 1.7], along="x", back_at=1, name="PartShelves")
for i, z in enumerate(lv[:-1]):
    stock(-1.65, -0.95, 0.84, z, lv[i + 1] - z - 0.03, kinds=("packet", "bottle", "box"))
# A barrel of oatmeal by the end of the counter, with its scoop.
b.cyl("Barrel", (-1.35, -0.25, 0), (0, 0, 1), 0.25, 0.4, "Wood", n=14, r2=0.28)
b.cyl("Barrel", (-1.35, -0.25, 0.4), (0, 0, 1), 0.28, 0.4, "Wood", n=14, r2=0.25)
for z in (0.12, 0.68):
    b.cyl("Barrel", (-1.35, -0.25, z), (0, 0, 1), 0.27 + 0.01, 0.04, "Iron", n=14, caps=False)
b.cyl("Barrel", (-1.35, -0.25, 0.76), (0, 0, 1), 0.24, 0.02, "Oats", n=14)
b.xbox("Barrel", (-1.3, -0.2, 0.82), (0.12, 0.03, 0.02), "Steel", Matrix.Rotation(0.6, 3, "Z"))
box_solid("Solid.Barrel", (-1.63, -0.53, 0), (-1.07, 0.03, 0.8))

# --- In the windows ----------------------------------------------------------------------------------
# Stepped stands inside each shop window, so the goods show from the Quay. Groceries and bread
# on the left, the chandlery on the right.
def window_stand(x0, x1, left):
    b.box("Window", (x0, -ID, 0), (x1, -ID + 0.42, 0.42), "DarkWood")
    b.box("Window", (x0, -ID + 0.18, 0.42), (x1, -ID + 0.42, 0.62), "DarkWood")
    b.box("Window", (x0 - 0.01, -ID - 0.01, 0.42), (x1 + 0.01, -ID + 0.43, 0.44), "Wood")
    box_solid(f"Solid.Window{'L' if left else 'R'}", (x0, -ID, 0), (x1, -ID + 0.42, 0.62))
    x = x0 + 0.12
    while x < x1 - 0.1:
        if left:
            r = rnd.random()
            if r < 0.4:
                loaf(x, -ID + 0.08, 0.44); x += 0.26
            elif r < 0.7:
                for k, (dx, dz) in enumerate([(0, 0), (0.085, 0), (0.0425, 0.115)]):
                    tin(x + dx, -ID + 0.1, 0.44 + dz, m="LabelR" if k < 2 else "LabelY")
                x += 0.22
            else:
                jar(x, -ID + 0.1, 0.44); x += 0.12
        else:
            r = rnd.random()
            if r < 0.35:
                float_ball(x + 0.05, -ID + 0.1, 0.44, r=0.09, m=rnd.choice(["Float", "FloatGlass"])); x += 0.24
            elif r < 0.6:
                coil(x + 0.08, -ID + 0.11, 0.44, r=0.11); x += 0.27
            else:
                paint_tin(x + 0.03, -ID + 0.1, 0.44); x += 0.19
    # Along the back step, packets and jars standing up.
    stock(x0, x1, -ID + 0.3, 0.62, 0.3, kinds=("packet", "jar", "tin") if left else ("paint", "box", "bottle"))

window_stand(-3.1, -0.95, True)
window_stand(0.95, 3.1, False)

# --- The back room ----------------------------------------------------------------------------------
lv = shelving(0.9, 3.4, 2.72, ID, [0.15, 0.75, 1.35, 1.95], along="x", back_at=1, name="Racking")
for z in lv[:-1]:
    x = 1.0
    while x < 3.3:
        w = rnd.uniform(0.3, 0.5)
        h = rnd.uniform(0.25, 0.45)
        if x + w > 3.35:
            break
        b.box("Stores", (x, 2.78, z), (x + w - 0.03, ID - 0.04, z + h), rnd.choice(["Carton", "Carton", "Canvas", "Wood"]))
        x += w
# Sacks of flour and a stack of crates under the window.
for k, (x, y) in enumerate([(3.1, 1.45), (3.1, 1.9), (2.75, 1.6)]):
    b.cyl("Stores", (x, y, 0), (0, 0, 1), 0.2, 0.45, "Sack", n=10, r2=0.17)
    b.cyl("Stores", (x, y, 0.45), (0, 0, 1), 0.17, 0.1, "Sack", n=10, r2=0.08)
box_solid("Solid.Sacks", (2.55, 1.25, 0), (3.4, 2.1, 0.55))
for k in range(3):
    crate(2.9, 2.2, 3.38, 2.68, k * 0.27, 0.26)
box_solid("Solid.Crates", (2.9, 2.2, 0), (3.38, 2.68, 0.81))

# --- Out front, on the stoop under the awning --------------------------------------------------------
SY = -D - 0.08                      # against the front wall
# The ice chest to the right of the door.
IX = (1.25, 2.3)
b.box("Outside", (IX[0], SY - 0.62, 0.0), (IX[1], SY, 0.08), "Iron")
b.box("Outside", (IX[0] + 0.02, SY - 0.6, 0.08), (IX[1] - 0.02, SY - 0.02, 0.78), "Enamel")
b.box("Outside", (IX[0] + 0.02, SY - 0.605, 0.42), (IX[1] - 0.02, SY - 0.6, 0.56), "Awning")
b.box("Outside", (IX[0], SY - 0.62, 0.78), (IX[1], SY, 0.86), "Enamel")
b.box("Outside", (IX[0] + 0.35, SY - 0.66, 0.72), (IX[1] - 0.35, SY - 0.62, 0.76), "Steel")
box_solid("Solid.IceChest", (IX[0], SY - 0.62, 0), (IX[1], SY, 0.86))
# Crates of whatever came in on the boat, stacked to the left, and a coil of rope on top.
crate(-2.5, SY - 0.55, -1.9, SY - 0.02, 0.0, 0.3)
crate(-1.85, SY - 0.55, -1.25, SY - 0.02, 0.0, 0.3, "Apple")
crate(-2.5, SY - 0.55, -1.9, SY - 0.02, 0.3, 0.3, "Potato")
coil(-1.55, SY - 0.28, 0.3, r=0.16)
box_solid("Solid.Stoop", (-2.5, SY - 0.55, 0), (-1.25, SY - 0.02, 0.6))
# A broom against the wall by the door.
b.xbox("Outside", (-0.82, SY - 0.06, 0.7), (0.012, 0.012, 0.7), "Wood", Matrix.Rotation(0.12, 3, "Y"))
b.xbox("Outside", (-0.91, SY - 0.06, 0.08), (0.12, 0.025, 0.08), "Sack", Matrix.Rotation(0.12, 3, "Y"))
# Enamel advertising plates on the side walls by the front corners, where they catch the eye from the Quay.
for sx in (-1, 1):
    x = sx * (W + 0.005)
    for (y0, y1, z0, z1, m) in [(-3.15, -2.62, 1.0, 1.72, "LabelB" if sx < 0 else "LabelR"), (-3.1, -2.67, 1.38, 1.62, "LabelY" if sx < 0 else "LabelW")]:
        b.box("Outside", (min(x, x + sx * 0.015), y0, z0), (max(x, x + sx * 0.015), y1, z1), m)
        x += sx * 0.004
    b.cyl("Outside", (sx * (W + 0.02), -2.885, 1.2), (sx, 0, 0), 0.08, 0.006, "LabelW" if sx < 0 else "LabelY", n=16)
