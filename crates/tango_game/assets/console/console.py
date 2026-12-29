# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""The rover's console, modelled and lit here and printed to the PNGs
beside this file. Run in Blender 5 (Cycles, CPU):

    BLENDER_MCP_OUTPUT=. blender -b --factory-startup -P console.py

Everything is laid out in the interface's own points, x right and y down,
so a centre here is the same number in `parts/hud/console.rs`. The game
paints what moves (needles, screens, lamps) and what must stay sharp
(scales and lettering) over the prints.
"""
import bpy, math, os

OUT = os.environ.get("BLENDER_MCP_OUTPUT", ".")
PX = 3          # printed pixels to a point
U = 0.1         # Blender units to a point
ONLY = os.environ.get("ONLY", "")   # one print by name, or all four
KNOB = [k * 10 for k in range(-7, 8)]           # degrees
BAT = [k / 4 for k in range(-5, 6)]             # -1 down, 1 up

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def at(x, y, z=0.0):
    return (x * U, -y * U, z)


def material(name, colour, rough=0.5, metal=0.0, worn=None, bump=0.0, scale=9.0, coat=0.0, blotch=0.12):
    """Paint that is a little uneven, and rubbed to `worn` on its edges."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Coat Weight"].default_value = coat
    where = n.new("ShaderNodeNewGeometry")
    cloud = n.new("ShaderNodeTexNoise")
    cloud.inputs["Scale"].default_value = 0.7
    cloud.inputs["Detail"].default_value = 8
    l.new(where.outputs["Position"], cloud.inputs["Vector"])
    ramp = n.new("ShaderNodeMapRange")
    ramp.inputs["From Min"].default_value = 0.3
    ramp.inputs["From Max"].default_value = 0.7
    ramp.inputs["To Min"].default_value = 1 - blotch * 2
    ramp.inputs["To Max"].default_value = 1 + blotch
    l.new(cloud.outputs["Fac"], ramp.inputs["Value"])
    paint = n.new("ShaderNodeVectorMath")
    paint.operation = "SCALE"
    paint.inputs[0].default_value = colour
    l.new(ramp.outputs["Result"], paint.inputs["Scale"])
    top = paint.outputs["Vector"]
    if worn:
        # An edge is where the rounded normal leaves the true one.
        soft = n.new("ShaderNodeBevel")
        soft.samples = 8
        soft.inputs["Radius"].default_value = 0.16
        dot = n.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        l.new(soft.outputs["Normal"], dot.inputs[0])
        l.new(where.outputs["Normal"], dot.inputs[1])
        grit = n.new("ShaderNodeTexNoise")
        grit.inputs["Scale"].default_value = 2.6
        grit.inputs["Detail"].default_value = 10
        grit.inputs["Roughness"].default_value = 0.7
        l.new(where.outputs["Position"], grit.inputs["Vector"])
        lose = n.new("ShaderNodeMath")          # grit less four times the dot
        lose.operation = "MULTIPLY_ADD"
        l.new(dot.outputs["Value"], lose.inputs[0])
        lose.inputs[1].default_value = -4.0
        l.new(grit.outputs["Fac"], lose.inputs[2])
        chip = n.new("ShaderNodeMapRange")
        chip.inputs["From Min"].default_value = -3.375
        chip.inputs["From Max"].default_value = -3.30
        l.new(lose.outputs["Value"], chip.inputs["Value"])
        mix = n.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        l.new(chip.outputs["Result"], mix.inputs[0])
        l.new(top, mix.inputs[6])
        mix.inputs[7].default_value = (*worn, 1)
        top = mix.outputs[2]
        l.new(chip.outputs["Result"], b.inputs["Metallic"])
    l.new(top, b.inputs["Base Color"])
    if bump:
        skin = n.new("ShaderNodeTexNoise")
        skin.inputs["Scale"].default_value = scale
        skin.inputs["Detail"].default_value = 3
        l.new(where.outputs["Position"], skin.inputs["Vector"])
        push = n.new("ShaderNodeBump")
        push.inputs["Strength"].default_value = bump
        push.inputs["Distance"].default_value = 0.05
        l.new(skin.outputs["Fac"], push.inputs["Height"])
        l.new(push.outputs["Normal"], b.inputs["Normal"])
    return m


