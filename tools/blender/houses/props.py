# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Furniture and the things that can differ from one house to the next, each its own
# model: prop-<name>.glb, one scene each. A house says where they go with Prop.* empties
# (see gable.py and quonset.py), and the game picks one of the names in each for each house.
#
# A prop's origin is on the floor under its middle, or on the wall it hangs on. Its back
# is towards +Y and the side you use it from towards -Y. Its Solid.* boxes and Sit.*,
# Stand.* and Lie.* empties go with it, the empties facing the way whoever is there looks.
#
# Most were first drawn where they stood in one of the houses, and At brings them back to
# their own origin: it takes the spot they were drawn about and how they were turned there.
import bpy, math, random
from mathutils import Vector, Matrix
exec(open(LIB).read())

class At:
    def __init__(self, name, origin=(0, 0, 0), rot=0.0):
        self.name = name; self.o = Vector(origin); self.rot = rot
        self.m = Matrix.Rotation(-rot, 3, "Z")
        self.b = Builder(); self.solids = []; self.marks = []

    def p(self, v):
        return self.m @ (Vector(v) - self.o)

    def box(self, group, lo, hi, m, skip=()):
        a, c = self.p(lo), self.p(hi)
        self.b.box(self.name, tuple(map(min, a, c)), tuple(map(max, a, c)), m, skip=skip)

    def xbox(self, group, centre, half, m, rot=Matrix.Identity(3)):
        self.b.xbox(self.name, self.p(centre), half, m, self.m @ rot)

    def cyl(self, group, base, axis, r, length, m, **kw):
        self.b.cyl(self.name, self.p(base), self.m @ Vector(axis), r, length, m, **kw)

    def poly(self, pts, m):
        self.b.poly(self.name, [self.p(q) for q in pts], m)

    def solid(self, name, lo, hi):
        a, c = self.p(lo), self.p(hi)
        self.solids.append((name, tuple(map(min, a, c)), tuple(map(max, a, c))))

    def mark(self, name, loc, rz):
        self.marks.append((name, self.p(loc), rz - self.rot))

    def rug(self, x0, y0, x1, y1, m, border):
        self.box("", (x0, y0, 0.0), (x1, y1, 0.012), border, skip=("z-",))
        self.box("", (x0 + 0.12, y0 + 0.12, 0.012), (x1 - 0.12, y1 - 0.12, 0.016), m, skip=("z-",))

PROPS = []
def prop(fn):
    PROPS.append(fn)
    return fn

# The gable's rooms, where much of this was first drawn.
IW, ID, LZ, CY = 2.9, 3.1, 3.02, 2.48
# The Quonset's.
IX, KNEE, L, T = 2.85, 0.6, 5.0, 0.18

# --- To sit on -------------------------------------------------------------------------------------
@prop
def sofa():
    """A sofa with a back, a blanket thrown over one arm."""
    b = At("Sofa", (-1.91, -2.655, 0), math.pi)
    FX0, FX1, FY0, FY1 = -IW + 0.05, -1.0, -ID, -ID + 0.85
    b.box("", (FX0, FY0 + 0.1, 0.08), (FX1, FY1, 0.32), "Sofa")
    b.box("", (FX0 + 0.16, FY0 + 0.28, 0.32), (FX1 - 0.16, FY1 - 0.02, 0.5), "Cushion")
    b.box("", (FX0, FY0, 0.08), (FX1, FY0 + 0.28, 0.95), "Sofa")
    for x0, x1 in [(FX0, FX0 + 0.16), (FX1 - 0.16, FX1)]:
        b.box("", (x0, FY0 + 0.1, 0.08), (x1, FY1, 0.66), "Sofa")
    for x in (FX0 + 0.05, FX1 - 0.1):
        for y in (FY0 + 0.12, FY1 - 0.08):
            b.box("", (x, y, 0), (x + 0.05, y + 0.05, 0.08), "DarkWood")
    b.box("", (FX1 - 0.2, FY0 + 0.22, 0.6), (FX1 + 0.02, FY1 + 0.04, 0.68), "Quilt")
    b.box("", (FX1 - 0.02, FY0 + 0.24, 0.2), (FX1 + 0.025, FY1 + 0.04, 0.66), "Quilt")
    b.solid("Solid.Sofa", (FX0, FY0, 0), (FX1 + 0.03, FY1 + 0.04, 0.95))
    b.mark("Sit.Sofa", (-1.95, FY0 + 0.55, 0.5), 0.0)
    return b

