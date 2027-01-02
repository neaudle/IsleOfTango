# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The garrison Quonset: a corrugated half-barrel the garrison left behind,
# made over into a house. Wooden end walls, an arctic entry on the front,
# dormers for light, and one long room: kitchen, living, bed and workbench.
import bpy, math, random
from mathutils import Vector, Matrix
exec(open(LIB).read())

sc = fresh_scene("house-quonset")
root = coll("house-quonset", sc.collection)
hidden = coll("house-quonset-solids", root)
b = Builder()
solids = []
def box_solid(name, lo, hi):
    solids.append((name, Vector(lo), Vector(hi)))

R, KNEE, L, T = 3.0, 0.6, 5.0, 0.18        # arch radius, kneewall, half length, end wall
DOOR = (0.55, 2.4)
IR = R - 0.1                               # inside of the arch
arch_z = lambda x, r=R: KNEE + math.sqrt(max(r * r - x * x, 0.0))
DORMERS = [(-1.2, 0.0), (2.4, 1.2)]        # (y0, y1) on both sides
DZ = 2.35                                  # dormer roof height
WAVE, PITCH = 0.025, 0.2

def in_dormer(x, y, z):
    return any(a <= y <= c for a, c in DORMERS) and z < DZ + 0.02 and abs(x) > 0.1

# --- The arch: corrugated sheet outside, lined inside ---------------------------
N = 40
ys = [-L - 0.12 + i * 0.05 for i in range(int((2 * L + 0.24) / 0.05) + 1)]
for dy in DORMERS:
    ys = sorted(set(ys) | {dy[0], dy[1]})
angles = [math.pi * i / N for i in range(N + 1)]
def apt(a, y, r):
    return Vector((r * math.cos(a), y, KNEE + r * math.sin(a)))
for j in range(len(ys) - 1):
    y0, y1 = ys[j], ys[j + 1]
    r0 = R + WAVE * math.sin(2 * math.pi * y0 / PITCH); r1 = R + WAVE * math.sin(2 * math.pi * y1 / PITCH)
    for i in range(N):
        a0, a1 = angles[i], angles[i + 1]
        mid = apt((a0 + a1) / 2, (y0 + y1) / 2, R)
        if in_dormer(mid.x, mid.y, mid.z):
            continue
        b.poly("Arch", [apt(a0, y0, r0), apt(a0, y1, r1), apt(a1, y1, r1), apt(a1, y0, r0)], "Tin")
        if -L + T <= (y0 + y1) / 2 <= L - T:
            b.poly("ArchLining", [apt(a0, y0, IR), apt(a1, y0, IR), apt(a1, y1, IR), apt(a0, y1, IR)], "Lining")
# Seams where the sheets lap, and purlins showing inside.
for y in [-L + 0.05 + k * 1.2 for k in range(9)]:
    for i in range(N):
        a0, a1 = angles[i], angles[i + 1]
        mid = apt((a0 + a1) / 2, y, R)
        if in_dormer(mid.x, y, mid.z):
            continue
        b.poly("Arch", [apt(a0, y - 0.04, R + 0.04), apt(a0, y + 0.04, R + 0.04), apt(a1, y + 0.04, R + 0.04), apt(a1, y - 0.04, R + 0.04)], "Tin")
for k in range(1, 9):
    a = math.pi * k / 9
    p = apt(a, 0, IR - 0.05)
    if p.z < DZ + 0.1:
        continue
    b.box("ArchLining", (p.x - 0.05, -L + T, p.z - 0.05), (p.x + 0.05, L - T, p.z + 0.05), "DarkWood")
