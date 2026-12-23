"""Original coopered soaking tub for Kittiwake's wash house, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-coopered-tub.py -- \
        crates/sim_preview/assets/models/tango/wash_house/coopered_tub.glb [render.png ...]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
skids rest at y = 0, the origin is the centre of the footprint, the 2.6 m
length (grip ears included) runs along X and the 1.7 m width along Z. The
front (chalk tally, owner's brand and drain bung) faces glTF +Z, the way the
wash house places each tub. The bather stands in the clear middle: nothing
but the water surface lies inside the staves. Bounds: 2.6 x 1.18 x 1.7 m.
"""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

N = 32  # staves round the oval; stave 0 is centred on +X
BASE = 0.08  # the tub stands on two skids
RIM = 1.0  # same rim height as the block stand-in
WATER = 0.78  # same water line as the stand-in
TIDE = 0.07  # grey scum band left above the water
EAR_TOP = 1.18
# Outer semi-axes at the chime (bottom) and the rim: the staves splay a little.
A0, B0 = 1.23, 0.77
A1, B1 = 1.285, 0.83
WALL = 0.055
HOOP_OUT = 0.015
HOOPS = (0.24, 0.55, 0.88)
HOOP_H = 0.07


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def paint(name, rgb, rough=0.85):
    # Matte only: the project prop contract keeps metallic at 0.
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1.0)
    mat.use_nodes = True
    pbr = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    pbr.inputs["Base Color"].default_value = (*rgb, 1.0)
    pbr.inputs["Roughness"].default_value = rough
    pbr.inputs["Metallic"].default_value = 0.0
    return mat


class Mesh:
    """One mesh built face by face, so hidden faces are never made."""

    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def face(self, pts, mat):
        base = len(self.verts)
        self.verts.extend(tuple(p) for p in pts)
        self.faces.append(tuple(range(base, base + len(pts))))
        self.mats.append(self.slot(mat))

    def box(self, center, size, mat, skip=()):
        cx, cy, cz = center
        hx, hy, hz = (s / 2 for s in size)
        quads = {
            "-z": [(-1, -1, -1), (-1, 1, -1), (1, 1, -1), (1, -1, -1)],
            "+z": [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)],
            "-y": [(-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1)],
            "+y": [(1, 1, -1), (-1, 1, -1), (-1, 1, 1), (1, 1, 1)],
            "-x": [(-1, 1, -1), (-1, -1, -1), (-1, -1, 1), (-1, 1, 1)],
            "+x": [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)],
        }
        for key, quad in quads.items():
            if key in skip:
                continue
            self.face([(cx + x * hx, cy + y * hy, cz + z * hz) for x, y, z in quad], mat)

    def build(self, name):
        me = bpy.data.meshes.new(name)
        me.from_pydata(self.verts, [], self.faces)
        for mat in self.slots:
            me.materials.append(mat)
        for poly, m in zip(me.polygons, self.mats):
            poly.material_index = m
        me.validate()
        me.update()
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def ring(t, z, out=0.0):
    """Point on the outer stave surface at angle t and height z."""
    k = (z - BASE) / (RIM - BASE)
    a = A0 + (A1 - A0) * k + out
    b = B0 + (B1 - B0) * k + out
    return Vector((a * math.cos(t), b * math.sin(t), z))


def inner(t, z):
    return ring(t, z, -WALL)