@prop
def longsofa():
    """A long sofa, a quilt folded on the seat."""
    b = At("LongSofa", (2.41, -0.9, 0), -math.pi / 2)
    FX0, FX1, FY0, FY1 = IX - 0.85, IX, -2.0, 0.2
    b.box("", (FX0, FY0, 0.08), (FX1 - 0.1, FY1, 0.32), "Sofa")
    b.box("", (FX0 + 0.02, FY0 + 0.16, 0.32), (FX1 - 0.28, FY1 - 0.16, 0.5), "Cushion")
    b.box("", (FX1 - 0.28, FY0, 0.08), (FX1, FY1, 0.95), "Sofa")
    for y0, y1 in [(FY0, FY0 + 0.16), (FY1 - 0.16, FY1)]:
        b.box("", (FX0, y0, 0.08), (FX1 - 0.1, y1, 0.66), "Sofa")
    b.box("", (FX0 - 0.02, -0.8, 0.3), (FX1 - 0.25, -0.2, 0.52), "Quilt")
    b.box("", (FX0 - 0.03, -0.75, 0.05), (FX0 + 0.01, -0.25, 0.52), "Quilt")
    for x in (FX0 + 0.05, FX1 - 0.12):
        for y in (FY0 + 0.05, FY1 - 0.1):
            b.box("", (x, y, 0), (x + 0.05, y + 0.05, 0.08), "DarkWood")
    b.solid("Solid.Sofa", (FX0 - 0.03, FY0, 0), (FX1, FY1, 0.95))
    b.mark("Sit.Sofa", (FX0 + 0.35, -0.9, 0.5), math.pi / 2)
    return b

@prop
def settle():
    """A high-backed wooden settle with two cushions, a quilt over its back."""
    b = At("Settle")
    b.box("", (-0.9, -0.3, 0.4), (0.9, 0.25, 0.45), "Wood")
    b.box("", (-0.9, 0.2, 0.45), (0.9, 0.3, 1.15), "Wood")
    for k in range(5):
        b.box("", (-0.86, 0.19, 0.55 + k * 0.12), (0.86, 0.2, 0.56 + k * 0.12), "DarkWood")
    for x0 in (-0.9, 0.84):
        b.box("", (x0, -0.3, 0), (x0 + 0.06, 0.3, 0.75), "DarkWood")
    b.box("", (-0.84, -0.3, 0.1), (0.84, -0.26, 0.4), "DarkWood")
    b.box("", (-0.92, 0.18, 1.15), (0.92, 0.32, 1.19), "DarkWood")
    for x0, x1 in [(-0.8, -0.02), (0.02, 0.8)]:
        b.box("", (x0, -0.25, 0.45), (x1, 0.18, 0.53), "Cushion")
    b.box("", (-0.5, 0.16, 0.86), (0.1, 0.34, 1.21), "Quilt")
    b.solid("Solid.Settle", (-0.92, -0.3, 0), (0.92, 0.34, 1.21))
    b.mark("Sit.Settle", (0.0, -0.08, 0.5), math.pi)
    return b

@prop
def armchair():
    """A deep armchair."""
    AX, AY = -IX + 0.5, -1.0
    b = At("Armchair", (AX, AY, 0), math.pi / 2)
    b.box("", (AX - 0.42, AY - 0.42, 0.1), (AX + 0.42, AY + 0.42, 0.42), "RugB")
    b.box("", (AX - 0.45, AY - 0.42, 0.1), (AX - 0.2, AY + 0.42, 1.0), "RugB")
    for y in (AY - 0.45, AY + 0.33):
        b.box("", (AX - 0.45, y, 0.1), (AX + 0.42, y + 0.12, 0.65), "RugB")
    b.box("", (AX - 0.2, AY - 0.33, 0.42), (AX + 0.4, AY + 0.33, 0.52), "Cushion")
    for x in (AX - 0.42, AX + 0.34):
        for y in (AY - 0.42, AY + 0.34):
            b.box("", (x, y, 0), (x + 0.07, y + 0.07, 0.1), "DarkWood")
    b.solid("Solid.Armchair", (AX - 0.45, AY - 0.45, 0), (AX + 0.42, AY + 0.45, 1.0))
    b.mark("Sit.Armchair", (AX + 0.1, AY, 0.52), -math.pi / 2)
    return b