# Ribs: the steel arches every 2.4 m, shown inside.
for y in (-2.6, -0.2, 2.2):
    for i in range(N):
        a0, a1 = angles[i], angles[i + 1]
        mid = apt((a0 + a1) / 2, y, IR)
        if in_dormer(mid.x, y, mid.z):
            continue
        p = [apt(a0, y - 0.05, IR - 0.12), apt(a1, y - 0.05, IR - 0.12), apt(a1, y + 0.05, IR - 0.12), apt(a0, y + 0.05, IR - 0.12)]
        b.poly("ArchLining", list(reversed(p)), "Iron")
        b.poly("ArchLining", [apt(a0, y - 0.05, IR), apt(a0, y - 0.05, IR - 0.12), apt(a1, y - 0.05, IR - 0.12), apt(a1, y - 0.05, IR)], "Iron")
        b.poly("ArchLining", [apt(a1, y + 0.05, IR), apt(a1, y + 0.05, IR - 0.12), apt(a0, y + 0.05, IR - 0.12), apt(a0, y + 0.05, IR)], "Iron")

# Kneewalls: boarded, the arch bolted on top.
for s in (-1, 1):
    x = s * R
    b.box("Walls", (min(x, x - s * 0.15), -L, 0), (max(x, x - s * 0.15), L, KNEE), "Paint", mats={("x+" if s < 0 else "x-"): "LiningLow"})
    b.box("Walls", (min(x, x + s * 0.05), -L - 0.05, KNEE - 0.06), (max(x, x + s * 0.05), L + 0.05, KNEE + 0.02), "Trim")
    box_solid("Solid.Knee", (min(x, x - s * 0.15), -L, 0), (max(x, x - s * 0.15), L, KNEE))
    # The arch is too low to stand under near the wall: wall it off for the rover and everyone.
    box_solid("Vault.Arch", (min(x, x - s * 0.5), -L, KNEE), (max(x, x - s * 0.5), L, KNEE + 1.0))

# --- Dormers -----------------------------------------------------------------------
dormer_walls = []
for s in (-1, 1):
    for (y0, y1) in DORMERS:
        x_in = math.sqrt(R * R - (DZ - KNEE) ** 2)
        # Front wall with a window, standing on the kneewall.
        if s > 0:
            w = Wall((R, y0, KNEE), (0, 1, 0), (1, 0, 0), [(0, 0), (y1 - y0, 0), (y1 - y0, DZ - KNEE), (0, DZ - KNEE)], [(0.2, 0.35, y1 - y0 - 0.2, DZ - KNEE - 0.25)], 0.12)
        else:
            w = Wall((-R, y1, KNEE), (0, -1, 0), (-1, 0, 0), [(0, 0), (y1 - y0, 0), (y1 - y0, DZ - KNEE), (0, DZ - KNEE)], [(0.2, 0.35, y1 - y0 - 0.2, DZ - KNEE - 0.25)], 0.12)
        w.build(b, "Dormers", "Paint", "Lining")
        w.clad(b, "Dormers", "Paint")
        w.window(b, "Windows", w.holes[0], bars=(0, 1))
        dormer_walls.append(w)
        # Cheeks: the gap between the arch and the dormer's side.
        for y, flip in ((y0, False), (y1, True)):
            pts = [Vector((s * R, y, KNEE)), Vector((s * R, y, DZ))]
            xs = [x_in + (R - x_in) * k / 8 for k in range(9)]
            pts += [Vector((s * x, y, arch_z(x))) for x in xs]
            pts = [pts[0], pts[1]] + [Vector((s * x_in, y, DZ))] + [Vector((s * x, y, arch_z(x))) for x in xs[1:]]
            if (s > 0) != flip:
                pts = list(reversed(pts))
            b.poly("Dormers", pts, "Paint")
            b.poly("Dormers", list(reversed([p + Vector((0, -0.015 if flip else 0.015, 0)) for p in pts])), "Lining")
        # A little flat tin roof over it.
        xa, xb = sorted((s * (R + 0.15), s * (x_in - 0.05)))
        b.box("Dormers", (xa, y0 - 0.1, DZ), (xb, y1 + 0.1, DZ + 0.08), "Tin")
        b.box("Dormers", (xa, y0 - 0.1, DZ - 0.01), (xb, y1 + 0.1, DZ), "LiningLow")

# --- End walls -------------------------------------------------------------------------
def end_outline():
    pts = [(0.0, 0.0), (2 * R, 0.0)]
    for k in range(0, 25):
        a = math.pi * k / 24
        pts.append((R + R * math.cos(a), KNEE + R * math.sin(a)))
    return pts
