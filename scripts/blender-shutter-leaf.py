"""Original board-and-batten shutter leaf for a coastal shop window, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-shutter-leaf.py -- \
        crates/sim_preview/assets/models/tango/shop/shutter_leaf.glb [render.png [half-open.png]]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
bottom of the leaf rests at y = 0, the origin is the centre of its footprint,
the 0.60 m width runs along X and the 0.06 m depth along Z. The painted,
battened face looks out from the wall along glTF +Z. The hinge edge, with its
two strap hinges and pintle knuckles, is the +X edge; the hinge pins sit on the
line x = +0.285, z = -0.012 (glTF), so swing the leaf about that line. Bounds: 0.60 x 1.90 x 0.06 m (w x h x d).
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

W, H, D = 0.60, 1.90, 0.06
HALF_D = D / 2
# Blender -Y is the outside face (glTF +Z). Layers, outside to wall:
STRAP = (-0.030, -0.025)  # iron strap hinges on the battens
BATTEN = (-0.025, -0.003)  # three battens and the brace
BOARD = (-0.003, 0.024)  # five vertical boards
PIN_X, PIN_Y = 0.285, 0.012  # pintle line on the hinge (+X) edge
rng = random.Random(40612)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def paint(name, rgb, rough=0.88):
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
    """One mesh built face by face, so faces nobody sees are never made.

    The leaf has to fit the 250-triangle prop budget, so boxes skip faces
    that sit against another board, and paint marks are single quads.
    """

    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def quad(self, pts, mat):
        base = len(self.verts)
        self.verts += pts
        self.faces.append(tuple(range(base, base + 4)))
        self.mats.append(self.slot(mat))

    def box(self, lo, hi, mat, skip=(), face_mats=None, slant=0.0):
        """An axis box from corner lo to hi; `slant` shifts the top (+z) ends in x."""
        (x0, y0, z0), (x1, y1, z1) = lo, hi

        def p(sx, sy, sz):
            x = x1 if sx > 0 else x0
            if sz > 0:
                x += slant
            return (x, y1 if sy > 0 else y0, z1 if sz > 0 else z0)

        faces = {
            "-x": [(-1, -1, -1), (-1, -1, 1), (-1, 1, 1), (-1, 1, -1)],
            "+x": [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)],
            "-y": [(-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1)],
            "+y": [(-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)],
            "-z": [(-1, -1, -1), (-1, 1, -1), (1, 1, -1), (1, -1, -1)],
            "+z": [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)],
        }
        for key, corners in faces.items():
            if key in skip:
                continue
            self.quad([p(*c) for c in corners], (face_mats or {}).get(key, mat))

    def brace(self, a, b, width, y0, y1, mat):
        """A flat diagonal board from point a to b (x, z) on the y0..y1 layer."""
        d = Vector((b[0] - a[0], b[1] - a[1]))
        n = Vector((-d.y, d.x)).normalized() * width / 2
        ring = [Vector(a) - n, Vector(b) - n, Vector(b) + n, Vector(a) + n]
        out = [(v.x, y0, v.y) for v in ring]
        back = [(v.x, y1, v.y) for v in ring]
        self.quad([out[0], out[3], out[2], out[1]], mat)  # outside face
        self.quad([out[0], out[1], back[1], back[0]], mat)  # long edges
        self.quad([out[2], out[3], back[3], back[2]], mat)

    def mark(self, x, z, w, h, mat, y=None, angle=0.0, back=False):
        """A flat paint, rust or wear mark lying 0.6 mm proud of a face."""
        ca, sa = math.cos(angle), math.sin(angle)
        pts = []
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            du = u * w / 2 * ca - v * h / 2 * sa
            dv = u * w / 2 * sa + v * h / 2 * ca
            pts.append((x + (-du if back else du), y, z + dv))
        self.quad(pts, mat)

    def object(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.verts, [], self.faces)
        for mat in self.slots:
            mesh.materials.append(mat)
        for poly, m in zip(mesh.polygons, self.mats):
            poly.material_index = m
        mesh.validate()
        mesh.update()
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def build():
    # The shop's shutter teal (storefront.rs paints placeholders 0x24514f), sun-faded.
    teal = paint("Sun-faded shop teal", (0.10, 0.27, 0.26))
    teal2 = paint("Chalky weathered teal", (0.17, 0.33, 0.31))
    teal_dark = paint("Repainted batten teal", (0.06, 0.19, 0.19), rough=0.8)
    bare = paint("Silvered bare spruce", (0.33, 0.31, 0.28))
    inside = paint("Unpainted inner boards", (0.26, 0.21, 0.16))
    fresh = paint("Replacement cedar board", (0.38, 0.25, 0.16), rough=0.8)
    iron = paint("Tarred strap iron", (0.07, 0.07, 0.07), rough=0.55)
    rust = paint("Rust bleed", (0.22, 0.11, 0.06), rough=0.9)
    salt = paint("Salt bloom", (0.36, 0.42, 0.40), rough=0.97)
    grime = paint("Hand grime", (0.09, 0.08, 0.07), rough=0.7)
    chalk = paint("Chalked storm date", (0.86, 0.83, 0.74), rough=0.97)
    m = Mesh()
    x0, x1 = -W / 2, PIN_X - 0.008  # boards stop short of the pintle barrels

    # Five vertical boards with hairline gaps; the bottoms are uneven from rot
    # and the third board was replaced in cedar and never painted to match.
    n = 5
    gap = 0.004
    bw = (x1 - x0 - gap * (n - 1)) / n
    board_mats = [teal, teal2, fresh, teal, teal2]
    for i in range(n):
        bx0 = x0 + i * (bw + gap)
        z0 = [0.0, 0.006, 0.0, 0.011, 0.003][i]
        z1 = H - [0.0, 0.004, 0.0, 0.0, 0.007][i]
        skip = [] if i in (0, n - 1) else ["-x", "+x"]
        if i == 0:
            skip.append("+x")
        if i == n - 1:
            skip.append("-x")
        m.box((bx0, BOARD[0], z0), (bx0 + bw, BOARD[1], z1), board_mats[i], skip=skip,
              face_mats={"+y": inside, "-z": inside, "+z": bare})

    # Three battens across the outside (shown when shut), Z-braced so the
    # brace climbs from the hinge side at the bottom: it holds the free edge up.
    bat_w = 0.11
    bat_x0, bat_x1 = x0 + 0.03, x1 - 0.012
    rows = [0.22, 0.95, H - 0.22]
    for z in rows:
        m.box((bat_x0, BATTEN[0], z - bat_w / 2), (bat_x1, BATTEN[1], z + bat_w / 2), teal_dark,
              skip=("+y",), face_mats={"+z": bare, "-x": bare})
    for lo, hi in ((rows[0], rows[1]), (rows[1], rows[2])):
        m.brace((bat_x1 - 0.06, lo + bat_w / 2), (bat_x0 + 0.06, hi - bat_w / 2), 0.09,
                BATTEN[0] + 0.002, BATTEN[1], teal_dark)

    # Strap hinges on the top and bottom battens, with a barrel at the edge.
    for z in (rows[0], rows[2]):
        m.box((x0 + 0.17, STRAP[0], z - 0.019), (PIN_X - 0.012, STRAP[1], z + 0.019), iron,
              skip=("+y",))
        m.box((PIN_X - 0.015, -HALF_D + 0.002, z - 0.045), (W / 2, HALF_D, z + 0.045), iron,
              skip=())
        m.mark(x0 + 0.165, z, 0.03, 0.03, iron, y=STRAP[0], angle=math.pi / 4)  # spear tip
        m.mark(x0 + 0.17, z - 0.035, 0.022, 0.04, rust, y=BATTEN[0] - 0.0006)  # rust bleed
        for k in range(3):  # clinched nails through the strap
            m.mark(x0 + 0.21 + 0.09 * k, z, 0.012, 0.012, grime, y=STRAP[0] - 0.0006)

    # The pull: an iron hook-and-eye block on the free edge, mid-height,
    # where hands have greyed the paint over years of opening and shutting.
    m.box((x0, -HALF_D, 0.93), (x0 + 0.03, BATTEN[0], 0.97), iron, skip=("+y",))
    fy = BOARD[0] - 0.0006
    m.mark(x0 + 0.05, 1.02, 0.07, 0.24, grime, y=fy)
    # Bare wood where the locking bar has rubbed across the middle batten.
    m.mark(-0.02, rows[1] + 0.05, W - 0.16, 0.014, bare, y=BATTEN[0] - 0.0006)
    m.mark(0.05, rows[1] - 0.048, 0.22, 0.01, bare, y=BATTEN[0] - 0.0006)
    # Paint peeled back to silvered wood on the weather side.
    for x, z, w, h, a in ((-0.17, 1.47, 0.07, 0.16, 0.1), (0.18, 0.62, 0.06, 0.11, -0.2),
                          (-0.06, 1.78, 0.05, 0.06, 0.3), (0.21, 1.31, 0.05, 0.09, 0.0)):
        m.mark(x, z, w, h, bare, y=fy, angle=a)
    # Salt bloom and rot darkening along the bottom, where spray and rain sit.
    m.mark(-0.01, 0.075, W - 0.06, 0.07, salt, y=fy)
    m.mark(0.0, 0.025, W - 0.04, 0.04, grime, y=fy - 0.0002)
    m.mark(0.02, rows[0] - 0.045, W - 0.14, 0.012, salt, y=BATTEN[0] - 0.0006)
    # Chalked tick marks on the top batten: each storm it was barred for.
    for k in range(5):
        m.mark(-0.18 + 0.02 * k, rows[2] + 0.005, 0.005, 0.05, chalk, y=BATTEN[0] - 0.0006,
               angle=rng.uniform(-0.08, 0.08))
    m.mark(-0.14, rows[2] + 0.005, 0.11, 0.005, chalk, y=BATTEN[0] - 0.0007, angle=0.5)
    # Inside face: the pencilled shop number and a salt tide line.
    by = BOARD[1] + 0.0006
    m.mark(0.0, 0.1, W - 0.08, 0.05, salt, y=by, back=True)
    m.mark(-0.12, 1.7, 0.09, 0.02, grime, y=by, back=True)
    return m.object("shutter_leaf")


def check(leaf):
    lo = Vector([min(v.co[i] for v in leaf.data.vertices) for i in range(3)])
    hi = Vector([max(v.co[i] for v in leaf.data.vertices) for i in range(3)])
    print("bounds min", tuple(round(c, 4) for c in lo), "max", tuple(round(c, 4) for c in hi))
    print("size", tuple(round(c, 4) for c in hi - lo), "tris",
          sum(len(p.vertices) - 2 for p in leaf.data.polygons))


def stage(leaf, open_deg):
    """A plank wall behind the leaf, the leaf hung on its pintles."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 64
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = 900
    scene.render.resolution_y = 1100
    world = bpy.data.worlds.new("overcast coast")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value = (0.55, 0.62, 0.68, 1)
    bg.inputs[1].default_value = 0.8
    scene.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.5
    sun.rotation_euler = (math.radians(55), 0, math.radians(-30))
    scene.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=6, location=(0, 1.0, 0))
    bpy.context.active_object.data.materials.append(paint("wet ground", (0.12, 0.11, 0.10)))
    bpy.ops.mesh.primitive_cube_add(location=(0, HALF_D + 0.03, 1.3), scale=(1.6, 0.03, 1.3))
    bpy.context.active_object.data.materials.append(paint("shop wall", (0.42, 0.36, 0.30)))
    # Pivot about the pintle line, as the game swings it.
    pin = Vector((PIN_X, PIN_Y, 0))
    leaf.location = pin
    leaf.data.transform(Matrix.Translation(-pin))
    leaf.rotation_euler = (0, 0, math.radians(open_deg))
    leaf.location.z = 0.35


def render(path, open_deg, eye):
    scene = bpy.context.scene
    leaf = bpy.data.objects["shutter_leaf"]
    if "cam" not in bpy.data.objects:
        stage(leaf, open_deg)
        cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
        cam.data.lens = 45
        scene.collection.objects.link(cam)
        scene.camera = cam
    leaf.rotation_euler = (0, 0, math.radians(open_deg))
    cam = scene.camera
    target = Vector((0, 0, 1.25))
    cam.location = Vector(eye)
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    out = Path(args[0])
    reset()
    leaf = build()
    check(leaf)
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    leaf.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", use_selection=True,
                              export_yup=True, export_apply=True)
    if len(args) > 1:
        render(str(Path(args[1]).resolve()), 0, (-1.3, -3.2, 1.8))
    if len(args) > 2:
        render(str(Path(args[2]).resolve()), 45, (1.6, -3.1, 2.1))


main()
