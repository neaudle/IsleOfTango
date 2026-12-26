# The player's delivery bot: a worn portable cooler on a steel frame with
# sprung wheels and a small arm. Original work, made for Isle of Tango.
#
# Run in Blender (5.x): writes cooler_bot.glb into BLENDER_MCP_OUTPUT (or
# the working directory). Copy it to
# crates/sim_preview/assets/models/tango/bot/cooler_bot.glb.
#
# Everything is authored in the game's own axes (x right, y up, -z ahead,
# metres, origin on the ground under the middle of the bot) and turned
# into Blender's just before export. Colour is in the vertices: paint,
# fading, grime low down and bare edges where hands and kerbs have been.
# Each mesh is one rigid piece the game moves by itself (see
# crates/sim_preview/src/rover/body.rs for the names).
import bpy, bmesh, math, os
from mathutils import Vector, Matrix, noise

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")


def lin(c):
    return tuple(((v / 255) / 12.92 if v / 255 < 0.04045 else ((v / 255 + 0.055) / 1.055) ** 2.4) for v in c)


TEAL = (38, 124, 134)
TEAL_DARK = (24, 98, 110)
CREAM = (244, 228, 188)
CREAM_DARK = (222, 204, 160)
ORANGE = (240, 128, 36)
GREEN = (118, 190, 96)
STEEL = (84, 88, 94)
BRIGHT = (176, 180, 180)
CHROME = (214, 214, 206)
RUST = (150, 84, 52)
RUBBER = (30, 34, 40)
TYRE = (34, 36, 40)
LAMP = (255, 226, 160)
LENS = (14, 22, 30)
WHITE = (255, 255, 255)

# name -> list of (bmesh, colour, wear) pieces
PARTS = {}


def piece(part, bm, colour, wear=0.5):
    PARTS.setdefault(part, []).append((bm, colour, wear))


def sharp_edges(bm, angle=0.5):
    return [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle() > angle]


def slice_up(bm, grid):
    """Cut the piece into cells about `grid` across, so colour has vertices to live on."""
    for axis in range(3):
        lo = min(v.co[axis] for v in bm.verts)
        hi = max(v.co[axis] for v in bm.verts)
        n = int((hi - lo) / grid)
        for k in range(1, n + 1):
            no = [0, 0, 0]
            no[axis] = 1
            co = [0, 0, 0]
            co[axis] = lo + (hi - lo) * k / (n + 1)
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no)


def box(part, centre, size, colour, bevel=0.008, seg=2, cuts=0, rot=None, wear=0.5, shape=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    if bevel > 0:
        bmesh.ops.bevel(bm, geom=sharp_edges(bm), offset=bevel, segments=seg, affect="EDGES", profile=0.5)
    if cuts:
        slice_up(bm, max(size) / (cuts + 1))
    if rot is not None:
        bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=rot, verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(centre), verts=bm.verts)
    if shape:
        for v in bm.verts:
            v.co = Vector(shape(v.co))
    piece(part, bm, colour, wear)
    return bm


AXIS = {
    "x": Matrix.Rotation(math.pi / 2, 4, "Y"),
    "y": Matrix.Rotation(-math.pi / 2, 4, "X"),
    "z": Matrix.Identity(4),
}


def cyl(part, centre, radius, length, axis, colour, segs=20, bevel=0.004, wear=0.5, r2=None):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=radius, radius2=radius if r2 is None else r2, depth=length)
    if bevel > 0:
        bmesh.ops.bevel(bm, geom=sharp_edges(bm, 1.0), offset=min(bevel, radius * 0.4, length * 0.4), segments=2, affect="EDGES", profile=0.5)
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=AXIS[axis], verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(centre), verts=bm.verts)
    piece(part, bm, colour, wear)
    return bm


def ball(part, centre, size, colour, wear=0.2):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=18, v_segments=10, radius=0.5)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(centre), verts=bm.verts)
    piece(part, bm, colour, wear)
    return bm


# ---------------------------------------------------------------- the tub
def tub_shape(p):
    # Tucked in under the belly, clear of the tyres.
    t = min(max((0.33 - p.y) / 0.08, 0.0), 1.0)
    t = t * t * (3 - 2 * t)
    return (p.x * (1 - 0.2 * t), p.y, p.z * (1 - 0.07 * t))