win = lambda c, w, v0, v1: (c - w / 2, v0, c + w / 2, v1)
front = Wall((-R, -L, 0), (1, 0, 0), (0, -1, 0), end_outline(),
             [(R - DOOR[0], 0, R + DOOR[0], DOOR[1]), win(R - 1.75, 0.9, 1.05, 2.05), win(R + 1.75, 0.9, 1.05, 2.05), win(R, 0.7, 2.85, 3.3)], T)
back = Wall((R, L, 0), (-1, 0, 0), (0, 1, 0), end_outline(), [win(R, 1.3, 1.15, 2.25), win(R, 0.6, 2.75, 3.25)], T)
for i, w in enumerate((front, back)):
    w.build(b, "Walls", "Paint", "Lining")
    w.clad(b, "Cladding", "Paint")
    for h in w.holes:
        if h[1] > 0.01:
            w.window(b, "Windows", h, bars=(1, 1) if h[2] - h[0] > 1.0 else (0, 1))
    for lo, hi in w.solids("end", v_top=2.6):
        box_solid(f"Solid.End{i}", lo, hi)
    for (u0, v0, u1, v1), poly in w.cells():
        if v0 < 1.0:
            w.slab(b, "Lining", (u0, v0), (u1, min(1.0, v1)), w.t, w.t + 0.012, "LiningLow")
    # Flashing where the arch meets the wall.
    o = end_outline()[2:]
    for k in range(len(o) - 1):
        (ua, va), (ub, vb) = o[k], o[k + 1]
        b.poly("Trim", [w.at(ua, va, -0.02), w.at(ub, vb, -0.02), w.at(ub, vb, 0.05), w.at(ua, va, 0.05)][:: (1 if w is front else -1)], "Trim")
# The garrison's number, stencilled on the back wall long ago and painted over since.
FONT = {"4": ["1.1", "1.1", "111", "..1", "..1"], "2": ["111", "..1", "111", "1..", "111"], "B": ["11.", "1.1", "11.", "1.1", "11."], "-": ["...", "...", "111", "...", "..."]}
def stencil(w, text, u, v, px=0.09):
    for ci, ch in enumerate(text):
        for row, line in enumerate(FONT[ch]):
            for col, on in enumerate(line):
                if on == "1":
                    uu, vv = u + (ci * 4 + col) * px, v + (4 - row) * px
                    w.slab(b, "Cladding", (uu, vv), (uu + px * 0.92, vv + px * 0.92), -0.026, -0.02, "Stencil")
stencil(back, "B-42", R - 0.7, 0.35)

# --- Floor, skirt -----------------------------------------------------------------------------
def boards(group, x0, x1, y0, y1, z, w=0.16):
    n, p = 0, x0
    while p < x1 - 1e-3:
        q = min(p + w, x1)
        b.box(group, (p + 0.0015, y0, z - 0.03), (q - 0.0015, y1, z), "Floor" if n % 3 else "Wood", skip=("z-",))
        p = q; n += 1
    b.box(group, (x0, y0, z - 0.2), (x1, y1, z - 0.028), "DarkWood")
boards("Floor", -R + 0.15, R - 0.15, -L + T, L - T, 0.0)
for (x0, y0, x1, y1) in [(-R, -L, R, L)]:
    b.box("Skirt", (x0 + 0.03, y0 + 0.03, -1.8), (x1 - 0.03, y1 - 0.03, -0.2), "Skirting", skip=("z+", "z-"))
    b.box("Skirt", (x0 - 0.03, y0 - 0.03, -0.22), (x1 + 0.03, y1 + 0.03, -0.02), "Trim", skip=("z-",))