STEEL = (0.42, 0.42, 0.38)
IRON = material("iron", (0.052, 0.058, 0.055), 0.55, worn=STEEL, bump=0.5)
OLIVE = material("olive", (0.115, 0.135, 0.075), 0.5, worn=STEEL, bump=0.3)
CREAM = material("cream", (0.56, 0.49, 0.34), 0.45, worn=(0.25, 0.19, 0.11), bump=0.12, blotch=0.16)
CHROME = material("chrome", (0.62, 0.61, 0.57), 0.24, 1.0, blotch=0.06)
BRASS = material("brass", (0.55, 0.36, 0.12), 0.32, 1.0, blotch=0.1)
BLACK = material("bakelite", (0.012, 0.012, 0.011), 0.28, coat=0.4, blotch=0.1)
FACE = material("dark face", (0.013, 0.015, 0.014), 0.8, blotch=0.1)
CARD = material("card face", (0.66, 0.58, 0.40), 0.85, blotch=0.06)
TUBE = material("tube", (0.006, 0.012, 0.009), 0.2, blotch=0.0)
HOLE = material("hole", (0.004, 0.004, 0.004), 0.9, blotch=0.0)
RUBBER = material("rubber", (0.02, 0.019, 0.018), 0.6, bump=0.2)
WIRE = material("wire", (0.34, 0.075, 0.02), 0.5)
IVORY = material("ivory", (0.80, 0.74, 0.56), 0.5, blotch=0.02)
CLOTH = material("cloth tape", (0.42, 0.36, 0.23), 0.9, bump=0.5, scale=22)


def mesh(name, verts, faces, mat, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.update()
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    me.materials.append(mat)
    for f in me.polygons:
        f.use_smooth = smooth
    return ob


def bevel(ob, width, seg=4):
    b = ob.modifiers.new("bevel", "BEVEL")
    b.width, b.segments, b.limit_method = width, seg, "ANGLE"
    return ob


def slab(x0, y0, x1, y1, z0, z1, r, mat, edge=0.14):
    """A plate with rounded corners."""
    ring = []
    for cx, cy, a in [(x1 - r, y0 + r, 0), (x0 + r, y0 + r, 90), (x0 + r, y1 - r, 180), (x1 - r, y1 - r, 270)]:
        for k in range(7):
            t = math.radians(a + k * 15)
            ring.append((cx + r * math.cos(t), cy - r * math.sin(t)))
    n = len(ring)
    verts = [at(x, y, z) for z in (z0, z1) for x, y in ring]
    faces = [tuple(range(n, 2 * n)), tuple(reversed(range(n)))]
    faces += [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)]
    return bevel(mesh("slab", verts, faces, mat), edge)


def lathe(x, y, profile, mat, sides=96, cap=True):
    """Turned about the line of sight: (radius in points, height)."""
    verts, faces = [], []
    for r, z in profile:
        for k in range(sides):
            t = math.tau * k / sides
            verts.append(at(x + r * math.cos(t), y - r * math.sin(t), z))
    for j in range(len(profile) - 1):
        for k in range(sides):
            a, b = j * sides + k, j * sides + (k + 1) % sides
            faces.append((a, b, b + sides, a + sides))
    if cap:
        j = (len(profile) - 1) * sides
        faces.append(tuple(range(j, j + sides)))
    ob = mesh("turned", verts, faces, mat, smooth=True)
    ob.modifiers.new("split", "EDGE_SPLIT").split_angle = math.radians(38)
    return ob


def dial(x, y, r, ring, face, wide, high=1.0):
    """A round instrument: a rolled ring standing proud of a sunk face."""
    o = r + wide
    lathe(x, y, [(o + 1.5, 0), (o + 1.5, 0.12), (o, 0.2), (o, high * 0.55), (o - wide * 0.18, high * 0.85), (o - wide * 0.45, high),
                 (o - wide * 0.7, high * 0.9), (r + 0.6, high * 0.6), (r, high * 0.4), (r, 0.12)], ring, cap=False)
    lathe(x, y, [(r + 0.5, 0.0), (r + 0.5, 0.13)], face)