box("body", (0, 0.4025, 0), (0.69, 0.305, 0.96), TEAL, bevel=0.05, seg=4, cuts=9, shape=tub_shape, wear=0.7)
box("body", (0, 0.538, 0), (0.704, 0.02, 0.974), TEAL_DARK, bevel=0.007, cuts=5, wear=0.9)
# Moulded ribs low on each flank, between the wheels.
for side in (-1, 1):
    for z in (-0.07, 0.0, 0.07):
        box("body", (side * 0.34, 0.325, z), (0.02, 0.07, 0.035), TEAL, bevel=0.008, wear=0.9)
# The lid, with two low rails that keep a bag from walking off.
box("body", (0, 0.5925, 0), (0.74, 0.085, 1.01), CREAM, bevel=0.028, seg=4, cuts=9, wear=0.6)
for side in (-1, 1):
    box("body", (side * 0.315, 0.640, 0.17), (0.028, 0.014, 0.6), CREAM_DARK, bevel=0.005, cuts=3, wear=1.0)
# Arm turret.
cyl("body_metal", (0, 0.640, -0.34), 0.105, 0.014, "y", BRIGHT, segs=28)
cyl("body", (0, 0.660, -0.34), 0.082, 0.04, "y", ORANGE, segs=24, bevel=0.01, wear=0.9)
for k in range(6):
    a = k * math.pi / 3
    cyl("body_metal", (0.094 * math.cos(a), 0.649, -0.34 + 0.094 * math.sin(a)), 0.008, 0.008, "y", STEEL, segs=8, bevel=0)
# Face: a rubber panel, two lamps in bright rings and the lens between.
box("body_rubber", (0, 0.44, -0.487), (0.56, 0.16, 0.036), RUBBER, bevel=0.014, seg=3, cuts=3)
for side in (-1, 1):
    cyl("body_metal", (side * 0.16, 0.44, -0.507), 0.06, 0.022, "z", CHROME, segs=28, bevel=0.006)
    ball("lamp", (side * 0.16, 0.44, -0.514), (0.098, 0.098, 0.034), LAMP)
cyl("body_metal", (0, 0.44, -0.507), 0.036, 0.024, "z", STEEL, segs=20, bevel=0.005)
ball("body_rubber", (0, 0.44, -0.514), (0.056, 0.056, 0.03), LENS)
ball("body_metal", (0.009, 0.449, -0.5285), (0.012, 0.012, 0.004), CHROME)
# Latches over the seam, hinges behind, a grab handle each side.
for side in (-1, 1):
    for z in (-0.34, 0.34):
        box("body_metal", (side * 0.3735, 0.553, z), (0.012, 0.09, 0.058), BRIGHT, bevel=0.004, wear=1.0)
        cyl("body_metal", (side * 0.380, 0.585, z), 0.008, 0.07, "z", STEEL, segs=10, bevel=0)
        box("body_metal", (side * 0.352, 0.512, z), (0.012, 0.02, 0.04), STEEL, bevel=0.003)
    cyl("body_metal", (side * 0.2, 0.552, 0.497), 0.014, 0.09, "x", BRIGHT, segs=12)
    box("body_metal", (side * 0.2, 0.575, 0.507), (0.07, 0.04, 0.008), STEEL, bevel=0.002)
    cyl("body_rubber", (side * 0.39, 0.49, 0), 0.013, 0.2, "z", RUBBER, segs=12)
    for z in (-0.1, 0.1):
        box("body_metal", (side * 0.368, 0.49, z), (0.05, 0.026, 0.018), STEEL, bevel=0.004)
# Drain plug and a works plate behind.
cyl("body", (-0.24, 0.3, 0.484), 0.024, 0.02, "z", ORANGE, segs=14, wear=1.0)
cyl("body", (-0.24, 0.3, 0.497), 0.012, 0.012, "z", CREAM_DARK, segs=10)
box("body", (0.21, 0.31, 0.4815), (0.17, 0.075, 0.004), CREAM_DARK, bevel=0.0015, cuts=2, wear=1.0)
box("body", (0.21, 0.31, 0.4825), (0.15, 0.012, 0.004), TEAL_DARK, bevel=0)
for x in (0.135, 0.285):
    cyl("body_metal", (x, 0.31, 0.485), 0.005, 0.005, "z", BRIGHT, segs=8, bevel=0)
# Tail lamps in bright rings, and a short tube to take a shove from behind.
for side in (-1, 1):
    cyl("body_metal", (side * 0.29, 0.475, 0.484), 0.034, 0.014, "z", CHROME, segs=18, bevel=0.004)
    ball("body", (side * 0.29, 0.475, 0.489), (0.05, 0.05, 0.024), (196, 44, 36), wear=0.0)
    box("body_metal", (side * 0.2, 0.25, 0.51), (0.03, 0.04, 0.06), STEEL, bevel=0.004)