# --- Arctic entry (as on the gable) -------------------------------------------------------------
EW, ED, ET, EH0, EH1 = 1.25, L + 1.7, 0.15, 2.9, 2.68
EL = ED - L
etop = lambda y: EH0 - (-L - y) / EL * (EH0 - EH1)
ef = Wall((-EW, -ED, 0), (1, 0, 0), (0, -1, 0), [(0, 0), (2 * EW, 0), (2 * EW, EH1), (0, EH1)], [(EW - DOOR[0], 0, EW + DOOR[0], DOOR[1])], ET)
el = Wall((-EW, -L, 0), (0, -1, 0), (-1, 0, 0), [(0, 0), (EL - ET, 0), (EL - ET, etop(-ED + ET)), (0, EH0)], [], ET)
er = Wall((EW, -ED + ET, 0), (0, 1, 0), (1, 0, 0), [(0, 0), (EL - ET, 0), (EL - ET, EH0), (0, etop(-ED + ET))], [win(EL / 2, 0.6, 1.3, 2.1)], ET)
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
u0, v0, u1, v1 = front.holes[0]
for lo, hi in [((u0 - 0.1, 0), (u0, v1 + 0.1)), ((u1, 0), (u1 + 0.1, v1 + 0.1)), ((u0 - 0.1, v1), (u1 + 0.1, v1 + 0.12))]:
    front.slab(b, "Trim", lo, hi, front.t, front.t + 0.03, "Trim")
for uu in (u0 - 0.1, u1 + 0.02):
    front.slab(b, "Trim", (uu, 0.55), (uu + 0.08, 1.15), front.t + 0.03, front.t + 0.034, "Wood")
a0, a1 = Vector((0, -L + 0.02, EH0 + 0.04)), Vector((0, -ED - 0.3, EH1 - 0.03))
b.poly("Roof", [Vector((-EW - 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a0.y, a0.z + 0.1)), Vector((-EW - 0.25, a0.y, a0.z + 0.1))], "Tin")
b.poly("Roof", [Vector((-EW - 0.25, a0.y, a0.z)), Vector((EW + 0.25, a0.y, a0.z)), Vector((EW + 0.25, a1.y, a1.z)), Vector((-EW - 0.25, a1.y, a1.z))], "LiningLow")
b.poly("Roof", [Vector((-EW - 0.25, a1.y, a1.z)), Vector((-EW - 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z + 0.1)), Vector((EW + 0.25, a1.y, a1.z))], "Trim")
d = (a0 - a1).normalized()
for k in range(12):
    x = -EW - 0.13 + k * 0.24
    if x > EW + 0.2:
        break
    c = Vector((x, 0, 0)) + (a0 + a1) / 2 + Vector((0, 0, 0.115))
    b.xbox("Roof", c, (0.018, (a0 - a1).length / 2, 0.015), "Tin", Matrix((Vector((1, 0, 0)), d, d.cross(Vector((1, 0, 0))) * -1)).transposed())
boards("Floor", -EW + ET, EW - ET, -ED + ET, -L, 0.0)
b.box("Skirt", (-EW + 0.03, -ED + 0.03, -1.8), (EW - 0.03, -L, -0.2), "Skirting", skip=("z+", "z-"))
b.box("Skirt", (-EW - 0.03, -ED - 0.03, -0.22), (EW + 0.03, -L, -0.02), "Trim", skip=("z-",))
# Entry things: a bench, coats on pegs, boots, a float and a net bag of floats.
EIW = EW - ET
b.box("Entry", (EIW - 0.4, -ED + ET + 0.2, 0.46), (EIW, -L - 0.1, 0.52), "Wood")
for y in (-ED + ET + 0.3, -L - 0.2):
    b.box("Entry", (EIW - 0.35, y - 0.03, 0), (EIW - 0.05, y + 0.03, 0.46), "DarkWood")
box_solid("Solid.EntryBench", (EIW - 0.4, -ED + ET + 0.2, 0), (EIW, -L - 0.1, 0.52))
b.box("Entry", (-EIW, -ED + ET + 0.2, 1.75), (-EIW + 0.04, -L - 0.1, 1.85), "Wood")
for i, (y, m) in enumerate([(-6.35, "CoatB"), (-5.85, "Coat"), (-5.4, "Canvas")]):
    b.xbox("Entry", (-EIW + 0.16, y, 1.35), (0.1, 0.19, 0.42), m, Matrix.Rotation(0.06 * (i - 1), 3, "Z"))
    b.xbox("Entry", (-EIW + 0.14, y, 1.7), (0.08, 0.12, 0.08), m)