@prop
def bench():
    """A backless bench for one side of a table: you sit on it facing its back, the table."""
    TX0, TX1, y0, y1 = -2.3, -0.7, -0.5, -0.15
    b = At("Bench", (-1.5, -0.325, 0), 0.0)
    b.box("", (TX0 + 0.05, y0, 0.48), (TX1 - 0.05, y1, 0.54), "Wood")
    for x in (TX0 + 0.12, TX1 - 0.18):
        b.box("", (x, y0 + 0.05, 0), (x + 0.06, y1 - 0.05, 0.48), "DarkWood")
    b.solid("Solid.Bench", (TX0 + 0.05, y0, 0), (TX1 - 0.05, y1, 0.54))
    b.mark("Sit.Bench", (-1.9, -0.32, 0.54), 0.0)
    return b

def stool(name, x, y, h, top):
    b = At(name, (x, y, 0), 0.0)
    b.cyl("", (x, y, h - top), (0, 0, 1), 0.2 if h < 0.6 else 0.18, top, "Wood", n=14)
    for k in range(3):
        a = 2 * math.pi * k / 3
        b.cyl("", (x + 0.13 * math.cos(a), y + 0.13 * math.sin(a), 0), (0, 0, 1), 0.025, h - top, "DarkWood", n=6)
    b.solid(f"Solid.{name}", (x - 0.2, y - 0.2, 0), (x + 0.2, y + 0.2, h))
    b.mark(f"Sit.{name}", (x, y, h), 0.0)
    return b

@prop
def lowstool():
    """A three-legged stool, facing whatever is at its back."""
    return stool("Stool", 0, 0, 0.52, 0.06)

@prop
def tallstool():
    """A tall stool for a workbench."""
    return stool("TallStool", 0, 0, 0.65, 0.05)

# --- Tables, chests and beds -----------------------------------------------------------------------
@prop
def table():
    """A kitchen table with a plate and a pot on it."""
    TX0, TX1, TY0, TY1 = -2.3, -0.7, 0.0, 0.95
    b = At("Table", (-1.5, 0.475, 0), 0.0)
    b.box("", (TX0, TY0, 0.78), (TX1, TY1, 0.84), "Wood")
    for x in (TX0 + 0.08, TX1 - 0.14):
        for y in (TY0 + 0.08, TY1 - 0.14):
            b.box("", (x, y, 0), (x + 0.06, y + 0.06, 0.78), "DarkWood")
    b.solid("Solid.Table", (TX0, TY0, 0), (TX1, TY1, 0.84))
    b.cyl("", (-1.5, 0.8, 0.84), (0, 0, 1), 0.12, 0.04, "Enamel", n=14)
    b.cyl("", (-1.1, 1.0, 0.84), (0, 0, 1), 0.045, 0.1, "Pot", n=10)
    return b

@prop
def lowtable():
    """A low table with a mug and a bowl."""
    b = At("LowTable", (-0.9, -1.05, 0), 0.0)
    b.box("", (-1.4, -1.6, 0.44), (-0.4, -0.5, 0.5), "Wood")
    for x in (-1.35, -0.5):
        for y in (-1.55, -0.6):
            b.box("", (x, y, 0), (x + 0.05, y + 0.05, 0.44), "DarkWood")
    b.solid("Solid.LowTable", (-1.4, -1.6, 0), (-0.4, -0.5, 0.5))
    b.cyl("", (-0.9, -1.05, 0.5), (0, 0, 1), 0.05, 0.1, "Enamel", n=10)
    b.cyl("", (-0.7, -0.8, 0.5), (0, 0, 1), 0.1, 0.05, "Pot", n=12)
    return b

