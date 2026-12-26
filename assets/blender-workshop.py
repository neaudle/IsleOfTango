# Workshop floor props for sim_preview (crates/sim_preview/src/workshop_floor.rs).
# Original models built from primitives; no imported or generated assets.
# Run headless in Blender; writes one GLB per prop into BLENDER_MCP_OUTPUT
# (or ./out). Game frame: X right, Y up, +Z the side people work from.
# Origin on the floor under the middle of each prop, metres.
import bpy, math, os
from mathutils import Matrix, Vector

OUT = os.environ.get("BLENDER_MCP_OUTPUT", "out")

GREEN = 0x5D7A6A
CREAM = 0xD9CFB5
OXIDE = 0x9A4A35
STEEL = 0x8B949A
BRIGHT = 0xC3CACD
IRON = 0x2D3134
BRASS = 0xB8924A
RUBBER = 0x1E2022
YELLOW = 0xD9A62E
TEAL = 0x4F7F7C
ORANGE = 0xE0782A
WOOD = 0x74503D
PALE = 0xD4C4A1
RED = 0xB23A2E
BOTTLE = 0x3F6B4A
BLUE = 0x3D5A78
SLATE = 0x56636B
TAG = 0xF1EAD2
OIL = 0x15171A

_mats = {}
_parts = []
_made = []


def srgb(c):
    c = c / 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def mat(hexc, rough=0.85, metal=0.0, emit=0.0):
    key = (hexc, rough, metal, emit)
    if key in _mats:
        return _mats[key]
    m = bpy.data.materials.new("ws_%06x%s" % (hexc, "_glow" if emit else ""))
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    col = (srgb(hexc >> 16 & 255), srgb(hexc >> 8 & 255), srgb(hexc & 255), 1)
    b.inputs["Base Color"].default_value = col
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if emit:
        b.inputs["Emission Color"].default_value = col
        b.inputs["Emission Strength"].default_value = emit
    m.diffuse_color = col
    _mats[key] = m
    return m


def rot(yaw=0.0, tilt=0.0, roll=0.0):
    """Game-frame rotation in degrees: yaw about up, tilt about X, roll about Z."""
    return (
        Matrix.Rotation(math.radians(yaw), 4, "Z")
        @ Matrix.Rotation(math.radians(tilt), 4, "X")
        @ Matrix.Rotation(math.radians(-roll), 4, "Y")
    )


def _finish(c, x, y, z, r, **kw):
    o = bpy.context.active_object
    o.matrix_world = Matrix.Translation(Vector((x, -z, y))) @ r @ o.matrix_world
    o.data.materials.append(mat(c, **kw))
    _parts.append(o)
    return o


def box(c, x, y, z, w, h, l, r=None, **kw):
    """A box centred at game (x, y, z), w along X, h up, l along Z."""
    bpy.ops.mesh.primitive_cube_add(size=1)
    o = bpy.context.active_object
    o.matrix_world = Matrix.Diagonal(Vector((w, l, h, 1)))
    return _finish(c, x, y, z, r or Matrix.Identity(4), **kw)


def cyl(c, x, y, z, rad, h, axis="y", segs=10, r2=None, r=None, **kw):
    """A cylinder or cone centred at game (x, y, z) along a game axis."""
    bpy.ops.mesh.primitive_cone_add(
        vertices=segs, radius1=rad, radius2=rad if r2 is None else r2, depth=h
    )
    o = bpy.context.active_object
    if axis == "x":
        o.matrix_world = Matrix.Rotation(math.radians(90), 4, "Y")
    elif axis == "z":
        o.matrix_world = Matrix.Rotation(math.radians(90), 4, "X")
    return _finish(c, x, y, z, r or Matrix.Identity(4), **kw)


def ring(c, x, y, z, rad, thick, axis="y", segs=14, r=None, **kw):
    bpy.ops.mesh.primitive_torus_add(
        major_radius=rad, minor_radius=thick, major_segments=segs, minor_segments=5
    )
    o = bpy.context.active_object
    if axis == "x":
        o.matrix_world = Matrix.Rotation(math.radians(90), 4, "Y")
    elif axis == "z":
        o.matrix_world = Matrix.Rotation(math.radians(90), 4, "X")
    return _finish(c, x, y, z, r or Matrix.Identity(4), **kw)


def rod(c, a, b, rad, segs=6, **kw):
    """A thin cylinder from game point a to game point b."""
    a, b = Vector(a), Vector(b)
    d = b - a
    bpy.ops.mesh.primitive_cone_add(vertices=segs, radius1=rad, radius2=rad, depth=d.length)
    o = bpy.context.active_object
    bl = Vector((d.x, -d.z, d.y))
    o.matrix_world = bl.to_track_quat("Z", "Y").to_matrix().to_4x4()
    m = (a + b) / 2
    return _finish(c, m.x, m.y, m.z, Matrix.Identity(4), **kw)


def tag(x, y, z, r=None):
    box(TAG, x, y, z, 0.09, 0.13, 0.012, r)


def caster(x, z, y=0.07):
    cyl(RUBBER, x, y, z, 0.07, 0.05, "x", 8)