for y in (-6.1, -5.92, -5.6, -5.42):
    b.box("Entry", (-EIW + 0.05, y - 0.06, 0), (-EIW + 0.35, y + 0.06, 0.1), "Rubber")
    b.box("Entry", (-EIW + 0.03, y - 0.06, 0.1), (-EIW + 0.12, y + 0.06, 0.38), "Rubber")
box_solid("Solid.Coats", (-EIW, -ED + ET + 0.2, 0), (-EIW + 0.4, -L - 0.1, 0.4))
for k, (dy, dz) in enumerate([(0, 0), (0.22, 0.05), (0.1, 0.24)]):
    b.cyl("Entry", (EIW - 0.2, -L - 0.55 + dy, 0.62 + dz), (0, 0, 1), 0.11, 0.2, ["Rug", "Enamel", "Cushion"][k], n=12)

# --- Inside: kitchen at the door end -------------------------------------------------------------
IX = R - 0.15
def rug(x0, y0, x1, y1, m, border):
    b.box("Rugs", (x0, y0, 0.0), (x1, y1, 0.012), border, skip=("z-",))
    b.box("Rugs", (x0 + 0.12, y0 + 0.12, 0.012), (x1 - 0.12, y1 - 0.12, 0.016), m, skip=("z-",))
# Counter along the left kneewall, with open shelves following the arch above it.
CX, CY0, CY1 = -IX, -L + T + 0.05, -2.75
b.box("Kitchen", (CX, CY0, 0), (CX + 0.62, CY1, 0.1), "DarkWood")
b.box("Kitchen", (CX, CY0, 0.1), (CX + 0.58, CY1, 1.0), "Wood")
b.box("Kitchen", (CX, CY0, 1.0), (CX + 0.65, CY1, 1.05), "Counter")
for k in range(3):
    y = CY0 + 0.05 + k * 0.7
    b.box("Kitchen", (CX + 0.58, y, 0.15), (CX + 0.6, y + 0.64, 0.95), "Door" if k % 2 == 0 else "Trim")
SINK = -3.55
b.box("Kitchen", (CX + 0.1, SINK - 0.35, 0.86), (CX + 0.55, SINK + 0.35, 1.052), "Steel")
b.cyl("Kitchen", (CX + 0.06, SINK, 1.05), (0, 0, 1), 0.02, 0.32, "Steel", n=8)
b.cyl("Kitchen", (CX + 0.06, SINK, 1.37), (1, 0, 0), 0.018, 0.2, "Steel", n=8)
box_solid("Solid.Counter", (CX, CY0, 0), (CX + 0.65, CY1, 1.05))
for z in (1.6, 2.0):
    x = -math.sqrt(IR * IR - (z - KNEE) ** 2) + 0.02
    b.box("Kitchen", (x, CY0, z), (x + 0.3, CY1, z + 0.03), "Wood")
    for k in range(6):
        y = CY0 + 0.15 + k * 0.33
        b.cyl("Kitchen", (x + 0.15, y, z + 0.03), (0, 0, 1), 0.06, 0.12 + 0.04 * (k % 2), ["Enamel", "Pot", "Counter", "RugB", "Glass", "Enamel"][k], n=10)
# The oil range on the right, its flue out through the arch.
SX, SY = 2.2, -3.6
b.box("Stove", (SX - 0.4, SY - 0.42, 0.12), (SX + 0.35, SY + 0.42, 0.85), "Enamel")
b.box("Stove", (SX - 0.41, SY - 0.35, 0.2), (SX - 0.4, SY + 0.35, 0.7), "Iron")
b.box("Stove", (SX - 0.43, SY - 0.45, 0.85), (SX + 0.37, SY + 0.45, 0.9), "Iron")
for dy in (-0.2, 0.2):
    b.cyl("Stove", (SX - 0.05, SY + dy, 0.9), (0, 0, 1), 0.13, 0.01, "Steel", n=16)
