"""Original empty produce crate for the shop stall out front, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-stall-crate.py -- \
        crates/sim_preview/assets/models/tango/shop/stall_crate_empty.glb [render.png]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
skids rest at y = 0, the origin is the centre of the footprint, the 0.62 m
width runs along X and the 0.64 m depth along Z. The front (stencilled grower
mark and the replacement slat) faces glTF +Z. Handholds are cut through the
top board at both X ends. Bounds: 0.62 x 0.30 x 0.64 m (w x h x d).
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Euler, Vector

# Shell is inset so the nail heads and paint land exactly on 0.62 x 0.64.
W, D, H = 0.6188, 0.6388, 0.30
POST = 0.042
SLAT_T = 0.014
rng = random.Random(7351)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def paint(name, rgb, rough=0.86):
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

    The crate has to fit the 250-triangle prop budget, so boxes skip faces
    that sit against another board or face the stall top.
    """

    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def box(self, center, size, mat, skip=(), tilt=None):
        cx, cy, cz = center
        hx, hy, hz = (v / 2 for v in size)
        corners = {}
        for sx in (-1, 1):
            for sy in (-1, 1):
                for sz in (-1, 1):
                    v = Vector((sx * hx, sy * hy, sz * hz))
                    if tilt:
                        v.rotate(Euler(tilt))
                    corners[sx, sy, sz] = len(self.verts)
                    self.verts.append((cx + v.x, cy + v.y, cz + v.z))
        c = corners
        quads = {
            "-x": (c[-1, -1, -1], c[-1, -1, 1], c[-1, 1, 1], c[-1, 1, -1]),
            "+x": (c[1, -1, -1], c[1, 1, -1], c[1, 1, 1], c[1, -1, 1]),
            "-y": (c[-1, -1, -1], c[1, -1, -1], c[1, -1, 1], c[-1, -1, 1]),
            "+y": (c[-1, 1, -1], c[-1, 1, 1], c[1, 1, 1], c[1, 1, -1]),
            "-z": (c[-1, -1, -1], c[-1, 1, -1], c[1, 1, -1], c[1, -1, -1]),
            "+z": (c[-1, -1, 1], c[1, -1, 1], c[1, 1, 1], c[-1, 1, 1]),
        }
        m = self.slot(mat)
        for key, quad in quads.items():
            if key not in skip:
                self.faces.append(quad)
                self.mats.append(m)

    def decal(self, center, w, h, mat, face, angle=0.0):
        """A flat paint or shadow mark lying 0.6 mm proud of a board face."""
        cx, cy, cz = center
        ca, sa = math.cos(angle), math.sin(angle)
        pts = []
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            du, dv = u * w / 2 * ca - v * h / 2 * sa, u * w / 2 * sa + v * h / 2 * ca
            if face == "-y":
                pts.append((cx + du, cy, cz + dv))
            elif face == "+y":
                pts.append((cx - du, cy, cz + dv))
            elif face == "-x":
                pts.append((cx, cy - du, cz + dv))
            else:
                pts.append((cx, cy + du, cz + dv))
        base = len(self.verts)
        self.verts += pts
        self.faces.append(tuple(range(base, base + 4)))
        self.mats.append(self.slot(mat))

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
    grey = paint("Sun-silvered spruce", (0.30, 0.28, 0.25))
    grey3 = paint("Brine-greyed spruce", (0.25, 0.25, 0.23))
    grey2 = paint("Damp-darkened spruce", (0.20, 0.17, 0.14))
    fresh = paint("Replacement cedar slat", (0.50, 0.32, 0.18), rough=0.78)
    post = paint("Oiled corner post", (0.17, 0.12, 0.08))
    iron = paint("Rusted nail heads", (0.22, 0.12, 0.07), rough=0.6)
    stain = paint("Root-soil stain", (0.10, 0.08, 0.06), rough=0.95)
    teal = paint("Faded teal stencil", (0.16, 0.36, 0.36), rough=0.9)
    ochre = paint("Chalked tally", (0.80, 0.74, 0.60), rough=0.95)
    m = Mesh()
    t = SLAT_T
    floor_z = 0.022

    # Two skids keep the floor off a wet stall top and give fingers a gap.
    for sx in (-1, 1):
        m.box((sx * (W / 2 - 0.06), 0, floor_z / 2), (0.05, D - 2 * t, floor_z), post, skip=("-z",))
    # Slatted floor across the width, with drainage gaps.
    n_floor = 4
    pitch = (D - 2 * t) / n_floor
    for i in range(n_floor):
        y = -D / 2 + t + pitch * (i + 0.5)
        m.box((0, y, floor_z + t / 2), (W - 2 * t, pitch - 0.022, t), stain if i == 1 else grey2,
              skip=("-z", "-x", "+x"))
    # Corner posts, hidden outside by the slats; only the inner faces and top show.
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.box((sx * (W / 2 - POST / 2 - t), sy * (D / 2 - POST / 2 - t), floor_z + (H - floor_z) / 2),
                  (POST, POST, H - floor_z), post,
                  skip=("-z", "-x" if sx < 0 else "+x", "-y" if sy < 0 else "+y"))
    # Three boards per face with daylight between them.
    rows = [(0.072, 0.070), (0.160, 0.070), (0.257, 0.082)]
    for sy in (-1, 1):  # front (Blender -Y = glTF +Z) and back, full width
        for r, (z, h) in enumerate(rows):
            mat = grey if (r + (sy > 0)) % 2 == 0 else grey3
            if sy == -1 and r == 1:
                mat = fresh  # the board that split was replaced in cedar
            m.box((0, sy * (D / 2 - t / 2), z), (W, t, h), mat, skip=("-z",),
                  tilt=(0, rng.uniform(-0.012, 0.012), 0))
    for sx in (-1, 1):  # ends sit between the long boards
        for r, (z, h) in enumerate(rows):
            mat = grey2 if (sx == 1 and r == 0) else (grey3 if r == 1 else grey)
            m.box((sx * (W / 2 - t / 2), 0, z), (t, D - 2 * t, h), mat, skip=("-z", "-y", "+y"),
                  tilt=(rng.uniform(-0.01, 0.01), 0, 0))
            if r == 2:
                # Handhold read as a dark slot, inside and out, at stall distance.
                face = "-x" if sx < 0 else "+x"
                inner = "+x" if sx < 0 else "-x"
                off = 0.0006
                m.decal((sx * (W / 2 + off), 0, H - 0.036), 0.11, 0.03, stain, face)
                m.decal((sx * (W / 2 - t - off), 0, H - 0.036), 0.11, 0.03, stain, inner)

    fy = -(D / 2 + 0.0006)
    # Rusted nails at the front corners where boards were re-fixed.
    for x in (-(W / 2 - 0.035), W / 2 - 0.035):
        for z in (rows[0][0], rows[2][0]):
            m.decal((x, fy, z), 0.009, 0.009, iron, "-y")
    # Faded grower stencil on the cedar board: a wave over three bars.
    for x, a in ((-0.19, 0.5), (-0.14, -0.5), (-0.09, 0.5), (-0.04, -0.5)):
        m.decal((x, fy, 0.165), 0.058, 0.011, teal, "-y", a)
    for k in range(3):
        m.decal((0.08 + 0.03 * k, fy, 0.16), 0.012, 0.035, teal, "-y")
    # Soil splashed up the bottom front board from being set down in mud.
    m.decal((0, fy, 0.05), W - 0.03, 0.024, stain, "-y")
    # A chalk tally on the top board: whoever minds the stall counts its trips.
    for k in range(4):
        m.decal((0.12 + 0.018 * k, fy, H - 0.04), 0.004, 0.04, ochre, "-y")
    m.decal((0.147, fy, H - 0.04), 0.075, 0.004, ochre, "-y", 0.45)
    # A dropped-corner chip on the back top board.
    m.decal((W / 2 - 0.07, D / 2 + 0.0006, H - 0.008), 0.05, 0.014, stain, "+y")
    return m.object("stall_crate_empty")


