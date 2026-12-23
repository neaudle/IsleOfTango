"""Original backed waiting settle for Kittiwake's wash house, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-waiting-settle.py -- \
        crates/sim_preview/assets/models/tango/wash_house/waiting_settle.glb [render.png ...]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
feet rest at y = 0, the origin is the centre of the footprint, the 3.4 m
length runs along X and the 0.8 m depth along Z. The seat front faces glTF
+Z (Blender -Y), the way the wash house places the settle with its front
toward the room. The two waiting places in `occupancy.rs` sit 0.55 m either
side of the centre and 0.2 m in front of it; the seat is rubbed pale there.
Bounds: 3.4 x 1.4 x 0.8 m.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

HALF = 1.70  # outer face of each end board
END_T = 0.08  # end board thickness
INNER = HALF - END_T
SEAT = 0.46  # seat top
TOP = 1.40  # top rail
FRONT, BACK = -0.40, 0.40  # Blender Y; front is -Y (glTF +Z)
PLACES = (-0.55, 0.55)  # waiting places along the seat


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
    """One mesh of closed solids; normals are made consistent at the end."""

    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def face(self, ids, mat):
        self.faces.append(tuple(ids))
        self.mats.append(self.slot(mat))

    def hexa(self, pts, mat, skip=()):
        """Eight corners: bottom ring (z0) then top ring (z1), each
        (-x-y, +x-y, +x+y, -x+y)."""
        b = len(self.verts)
        self.verts.extend(tuple(p) for p in pts)
        sides = {
            "-z": (0, 3, 2, 1),
            "+z": (4, 5, 6, 7),
            "-y": (0, 1, 5, 4),
            "+x": (1, 2, 6, 5),
            "+y": (2, 3, 7, 6),
            "-x": (3, 0, 4, 7),
        }
        for key, quad in sides.items():
            if key not in skip:
                self.face([b + i for i in quad], mat)

    def box(self, lo, hi, mat, skip=()):
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        self.hexa(
            [
                (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
                (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1),
            ],
            mat,
            skip,
        )

    def prism(self, profile, x0, x1, mat, side_mat=None):
        """A board cut to a (y, z) outline, from x0 to x1."""
        b = len(self.verts)
        n = len(profile)
        self.verts.extend((x0, y, z) for y, z in profile)
        self.verts.extend((x1, y, z) for y, z in profile)
        self.face([b + i for i in range(n)], side_mat or mat)
        self.face([b + n + i for i in reversed(range(n))], side_mat or mat)
        for i in range(n):
            j = (i + 1) % n
            self.face([b + i, b + j, b + n + j, b + n + i], mat)

    def build(self, name):
        me = bpy.data.meshes.new(name)
        me.from_pydata(self.verts, [], self.faces)
        for mat in self.slots:
            me.materials.append(mat)
        for poly, m in zip(me.polygons, self.mats):
            poly.material_index = m
        me.validate()
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        me.update()
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def back_y(z, out=0.0):
    """Front face of the raked back boards at height z."""
    return 0.30 + (z - SEAT) / (TOP - 0.08 - SEAT) * 0.06 - out


def build():
    oak = paint("oak_settle", (0.42, 0.27, 0.15))
    oak2 = paint("oak_settle_dark", (0.33, 0.20, 0.11))
    oak3 = paint("oak_settle_grey", (0.48, 0.39, 0.29))
    pine = paint("pine_new_board", (0.64, 0.46, 0.28))
    worn = paint("seat_worn", (0.55, 0.38, 0.24), 0.6)
    arm = paint("arm_worn", (0.60, 0.44, 0.29), 0.6)
    wet = paint("oak_wet_foot", (0.20, 0.13, 0.08))
    carved = paint("carved_mark", (0.10, 0.07, 0.05), 1.0)
    chalk = paint("chalk", (0.88, 0.87, 0.80), 1.0)
    towel = paint("towel", (0.30, 0.45, 0.52), 0.95)
    towel_stripe = paint("towel_stripe", (0.86, 0.80, 0.66), 0.95)
    rug = paint("rag_blanket", (0.62, 0.30, 0.20), 0.95)
    rug_stripe = paint("rag_blanket_stripe", (0.80, 0.68, 0.40), 0.95)
    leather = paint("clog_leather", (0.24, 0.15, 0.10), 0.8)
    sole = paint("clog_sole", (0.64, 0.52, 0.36), 0.9)

    m = Mesh()

    # End boards: tall at the back, a forward arm, bracket feet cut out.
    profile = [
        (FRONT, 0.0), (-0.24, 0.0), (-0.18, 0.08), (0.16, 0.08), (0.22, 0.0),
        (BACK, 0.0), (BACK, TOP), (0.27, TOP), (0.22, 1.12), (0.13, 0.88),
        (0.03, 0.76), (-0.34, 0.76), (FRONT, 0.71),
    ]
    for s in (-1, 1):
        x0, x1 = sorted((s * INNER, s * HALF))
        m.prism(profile, x0, x1, oak2)
        # Hand-rubbed arm cap and the dark wet band where the floor is sluiced.
        m.box((x0, FRONT, 0.76), (x1, 0.04, 0.80), arm)
        for y0, y1 in ((FRONT, -0.24), (0.22, BACK)):
            m.box((x0 - 0.003, y0 - 0.003, 0.0), (x1 + 0.003, y1 + 0.003, 0.11), wet, ("-z",))

    # Seat: three planks; the front two are rubbed pale at the waiting places.
    planks = ((-0.38, -0.19, oak), (-0.18, 0.01, oak3), (0.02, 0.22, oak))
    for y0, y1, mat in planks:
        m.box((-INNER, y0, SEAT - 0.05), (INNER, y1, SEAT), mat)
    for px in PLACES:
        m.box((px - 0.22, -0.375, SEAT), (px + 0.22, 0.0, SEAT + 0.003), worn, ("-z",))

    # Under the seat: front apron, centre bearer and a low back stretcher.
    m.box((-INNER, -0.37, 0.30), (INNER, -0.34, SEAT - 0.05), oak2)
    m.box((-0.03, -0.30, 0.0), (0.03, 0.26, SEAT - 0.05), oak2)
    m.box((-0.03, -0.30, 0.0), (0.03, 0.26, 0.10), wet, ("-z", "+z"))
    m.box((-INNER, 0.20, 0.08), (INNER, 0.26, 0.18), oak2)

    # Back: ten raked tongue-and-groove boards; the seventh is a new pine one.
    n = 10
    w = 2 * INNER / n
    tones = [oak, oak3, oak2, oak, oak3, oak, pine, oak2, oak, oak3]
    zt = TOP - 0.08
    for i in range(n):
        xa, xb = -INNER + i * w + 0.003, -INNER + (i + 1) * w - 0.003
        yb, yt = back_y(SEAT), back_y(zt)
        m.hexa(
            [
                (xa, yb, SEAT), (xb, yb, SEAT), (xb, yb + 0.03, SEAT), (xa, yb + 0.03, SEAT),
                (xa, yt, zt), (xb, yt, zt), (xb, yt + 0.03, zt), (xa, yt + 0.03, zt),
            ],
            tones[i],
        )
    # Top rail cap, worn where hands pull people up off the settle.
    m.box((-INNER, 0.26, zt), (INNER, BACK, TOP), arm)

    # Three turned pegs on the back, one hung with a striped towel to dry.
    for px in (-1.1, 0.0, 1.1):
        y = back_y(1.22)
        m.box((px - 0.02, y - 0.09, 1.20), (px + 0.02, y, 1.24), oak2)
    ty = back_y(1.22) - 0.07
    m.box((0.96, ty, 0.88), (1.24, ty + 0.025, 1.25), towel)
    m.box((0.96, ty - 0.002, 0.93), (1.24, ty + 0.027, 0.97), towel_stripe, ("-z", "+z"))

    # Marks of use on the back boards: a chalked queue tally (four and a
    # slash) and a kittiwake cut with a pocket knife between the places.
    def mark(x, z, wd, ht, mat, lean=0.0):
        y = back_y(z, 0.004)
        c, s = math.cos(lean), math.sin(lean)
        corners = [(-wd / 2, -ht / 2), (wd / 2, -ht / 2), (wd / 2, ht / 2), (-wd / 2, ht / 2)]
        ring = [(x + u * c - v * s, z + u * s + v * c) for u, v in corners]
        pts = [(rx, y, rz) for rx, rz in ring] + [(rx, y + 0.006, rz) for rx, rz in ring]
        # hexa's two rings are the mark's front and back faces here.
        m.hexa(pts, mat)

    for k in range(4):
        mark(-1.30 + k * 0.035, 0.98, 0.012, 0.11, chalk)
    mark(-1.25, 0.98, 0.012, 0.16, chalk, lean=-1.0)
    mark(-0.045, 1.08, 0.012, 0.09, carved, lean=1.1)
    mark(0.045, 1.08, 0.012, 0.09, carved, lean=-1.1)

    # A folded rag blanket left at the far end for cold waits.
    m.box((1.08, -0.30, SEAT), (1.54, 0.16, SEAT + 0.09), rug, ("-z",))
    m.box((1.08, -0.302, SEAT + 0.03), (1.54, 0.162, SEAT + 0.05), rug_stripe, ("-z", "+z"))

    # Someone's wooden-soled clogs kicked under the seat.
    for cx, rot in ((-1.02, 0.15), (-0.86, -0.1)):
        c, s = math.cos(rot), math.sin(rot)
        def pt(u, v, z):
            return (cx + u * c - v * s, -0.10 + u * s + v * c, z)
        foot = [(-0.05, -0.14), (0.05, -0.14), (0.05, 0.14), (-0.05, 0.14)]
        m.hexa([pt(u, v, 0.0) for u, v in foot] + [pt(u, v, 0.035) for u, v in foot], sole, ("-z",))
        m.hexa([pt(u, v, 0.035) for u, v in foot] + [pt(u * 0.9, v * 0.9, 0.09) for u, v in foot], leather, ("-z",))

    return m.build("waiting_settle")


def frame_render(path, ob, view):
    scene = bpy.context.scene
    for o in list(scene.objects):
        if o.type in {"CAMERA", "LIGHT"}:
            bpy.data.objects.remove(o)
    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    target = Vector((0, 0, 0.6))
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
    out = Path(argv[0] if argv else "waiting_settle.glb")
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
    tris = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    print(f"waiting_settle: {tris} triangles, dims {tuple(round(d, 3) for d in ob.dimensions)}")
    views = [(2.4, -4.6, 1.6), (-3.2, -3.0, 2.8), (4.6, 0.4, 0.9), (0.6, 4.2, 1.4)]
    for png, view in zip(argv[1:], views):
        frame_render(str(Path(png).resolve()), ob, view)


if __name__ == "__main__":
    main()