def screw(x, y, turn, r=3.4, z=0.0, mat=CHROME):
    lathe(x, y, [(r + 0.9, z), (r + 0.9, z + 0.06), (r, z + 0.08), (r * 0.95, z + 0.18), (r * 0.6, z + 0.27), (0.01, z + 0.29)], mat, 32)
    s, c = math.sin(math.radians(turn)), math.cos(math.radians(turn))
    corner = [(-r, -0.55), (r, -0.55), (r, 0.55), (-r, 0.55)]
    pts = [(x + a * c - b * s, y + a * s + b * c) for a, b in corner]
    mesh("slot", [at(px, py, z + 0.3) for px, py in pts], [(3, 2, 1, 0)], HOLE)


def hose(points, r, mat):
    c = bpy.data.curves.new("hose", "CURVE")
    c.dimensions, c.bevel_depth, c.bevel_resolution = "3D", r * U, 6
    s = c.splines.new("NURBS")
    s.points.add(len(points) - 1)
    for p, (x, y, z) in zip(s.points, points):
        p.co = (*at(x, y, z), 1)
    s.use_endpoint_u, s.order_u = True, 4
    ob = bpy.data.objects.new("hose", c)
    scene.collection.objects.link(ob)
    c.materials.append(mat)


def moulding(x0, y0, x1, y1, lip, z, mat):
    """A square moulding round a window: four mitred, chamfered rails."""
    o = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    i = [(x0 + lip, y0 + lip), (x1 - lip, y0 + lip), (x1 - lip, y1 - lip), (x0 + lip, y1 - lip)]
    m = [(a[0] * 0.55 + b[0] * 0.45, a[1] * 0.55 + b[1] * 0.45) for a, b in zip(o, i)]
    rows = [(o, 0.0), (o, z * 0.8), (m, z), (i, z * 0.55)]
    verts = [at(px, py, h) for row, h in rows for px, py in row]
    faces = [(j * 4 + k, j * 4 + 4 + k, j * 4 + 4 + (k + 1) % 4, j * 4 + (k + 1) % 4) for j in range(3) for k in range(4)]
    bevel(mesh("moulding", verts, faces, mat), 0.2, 5)


def socket(x, y, r=5.4):
    lathe(x, y, [(r + 2.4, 0), (r + 2.4, 0.22), (r + 1.4, 0.36), (r + 0.4, 0.34), (r, 0.1)], CHROME, 48, cap=False)
    lathe(x, y, [(r + 0.4, 0), (r + 0.4, 0.12)], HOLE, 48)


def clear():
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob, do_unlink=True)


def light():
    w = scene.world or bpy.data.worlds.new("room")
    scene.world = w
    w.use_nodes = True
    n, l = w.node_tree.nodes, w.node_tree.links
    n.clear()
    # A pale sky over the top edge and dark ground below, for the metal to show.
    look = n.new("ShaderNodeTexCoord")
    axes = n.new("ShaderNodeSeparateXYZ")
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.25, (0.03, 0.03, 0.03, 1)
    ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.8, (0.95, 1.0, 1.0, 1)
    half = n.new("ShaderNodeMapRange")
    half.inputs["From Min"].default_value = -1
    back, out = n.new("ShaderNodeBackground"), n.new("ShaderNodeOutputWorld")
    back.inputs["Strength"].default_value = 0.75
    l.new(look.outputs["Generated"], axes.inputs[0])
    l.new(axes.outputs["Y"], half.inputs["Value"])
    l.new(half.outputs["Result"], ramp.inputs["Fac"])
    l.new(ramp.outputs["Color"], back.inputs["Color"])
    l.new(back.outputs[0], out.inputs[0])
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle, sun.color = 3.6, 0.12, (1.0, 0.94, 0.84)
    ob = bpy.data.objects.new("sun", sun)
    ob.rotation_euler = (math.radians(-42), math.radians(-30), 0)
    scene.collection.objects.link(ob)