@prop
def lampstand():
    """A square side table with a lamp."""
    b = At("Lampstand", (-0.65, -ID + 0.25, 0), math.pi)
    b.box("", (-0.85, -ID + 0.05, 0), (-0.45, -ID + 0.45, 0.62), "DarkWood")
    b.cyl("", (-0.65, -ID + 0.25, 0.62), (0, 0, 1), 0.06, 0.32, "Enamel", n=10, r2=0.03)
    b.cyl("", (-0.65, -ID + 0.25, 0.9), (0, 0, 1), 0.17, 0.2, "Lamp", n=14, r2=0.09)
    b.solid("Solid.Lampstand", (-0.85, -ID + 0.05, 0), (-0.45, -ID + 0.45, 0.62))
    return b

@prop
def roundlamp():
    """A round side table with a lamp."""
    b = At("RoundLamp", (-2.5, -0.25, 0), 0.0)
    b.cyl("", (-2.5, -0.25, 0), (0, 0, 1), 0.2, 0.55, "DarkWood", n=12)
    b.cyl("", (-2.5, -0.25, 0.55), (0, 0, 1), 0.04, 0.3, "Enamel", n=8)
    b.cyl("", (-2.5, -0.25, 0.82), (0, 0, 1), 0.16, 0.2, "Lamp", n=14, r2=0.08)
    b.solid("Solid.RoundLamp", (-2.7, -0.45, 0), (-2.3, -0.05, 0.55))
    return b

@prop
def dresser():
    """A chest of drawers, the top one sticking, a vase on it and a mirror over it."""
    b = At("Dresser", (IW - 0.275, 1.1, 0), -math.pi / 2)
    b.box("", (IW - 0.5, 0.5, 0), (IW, 1.7, 1.1), "DarkWood")
    for k in range(4):
        z = 0.1 + k * 0.25
        b.box("", (IW - 0.52, 0.56, z), (IW - 0.5, 1.64, z + 0.21), "Wood")
        for y in (0.8, 1.4):
            b.box("", (IW - 0.55, y - 0.04, z + 0.09), (IW - 0.52, y + 0.04, z + 0.12), "Steel")
    b.box("", (IW - 0.53, 0.56, 0.85), (IW - 0.48, 1.64, 1.06), "Wood")
    b.cyl("", (IW - 0.25, 0.8, 1.1), (0, 0, 1), 0.07, 0.25, "Pot", n=10, r2=0.04)
    b.box("", (IW - 0.02, 0.7, 1.4), (IW, 1.5, 2.0), "DarkWood")
    b.box("", (IW - 0.025, 0.76, 1.46), (IW - 0.02, 1.44, 1.94), "Glass")
    b.solid("Solid.Dresser", (IW - 0.55, 0.5, 0), (IW, 1.7, 1.1))
    return b

@prop
def trunk():
    """A sea trunk at the foot of a bed."""
    b = At("Trunk", (0, 0.625, LZ), 0.0)
    b.box("", (-0.55, 0.4, LZ), (0.55, 0.85, LZ + 0.5), "Pot")
    b.box("", (-0.57, 0.38, LZ + 0.45), (0.57, 0.87, LZ + 0.52), "DarkWood")
    for x in (-0.35, 0.35):
        b.box("", (x - 0.03, 0.37, LZ + 0.05), (x + 0.03, 0.88, LZ + 0.5), "Iron")
    b.solid("Solid.Trunk", (-0.57, 0.38, LZ), (0.57, 0.87, LZ + 0.52))
    return b

@prop
def lowbed():
    """A low bed for under a roof, its head at the back."""
    b = At("LowBed", (0, 2.025, LZ), 0.0)
    b.box("", (-0.9, 1.0, LZ), (0.9, ID - 0.05, LZ + 0.22), "DarkWood")
    b.box("", (-0.85, 1.05, LZ + 0.22), (0.85, ID - 0.1, LZ + 0.4), "Enamel")
    b.box("", (-0.88, 1.0, LZ + 0.3), (0.88, ID - 0.6, LZ + 0.44), "QuiltB")
    b.box("", (-0.88, 1.02, LZ + 0.44), (0.88, 1.5, LZ + 0.46), "Quilt")
    for x in (-0.45, 0.45):
        b.box("", (x - 0.32, ID - 0.55, LZ + 0.4), (x + 0.32, ID - 0.15, LZ + 0.55), "Paper")
    b.solid("Solid.LowBed", (-0.9, 1.0, LZ), (0.9, ID - 0.05, LZ + 0.46))
    b.mark("Lie.Bed", (0.0, 2.1, LZ + 0.4), math.pi)
    return b