def check(crate):
    lo = Vector([min(v.co[i] for v in crate.data.vertices) for i in range(3)])
    hi = Vector([max(v.co[i] for v in crate.data.vertices) for i in range(3)])
    print("bounds min", tuple(round(c, 4) for c in lo), "max", tuple(round(c, 4) for c in hi))
    print("size", tuple(round(c, 4) for c in hi - lo), "tris",
          sum(len(p.vertices) - 2 for p in crate.data.polygons))


def render(path):
    scene = bpy.context.scene
    # Cycles on the CPU: headless runs often have no GPU device for EEVEE.
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 64
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = 1024
    scene.render.resolution_y = 768
    world = bpy.data.worlds.new("overcast coast")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value = (0.55, 0.62, 0.68, 1)
    bg.inputs[1].default_value = 0.8
    scene.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.5
    sun.rotation_euler = (math.radians(50), 0, math.radians(35))
    scene.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, 0))
    ground = bpy.context.active_object
    ground.data.materials.append(paint("stall boards", (0.12, 0.11, 0.10)))
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.lens = 50
    scene.collection.objects.link(cam)
    scene.camera = cam
    target = Vector((0, 0, 0.12))
    cam.location = Vector((0.95, -1.35, 1.0))
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    out = Path(args[0])
    reset()
    crate = build()
    check(crate)
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    crate.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", use_selection=True,
                              export_yup=True, export_apply=True)
    if len(args) > 1:
        render(str(Path(args[1]).resolve()))


main()