b.cyl("Stove", (SX - 0.05, SY - 0.2, 0.91), (0, 0, 1), 0.1, 0.14, "Steel", n=14, r2=0.07)
b.cyl("Stove", (SX - 0.05, SY + 0.2, 0.91), (0, 0, 1), 0.14, 0.18, "Pot", n=14)
for dx in (-0.35, 0.3):
    for dy in (-0.38, 0.38):
        b.box("Stove", (SX + dx - 0.03, SY + dy - 0.03, 0), (SX + dx + 0.03, SY + dy + 0.03, 0.12), "Iron")
b.cyl("Stove", (SX + 0.15, SY, 0.9), (0, 0, 1), 0.075, arch_z(SX + 0.15) - 0.9 + 0.6, "Iron", n=12)
b.cyl("Stove", (SX + 0.15, SY, arch_z(SX + 0.15) + 0.5), (0, 0, 1), 0.13, 0.08, "Iron", n=12)
box_solid("Solid.Stove", (SX - 0.45, SY - 0.45, 0), (SX + 0.4, SY + 0.45, 0.9))
# A fuel can and a kettle.
b.box("Stove", (SX - 0.2, SY + 0.6, 0), (SX + 0.2, SY + 0.85, 0.5), "Rug")
b.cyl("Stove", (SX, SY + 0.72, 0.5), (0, 0, 1), 0.03, 0.05, "Steel", n=8)

# --- Living in the middle -------------------------------------------------------------------------
# Shelves on the curve above the sofa: books, a shell, a photograph.
for z in (1.85,):
    x = math.sqrt(IR * IR - (z - KNEE) ** 2) - 0.32
    b.box("Shelves", (x, -2.0, z), (x + 0.3, 0.2, z + 0.03), "Wood")
    yy = -1.9
    random.seed(4)
    while yy < 0.0:
        t = random.uniform(0.04, 0.07); h = random.uniform(0.18, 0.28)
        b.box("Shelves", (x + 0.05, yy, z + 0.03), (x + 0.25, yy + t, z + 0.03 + h), random.choice(["Rug", "RugB", "QuiltB", "Paper", "Coat", "Quilt"]))
        yy += t + 0.005
        if random.random() < 0.08:
            yy += 0.2

# --- The far end: a curtain across for the bed, and the workbench --------------------------------------
CUR = 1.4
for k in range(12):
    x = -IX + 0.1 + k * 0.19
    b.xbox("Curtain", (x, CUR + (0.03 if k % 2 else -0.03), 1.3), (0.1, 0.025, 1.25), "Quilt" if k % 4 < 2 else "Cushion")
b.cyl("Curtain", (-IX, CUR, 2.58), (1, 0, 0), 0.015, 2.4, "Iron", n=6)
box_solid("Solid.Curtain", (-IX, CUR - 0.06, 0), (-IX + 2.4, CUR + 0.06, 2.55))
# Lamps hung from the ridge.
b.cyl("Lamps", (0, -1.0, arch_z(0) - 0.1), (0, 0, -1), 0.012, 0.7, "Iron", n=6, caps=False)
b.cyl("Lamps", (0, -1.0, arch_z(0) - 0.8), (0, 0, -1), 0.06, 0.2, "Lamp", n=14, r2=0.24)
b.cyl("Lamps", (0, 3.0, arch_z(0) - 0.1), (0, 0, -1), 0.012, 0.9, "Iron", n=6, caps=False)
b.cyl("Lamps", (0, 3.0, arch_z(0) - 1.0), (0, 0, -1), 0.06, 0.18, "Lamp", n=14, r2=0.2)
objs = b.finish(root)

# --- Markers for the game ----------------------------------------------------------------------------
# The arch, as far as cameras and anything else overhead is concerned.
for s_ in (-1, 1):
    z0 = KNEE + 1.0
    while z0 < 2.6:
        x = math.sqrt(R * R - (z0 + 0.5 - KNEE) ** 2) - 0.05
        box_solid("Vault.Shoulder", (min(s_ * x, s_ * (R + 0.05)), -L - 0.1, z0), (max(s_ * x, s_ * (R + 0.05)), L + 0.1, z0 + 0.5))
        z0 += 0.5