@prop
def bed():
    """A bed with a headboard, its head at the back."""
    BX0, BX1, BY0, BY1 = -IX + 0.02, -IX + 1.7, 2.2, 4.4
    b = At("Bed", ((BX0 + BX1 + 0.02) / 2, (BY0 + BY1) / 2, 0), 0.0)
    b.box("", (BX0, BY0, 0), (BX1, BY1, 0.35), "DarkWood")
    b.box("", (BX0 + 0.03, BY0 + 0.03, 0.35), (BX1 - 0.03, BY1 - 0.03, 0.55), "Enamel")
    b.box("", (BX0, BY0, 0.45), (BX1 + 0.02, BY1 - 0.55, 0.6), "Quilt")
    b.box("", (BX0, BY0 - 0.02, 0.6), (BX1 + 0.02, BY0 + 0.5, 0.62), "QuiltB")
    for x in (BX0 + 0.4, BX1 - 0.4):
        b.box("", (x - 0.35, BY1 - 0.5, 0.55), (x + 0.35, BY1 - 0.1, 0.7), "Paper")
    b.box("", (BX0, BY1 - 0.05, 0), (BX1, BY1, 1.1), "DarkWood")
    b.solid("Solid.Bed", (BX0, BY0, 0), (BX1 + 0.02, BY1, 0.62))
    b.mark("Lie.Bed", (BX0 + 0.85, BY0 + 1.2, 0.6), math.pi)
    return b

@prop
def nightstand():
    """A bedside cupboard with a lamp."""
    BX1, BY1 = -IX + 1.7, 4.4
    b = At("Nightstand", (BX1 + 0.325, BY1 - 0.25, 0), 0.0)
    b.box("", (BX1 + 0.1, BY1 - 0.5, 0), (BX1 + 0.55, BY1, 0.6), "Wood")
    b.box("", (BX1 + 0.14, BY1 - 0.51, 0.08), (BX1 + 0.51, BY1 - 0.5, 0.5), "DarkWood")
    b.cyl("", (BX1 + 0.32, BY1 - 0.25, 0.6), (0, 0, 1), 0.11, 0.18, "Lamp", n=12, r2=0.06)
    b.solid("Solid.Nightstand", (BX1 + 0.1, BY1 - 0.5, 0), (BX1 + 0.55, BY1, 0.6))
    return b

@prop
def workbench():
    """A workbench with a radio set, a vice, tools, and a lamp on an arm."""
    WX0, WY0, WY1 = IX - 0.75, 2.0, L - T
    b = At("Workbench", ((WX0 + IX) / 2, (WY0 + WY1) / 2, 0), -math.pi / 2)
    b.box("", (WX0, WY0, 0.92), (IX, WY1, 0.98), "Wood")
    for x in (WX0 + 0.05, IX - 0.1):
        for y in (WY0 + 0.05, WY1 - 0.1):
            b.box("", (x, y, 0), (x + 0.06, y + 0.06, 0.92), "DarkWood")
    b.box("", (WX0 + 0.05, WY0 + 0.05, 0.25), (IX - 0.05, WY1 - 0.05, 0.28), "Wood")
    b.solid("Solid.Workbench", (WX0, WY0, 0), (IX, WY1, 0.98))
    b.box("", (IX - 0.55, 3.6, 0.98), (IX - 0.05, 4.4, 1.36), "Radio")
    for k in range(4):
        b.cyl("", (IX - 0.56, 3.75 + k * 0.17, 1.2), (-1, 0, 0), 0.035, 0.03, "Enamel" if k % 2 else "Iron", n=10)
    b.box("", (IX - 0.57, 3.7, 1.02), (IX - 0.555, 4.3, 1.1), "Lamp")
    b.cyl("", (IX - 0.3, 4.3, 1.36), (0, 0, 1), 0.006, 0.9, "Steel", n=4)
    b.box("", (WX0 + 0.1, 2.3, 0.98), (WX0 + 0.35, 2.55, 1.18), "Iron")
    b.box("", (WX0 + 0.05, 2.22, 1.1), (WX0 + 0.4, 2.63, 1.16), "Iron")
    for k in range(3):
        b.box("", (WX0 + 0.2, 2.9 + k * 0.2, 0.98), (WX0 + 0.5, 3.0 + k * 0.2, 1.02), ["Rug", "Steel", "DarkWood"][k])
    return b