cyl("body_metal", (0, 0.262, 0.535), 0.018, 0.52, "x", BRIGHT, segs=12, wear=1.0)
# Old stickers, flat on the flanks.
cyl("body", (0.3462, 0.43, 0.31), 0.062, 0.0035, "x", ORANGE, segs=28, bevel=0, wear=1.0)
cyl("body", (0.3470, 0.43, 0.31), 0.04, 0.0035, "x", CREAM, segs=24, bevel=0, wear=1.0)
cyl("body", (0.3478, 0.43, 0.31), 0.018, 0.0035, "x", ORANGE, segs=16, bevel=0, wear=1.0)
box("body", (-0.3462, 0.44, -0.27), (0.0035, 0.075, 0.17), GREEN, bevel=0, cuts=2, wear=1.0)
box("body", (-0.3470, 0.44, -0.27), (0.0035, 0.02, 0.17), CREAM, bevel=0, cuts=2, wear=1.0)
box("body", (-0.3462, 0.42, 0.33), (0.0035, 0.05, 0.05), CREAM, bevel=0, rot=Matrix.Rotation(0.5, 4, "X"), wear=1.0)
# The frame under it: two rails, three cross members, a bumper tube.
for side in (-1, 1):
    box("body_metal", (side * 0.2, 0.225, 0), (0.045, 0.05, 1.0), STEEL, bevel=0.006, cuts=4, wear=0.8)
    box("body_metal", (side * 0.2, 0.25, -0.535), (0.03, 0.045, 0.1), STEEL, bevel=0.004)
    ball("body_rubber", (side * 0.375, 0.27, -0.572), (0.056, 0.056, 0.056), RUBBER)
for z in (-0.17, 0.17, 0.46):
    box("body_metal", (0, 0.225, z), (0.62 if z < 0.4 else 0.44, 0.04, 0.05), STEEL, bevel=0.005, cuts=3, wear=0.8)
cyl("body_metal", (0, 0.27, -0.572), 0.023, 0.75, "x", BRIGHT, segs=14, wear=1.0)
# A skid plate under the nose, bent up.
box("body_metal", (0, 0.2, -0.43), (0.36, 0.008, 0.16), RUST, bevel=0.002, cuts=2, rot=Matrix.Rotation(0.35, 4, "X"), wear=1.0)

# -------------------------------------------------------------- one wheel
# Axle along x, outside face towards +x, centre at the origin.
def lathe(part, profile, colour, steps=36, wear=0.3):
    bm = bmesh.new()
    verts = [bm.verts.new((x, r, 0)) for x, r in profile]
    edges = [bm.edges.new((verts[i], verts[i + 1])) for i in range(len(verts) - 1)]
    bmesh.ops.spin(bm, geom=verts + edges, cent=(0, 0, 0), axis=(1, 0, 0), angle=math.tau, steps=steps, use_merge=True)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    piece(part, bm, colour, wear)
    return bm


R, W = 0.19, 0.075
lathe("wheel_tyre", [(-W, 0.112), (-W, 0.15), (-W + 0.008, 0.168), (-W + 0.022, 0.18), (-0.03, 0.184), (0.03, 0.184), (W - 0.022, 0.18), (W - 0.008, 0.168), (W, 0.15), (W, 0.112), (W - 0.012, 0.106), (-W + 0.012, 0.106), (-W, 0.112)], TYRE)
LUGS = 18
for k in range(LUGS):
    a = k * math.tau / LUGS
    off = 0.026 if k % 2 else -0.026
    turn = Matrix.Rotation(a, 4, "X")
    skew = Matrix.Rotation(0.32 if k % 2 else -0.32, 4, "Y")
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector((0.07, 0.014, 0.028)), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.003, segments=1, affect="EDGES")
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=skew, verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector((off, R - 0.006, 0)), verts=bm.verts)
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=turn, verts=bm.verts)
    piece("wheel_tyre", bm, TYRE, 0.0)