def shoot(name, w, h, samples=48):
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale = "ORTHO", max(w, h) * U
    ob = bpy.data.objects.new("cam", cam)
    ob.location = at(w / 2, h / 2, 30)
    scene.collection.objects.link(ob)
    scene.camera = ob
    r = scene.render
    r.engine, r.film_transparent = "CYCLES", True
    r.resolution_x, r.resolution_y, r.resolution_percentage = w * PX, h * PX, 100
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGBA"
    r.image_settings.compression = 100
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", samples, True
    scene.view_settings.view_transform = "Standard"
    r.filepath = os.path.join(OUT, name)
    bpy.ops.render.render(write_still=True)


def cluster():
    slab(8, 42, 440, 170, -1.2, 0, 9, IRON)
    slab(14, 48, 434, 164, 0, 0.1, 6, IRON, 0.06)
    # The speedometer is off something bigger and hangs over the edge.
    dial(82, 92, 64, CHROME, FACE, 11, 1.7)
    # The charge dial has a paper card, the draw below it is its poor relation.
    dial(200, 72, 36, BRASS, CARD, 6.5, 1.1)
    dial(200, 139, 19, BLACK, CARD, 5, 0.8)
    # The tube, in a yellowed plastic housing that was never made for it.
    slab(248, 28, 352, 136, -0.4, 0.5, 8, CREAM, 0.22)
    moulding(255, 35, 345, 117, 8, 1.1, CREAM)
    slab(261, 41, 339, 111, 0.2, 0.58, 3, TUBE, 0.05)
    for k in range(5):
        slab(262 + k * 6, 122, 265 + k * 6, 131, 0.48, 0.52, 1.4, HOLE, 0.004)
    lathe(337, 126.5, [(5, 0.5), (5, 0.8), (4.2, 0.95), (0.01, 0.98)], BLACK, 40)
    # The nose screen's repeater, a porthole.
    dial(396, 80, 33, IRON, TUBE, 7, 1.2)
    for k in range(6):
        t = math.radians(30 + k * 60)
        screw(396 + 43 * math.cos(t), 80 + 43 * math.sin(t), 40 * k, 2.0, 0.1)
    # Five warning lamps behind little windows.
    slab(247, 141, 353, 163, 0, 0.2, 3, CHROME, 0.06)
    for k in range(5):
        slab(249.5 + k * 20.4, 143.5, 268.5 + k * 20.4, 160.5, 0.1, 0.215, 1.5, HOLE, 0.01)
    for x, y, t in [(20, 54, 20), (150, 160, 105), (428, 158, 62), (20, 160, 151), (238, 158, 12)]:
        screw(x, y, t, 3.2, 0.1)
    # Loom from the tube round to the porthole, tied where it would rattle.
    hose([(300, 32, 0.3), (301, 20, 0.7), (330, 13, 0.8), (372, 17, 0.8), (392, 24, 0.6), (396, 40, 0.3)], 3.2, RUBBER)
    hose([(306, 32, 0.4), (309, 24, 1.0), (336, 19, 1.1), (368, 20, 1.1), (386, 30, 0.8), (388, 42, 0.3)], 1.5, WIRE)
    slab(338, 7, 350, 26, 0.6, 1.35, 2, CLOTH, 0.12)


def switchbox():
    slab(4, 6, 336, 120, -1.1, 0, 5, OLIVE)
    slab(178, 10, 180, 116, 0, 0.09, 0.9, OLIVE, 0.05)
    slab(281, 10, 283, 116, 0, 0.09, 0.9, OLIVE, 0.05)
    # The ring the drive selector turns in, bright from use.
    lathe(58, 56, [(25, 0), (25, 0.1), (23.5, 0.16), (22, 0.12)], CHROME)
    dial(136, 50, 27, CHROME, FACE, 5, 1.0)
    dial(244, 50, 27, BLACK, CARD, 5.5, 1.0)
    for x, y in [(136, 103), (244, 103), (323, 32)]:
        socket(x, y)
    for x in (196, 302):
        lathe(x, 54, [(9.8, 0), (9.8, 0.4), (8.8, 0.5), (5.6, 0.5), (5.2, 0.12)], CHROME, 6, cap=False)
        lathe(x, 54, [(5.6, 0), (5.6, 0.12)], HOLE, 40)
    for x, y, t in [(12, 14, 20), (328, 14, 105), (12, 112, 62), (328, 112, 151)]:
        screw(x, y, t, 3.4)
    # A patch from an older panel covers a hole nobody remembers.
    slab(88, 92, 114, 114, 0, 0.13, 3, CHROME, 0.05)
    screw(93, 103, 33, 2.0, 0.13, BRASS)
    screw(109, 103, 120, 2.0, 0.13, BRASS)