# --- Rugs ----------------------------------------------------------------------------------------------
@prop
def ragrug():
    """A big rag rug."""
    b = At("RagRug", (-0.45, -1.3, 0), 0.0)
    b.rug(-2.1, -2.3, 1.2, -0.3, "Rug", "RugB")
    return b

@prop
def braidedrug():
    """An oval braided rug, round and round in three colours."""
    b = At("BraidedRug")
    n, rings = 40, 9
    for k in range(rings):
        s = 1.0 - k / rings
        z = 0.008 + k * 0.0008
        pts = [(1.5 * s * math.cos(2 * math.pi * i / n), 1.0 * s * math.sin(2 * math.pi * i / n), z) for i in range(n)]
        b.poly(pts, ["Rug", "Canvas", "RugB"][k % 3])
    ring = [(1.5 * math.cos(2 * math.pi * i / n), math.sin(2 * math.pi * i / n)) for i in range(n)]
    for i in range(n):
        (x0, y0), (x1, y1) = ring[i], ring[(i + 1) % n]
        b.poly([(x0, y0, 0), (x1, y1, 0), (x1, y1, 0.008), (x0, y0, 0.008)], "Rug")
    return b

@prop
def runner():
    """A narrow rug by a bed."""
    BX1 = -IX + 1.7
    b = At("Runner", (BX1 + 0.45, 3.1, 0), 0.0)
    b.rug(BX1 + 0.05, 2.3, BX1 + 0.85, 3.9, "QuiltB", "Rug")
    return b

# --- Small things ------------------------------------------------------------------------------------
@prop
def radio():
    """A wireless set."""
    b = At("Radio", (IW - 0.3, 1.375, 1.1), -math.pi / 2)
    b.box("", (IW - 0.45, 1.15, 1.1), (IW - 0.15, 1.6, 1.32), "Radio")
    b.cyl("", (IW - 0.45, 1.3, 1.21), (-1, 0, 0), 0.06, 0.005, "Iron", n=12)
    b.cyl("", (IW - 0.45, 1.48, 1.18), (-1, 0, 0), 0.025, 0.02, "Enamel", n=10)
    return b

@prop
def kettle():
    """A kettle and a teapot."""
    b = At("Kettle", (-0.75, CY + 0.3, 1.05), 0.0)
    b.cyl("", (-0.75, CY + 0.3, 1.05), (0, 0, 1), 0.09, 0.14, "Enamel", n=12, r2=0.07)
    b.cyl("", (-0.75, CY + 0.3, 1.19), (0, 0, 1), 0.02, 0.03, "Iron", n=6)
    b.cyl("", (-0.5, CY + 0.32, 1.05), (0, 0, 1), 0.07, 0.11, "Pot", n=12, r2=0.06)
    return b

@prop
def plant():
    """A potted plant to stand on the floor."""
    b = At("Plant", (0.9, -ID + 0.3, 0), 0.0)
    b.cyl("", (0.9, -ID + 0.3, 0), (0, 0, 1), 0.16, 0.3, "Pot", n=12, r2=0.2)
    for k in range(6):
        random.seed(k)
        b.xbox("", (0.9 + random.uniform(-0.1, 0.1), -ID + 0.3 + random.uniform(-0.1, 0.1), 0.55), (0.06, 0.06, 0.28), "Plant",
               Matrix.Rotation(random.uniform(-0.5, 0.5), 3, "X") @ Matrix.Rotation(random.uniform(0, 3), 3, "Z"))
    b.solid("Solid.Plant", (0.7, -ID + 0.1, 0), (1.1, -ID + 0.5, 0.8))
    return b

@prop
def potplant():
    """A small plant for a sill."""
    b = At("PotPlant")
    b.cyl("", (0, 0, 0), (0, 0, 1), 0.12, 0.2, "Pot", n=12)
    b.cyl("", (0, 0, 0.2), (0, 0, 1), 0.14, 0.2, "Plant", n=8, r2=0.05)
    return b