# Rim: a dished disc, a painted ring, a cap and five nuts.
lathe("wheel_hub", [(0.046, 0.0), (0.046, 0.05), (0.03, 0.075), (0.036, 0.098), (0.066, 0.106), (0.07, 0.116), (-0.066, 0.116), (-0.066, 0.106), (-0.03, 0.09), (-0.03, 0.0)], WHITE, steps=30, wear=0.8)
cyl("wheel_hub", (0.05, 0, 0), 0.03, 0.03, "x", (150, 150, 146), segs=14, bevel=0.006)
for k in range(5):
    a = k * math.tau / 5
    cyl("wheel_hub", (0.05, 0.052 * math.cos(a), 0.052 * math.sin(a)), 0.0095, 0.016, "x", (70, 72, 76), segs=6, bevel=0)
cyl("wheel_hub", (-0.07, 0, 0), 0.026, 0.1, "x", (70, 72, 76), segs=12)

# ---------------------------------------------- swing arm, spring, damper
# Arm: pivot at the origin, hub 0.17 m along +z.
ARM = 0.17
box("swing_arm", (0, 0, ARM / 2), (0.034, 0.046, ARM), STEEL, bevel=0.006, cuts=2, wear=1.0)
cyl("swing_arm", (0, 0, 0), 0.03, 0.07, "x", BRIGHT, segs=14)
cyl("swing_arm", (0.01, 0, ARM), 0.036, 0.07, "x", STEEL, segs=14)
# Spring: one metre of coil up +y from the origin; the game squeezes it.
bm = bmesh.new()
TURNS, RING, WIRE, SEG = 5.5, 0.024, 0.0055, 14
rings = []
n = int(TURNS * SEG)
for i in range(n + 1):
    t = i / n
    a = t * TURNS * math.tau
    c = Vector((RING * math.cos(a), t, RING * math.sin(a)))
    out = Vector((math.cos(a), 0, math.sin(a)))
    up = Vector((0, 1, 0))
    rings.append([bm.verts.new(c + out * (WIRE * math.cos(b)) + up * (WIRE * 6 * math.sin(b))) for b in (j * math.tau / 6 for j in range(6))])
for i in range(n):
    for j in range(6):
        bm.faces.new((rings[i][j], rings[i][(j + 1) % 6], rings[i + 1][(j + 1) % 6], rings[i + 1][j]))
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
piece("spring", bm, (196, 60, 44), 0.0)
# Damper body hangs from the top mount; the rod is one metre, stretched.
cyl("damper", (0, -0.04, 0), 0.017, 0.08, "y", (228, 190, 70), segs=12, wear=1.0)
cyl("damper", (0, 0, 0), 0.02, 0.05, "x", STEEL, segs=10)
cyl("rod", (0, 0.5, 0), 0.007, 1.0, "y", CHROME, segs=8, bevel=0)

# ------------------------------------------------------------------- arm
# A link is one unit long up y and one unit thick; the game sizes it.
box("link", (0, 0, 0), (0.78, 1.0, 0.78), WHITE, bevel=0.16, seg=2, cuts=2, wear=0.6)
for y in (-0.36, 0.36):
    box("link", (0, y, 0), (1.0, 0.07, 1.0), (96, 98, 104), bevel=0.1, seg=1, wear=1.0)
box("link", (0.4, 0, 0), (0.06, 0.52, 0.34), (70, 72, 78), bevel=0.02, seg=1)
box("link", (-0.4, 0, 0), (0.06, 0.52, 0.34), (70, 72, 78), bevel=0.02, seg=1)
# Elbow: a motor drum across the arm, one unit in diameter.
cyl("joint", (0, 0, 0), 0.5, 1.2, "x", (60, 64, 72), segs=20, bevel=0.08)
cyl("joint", (0, 0, 0), 0.32, 1.36, "x", ORANGE, segs=16, bevel=0.04, wear=1.0)
for side in (-1, 1):
    cyl("joint", (side * 0.7, 0, 0), 0.1, 0.06, "x", CHROME, segs=8, bevel=0)
# One jaw of the claw, for the bot's right (+x); the inside faces -x.
def jaw_shape(p):
    # The lower end hooks in under the load.
    t = min(max((-0.04 - p.y) / 0.08, 0.0), 1.0)
    return (p.x - 0.045 * t * t, p.y, p.z * (1 - 0.25 * t))


box("jaw", (0.004, 0, 0), (0.03, 0.24, 0.15), (60, 64, 72), bevel=0.012, seg=2, cuts=5, shape=jaw_shape, wear=1.0)
box("jaw", (-0.014, -0.005, 0), (0.012, 0.2, 0.12), RUBBER, bevel=0.004, cuts=5, shape=jaw_shape)
for y in (-0.06, 0.0, 0.06):
    box("jaw", (0.022, y, 0), (0.008, 0.016, 0.13), ORANGE, bevel=0.002, cuts=2, shape=jaw_shape, wear=1.0)