def build():
    oak = paint("oak_stave", (0.43, 0.27, 0.15))
    oak2 = paint("oak_stave_dark", (0.35, 0.21, 0.12))
    oak3 = paint("oak_stave_grey", (0.47, 0.37, 0.27))
    cedar = paint("cedar_new_stave", (0.66, 0.40, 0.24))
    wet = paint("oak_wet_foot", (0.22, 0.14, 0.09))
    inside = paint("oak_inside_wet", (0.27, 0.17, 0.10))
    tide = paint("tide_mark", (0.74, 0.72, 0.63), 0.95)
    rim = paint("rim_worn", (0.62, 0.46, 0.32), 0.7)
    water = paint("soak_water", (0.15, 0.31, 0.32), 0.3)
    iron = paint("hoop_iron", (0.17, 0.18, 0.18), 0.6)
    rust = paint("hoop_rust", (0.50, 0.24, 0.12), 0.95)
    chalk = paint("chalk", (0.88, 0.87, 0.80), 1.0)
    brand = paint("burnt_brand", (0.10, 0.07, 0.05), 1.0)
    cloth = paint("bath_cloth", (0.70, 0.27, 0.22), 0.95)
    cloth_stripe = paint("bath_cloth_stripe", (0.86, 0.80, 0.66), 0.95)
    hole = paint("ear_hole", (0.07, 0.05, 0.04), 1.0)

    m = Mesh()
    step = 2 * math.pi / N
    # Staves weathered unevenly; stave 21 (back-left) was replaced in cedar.
    tones = [oak, oak2, oak, oak3, oak2, oak, oak, oak3]
    for i in range(N):
        t0, t1 = (i - 0.5) * step, (i + 0.5) * step
        mat = cedar if i == 21 else tones[(i * 5) % len(tones)]
        ear = i in (0, N // 2)
        top = EAR_TOP if ear else RIM
        # Outer face: a wet, darker foot where the floor is sluiced every day.
        for z0, z1, mt in ((BASE, 0.2, wet), (0.2, top, mat)):
            m.face([ring(t0, z0), ring(t1, z0), ring(t1, z1), ring(t0, z1)], mt)
        # Inner face above the water: the soaked wood, then the tide band.
        for z0, z1, mt in ((WATER - 0.02, WATER + TIDE, tide), (WATER + TIDE, top, inside)):
            m.face([inner(t1, z0), inner(t0, z0), inner(t0, z1), inner(t1, z1)], mt)
        # Rim, polished pale by arms and towels.
        m.face([ring(t0, top), ring(t1, top), inner(t1, top), inner(t0, top)], rim)
        if ear:
            # The grip ears stand proud of the rim: close their sides and
            # cut a dark hand hole through both faces.
            for t in (t0, t1):
                a, b = ring(t, RIM), ring(t, EAR_TOP)
                c, d = inner(t, EAR_TOP), inner(t, RIM)
                pts = [a, b, c, d] if t == t0 else [d, c, b, a]
                m.face(pts, mat)
            tm = (t0 + t1) / 2
            for f, sgn in ((ring, 1), (inner, -1)):
                p = f(tm, 1.09)
                n = Vector((math.cos(tm), math.sin(tm), 0)) * 0.003 * sgn
                side = Vector((-math.sin(tm), math.cos(tm), 0)) * 0.075
                up = Vector((0, 0, 0.035))
                quad = [p - side - up, p + side - up, p + side + up, p - side + up]
                if sgn < 0:
                    quad.reverse()
                m.face([q + n for q in quad], hole)

    # Three iron hoops, standing just proud of the staves.
    for h in HOOPS:
        z0, z1 = h - HOOP_H / 2, h + HOOP_H / 2
        for i in range(N):
            t0, t1 = (i - 0.5) * step, (i + 0.5) * step
            m.face(
                [ring(t0, z0, HOOP_OUT), ring(t1, z0, HOOP_OUT),
                 ring(t1, z1, HOOP_OUT), ring(t0, z1, HOOP_OUT)],
                iron,
            )
            m.face(
                [ring(t0, z1, HOOP_OUT), ring(t1, z1, HOOP_OUT), ring(t1, z1), ring(t0, z1)],
                iron,
            )
    # Rust bled down the staves from the hoops, worst on the front and right.
    for i, h, drop in ((29, 0.55, 0.16), (27, 0.88, 0.12), (3, 0.24, 0.1), (25, 0.55, 0.1), (12, 0.88, 0.14)):
        t = i * step
        z1 = h - HOOP_H / 2
        w = step * 0.18
        m.face([ring(t - w, z1 - drop, 0.003), ring(t + w, z1 - drop, 0.003),
                ring(t + w, z1, 0.003), ring(t - w, z1, 0.003)], rust)

    # Water surface: an opaque oval just inside the staves at the water line.
    cx = [inner((k + 0.5) * step, WATER) for k in range(N)]
    m.face([Vector((p.x, p.y, WATER)) for p in cx], water)

    # Two skids along the short axis keep the chime off the wet floor.
    for x in (-0.62, 0.62):
        m.box((x, 0, BASE / 2), (0.14, 1.36, BASE), oak2, skip=("-z",))

    # Front (Blender -Y = glTF +Z): a chalk tally of this week's soaks on the
    # stave between the bottom and middle hoops, and the owner's burnt brand.
    front = -math.pi / 2
    for k in range(5):
        t = front + 0.06 + k * 0.025
        z0, z1 = 0.33, 0.47
        if k == 4:  # the fifth stroke crosses the other four
            a, b = ring(front + 0.05, 0.35, 0.004), ring(front + 0.17, 0.45, 0.004)
            off = Vector((0, 0, 0.008))
            m.face([a - off, b - off, b + off, a + off], chalk)
            continue
        dx = Vector((0.006, 0, 0))
        a, b = ring(t, z0, 0.004), ring(t, z1, 0.004)
        m.face([a - dx, a + dx, b + dx, b - dx], chalk)
    # Brand: a small kittiwake-wing chevron burnt into the stave left of centre.
    p = ring(front - 0.16, 0.72, 0.003)
    for s in (-1, 1):
        a = p + Vector((s * 0.09, 0, 0.04))
        b = p + Vector((0, 0, -0.01))
        off = Vector((0, 0, 0.018))
        quad = [b - off, a - off, a + off, b + off] if s > 0 else [a - off, b - off, b + off, a + off]
        m.face(quad, brand)

    # Drain bung low on the front right: a turned peg plugging the stave.
    t = front + 0.55
    c = ring(t, 0.13, 0.0)
    nrm = Vector((math.cos(t) / A0, math.sin(t) / B0, 0)).normalized()
    m.box(tuple(c + nrm * 0.035), (0.07, 0.07, 0.07), oak3, skip=())

    # Bath cloth folded over the back rim (Blender +Y), hung to dry.
    tb = math.pi / 2 + 0.35
    side = 0.2
    tl, tr = tb - side, tb + side
    lift = 0.012
    o = lambda t, z: ring(t, z, lift)
    n = lambda t, z: ring(t, z, -WALL - lift)
    # Outer flap with a stripe at its hem, over the rim, then a short inner flap.
    m.face([o(tr, 0.6), o(tl, 0.6), o(tl, RIM + lift), o(tr, RIM + lift)], cloth)
    m.face([o(tr, 0.53), o(tl, 0.53), o(tl, 0.6), o(tr, 0.6)], cloth_stripe)
    m.face([o(tr, RIM + lift), o(tl, RIM + lift), n(tl, RIM + lift), n(tr, RIM + lift)], cloth)
    m.face([n(tl, 0.9), n(tr, 0.9), n(tr, RIM + lift), n(tl, RIM + lift)], cloth)

    ob = m.build("coopered_tub")
    return ob


def frame_render(path, ob, view):
    scene = bpy.context.scene
    for o in list(scene.objects):
        if o.type in {"CAMERA", "LIGHT"}:
            bpy.data.objects.remove(o)
    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    target = Vector((0, 0, 0.5))
    cam.location = target + Vector(view)
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam_data.lens = 50
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.5
    sun.rotation_euler = (math.radians(50), math.radians(10), math.radians(-35))
    scene.collection.objects.link(sun)
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.55, 0.6, 0.65, 1)
    bg.inputs["Strength"].default_value = 0.6
    scene.world = world
    # Cycles on the CPU: renders headless without a GPU.
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = False
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = 1024
    scene.render.resolution_y = 768
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = Path(argv[0] if argv else "coopered_tub.glb")
    reset()
    ob = build()
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.export_scene.gltf(
        filepath=str(out),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
    )
    views = [(2.6, -4.2, 3.0), (-1.2, -2.2, 4.6), (4.6, 1.4, 1.2)]
    for png, view in zip(argv[1:], views):
        frame_render(str(Path(png).resolve()), ob, view)


if __name__ == "__main__":
    main()