@prop
def wool():
    """A basket of wool."""
    b = At("Wool")
    b.cyl("", (0, 0, 0), (0, 0, 1), 0.2, 0.24, "Canvas", n=14, r2=0.23)
    for k, m in enumerate(("Coat", "QuiltB", "Paper", "Rug")):
        a = k * 1.6
        b.cyl("", (0.09 * math.cos(a), 0.09 * math.sin(a), 0.2), (0, 0, 1), 0.07, 0.1, m, n=10)
    b.solid("Solid.Wool", (-0.23, -0.23, 0), (0.23, 0.23, 0.32))
    return b

@prop
def sewingbox():
    """A sewing box, balls of wool on it."""
    b = At("SewingBox", (-2.35, -ID + 1.1, 0), math.pi)
    b.box("", (-2.55, -ID + 0.95, 0), (-2.15, -ID + 1.25, 0.2), "Cushion")
    b.box("", (-2.55, -ID + 0.95, 0.2), (-2.15, -ID + 1.25, 0.22), "Pot")
    for k, m in enumerate(("Coat", "QuiltB", "Paper")):
        b.cyl("", (-2.47 + k * 0.12, -ID + 1.1, 0.22), (0, 0, 1), 0.06, 0.06, m, n=10)
    return b

@prop
def books():
    """Books and magazines stacked on the floor."""
    b = At("Books", (1.9, -2.75, 0), 0.0)
    for k in range(5):
        b.box("", (1.75, -2.9, k * 0.05), (2.05 - 0.02 * (k % 2), -2.6, k * 0.05 + 0.045), ["Rug", "RugB", "Paper", "QuiltB", "Coat"][k])
    b.solid("Solid.Books", (1.75, -2.9, 0), (2.05, -2.6, 0.25))
    return b

# --- On the walls ----------------------------------------------------------------------------------------
@prop
def clock():
    """A wall clock."""
    b = At("Clock", (1.05, -ID, 2.6), math.pi)
    b.cyl("", (1.05, -ID, 2.6), (0, 1, 0), 0.17, 0.05, "DarkWood", n=16)
    b.cyl("", (1.05, -ID + 0.05, 2.6), (0, 1, 0), 0.14, 0.006, "Enamel", n=16)
    b.box("", (1.04, -ID + 0.055, 2.58), (1.06, -ID + 0.062, 2.72), "Iron")
    b.box("", (1.04, -ID + 0.055, 2.59), (1.15, -ID + 0.062, 2.61), "Iron")
    return b

@prop
def photos():
    """Three photographs in frames."""
    b = At("Photos", (-IW, -2.0, 1.65), math.pi / 2)
    for (y, z, a, c) in [(-2.3, 1.7, 0.34, 0.26), (-1.85, 1.85, 0.22, 0.3), (-1.9, 1.45, 0.26, 0.2)]:
        b.box("", (-IW, y - a / 2, z - c / 2), (-IW + 0.03, y + a / 2, z + c / 2), "DarkWood")
        b.box("", (-IW + 0.03, y - a / 2 + 0.03, z - c / 2 + 0.03), (-IW + 0.035, y + a / 2 - 0.03, z + c / 2 - 0.03), "Paper")
    return b

@prop
def calendar():
    """A calendar from the store."""
    b = At("Calendar", (0.7, ID, 1.65), 0.0)
    b.box("", (0.55, ID - 0.02, 1.45), (0.85, ID, 1.85), "Paper")
    b.box("", (0.55, ID - 0.025, 1.75), (0.85, ID - 0.02, 1.85), "Rug")
    return b

def build(a):
    """Give a prop its own scene: the mesh, its boxes and its empties."""
    name = "prop-" + a.name.lower()
    sc = fresh_scene(name)
    root = coll(name, sc.collection)
    a.b.finish(root)
    for n, lo, hi in a.solids:
        solid(root, n, lo, hi)
    for n, loc, rz in a.marks:
        empty(root, n, loc, rz, 0.35)
    return name

def build_all():
    return [build(fn()) for fn in PROPS]