def catcher():
    ob = mesh("floor", [at(-900, 900), at(900, 900), at(900, -900), at(-900, -900)], [(0, 1, 2, 3)], IRON)
    ob.is_shadow_catcher = True


def knobs():
    """Every place the selector stops or swings through, side by side."""
    for k, deg in enumerate(KNOB):
        x, y = 30 + 60 * k, 30
        verts, faces, n = [], [], 120
        rows = [(1.0, 0.1), (1.0, 0.35), (0.86, 0.42), (0.84, 1.25), (0.77, 1.42), (0.0, 1.42)]
        for part, z in rows:
            for j in range(n):
                t = math.tau * j / n
                flute = 1.0 - (0.055 * (0.5 + 0.5 * math.cos(t * 12)) if 0.8 < part < 0.87 else 0.0)
                r = max(20.5 * part * flute, 0.02)
                a = t + math.radians(deg)
                verts.append(at(x + r * math.sin(a), y - r * math.cos(a), z))
        for j in range(len(rows) - 1):
            for i in range(n):
                a, b = j * n + i, j * n + (i + 1) % n
                faces.append((a, a + n, b + n, b))
        ob = mesh("knob", verts, faces, BLACK, True)
        ob.modifiers.new("split", "EDGE_SPLIT").split_angle = math.radians(38)
        s, c = math.sin(math.radians(deg)), math.cos(math.radians(deg))

        def turned(a, b, z):
            return at(x + a * c - b * s, y + a * s + b * c, z)
        # A finger bar across the top with the pointer let into it.
        bar = [(-4.2, 15), (4.2, 15), (3.4, -19), (-3.4, -19)]
        top = [(-3.2, 14), (3.2, 14), (2.4, -18), (-2.4, -18)]
        v = [turned(a, b, 1.4) for a, b in bar] + [turned(a, b, 2.1) for a, b in top]
        sides = [(j, (j + 1) % 4, 4 + (j + 1) % 4, 4 + j) for j in range(4)]
        bevel(mesh("bar", v, [(4, 5, 6, 7)] + sides, BLACK), 0.08)
        mark = [(-1.5, -1), (1.5, -1), (1.5, -17.4), (-1.5, -17.4)]
        mesh("mark", [turned(a, b, 2.115) for a, b in mark], [(0, 1, 2, 3)], IVORY)


def bats():
    """Bat-handle toggles from the bottom stop to the top."""
    for k, throw in enumerate(BAT):
        x, y = 20 + 40 * k, 30
        lean = math.radians(56 * throw)
        up, out = math.sin(lean), math.cos(lean)
        verts, faces, n = [], [], 32
        prof = [(3.0, 0.2), (3.4, 6), (4.6, 15), (5.6, 21), (5.4, 24), (4.0, 26.6), (1.8, 27.9), (0.02, 28.2)]
        for r, along in prof:
            for j in range(n):
                t = math.tau * j / n
                a, b = r * math.cos(t), r * math.sin(t)
                verts.append(at(x + a, y - (up * along + b * out), 0.3 + (out * along - b * up) * U))
        for j in range(len(prof) - 1):
            for i in range(n):
                a, b = j * n + i, j * n + (i + 1) % n
                faces.append((a, b, b + n, a + n))
        mesh("bat", verts, faces, CHROME, True)


for build, name, w, h in [
    (cluster, "cluster", 446, 176),
    (switchbox, "switchbox", 340, 126),
    (knobs, "knob", 60 * len(KNOB), 60),
    (bats, "bat", 40 * len(BAT), 60),
]:
    if ONLY in ("", name):
        clear()
        light()
        if build in (knobs, bats):
            catcher()
        build()
        shoot(name + ".png", w, h)