z0 = 2.6
while z0 < KNEE + R:
    x = math.sqrt(max(R * R - (z0 - KNEE) ** 2, 0)) + 0.05
    box_solid("Vault.Roof", (-x, -L - 0.1, z0), (x, L + 0.1, min(z0 + 0.35, KNEE + R + 0.1)))
    z0 += 0.35
box_solid("Vault.EntryRoof", (-EW - 0.25, -ED - 0.3, EH1), (EW + 0.25, -L, EH0 + 0.15))
box_solid("Floor.Main", (-R, -L, -0.2), (R, L, 0.0))
box_solid("Floor.Entry", (-EW, -ED, -0.2), (EW, -L, 0.0))
for name, lo, hi in solids:
    solid(hidden, name, lo, hi)
marks = coll("house-quonset-marks", root)
hinges = [("Door.Outer", (-DOOR[0] + 0.01, -ED + ET / 2, 0)), ("Door.Inner", (-DOOR[0] + 0.01, -L + T / 2, 0))]
for name, loc in hinges:
    empty(marks, name, loc, 0.0, 0.4)
empty(marks, "Flue", (SX + 0.15, SY, arch_z(SX + 0.15) + 0.58), 0.0, 0.3)
for name, loc, rz in [
    ("Stand.Stove", (SX - 0.95, SY, 0), -math.pi / 2),
    ("Stand.Sink", (CX + 1.15, SINK, 0), math.pi / 2),
    ("Stand.Coats", (-0.2, -5.9, 0), math.pi / 2),
]:
    empty(marks, name, loc, rz, 0.35)
# The furniture and things that differ from house to house, as in the gable.
SLOTS = [
    ("LongSofa|Settle", (2.41, -0.9, 0), -math.pi / 2),
    ("LowTable", (-0.9, -1.05, 0), 0.0),
    ("Stool", (0.2, -1.1, 0), math.pi / 2),
    ("Stool", (-0.9, 0.2, 0), math.pi),
    ("Armchair", (-IX + 0.5, -1.0, 0), math.pi / 2),
    ("RoundLamp|Lampstand", (-2.5, -0.25, 0), math.pi / 2),
    ("Wool|Books|none", (-2.45, -1.9, 0), 0.0),
    ("RagRug|BraidedRug", (-0.2, -0.85, 0), 0.0),
    ("Bed", (-1.98, 3.3, 0), 0.0),
    ("Nightstand", (-0.825, 4.15, 0), 0.0),
    ("Runner|none", (-0.7, 3.1, 0), 0.0),
    ("Workbench", (2.475, 3.41, 0), -math.pi / 2),
    ("TallStool", (1.75, 3.2, 0), -math.pi / 2),
    ("PotPlant|none", (IX - 0.02, 0.6, KNEE + 0.02), 0.0),
    ("Clock", (-1.0, -L + T, 2.55), math.pi),
    ("Photos|Calendar", (1.2, -L + T, 2.5), math.pi),
]
for slot, loc, rz in SLOTS:
    empty(marks, "Prop." + slot, loc, rz, 0.3, "SINGLE_ARROW")
for w in [front, back, er] + dormer_walls:
    for h in w.holes:
        if h[1] < 0.01:
            continue
        u0, v0, u1, v1 = h
        c = w.at((u0 + u1) / 2, (v0 + v1) / 2, 0.11)
        ang = math.atan2(w.n.y, w.n.x) - math.pi / 2
        e = empty(marks, f"Pane.{len([o for o in marks.objects if o.name.startswith('Pane')])}", c, ang, 0.5, "CUBE")
        e.scale = ((u1 - u0) / 2, 0.02, (v1 - v0) / 2)
# Preview the door leaves in place, from the gable's file.
preview = coll("house-quonset-preview", root)
leafmesh = bpy.data.meshes.get("DoorLeaf")
if leafmesh:
    for name, loc in hinges:
        inst = bpy.data.objects.new(name + ".preview", leafmesh)
        inst.location = loc
        preview.objects.link(inst)
for k, (slot, loc, rz) in enumerate(SLOTS):
    preview_prop(preview, f"Prop{k}", slot, loc, rz)
print("built", len(objs), "groups", len(solids), "solids", sum(len(o.data.polygons) for o in objs.values()), "faces")