def save(name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in _parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = _parts[0]
    bpy.ops.object.join()
    o = bpy.context.active_object
    o.name = name
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
    os.makedirs(OUT, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(OUT, name + ".glb"),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
    )
    lo = [min(v.co[i] for v in o.data.vertices) for i in range(3)]
    hi = [max(v.co[i] for v in o.data.vertices) for i in range(3)]
    print("MODEL %s tris=%d x=%.2f..%.2f z=%.2f..%.2f h=%.2f" % (name, tris, lo[0], hi[0], -hi[1], -lo[1], hi[2]))
    _parts.clear()
    _made.append(o)
    return o


# ---------------------------------------------------------------- the props


def service_lift():
    """A scissor lift table, up, with a wheel off, a drip tray and a creeper."""
    box(IRON, 0, 0.06, 0, 1.7, 0.12, 2.9)
    for sx in (-0.78, 0.78):
        box(YELLOW, sx, 0.13, 0, 0.1, 0.03, 2.9)
        for t in (19, -19):
            box(BLUE, sx * 0.86, 0.56, 0, 0.09, 0.1, 2.7, rot(tilt=t))
        cyl(STEEL, sx * 0.86, 0.56, 0, 0.06, 0.14, "x", 8)
    rod(BRIGHT, (0, 0.18, -0.9), (0, 0.82, 0.25), 0.05)
    rod(IRON, (0, 0.16, -1.05), (0, 0.5, -0.45), 0.08)
    # the deck: chequer plate with a yellow lip and wheel chocks
    box(SLATE, 0, 1.02, 0, 2.0, 0.1, 3.1)
    for sx in (-1.0, 1.0):
        box(YELLOW, sx, 1.03, 0, 0.06, 0.14, 3.1)
    for z in (-0.5, 0.5):
        box(OXIDE, 0.55, 1.12, z * 2.3, 0.4, 0.1, 0.14, rot(tilt=20 * (1 if z > 0 else -1)))
    box(WOOD, -0.55, 1.13, 0.2, 0.5, 0.12, 0.5)
    # pump with its foot pedal and a patched hose
    box(BLUE, 1.25, 0.3, -1.1, 0.4, 0.6, 0.5)
    box(CREAM, 1.25, 0.45, -0.84, 0.22, 0.12, 0.02)
    box(IRON, 1.25, 0.05, -0.6, 0.22, 0.06, 0.4, rot(tilt=-8))
    rod(RUBBER, (1.1, 0.5, -1.1), (0.5, 0.1, -1.2), 0.03)
    box(TEAL, 0.8, 0.3, -1.15, 0.1, 0.08, 0.08)
    # the wheel that is off, leaning on the frame, and its nuts in a tin
    lean = rot(yaw=12, tilt=0, roll=14)
    cyl(RUBBER, -1.32, 0.42, 0.9, 0.42, 0.3, "x", 12, r=lean)
    cyl(CREAM, -1.3, 0.42, 0.9, 0.22, 0.32, "x", 8, r=lean)
    cyl(STEEL, -1.45, 0.05, 0.25, 0.11, 0.09, "y", 8)
    for i in range(4):
        cyl(BRIGHT, -1.45 + 0.04 * math.cos(i * 1.6), 0.1, 0.25 + 0.04 * math.sin(i * 1.6), 0.018, 0.02, "y", 6, metal=0.6)
    # drip tray with yesterday's oil, and the creeper pulled half out
    box(STEEL, 0.15, 0.025, 1.9, 0.8, 0.05, 0.6)
    box(OIL, 0.15, 0.052, 1.9, 0.66, 0.01, 0.46, rough=0.25)
    box(WOOD, -0.6, 0.12, -1.95, 0.55, 0.05, 1.3, rot(yaw=18))
    box(OXIDE, -0.42, 0.17, -2.45, 0.4, 0.08, 0.22, rot(yaw=18))
    for sx, sz in ((-0.8, -1.5), (-0.28, -1.65), (-0.95, -2.3), (-0.4, -2.5)):
        cyl(RUBBER, sx, 0.05, sz, 0.05, 0.04, "x", 6)
    # a trouble lamp hung on the deck edge
    cyl(YELLOW, 1.02, 0.86, 0.9, 0.06, 0.26, "y", 6)
    cyl(CREAM, 1.02, 0.68, 0.9, 0.07, 0.12, "y", 6, emit=1.5)
    rod(RUBBER, (1.02, 1.0, 0.9), (1.25, 0.6, -0.85), 0.015, 4)
    save("service_lift")


def tool_chest():
    """A rolling chest in chipped red, one drawer left open."""
    for sx in (-0.45, 0.45):
        for sz in (-0.22, 0.22):
            caster(sx, sz)
    box(RED, 0, 0.62, 0, 1.15, 0.92, 0.62)
    box(IRON, 0, 0.16, 0, 1.17, 0.04, 0.64)
    for i, y in enumerate((0.3, 0.48, 0.66, 0.84, 0.98)):
        out = 0.3 if i == 3 else 0.0
        box(0x9B2F26, 0, y, 0.315 + out / 2, 1.05, 0.14 if i < 4 else 0.1, 0.02 + out)
        box(BRIGHT, 0, y + 0.03, 0.335 + out, 0.8, 0.025, 0.03, metal=0.5)
    # what is in the open drawer
    for k, c in enumerate((BRIGHT, BRIGHT, TEAL, YELLOW, BRIGHT, ORANGE)):
        box(c, -0.4 + k * 0.16, 0.925, 0.45, 0.05, 0.03, 0.22 - 0.02 * (k % 3), rot(yaw=6 * (k % 2)))
    # top box with its lid up, a replacement lid in plain steel
    box(RED, 0, 1.24, -0.05, 1.05, 0.3, 0.5)
    box(STEEL, 0, 1.6, -0.34, 1.05, 0.5, 0.04, rot(tilt=-12))
    box(IRON, 0, 1.4, 0.05, 0.95, 0.02, 0.36)
    for k, c in enumerate((BRIGHT, WOOD, BRIGHT, YELLOW)):
        box(c, -0.3 + k * 0.2, 1.43, 0.06, 0.06, 0.04, 0.3, rot(yaw=-10 + 7 * k))
    # a flask and a rag on the side tray
    box(IRON, 0.72, 0.9, 0, 0.3, 0.03, 0.5)
    cyl(BOTTLE, 0.72, 1.06, -0.1, 0.07, 0.3, "y", 8)
    cyl(BRIGHT, 0.72, 1.23, -0.1, 0.06, 0.05, "y", 8)
    box(0xC8A68A, 0.72, 0.93, 0.14, 0.22, 0.03, 0.16, rot(yaw=25))
    tag(-0.5, 1.0, 0.33)
    save("tool_chest")


def welding_bay():
    """Steel table with a bicycle frame in a jig, bottles on a trolley, a screen."""
    # table
    box(SLATE, 0, 1.08, 0, 2.3, 0.08, 1.2, metal=0.3, rough=0.6)
    for sx in (-1.05, 1.05):
        for sz in (-0.5, 0.5):
            box(IRON, sx, 0.52, sz, 0.09, 1.04, 0.09)
    box(IRON, 0, 0.3, -0.5, 2.1, 0.07, 0.07)
    box(IRON, 0, 0.22, 0, 2.1, 0.04, 1.0)
    box(OIL, -0.3, 1.122, 0.2, 0.7, 0.005, 0.5)  # scorch
    # offcuts under the table
    for k in range(5):
        box((STEEL, OXIDE, BRIGHT)[k % 3], -0.8 + k * 0.33, 0.29, 0.1 * (k % 2), 0.08, 0.08, 0.7 - 0.1 * k, rot(yaw=4 * k))
    # jig: two uprights and a bar, holding a frame
    for sx in (-0.75, 0.55):
        box(BLUE, sx, 1.4, -0.3, 0.08, 0.6, 0.08)
        box(YELLOW, sx, 1.68, -0.3, 0.14, 0.08, 0.14)
    A, B, C, D, E = (-0.72, 1.7, -0.3), (0.5, 1.72, -0.3), (0.15, 1.22, -0.3), (-0.55, 1.25, -0.3), (0.75, 1.3, -0.3)
    rod(OXIDE, A, B, 0.03)  # top tube
    rod(OXIDE, B, C, 0.03)
    rod(TEAL, A, C, 0.035)  # the tube from another bike
    rod(OXIDE, A, D, 0.03)
    rod(BRIGHT, C, D, 0.022, metal=0.5)
    rod(BRIGHT, B, E, 0.022, metal=0.5)
    rod(BRIGHT, C, E, 0.022, metal=0.5)
    cyl(BRIGHT, 0.15, 1.22, -0.3, 0.06, 0.1, "z", 8, metal=0.5)
    # mask, gloves, clamp, wire brush, rods in a tin
    box(IRON, 0.75, 1.26, 0.25, 0.3, 0.28, 0.26, rot(yaw=-25, tilt=-10))
    box(BOTTLE, 0.82, 1.3, 0.37, 0.16, 0.07, 0.02, rot(yaw=-25, tilt=-10), rough=0.2)
    box(0xB98A55, -0.85, 1.15, 0.35, 0.24, 0.06, 0.34, rot(yaw=20))
    box(0xA97B49, -0.6, 1.15, 0.42, 0.22, 0.06, 0.32, rot(yaw=-15))
    cyl(STEEL, 0.25, 1.24, 0.42, 0.06, 0.24, "y", 8)
    for k in range(5):
        rod(BRASS, (0.25 + 0.02 * (k - 2), 1.3, 0.42), (0.2 + 0.05 * k, 1.62, 0.36 + 0.02 * k), 0.008, 4)
    # torch on the table, hoses back to the bottles
    rod(BRASS, (-0.25, 1.15, 0.15), (0.1, 1.17, 0.3), 0.018, 6, metal=0.6)
    rod(BRASS, (0.1, 1.17, 0.3), (0.2, 1.24, 0.24), 0.012, 6, metal=0.6)
    # bottle trolley at the right end
    tx, tz = 1.75, -0.25
    box(IRON, tx, 0.08, tz, 0.7, 0.05, 0.45)
    for s in (-0.38, 0.38):
        cyl(RUBBER, tx + s, 0.16, tz - 0.2, 0.16, 0.06, "x", 10)
    box(IRON, tx, 0.9, tz - 0.25, 0.7, 1.7, 0.04)
    rod(IRON, (tx - 0.3, 1.75, tz - 0.25), (tx + 0.3, 1.75, tz - 0.25), 0.025)
    for s, c, cap in ((-0.17, BOTTLE, BOTTLE), (0.17, IRON, YELLOW)):
        cyl(c, tx + s, 0.85, tz, 0.15, 1.5, "y", 10)
        cyl(cap, tx + s, 1.66, tz, 0.15, 0.14, "y", 10, r2=0.06)
        cyl(BRASS, tx + s, 1.78, tz, 0.04, 0.12, "y", 6, metal=0.6)
        box(BRASS, tx + s, 1.82, tz + 0.08, 0.07, 0.07, 0.12, metal=0.6)
        for g in (-0.06, 0.06):
            cyl(CREAM, tx + s + g, 1.9, tz + 0.14, 0.055, 0.03, "z", 8)
            cyl(BRASS, tx + s + g, 1.9, tz + 0.125, 0.062, 0.03, "z", 8, metal=0.6)
    rod(BRIGHT, (tx - 0.36, 1.3, tz + 0.02), (tx + 0.36, 1.3, tz + 0.02), 0.012, 4)
    for s, c in ((-0.17, RED), (0.17, 0x3F7F5A)):
        pts = [(tx + s, 1.8, tz + 0.2), (tx + s - 0.25, 0.9, tz + 0.5), (0.9 + s, 0.12, 0.75), (0.1 + s, 0.1, 0.8), (-0.3, 0.6, 0.62), (-0.25, 1.15, 0.15)]
        for a, b in zip(pts, pts[1:]):
            rod(c, a, b, 0.02, 5)
    # folding screen behind, three panels on a pipe frame, one patched
    for k, (px, yaw) in enumerate(((-1.1, 22), (0.15, 0), (1.4, -22))):
        r = rot(yaw=yaw)
        pz = -1.05 + (0.24 if k != 1 else 0)
        box(0xB5532D if k != 2 else 0xA2452A, px, 1.15, pz, 1.2, 1.7, 0.03, r)
        for s in (-0.62, 0.62):
            o = r @ Vector((s, 0, 0))
            rod(STEEL, (px + o.x, 0.0, pz - o.y), (px + o.x, 2.1, pz - o.y), 0.025)
        box(STEEL, px, 2.08, pz, 1.26, 0.04, 0.04, r)
    box(BOTTLE, 1.3, 0.9, -0.78, 0.4, 0.34, 0.01, rot(yaw=-22))
    # floor: scorched plate, a bucket of water, the extinguisher
    box(IRON, -0.2, 0.012, 1.05, 1.8, 0.02, 0.9)
    cyl(STEEL, -1.5, 0.2, 0.7, 0.2, 0.4, "y", 10, r2=0.24)
    cyl(0x5E8799, -1.5, 0.36, 0.7, 0.215, 0.02, "y", 10, rough=0.2)
    cyl(RED, -1.55, 0.36, -0.3, 0.11, 0.62, "y", 8)
    cyl(IRON, -1.55, 0.72, -0.3, 0.04, 0.1, "y", 6)
    save("welding_bay")


def lathe():
    """An engine lathe older than anyone who uses it."""
    for sx, w in ((-0.95, 0.7), (0.95, 0.5)):
        box(GREEN, sx, 0.42, 0, w, 0.84, 0.62)
        box(0x4E6A5B, sx, 0.42, 0.315, w * 0.7, 0.5, 0.01)
    box(IRON, 0, 0.86, 0.02, 2.75, 0.05, 0.8)  # chip tray
    box(0x353B3F, 0.05, 0.99, 0, 2.5, 0.2, 0.36)  # bed
    for sz in (-0.13, 0.13):
        box(BRIGHT, 0.3, 1.1, sz, 1.9, 0.03, 0.06, metal=0.6, rough=0.4)
    # headstock, with the door of another machine
    box(GREEN, -0.95, 1.37, 0, 0.66, 0.58, 0.56)
    box(CREAM, -0.95, 1.37, 0.285, 0.44, 0.36, 0.012)
    box(BRASS, -0.95, 1.5, 0.295, 0.2, 0.08, 0.01, metal=0.5)
    for k in range(3):
        cyl(IRON, -1.1 + k * 0.15, 1.3, 0.31, 0.03, 0.05, "z", 6)
        rod(BRIGHT, (-1.1 + k * 0.15, 1.3, 0.33), (-1.12 + k * 0.17, 1.4 - 0.05 * k, 0.4), 0.012, 4)
    box(0x8A9A6A, -1.3, 1.25, 0, 0.06, 0.8, 0.6)  # belt guard, wrong green
    cyl(IRON, -1.33, 0.6, -0.4, 0.2, 0.34, "x", 8)  # motor
    # chuck, work, tailstock
    cyl(BRIGHT, -0.52, 1.37, 0, 0.19, 0.16, "x", 12, metal=0.6, rough=0.4)
    for a in range(3):
        box(IRON, -0.44, 1.37, 0, 0.05, 0.12, 0.07, rot(tilt=120 * a + 30) @ Matrix.Translation(Vector((0, 0, 0.12))))
    cyl(BRIGHT, 0.05, 1.37, 0, 0.055, 1.0, "x", 8, metal=0.7, rough=0.3)
    cyl(BRASS, -0.2, 1.37, 0, 0.075, 0.3, "x", 8, metal=0.6)
    box(GREEN, 0.95, 1.27, 0, 0.32, 0.36, 0.3)
    cyl(BRIGHT, 0.72, 1.37, 0, 0.04, 0.3, "x", 6, r2=0.005, metal=0.6)
    ring(IRON, 1.15, 1.37, 0, 0.11, 0.015, "x", 10)
    rod(IRON, (1.15, 1.37, 0), (1.15, 1.37, 0.11), 0.012, 4)
    # carriage, cross slide, tool post, handwheels
    box(0x4E6A5B, 0.25, 1.15, 0.05, 0.5, 0.12, 0.6)
    box(IRON, 0.25, 1.24, 0.08, 0.26, 0.08, 0.46)
    box(BRIGHT, 0.2, 1.33, 0.0, 0.14, 0.12, 0.14, metal=0.5)
    box(0x4E6A5B, 0.25, 0.98, 0.3, 0.44, 0.28, 0.08)
    ring(IRON, 0.12, 0.98, 0.38, 0.1, 0.014, "z", 10)
    ring(IRON, 0.4, 1.02, 0.38, 0.06, 0.012, "z", 8)
    rod(BRIGHT, (0.25, 1.26, 0.3), (0.25, 1.26, 0.48), 0.014, 4)
    cyl(PALE, 0.25, 1.26, 0.5, 0.03, 0.08, "z", 6)  # a whittled handle
    # lead screw, gooseneck lamp, swarf
    rod(BRIGHT, (-0.6, 0.93, 0.21), (1.1, 0.93, 0.21), 0.015, 5, metal=0.6)
    rod(IRON, (-0.7, 1.66, -0.2), (-0.5, 2.05, -0.1), 0.015, 4)
    rod(IRON, (-0.5, 2.05, -0.1), (-0.2, 1.95, 0.02), 0.015, 4)
    cyl(CREAM, -0.14, 1.9, 0.04, 0.09, 0.14, "y", 8, r2=0.04, r=rot(roll=-50))
    cyl(CREAM, -0.1, 1.86, 0.05, 0.05, 0.02, "y", 6, emit=2.0, r=rot(roll=-50))
    for k in range(7):
        box(BRASS if k % 3 else BRIGHT, -0.3 + 0.13 * k, 0.9, 0.2 + 0.05 * (k % 3) - 0.1, 0.1, 0.03, 0.07, rot(yaw=37 * k), metal=0.5)
    for k in range(5):
        box(BRASS if k % 2 else BRIGHT, -0.1 + 0.2 * k, 0.012, 0.55 + 0.06 * (k % 2), 0.12, 0.02, 0.08, rot(yaw=50 * k), metal=0.5)
    # duckboard to stand on, a coolant drum, bar stock leaning
    for k in range(4):
        box(WOOD if k != 2 else PALE, 0.1, 0.04, 0.72 + 0.17 * k, 1.9, 0.05, 0.13)
    cyl(BLUE, 1.65, 0.38, -0.1, 0.25, 0.76, "y", 10)
    cyl(IRON, 1.65, 0.77, -0.1, 0.26, 0.03, "y", 10)
    for k in range(3):
        rod((BRIGHT, OXIDE, BRASS)[k], (1.55 + 0.1 * k, 0.0, 0.3), (1.45 + 0.1 * k, 1.9 - 0.2 * k, -0.35), 0.022, 5)
    tag(-0.75, 1.2, 0.3)
    save("lathe")


def drill_press():
    box(IRON, 0, 0.05, 0, 0.6, 0.1, 0.85)
    cyl(STEEL, 0, 1.15, -0.25, 0.06, 2.2, "y", 8, metal=0.4)
    box(GREEN, 0, 1.05, 0.02, 0.5, 0.06, 0.5)
    box(IRON, 0, 1.0, -0.2, 0.16, 0.14, 0.16)
    box(WOOD, 0, 1.11, 0.02, 0.4, 0.06, 0.4)  # sacrificial block
    box(GREEN, 0, 2.05, -0.05, 0.42, 0.4, 0.8)
    box(0x8A9A6A, 0, 2.3, -0.05, 0.46, 0.12, 0.86)
    cyl(IRON, 0, 2.0, -0.55, 0.16, 0.34, "y", 8)
    cyl(BRIGHT, 0, 1.75, 0.15, 0.05, 0.2, "y", 8, metal=0.6)
    cyl(IRON, 0, 1.6, 0.15, 0.045, 0.12, "y", 8, r2=0.03)
    cyl(BRIGHT, 0, 1.45, 0.15, 0.012, 0.2, "y", 5, metal=0.6)
    for a in range(3):
        an = math.radians(120 * a + 20)
        rod(BRIGHT, (0.23, 1.95, 0.1), (0.25, 1.95 + 0.22 * math.sin(an), 0.1 + 0.22 * math.cos(an)), 0.012, 4)
        cyl(RED if a else PALE, 0.25, 1.95 + 0.24 * math.sin(an), 0.1 + 0.24 * math.cos(an), 0.03, 0.04, "x", 6)
    cyl(RED, -0.22, 2.1, 0.3, 0.035, 0.03, "z", 6)
    cyl(0x4F9A5A, -0.12, 2.1, 0.3, 0.035, 0.03, "z", 6)
    for k in range(4):
        box(BRIGHT, -0.1 + 0.07 * k, 0.11, 0.35 + 0.03 * (k % 2), 0.08, 0.02, 0.05, rot(yaw=40 * k), metal=0.5)
    save("drill_press")


def parts_rack():
    """Steel racking with what a repair shop keeps because it will be wanted."""
    W, D, H = 3.6, 0.95, 3.0
    for sx in (-W / 2 + 0.05, W / 2 - 0.05):
        for sz in (-D / 2 + 0.05, D / 2 - 0.05):
            box(BLUE, sx, H / 2, sz, 0.08, H, 0.08)
        for y in (0.5, 1.5, 2.5):
            box(BLUE, sx, y, 0, 0.04, 0.06, 1.1, rot(tilt=38 if y != 1.5 else -38))
    levels = (0.22, 1.05, 1.85, 2.6)
    for i, y in enumerate(levels):
        box(ORANGE if i != 2 else YELLOW, 0, y - 0.06, D / 2 - 0.05, W - 0.1, 0.1, 0.06)
        box(ORANGE, 0, y - 0.06, -D / 2 + 0.05, W - 0.1, 0.1, 0.06)
        box(PALE if i != 1 else WOOD, 0, y, 0, W - 0.16, 0.04, D - 0.1)
    # floor level: tyres, cans, a crate of chain
    for k in range(3):
        cyl(RUBBER, -1.25, 0.37 + 0.24 * k, 0.02, 0.4 - 0.02 * k, 0.22, "y", 12)
        cyl(CREAM if k != 1 else ORANGE, -1.25, 0.37 + 0.24 * k, 0.02, 0.2, 0.23, "y", 8)
    for k, c in enumerate((BOTTLE, RED, BOTTLE)):
        box(c, -0.45 + 0.36 * k, 0.5, 0.05, 0.3, 0.5, 0.5)
        cyl(IRON, -0.5 + 0.36 * k, 0.78, 0.2, 0.04, 0.06, "y", 6)
        box(c, -0.4 + 0.36 * k, 0.78, 0.0, 0.16, 0.05, 0.05)
    box(WOOD, 1.15, 0.47, 0, 1.0, 0.45, 0.7)
    box(IRON, 1.15, 0.71, 0, 0.86, 0.04, 0.56)
    ring(STEEL, 1.15, 0.74, 0.02, 0.2, 0.05, "y", 8)
    # second: bins in whatever colours came, each with a label
    cols = (TEAL, YELLOW, CREAM, ORANGE, SLATE, TEAL, RED, CREAM, BLUE)
    for k, c in enumerate(cols):
        x = -1.5 + k * 0.375
        box(c, x, 1.22, 0.1, 0.33, 0.3, 0.6)
        box(IRON, x, 1.36, 0.12, 0.27, 0.03, 0.5)
        box(TAG, x, 1.2, 0.405, 0.2, 0.1, 0.01)
        if k % 3 == 1:
            box(BRIGHT, x, 1.4, 0.2, 0.2, 0.06, 0.2, rot(yaw=30), metal=0.5)
    # third: cable reels, boxed parts, a coil of hose, a motor
    for k, c in enumerate((RED, IRON, 0x3F7F5A)):
        x = -1.35 + 0.5 * k
        cyl(PALE, x, 2.1, 0, 0.23, 0.3, "z", 10)
        cyl(c, x, 2.1, 0, 0.17, 0.26, "z", 10)
    for k in range(3):
        box(0xC9B38A, 0.1 + 0.42 * (k % 2), 2.03 + 0.3 * (k // 2), 0, 0.38, 0.3, 0.5, rot(yaw=4 * k))
        box(TAG, 0.1 + 0.42 * (k % 2), 2.03 + 0.3 * (k // 2), 0.255, 0.4, 0.05, 0.01)
    ring(0x3F7F5A, 1.3, 1.95, 0, 0.26, 0.05, "y", 10)
    ring(0x3F7F5A, 1.3, 2.04, 0, 0.25, 0.05, "y", 10)
    cyl(IRON, 0.95, 2.02, -0.1, 0.13, 0.3, "x", 8)
    # top: long stock that overhangs, a tarp, an old helmet
    for k, c in enumerate((BRIGHT, OXIDE, STEEL, BRASS, OXIDE)):
        cyl(c, -0.3 + 0.07 * k, 2.66 + 0.02 * (k % 2), -0.25 + 0.09 * k, 0.03 + 0.008 * (k % 2), 3.3 + 0.25 * k, "x", 6)
    cyl(BOTTLE, 0.9, 2.76, 0.22, 0.14, 1.3, "x", 8)
    cyl(YELLOW, -1.3, 2.72, 0.2, 0.17, 0.2, "y", 8, r2=0.1)
    # hung on the end: belts and a hank of rope
    for k in range(3):
        ring(RUBBER, W / 2 + 0.04, 1.7 - 0.12 * k, -0.2 + 0.2 * k, 0.2 + 0.04 * k, 0.015, "x", 10)
    ring(0xC8A86A, -W / 2 - 0.05, 1.5, 0.1, 0.2, 0.05, "x", 8)
    save("parts_rack")


def metal_printer():
    """A wartime cabinet that now sinters metal: one new window, one borrowed panel."""
    grey = 0xA9A791
    box(IRON, 0, 0.06, 0, 1.7, 0.12, 1.15)
    box(grey, 0, 1.1, 0, 1.6, 1.96, 1.05)
    box(TEAL, -0.42, 0.62, 0.53, 0.7, 0.86, 0.015)  # the borrowed panel
    for sx in (-0.72, -0.12):
        for y in (0.25, 1.0):
            cyl(BRIGHT, sx, y, 0.54, 0.02, 0.01, "z", 6, metal=0.5)
    box(0x8F8D79, 0.45, 0.62, 0.53, 0.6, 0.86, 0.012)
    for k in range(5):
        box(IRON, 0.45, 0.35 + 0.13 * k, 0.54, 0.46, 0.035, 0.01)  # louvres
    # the chamber window, glowing
    box(IRON, -0.35, 1.52, 0.53, 0.86, 0.62, 0.03)
    box(0x2A1A12, -0.35, 1.52, 0.545, 0.72, 0.48, 0.01, rough=0.15)
    box(0xFF9A3C, -0.35, 1.42, 0.552, 0.3, 0.12, 0.004, emit=6.0)
    box(0xFFD9A0, -0.3, 1.43, 0.556, 0.06, 0.05, 0.004, emit=12.0)
    box(BRIGHT, -0.82, 1.52, 0.56, 0.04, 0.3, 0.04, metal=0.5)
    # control desk: sloped, with real knobs, lamps and a small screen
    r = rot(tilt=-28)
    box(IRON, 0.45, 1.5, 0.56, 0.6, 0.5, 0.1, r)
    box(0x7FD8C4, 0.36, 1.62, 0.63, 0.26, 0.16, 0.01, r, emit=2.5)
    for k, c in enumerate((0x6FD46F, 0xFFB648, 0x6FD46F)):
        cyl(c, 0.58 + 0.07 * k, 1.66, 0.61, 0.022, 0.02, "z", 6, r=r, emit=4.0)
    for k in range(4):
        cyl(CREAM if k != 2 else RED, 0.24 + 0.13 * k, 1.42, 0.72, 0.035, 0.05, "z", 8, r=r)
    box(TAG, 0.45, 1.86, 0.535, 0.5, 0.1, 0.01)
    box(YELLOW, 0, 0.2, 0.535, 1.56, 0.06, 0.01)
    # powder hopper, a duct up to the roof, a stack lamp
    cyl(STEEL, -0.35, 2.3, -0.1, 0.3, 0.44, "y", 10, r2=0.12, r=rot(tilt=180))
    cyl(STEEL, -0.35, 2.55, -0.1, 0.31, 0.08, "y", 10)
    cyl(BRIGHT, 0.5, 2.8, -0.25, 0.11, 1.45, "y", 8)
    cyl(0xFFB648, 0.62, 2.2, 0.3, 0.05, 0.14, "y", 6, emit=3.0)
    # argon bottle strapped to the side, its line taped where it chafed
    cyl(0x6D7F8C, 1.0, 0.86, -0.1, 0.15, 1.5, "y", 10)
    cyl(0x6D7F8C, 1.0, 1.67, -0.1, 0.15, 0.14, "y", 10, r2=0.06)
    cyl(BRASS, 1.0, 1.8, -0.1, 0.04, 0.14, "y", 6, metal=0.6)
    box(IRON, 0.98, 1.2, -0.1, 0.36, 0.05, 0.36)
    rod(RUBBER, (1.0, 1.84, -0.1), (0.75, 2.12, -0.1), 0.015, 4)
    box(YELLOW, 0.86, 2.0, -0.1, 0.06, 0.06, 0.06)
    # cooling cart with a finished part: a gear nobody sells
    cx, cz = -1.45, 0.35
    for sx in (-0.3, 0.3):
        for sz in (-0.25, 0.25):
            caster(cx + sx, cz + sz)
            box(STEEL, cx + sx, 0.5, cz + sz, 0.04, 0.8, 0.04)
    box(STEEL, cx, 0.9, cz, 0.72, 0.04, 0.62)
    box(STEEL, cx, 0.35, cz, 0.72, 0.03, 0.62)
    box(IRON, cx, 0.95, cz, 0.44, 0.05, 0.44)
    cyl(BRIGHT, cx, 1.03, cz, 0.17, 0.1, "y", 12, metal=0.8, rough=0.3)
    for a in range(8):
        an = a * math.pi / 4
        box(BRIGHT, cx + 0.19 * math.cos(an), 1.03, cz + 0.19 * math.sin(an), 0.07, 0.1, 0.06, rot(yaw=-math.degrees(an)), metal=0.8, rough=0.3)
    cyl(IRON, cx, 1.04, cz, 0.06, 0.11, "y", 8)
    box(0x8A6A4A, cx, 0.42, cz, 0.3, 0.12, 0.3)  # the worn one it replaces
    tag(cx + 0.28, 0.98, cz + 0.3, rot(tilt=-70))
    save("metal_printer")


def mending_table():
    """Things brought in to be mended, each with its owner's tag."""
    box(PALE, 0, 0.8, 0, 3.4, 0.07, 0.85)
    for sx in (-1.5, 1.5):
        box(WOOD, sx, 0.4, 0, 0.1, 0.78, 0.7)
    box(WOOD, 0, 0.3, 0, 2.9, 0.08, 0.1)
    box(0xE9D9B0, 0.9, 0.8, 0.1, 0.5, 0.075, 0.87)  # a newer plank let in
    # a radio with its back off
    box(TEAL, -1.2, 1.06, -0.05, 0.6, 0.44, 0.3)
    box(CREAM, -1.3, 1.08, 0.105, 0.3, 0.3, 0.01)
    for k in range(2):
        cyl(BRASS, -1.02, 0.98 + 0.16 * k, 0.11, 0.04, 0.03, "z", 8)
    rod(BRIGHT, (-0.95, 1.28, -0.1), (-0.75, 1.75, -0.15), 0.008, 4)
    box(0x6FA08A, -0.75, 0.86, 0.2, 0.3, 0.02, 0.2, rot(yaw=20))  # its board
    tag(-1.45, 0.9, 0.3, rot(tilt=-80))
    # a kettle with a new spout, a lamp, a hand mixer in pieces
    cyl(BRIGHT, -0.25, 0.99, 0, 0.16, 0.3, "y", 10, r2=0.12, metal=0.6, rough=0.35)
    cyl(BRASS, -0.05, 1.02, 0, 0.035, 0.2, "x", 6, r=rot(roll=30), metal=0.6)
    ring(IRON, -0.25, 1.18, 0, 0.12, 0.014, "z", 8)
    tag(-0.25, 0.9, 0.24, rot(tilt=-80))
    cyl(IRON, 0.35, 0.86, -0.1, 0.12, 0.04, "y", 8)
    rod(BRASS, (0.35, 0.86, -0.1), (0.35, 1.3, -0.1), 0.014, 5)
    cyl(0xD9A05A, 0.35, 1.42, -0.1, 0.17, 0.24, "y", 8, r2=0.09)
    for k, c in enumerate((CREAM, BRIGHT, RED)):
        box(c, 0.75 + 0.2 * k, 0.87, 0.15 - 0.08 * k, 0.16, 0.07, 0.1, rot(yaw=25 * k))
    # a boot being resoled, a clock
    box(0x5A3D2B, 1.35, 0.93, -0.05, 0.14, 0.18, 0.34)
    box(0x5A3D2B, 1.35, 1.08, -0.15, 0.14, 0.2, 0.15)
    box(PALE, 1.35, 0.85, -0.05, 0.15, 0.03, 0.36)
    cyl(CREAM, 1.3, 1.02, 0.3, 0.12, 0.06, "z", 10)
    ring(BRASS, 1.3, 1.02, 0.33, 0.12, 0.012, "z", 10)
    # under and beside: a wash drum with its front off, a stool with a new leg
    box(CREAM, -2.25, 0.55, -0.02, 0.8, 1.1, 0.78)
    cyl(IRON, -2.25, 0.6, 0.38, 0.27, 0.04, "z", 12)
    cyl(BRIGHT, -2.25, 0.6, 0.39, 0.2, 0.04, "z", 10, metal=0.5)
    box(CREAM, -1.75, 0.5, 0.55, 0.76, 1.0, 0.03, rot(yaw=12, tilt=14))
    box(IRON, -2.25, 1.11, -0.02, 0.82, 0.03, 0.8)
    tag(-2.0, 1.0, 0.38)
    sx, sz = 2.2, 0.15
    box(TEAL, sx, 0.52, sz, 0.5, 0.07, 0.5)
    for k, (dx, dz) in enumerate(((-0.18, -0.18), (0.18, -0.18), (-0.18, 0.18), (0.18, 0.18))):
        box(PALE if k == 3 else WOOD, sx + dx, 0.25, sz + dz, 0.07, 0.5, 0.07)
    # a bicycle wheel and a spare rim against the wall
    ring(RUBBER, 0.4, 0.42, -0.36, 0.38, 0.03, "z", 14, r=rot(tilt=-8))
    ring(BRIGHT, 0.4, 0.42, -0.36, 0.33, 0.012, "z", 14, r=rot(tilt=-8))
    for a in range(6):
        an = a * math.pi / 6
        rod(BRIGHT, (0.4 - 0.33 * math.cos(an), 0.42 - 0.33 * math.sin(an), -0.36), (0.4 + 0.33 * math.cos(an), 0.42 + 0.33 * math.sin(an), -0.36), 0.005, 3)
    ring(BRIGHT, -0.6, 0.36, -0.36, 0.3, 0.02, "z", 12, r=rot(tilt=-10))
    save("mending_table")


def outboard_stand():
    """An outboard clamped to a trestle with its cowl off."""
    for sx in (-0.4, 0.4):
        box(WOOD, sx, 0.55, 0.25, 0.08, 1.15, 0.08, rot(tilt=-14))
        box(WOOD, sx, 0.55, -0.25, 0.08, 1.15, 0.08, rot(tilt=14))
    box(PALE, 0, 1.1, 0, 1.0, 0.2, 0.09)
    box(WOOD, 0, 0.35, 0, 0.9, 0.06, 0.06)
    box(IRON, 0, 1.12, 0.1, 0.24, 0.24, 0.1)  # clamp
    box(STEEL, 0, 1.45, 0.24, 0.34, 0.5, 0.4)  # powerhead, bare
    cyl(IRON, 0, 1.74, 0.24, 0.14, 0.06, "y", 10)
    box(OXIDE, 0.19, 1.45, 0.24, 0.05, 0.3, 0.26)
    rod(RED, (-0.1, 1.6, 0.4), (0.12, 1.3, 0.46), 0.012, 4)
    cyl(STEEL, 0, 0.75, 0.2, 0.06, 0.95, "y", 8)
    box(STEEL, 0, 0.3, 0.26, 0.05, 0.3, 0.28)
    cyl(STEEL, 0, 0.25, 0.3, 0.07, 0.3, "z", 8, r2=0.03)
    for a in range(3):
        box(BRASS, 0, 0.25, 0.44, 0.07, 0.22, 0.02, rot(roll=120 * a + 10) @ Matrix.Translation(Vector((0, 0, 0.1))) @ rot(tilt=0, yaw=25), metal=0.6)
    rod(IRON, (0, 1.5, 0.05), (0, 1.56, -0.5), 0.022, 5)  # tiller
    cyl(RUBBER, 0, 1.57, -0.55, 0.03, 0.16, "z", 6)
    # the cowl on the floor beside it, two-tone
    box(TEAL, 0.85, 0.2, 0.3, 0.42, 0.4, 0.52, rot(yaw=20))
    box(CREAM, 0.85, 0.36, 0.3, 0.43, 0.1, 0.53, rot(yaw=20))
    cyl(STEEL, -0.75, 0.12, 0.35, 0.16, 0.24, "y", 8)
    tag(0.15, 1.05, 0.06)
    save("outboard_stand")


def gantry_hoist():
    """A rolling gantry with an engine hanging from its chain."""
    W, H = 2.7, 3.05
    for sx in (-W / 2, W / 2):
        box(YELLOW, sx, 0.12, 0, 0.1, 0.1, 1.5)
        for sz in (-0.7, 0.7):
            caster(sx, sz)
            rod(YELLOW, (sx, 0.14, sz), (sx, H - 0.1, 0), 0.05, 6)
        box(YELLOW, sx, 1.4, 0, 0.06, 0.06, 0.8)
    box(YELLOW, 0, H, 0, W + 0.3, 0.2, 0.12)
    box(0xC0922A, 0, H + 0.1, 0, W + 0.3, 0.03, 0.2)
    box(0xC0922A, 0, H - 0.1, 0, W + 0.3, 0.03, 0.2)
    # trolley, hoist body, chain, hook
    hx = 0.15
    box(IRON, hx, H - 0.2, 0, 0.3, 0.16, 0.26)
    box(OXIDE, hx, H - 0.48, 0, 0.34, 0.36, 0.3)
    rod(STEEL, (hx, H - 0.66, 0), (hx, 1.95, 0), 0.02, 4)
    rod(STEEL, (hx + 0.2, H - 0.6, 0.1), (hx + 0.3, 1.5, 0.3), 0.012, 4)  # hand chain
    ring(IRON, hx, 1.87, 0, 0.07, 0.022, "z", 8)
    rod(STEEL, (hx, 1.82, 0), (hx - 0.3, 1.52, 0), 0.015, 4)
    rod(STEEL, (hx, 1.82, 0), (hx + 0.3, 1.52, 0), 0.015, 4)
    # the engine: block, head, sump, pulleys, manifold
    box(SLATE, hx, 1.22, 0, 0.82, 0.5, 0.52)
    box(GREEN, hx, 1.52, 0, 0.78, 0.12, 0.4)
    box(IRON, hx, 0.92, 0, 0.7, 0.14, 0.4)
    for k in range(4):
        cyl(CREAM, hx - 0.27 + 0.18 * k, 1.61, 0.05, 0.025, 0.08, "y", 6)
        rod(OXIDE, (hx - 0.27 + 0.18 * k, 1.3, -0.26), (hx - 0.2 + 0.12 * k, 1.1, -0.4), 0.035, 5)
    cyl(OXIDE, hx + 0.05, 1.05, -0.42, 0.05, 0.6, "x", 6)
    cyl(IRON, hx - 0.46, 1.25, 0, 0.15, 0.06, "x", 10)
    cyl(BRIGHT, hx - 0.46, 1.05, 0.14, 0.09, 0.06, "x", 8, metal=0.5)
    cyl(STEEL, hx + 0.5, 1.2, 0, 0.24, 0.1, "x", 12)
    # where it came out of: a tray, blocks and a tin of bolts
    box(STEEL, hx, 0.03, 0.1, 1.1, 0.06, 0.8)
    box(OIL, hx, 0.062, 0.1, 0.9, 0.01, 0.6, rough=0.25)
    for sx in (-0.3, 0.3):
        box(WOOD, hx + sx, 0.14, 0.1, 0.18, 0.16, 0.6)
    cyl(BRASS, hx - 0.8, 0.07, 0.5, 0.1, 0.14, "y", 8)
    tag(hx + 0.2, 1.3, 0.27)
    save("gantry_hoist")


def scrap_raven():
    """A raven welded from what could not be mended, on an oil drum."""
    cyl(BLUE, 0, 0.42, 0, 0.3, 0.84, "y", 12)
    for y in (0.25, 0.6):
        ring(0x34506C, 0, y, 0, 0.3, 0.02, "y", 12)
    cyl(IRON, 0, 0.85, 0, 0.31, 0.03, "y", 12)
    dark = dict(metal=0.5, rough=0.5)
    # legs of rebar, toes of bent nails
    for sx in (-0.1, 0.1):
        rod(OXIDE, (sx, 0.86, 0.0), (sx * 0.9, 1.22, -0.03), 0.02, 5)
        for a in (-35, 0, 35):
            an = math.radians(a)
            rod(OXIDE, (sx, 0.88, 0), (sx + 0.14 * math.sin(an), 0.88, 0.14 * math.cos(an)), 0.014, 4)
    # body: a tank half, leaning forward; a chest gear
    cyl(IRON, 0, 1.4, 0.0, 0.2, 0.52, "z", 8, r2=0.13, r=rot(tilt=-38), **dark)
    ring(BRASS, 0, 1.5, 0.2, 0.09, 0.03, "z", 10, r=rot(tilt=-38), metal=0.6)
    cyl(BRASS, 0, 1.5, 0.2, 0.04, 0.05, "z", 6, r=rot(tilt=-38), metal=0.6)
    # head: a wedge of plate, a pick for a beak, a washer for the eye
    box(IRON, 0, 1.74, 0.22, 0.17, 0.2, 0.26, rot(tilt=-10), **dark)
    cyl(STEEL, 0, 1.72, 0.47, 0.055, 0.3, "z", 4, r2=0.004, r=rot(tilt=8), metal=0.6)
    for sx in (-0.09, 0.09):
        ring(BRASS, sx, 1.78, 0.25, 0.035, 0.012, "x", 8, metal=0.7)
        cyl(0xFFB648, sx * 0.98, 1.78, 0.25, 0.018, 0.012, "x", 6, emit=2.0)
    # wings: spanners and leaf springs fanned, half open
    for side in (-1, 1):
        for k in range(5):
            a = 18 + 17 * k
            r = rot(yaw=side * 8, roll=side * a)
            c = (BRIGHT, IRON, STEEL, IRON, OXIDE)[k]
            ln = 0.62 - 0.05 * k
            off = r @ Vector((0, 0, ln / 2))
            box(c, side * 0.17 + off.x, 1.5 + off.z, -0.05 - 0.03 * k - off.y, 0.07, ln, 0.02, r, metal=0.5, rough=0.45)
    # tail: three saw blades
    for k in (-1, 0, 1):
        box(STEEL if k else OXIDE, 0.07 * k, 1.2, -0.42, 0.1, 0.02, 0.5, rot(yaw=10 * k, tilt=-30), metal=0.5)
    box(TAG, 0, 0.55, 0.305, 0.22, 0.12, 0.01)
    save("scrap_raven")


def assembly_table():
    """A heavy steel-topped table with a hand cart half built on it."""
    box(SLATE, 0, 0.98, 0, 3.2, 0.1, 1.8, metal=0.3, rough=0.6)
    box(IRON, 0, 0.9, 0, 3.0, 0.08, 1.6)
    for sx in (-1.45, 1.45):
        for sz in (-0.75, 0.75):
            box(WOOD, sx, 0.45, sz, 0.16, 0.9, 0.16)
    box(PALE, 0, 0.3, 0, 2.9, 0.05, 1.5)
    # under: a crate of offcuts, a coil of rope, paint tins
    box(WOOD, -0.9, 0.5, 0.1, 0.8, 0.35, 0.6)
    for k in range(4):
        box((BRIGHT, PALE, OXIDE, STEEL)[k], -1.15 + 0.17 * k, 0.72, 0.1, 0.07, 0.22 + 0.05 * k, 0.07, rot(roll=6 * k - 8))
    ring(0xC8A86A, 0.3, 0.38, -0.1, 0.24, 0.06, "y", 10)
    for k, c in enumerate((TEAL, CREAM, RED)):
        cyl(c, 0.95 + 0.26 * k, 0.44, 0.2 - 0.2 * (k % 2), 0.11, 0.24, "y", 8)
        cyl(BRIGHT, 0.95 + 0.26 * k, 0.565, 0.2 - 0.2 * (k % 2), 0.115, 0.015, "y", 8)
    # the cart, upside down: bed, sides, one wheel on, axle bare at the other end
    bx = -0.45
    box(PALE, bx, 1.1, 0, 1.5, 0.05, 0.9)
    for sz in (-0.43, 0.43):
        box(TEAL, bx, 1.2, sz, 1.5, 0.22, 0.04)
    box(TEAL, bx - 0.74, 1.2, 0, 0.04, 0.22, 0.9)
    box(0xE9D9B0, bx + 0.3, 1.1, 0.2, 0.3, 0.055, 0.5)  # a new board
    for sx in (-0.4, 0.4):
        box(OXIDE, bx + sx, 1.36, 0, 0.06, 0.1, 1.0)
    rod(BRIGHT, (bx, 1.48, -0.7), (bx, 1.48, 0.7), 0.025, 6, metal=0.6)
    cyl(RUBBER, bx, 1.48, -0.64, 0.3, 0.1, "z", 12)
    cyl(CREAM, bx, 1.48, -0.64, 0.14, 0.11, "z", 8)
    rod(STEEL, (bx + 0.74, 1.12, -0.3), (bx + 1.55, 1.3, -0.32), 0.022, 5)
    rod(STEEL, (bx + 0.74, 1.12, 0.3), (bx + 1.55, 1.3, 0.32), 0.022, 5)
    rod(PALE, (bx + 1.55, 1.3, -0.36), (bx + 1.55, 1.3, 0.36), 0.03, 6)
    # the other wheel, lying beside it with its tyre off
    cyl(CREAM, 1.05, 1.07, 0.45, 0.15, 0.08, "y", 8)
    ring(RUBBER, 1.15, 1.06, -0.35, 0.27, 0.05, "y", 12)
    # clamps, a square, a mallet, a drawing held down by a spanner
    for sx in (-1.0, 0.1):
        box(YELLOW, sx, 1.12, 0.86, 0.06, 0.34, 0.1)
        rod(BRIGHT, (sx, 1.0, 0.92), (sx, 1.3, 0.92), 0.012, 4)
    box(TAG, 1.0, 1.035, 0.05, 0.6, 0.006, 0.42, rot(yaw=12))
    box(0x7FA7C4, 1.0, 1.04, 0.05, 0.4, 0.004, 0.25, rot(yaw=12))
    box(BRIGHT, 1.2, 1.05, 0.2, 0.05, 0.02, 0.3, rot(yaw=-30), metal=0.5)
    box(STEEL, 0.55, 1.04, 0.6, 0.4, 0.012, 0.05)
    box(STEEL, 0.37, 1.04, 0.45, 0.05, 0.012, 0.3)
    cyl(WOOD, 1.38, 1.1, -0.55, 0.07, 0.16, "x", 8)
    rod(PALE, (1.38, 1.1, -0.55), (1.3, 1.08, -0.2), 0.02, 5)
    # a stool pulled out, backless
    box(TEAL, 0.4, 0.62, 1.35, 0.5, 0.07, 0.5)
    for dx, dz in ((-0.18, -0.18), (0.18, -0.18), (-0.18, 0.18), (0.18, 0.18)):
        box(WOOD, 0.4 + dx, 0.3, 1.35 + dz, 0.07, 0.6, 0.07)
    save("assembly_table")


def stock_rack():
    """Bar, pipe and board on a tree rack, sheet leaning, a sack truck parked."""
    for sx in (-1.3, 1.3):
        box(BLUE, sx, 0.06, 0, 0.12, 0.12, 1.1)
        box(BLUE, sx, 1.1, -0.1, 0.1, 2.1, 0.1)
        for k, y in enumerate((0.55, 1.1, 1.65, 2.1)):
            box(BLUE, sx, y, 0.2, 0.07, 0.07, 0.7, rot(tilt=8))
    loads = (
        (0.62, ((STEEL, 0.05), (STEEL, 0.05), (OXIDE, 0.04), (BRIGHT, 0.035), (OXIDE, 0.04))),
        (1.17, ((BRASS, 0.03), (BRIGHT, 0.03), (BOTTLE, 0.045), (BRIGHT, 0.025))),
        (1.72, ((PALE, 0.05), (WOOD, 0.05), (PALE, 0.05))),
        (2.17, ((0x6D7F8C, 0.06), (STEEL, 0.03))),
    )
    for y, items in loads:
        for k, (c, rad) in enumerate(items):
            ln = 3.2 + 0.3 * ((k * 3) % 4) - 0.2 * k
            if c in (PALE, WOOD):
                box(c, 0.1 * (k - 1), y + 0.02, 0.05 + 0.14 * k, ln, 0.06, 0.12)
            else:
                cyl(c, 0.12 * (k % 2), y + rad - 0.02, 0.0 + 0.12 * k, rad, ln, "x", 6, metal=0.4)
    for sx in (-0.6, 0.5):
        box(TAG, sx, 1.2, 0.56, 0.1, 0.14, 0.01)
    # sheet leaning on the end, one of them a road sign
    for k, c in enumerate((STEEL, OXIDE, 0x3E7B5C)):
        box(c, 1.62 + 0.07 * k, 0.72, 0.0, 0.02, 1.4 - 0.15 * k, 1.0 - 0.1 * k, rot(roll=-9))
    box(CREAM, 1.775, 0.8, 0.0, 0.005, 0.2, 0.6, rot(roll=-9))
    # sack truck
    tx = -1.9
    box(RED, tx, 0.04, 0.25, 0.5, 0.03, 0.3)
    for s in (-0.22, 0.22):
        rod(RED, (tx + s, 0.04, 0.1), (tx + s, 1.3, -0.15), 0.02, 5)
        cyl(RUBBER, tx + s * 1.3, 0.13, 0.05, 0.13, 0.06, "x", 10)
    rod(RED, (tx - 0.22, 1.3, -0.15), (tx + 0.22, 1.3, -0.15), 0.02, 5)
    rod(RED, (tx - 0.22, 0.7, -0.03), (tx + 0.22, 0.7, -0.03), 0.015, 5)
    box(0xC9B38A, tx, 0.3, 0.27, 0.42, 0.5, 0.26)
    save("stock_rack")


def forge_hearth():
    """A brick hearth under a sheet hood, coals lit, a hand-cranked blower."""
    brick, mortar, soot = 0x8E4A3A, 0x7A4034, 0x1C1D1F
    box(brick, 0, 0.5, -0.1, 2.4, 1.0, 1.4)
    for k in range(4):
        box(mortar, 0, 0.14 + 0.24 * k, 0.605, 2.42, 0.02, 0.01)
    box(soot, 0, 1.03, -0.1, 2.5, 0.08, 1.5)
    box(0x2A2220, 0.1, 1.09, -0.1, 1.3, 0.06, 0.9)  # coke
    box(0xFF7A2A, 0.1, 1.12, -0.1, 0.7, 0.03, 0.5, emit=8.0)
    box(0xFFD27A, 0.15, 1.135, -0.12, 0.3, 0.02, 0.22, emit=14.0)
    for k in range(6):
        box(0x2A2220, -0.4 + 0.2 * k, 1.13, 0.25 - 0.1 * (k % 3), 0.12, 0.07, 0.1, rot(yaw=30 * k))
    # ash door, a bar in the fire, the back wall
    box(soot, -0.5, 0.4, 0.61, 0.5, 0.36, 0.02)
    rod(BRIGHT, (0.2, 1.16, 0.0), (0.9, 1.2, 0.85), 0.02, 5)
    box(0xFFB060, 0.25, 1.16, 0.06, 0.1, 0.045, 0.14, rot(yaw=40), emit=6.0)
    box(brick, 0, 1.6, -0.72, 2.4, 1.2, 0.16)
    # hood of patched sheet and a flue
    box(STEEL, 0, 2.45, -0.15, 2.5, 0.06, 1.4, rot(tilt=14))
    box(OXIDE, 0.6, 2.5, -0.1, 0.8, 0.065, 0.7, rot(tilt=14))
    for sx in (-1.22, 1.22):
        box(STEEL, sx, 2.3, -0.15, 0.04, 0.5, 1.3)
    cyl(soot, 0, 3.2, -0.5, 0.2, 1.4, "y", 8)
    # blower on a stand, its pipe into the hearth
    bx = -1.75
    rod(IRON, (bx, 0, 0.1), (bx, 0.9, 0.1), 0.04, 6)
    box(IRON, bx, 0.03, 0.1, 0.5, 0.05, 0.5)
    cyl(GREEN, bx, 1.0, 0.1, 0.3, 0.2, "z", 12)
    ring(IRON, bx, 1.0, 0.24, 0.2, 0.014, "z", 10)
    rod(PALE, (bx + 0.2, 1.0, 0.25), (bx + 0.2, 1.0, 0.4), 0.02, 5)
    rod(GREEN, (bx + 0.25, 0.85, 0.1), (-1.2, 0.8, 0.0), 0.07, 6)
    # coal bin and shovel
    box(WOOD, 1.75, 0.3, 0.1, 0.8, 0.6, 0.8)
    box(0x2A2220, 1.75, 0.6, 0.1, 0.7, 0.08, 0.7)
    rod(PALE, (1.5, 0.6, 0.3), (1.3, 1.4, 0.55), 0.02, 5)
    box(IRON, 1.53, 0.5, 0.27, 0.22, 0.26, 0.03, rot(tilt=-20))
    save("forge_hearth")


def anvil_stand():
    """The anvil on its stump, the quench tub, tongs and hammers to hand."""
    cyl(WOOD, 0, 0.35, 0, 0.36, 0.7, "y", 10)
    ring(IRON, 0, 0.55, 0, 0.365, 0.015, "y", 10)
    dark = dict(metal=0.5, rough=0.45)
    box(IRON, 0, 0.76, 0, 0.5, 0.12, 0.32, **dark)
    box(IRON, 0, 0.88, 0, 0.3, 0.14, 0.22, **dark)
    box(SLATE, 0, 1.03, 0, 0.72, 0.16, 0.26, **dark)
    box(BRIGHT, 0, 1.115, 0, 0.7, 0.012, 0.24, metal=0.7, rough=0.3)
    cyl(SLATE, 0.52, 1.03, 0, 0.1, 0.36, "x", 8, r2=0.01, **dark)
    box(0xFFA050, -0.05, 1.14, 0.02, 0.3, 0.03, 0.05, rot(yaw=20), emit=5.0)  # the work
    # hammer left on the face, tongs hung on the stump
    box(IRON, -0.25, 1.16, -0.04, 0.16, 0.07, 0.07, rot(yaw=30))
    rod(PALE, (-0.25, 1.16, -0.04), (-0.5, 1.16, 0.3), 0.018, 5)
    for k in range(2):
        rod(IRON, (-0.3 + 0.08 * k, 0.72, 0.36), (-0.34 + 0.12 * k, 0.1, 0.42), 0.012, 4)
    # quench tub: half a barrel, water dark
    cyl(WOOD, -0.95, 0.3, 0.35, 0.36, 0.6, "y", 10, r2=0.4)
    for y in (0.15, 0.48):
        ring(IRON, -0.95, y, 0.35, 0.385, 0.014, "y", 10)
    cyl(0x2F4A52, -0.95, 0.57, 0.35, 0.36, 0.02, "y", 10, rough=0.15)
    # a rack of hammers and swages
    for sx in (0.75, 1.45):
        box(WOOD, sx, 0.55, -0.45, 0.08, 1.1, 0.08)
    box(WOOD, 1.1, 1.05, -0.45, 0.86, 0.07, 0.14)
    for k in range(4):
        rod(PALE, (0.84 + 0.17 * k, 1.1, -0.42), (0.84 + 0.17 * k, 0.55, -0.4), 0.016, 5)
        box((IRON, SLATE, IRON, OXIDE)[k], 0.84 + 0.17 * k, 1.14, -0.42, 0.07 + 0.02 * (k % 2), 0.09, 0.18)
    # scale and clinker round the stump
    for k in range(6):
        box(0x3A3432, 0.5 * math.cos(k * 1.1), 0.012, 0.55 * math.sin(k * 1.1) + 0.1, 0.1, 0.02, 0.07, rot(yaw=50 * k))
    # a finished row: hooks and a gate hinge on a board
    box(PALE, 1.1, 0.04, 0.45, 0.8, 0.04, 0.3, rot(yaw=-10))
    for k in range(4):
        box(IRON, 0.85 + 0.17 * k, 0.08, 0.45, 0.04, 0.03, 0.2, rot(yaw=-10))
    save("anvil_stand")


ALL = [service_lift, tool_chest, welding_bay, lathe, drill_press, parts_rack, metal_printer, mending_table, outboard_stand, gantry_hoist, scrap_raven, assembly_table, stock_rack, forge_hearth, anvil_stand]


def build_all():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _made.clear()
    for f in ALL:
        f()
    return list(_made)


if __name__ == "__main__":
    build_all()