cyl("jaw", (0.004, 0.125, 0), 0.022, 0.17, "z", BRIGHT, segs=12)
# The bar the jaws slide on, centred on the wrist.
box("palm", (0, 0, 0), (0.7, 0.034, 0.05), (60, 64, 72), bevel=0.008, cuts=3, wear=1.0)
cyl("palm", (0, 0, 0), 0.04, 0.09, "x", ORANGE, segs=14, wear=1.0)
for side in (-1, 1):
    box("palm", (side * 0.345, 0, 0), (0.014, 0.05, 0.066), BRIGHT, bevel=0.003)


# ---------------------------------------------------------------- finish
def paint(bm, colour, wear, part):
    """Colour per vertex: the paint, faded on top, grimy low down, bare at edges."""
    base = Vector(lin(colour))
    metal = part in ("body_metal", "swing_arm", "rod")
    rubber = part in ("body_rubber", "wheel_tyre")
    bare = Vector(lin((205, 200, 186))) if not metal else Vector(lin((210, 208, 200)))
    if rubber:
        bare = Vector(lin((74, 76, 80)))
    grime = Vector(lin((74, 62, 46)))
    rust = Vector(lin(RUST))
    bm.normal_update()
    out = {}
    for v in bm.verts:
        c = base.copy()
        p = v.co
        # Blotchy fading, lighter where the sun and rain get at it.
        n = noise.noise(p * 7.0) * 0.5 + noise.noise(p * 23.0) * 0.25
        c *= 1.0 + 0.16 * n
        if part in ("body",):
            c = c.lerp(bare, max(v.normal.y, 0.0) * 0.12)
            low = min(max((0.36 - p.y) / 0.12, 0.0), 1.0)
            c = c.lerp(grime, low * (0.28 + 0.2 * noise.noise(p * 11.0)))
        if metal and colour == STEEL:
            c = c.lerp(rust, min(max(noise.noise(p * 17.0) * 1.6 + 0.15, 0.0), 0.7))
        # Convex edges: knocked back to bare plastic or bright metal.
        convex = 0.0
        for e in v.link_edges:
            if len(e.link_faces) == 2:
                convex = max(convex, e.calc_face_angle_signed())
        if wear > 0 and convex > 0.25:
            mask = min(max(noise.noise(p * 31.0 + Vector((3.1, 0, 0))) * 1.5 + 0.35, 0.0), 1.0)
            c = c.lerp(bare, min(convex * 1.4, 1.0) * wear * (0.3 + 0.7 * mask))
        out[v.index] = (c.x, c.y, c.z, 1.0)
    return out


TURN = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))  # game (x,y,z) -> blender (x,-z,y)
bpy.ops.wm.read_factory_settings(use_empty=True)
mat = bpy.data.materials.new("vertex")
mat.use_nodes = True
tree = mat.node_tree
bsdf = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
attr = tree.nodes.new("ShaderNodeVertexColor")
attr.layer_name = "Color"
tree.links.new(attr.outputs["Color"], bsdf.inputs["Base Color"])
bsdf.inputs["Roughness"].default_value = 0.6

for name in sorted(PARTS):
    verts, faces, colours = [], [], []
    for bm, colour, wear in PARTS[name]:
        bm.verts.index_update()
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        tint = paint(bm, colour, wear, name)
        start = len(verts)
        for v in bm.verts:
            verts.append(TURN @ v.co)
            colours.append(tint[v.index])
        for f in bm.faces:
            faces.append([start + v.index for v in f.verts])
        bm.free()
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    layer = mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    for i, c in enumerate(colours):
        layer.data[i].color = c
    mesh.color_attributes.active_color = layer
    mesh.color_attributes.render_color_index = 0
    for p in mesh.polygons:
        p.use_smooth = True
    mesh.set_sharp_from_angle(angle=math.radians(42))
    mesh.materials.append(mat)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    print(f"{name}: {len(verts)} vertices, {len(faces)} faces")

bpy.ops.export_scene.gltf(
    filepath=os.path.join(OUT, "cooler_bot.glb"),
    export_format="GLB",
    export_yup=True,
    export_apply=True,
    export_vertex_color="ACTIVE",
    export_all_vertex_colors=False,
    export_materials="NONE",
    export_normals=True,
    export_texcoords=False,
)
print("wrote", os.path.join(OUT, "cooler_bot.glb"), os.path.getsize(os.path.join(OUT, "cooler_bot.glb")))
