"""Original shallow laundry basin for Kittiwake's wash house, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-laundry-basin.py -- \
        crates/sim_preview/assets/models/tango/wash_house/laundry_basin.glb [render.png ...]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
stand's feet rest at y = 0, the origin is the centre of the footprint, the
1.4 m length (handles included) runs along X and the 0.94 m depth along Z.
The washer's side faces glTF +Z (Blender -Y): the front rail is rubbed pale
there and nothing is built below it, so feet go under the basin. A zinc oval
basin, 0.3 m deep with 0.18 m of soapy water, sits on an oak trestle with its
rolled rim at 0.95 m. A washboard leans against the back rim; the front two
thirds of the water stay clear for the garment being scrubbed.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

N = 20  # segments round the oval; segment 0 is on +X
STAND = 0.62  # stand top, where the basin's floor rests
WALL = 0.92  # top of the pressed wall, under the rolled rim
RIM = 0.95  # top of the rolled rim
WATER = 0.80  # soapy water line
SCUM = 0.03  # pale band above the water
A0, B0 = 0.50, 0.34  # outer semi-axes at the basin floor
A1, B1 = 0.60, 0.43  # at the top of the wall
LIP = 0.025  # the rolled rim stands out this far
THICK = 0.015  # wall thickness seen at the rim
LEG_X, LEG_Y = 0.47, 0.30  # leg centres
FRONT = -1  # Blender -Y is glTF +Z, the washer's side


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
    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def face(self, pts, mat):
        b = len(self.verts)
        self.verts.extend(tuple(p) for p in pts)
        self.faces.append(tuple(range(b, b + len(pts))))
        self.mats.append(self.slot(mat))

    def hexa(self, p, mat, skip=()):
        """Eight corners: bottom ring then top ring, each (-x-y, +x-y, +x+y, -x+y)."""
        sides = {
            "-z": (0, 3, 2, 1), "+z": (4, 5, 6, 7), "-y": (0, 1, 5, 4),
            "+x": (1, 2, 6, 5), "+y": (2, 3, 7, 6), "-x": (3, 0, 4, 7),
        }
        for key, quad in sides.items():
            if key not in skip:
                self.face([p[i] for i in quad], mat)

    def box(self, lo, hi, mat, skip=()):
        (x0, y0, z0), (x1, y1, z1) = lo, hi
        self.hexa(
            [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
             (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
            mat, skip,
        )

    def build(self, name):
        # Every face is wound outward as built and kept flat; nothing is
        # welded or recalculated, so touching boxes keep their own normals.
        me = bpy.data.meshes.new(name)
        me.from_pydata(self.verts, [], self.faces)
        for mat in self.slots:
            me.materials.append(mat)
        for poly, mi in zip(me.polygons, self.mats):
            poly.material_index = mi
        me.validate()
        bm = bmesh.new()
        bm.from_mesh(me)
        # Centre the footprint exactly on the origin.
        xs = [v.co.x for v in bm.verts]
        ys = [v.co.y for v in bm.verts]
        shift = Vector(((min(xs) + max(xs)) / -2, (min(ys) + max(ys)) / -2, 0))
        for v in bm.verts:
            v.co += shift
        bm.to_mesh(me)
        bm.free()
        me.update()
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob


def oval(t, z, out=0.0):
    """Point on the basin wall at angle t and height z, pushed out by `out`."""
    f = (z - STAND) / (WALL - STAND)
    a = A0 + (A1 - A0) * f + out
    b = B0 + (B1 - B0) * f + out
    return (a * math.cos(t), b * math.sin(t), z)


def oriented(origin, u, v, w):
    """Box corners from an origin and three edge vectors."""
    o = Vector(origin)
    u, v, w = Vector(u), Vector(v), Vector(w)
    if u.cross(v).dot(w) < 0:  # keep the corner order right-handed
        o, u = o + u, -u
    return [o, o + u, o + u + v, o + v, o + w, o + u + w, o + u + v + w, o + v + w]


def build():
    zinc = paint("zinc_basin", (0.40, 0.43, 0.43), 0.55)
    zinc_dull = paint("zinc_dull", (0.30, 0.32, 0.32), 0.7)
    zinc_rim = paint("zinc_rim_worn", (0.56, 0.57, 0.55), 0.45)
    solder = paint("solder_patch", (0.20, 0.21, 0.22), 0.6)
    scum = paint("soap_scum", (0.66, 0.65, 0.58), 0.9)
    water = paint("soapy_water", (0.30, 0.37, 0.36), 0.25)
    suds = paint("suds", (0.74, 0.76, 0.72), 0.95)
    oak = paint("oak_stand", (0.40, 0.27, 0.16))
    oak2 = paint("oak_stand_dark", (0.31, 0.20, 0.12))
    worn = paint("oak_rubbed", (0.58, 0.43, 0.29), 0.6)
    wet = paint("oak_wet_foot", (0.19, 0.12, 0.08))
    carved = paint("carved_mark", (0.10, 0.07, 0.05), 1.0)
    pine = paint("pine_board", (0.66, 0.50, 0.32))
    rib = paint("washboard_zinc", (0.50, 0.52, 0.50), 0.5)
    soap = paint("yellow_soap", (0.86, 0.72, 0.36), 0.7)
    bristle = paint("bristle", (0.22, 0.17, 0.12), 1.0)
    hoop = paint("pail_hoop", (0.29, 0.31, 0.32), 0.7)

    m = Mesh()
    step = 2 * math.pi / N
    angles = [i * step for i in range(N)]

    # Basin: floor cap, pressed outer wall, rolled rim, inner wall down to the
    # water, a scum band and the water surface. Nothing below the water.
    m.face([oval(t, STAND) for t in reversed(angles)], zinc_dull)
    for i, t0 in enumerate(angles):
        t1 = t0 + step
        m.face([oval(t0, STAND), oval(t1, STAND), oval(t1, 0.70), oval(t0, 0.70)], zinc_dull)
        m.face([oval(t0, 0.70), oval(t1, 0.70), oval(t1, WALL), oval(t0, WALL)], zinc)
        # Rolled rim: under-side, outer face, worn top, then the inner lip.
        m.face([oval(t0, WALL), oval(t1, WALL), oval(t1, WALL, LIP), oval(t0, WALL, LIP)], zinc)
        m.face([oval(t0, WALL, LIP), oval(t1, WALL, LIP),
                oval(t1, RIM, LIP), oval(t0, RIM, LIP)], zinc_rim)
        m.face([oval(t0, RIM, LIP), oval(t1, RIM, LIP),
                oval(t1, RIM, -THICK), oval(t0, RIM, -THICK)], zinc_rim)
        top = WATER + SCUM
        m.face([oval(t0, RIM, -THICK), oval(t1, RIM, -THICK),
                oval(t1, top, -THICK), oval(t0, top, -THICK)], zinc)
        m.face([oval(t0, top, -THICK), oval(t1, top, -THICK),
                oval(t1, WATER, -THICK), oval(t0, WATER, -THICK)], scum)
    m.face([oval(t, WATER, -THICK) for t in angles], water)
    # A dent on the front right, patched with a dark smear of solder.
    tp = 17.4 * step
    m.face([oval(tp, 0.73, 0.003), oval(tp + 0.22, 0.73, 0.003),
            oval(tp + 0.2, 0.82, 0.003), oval(tp + 0.03, 0.84, 0.003)], solder)

    # Suds drifting against the back and the left end, clear of the front.
    for cx, cy, r in ((-0.38, 0.12, 0.09), (-0.26, 0.24, 0.07), (0.30, 0.26, 0.06),
                      (-0.44, -0.06, 0.05)):
        pts = [(cx + r * math.cos(k * math.pi / 3), cy + 0.8 * r * math.sin(k * math.pi / 3),
                WATER + 0.004) for k in range(6)]
        m.face(pts, suds)

    # Pressed handles at both ends.
    for s in (-1, 1):
        x0 = s * (A1 + LIP)
        x1 = s * (A1 + LIP + 0.075)
        lo, hi = sorted((x0 - s * 0.01, x1))
        m.box((lo, -0.10, 0.86), (hi, 0.10, 0.885), zinc)
        for y in (-0.10, 0.08):
            m.box((lo, y, 0.83), (hi, y + 0.02, 0.86), zinc)

    # Oak trestle. Four legs, top frame, two slats under the basin, side
    # stretchers and a back shelf; nothing low at the front, for the feet.
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * LEG_X, sy * LEG_Y
            m.box((x - 0.03, y - 0.03, 0.10), (x + 0.03, y + 0.03, STAND - 0.004), oak2, ("-z",))
            m.box((x - 0.033, y - 0.033, 0.0), (x + 0.033, y + 0.033, 0.10), wet, ("+z",))
    rail_z = (STAND - 0.07, STAND)
    # Front rail: rubbed pale along the middle where the washer leans.
    fy = FRONT * LEG_Y
    m.box((-LEG_X - 0.025, fy - 0.025, rail_z[0]), (-0.25, fy + 0.01, rail_z[1]), oak)
    m.box((-0.25, fy - 0.025, rail_z[0]), (0.25, fy + 0.01, rail_z[1]), worn)
    m.box((0.25, fy - 0.025, rail_z[0]), (LEG_X + 0.025, fy + 0.01, rail_z[1]), oak)
    m.box((-LEG_X - 0.025, LEG_Y - 0.01, rail_z[0]), (LEG_X + 0.025, LEG_Y + 0.025, rail_z[1]), oak)
    for sx in (-1, 1):
        x0, x1 = sorted((sx * (LEG_X + 0.022), sx * (LEG_X - 0.012)))
        m.box((x0, -LEG_Y + 0.03, rail_z[0] - 0.005), (x1, LEG_Y - 0.03, rail_z[1] - 0.005), oak)
        m.box((x0, -LEG_Y + 0.03, 0.12), (x1, LEG_Y - 0.03, 0.18), oak2)
    for x in (-0.22, 0.22):
        m.box((x - 0.04, -LEG_Y, STAND - 0.03), (x + 0.04, LEG_Y, STAND), oak2, ("-z",))
    # A small wing cut into the front rail, the wash house's mark.
    for lean, dx in ((1.1, -0.03), (-1.1, 0.03)):
        c, s = math.cos(lean), math.sin(lean)
        y = fy - 0.028
        ring = [(dx + u * c - v * s, 0.585 + u * s + v * c)
                for u, v in ((-0.006, -0.035), (0.006, -0.035), (0.006, 0.035), (-0.006, 0.035))]
        m.hexa([(x, y, z) for x, z in ring] + [(x, y + 0.004, z) for x, z in ring], carved)

    # Back shelf, one replaced pine board, with the rinse pail and soap.
    m.box((-LEG_X, 0.04, 0.18), (0.0, LEG_Y, 0.20), oak)
    m.box((0.0, 0.04, 0.18), (LEG_X, LEG_Y, 0.20), pine)
    m.box((-LEG_X, 0.04, 0.14), (LEG_X, 0.07, 0.18), oak2)

    # Staved rinse pail with an iron hoop, half full.
    px, py, pr0, pr1, pz0, pz1 = -0.20, 0.16, 0.10, 0.12, 0.20, 0.44
    sides = 8
    def pail(k, z, out=0.0):
        t = k * 2 * math.pi / sides + math.pi / sides
        r = pr0 + (pr1 - pr0) * (z - pz0) / (pz1 - pz0) + out
        return (px + r * math.cos(t), py + r * math.sin(t), z)
    for k in range(sides):
        tone = oak if k % 2 else oak2
        m.face([pail(k, pz0), pail(k + 1, pz0), pail(k + 1, pz1), pail(k, pz1)], tone)
        m.face([pail(k, 0.30, 0.006), pail(k + 1, 0.30, 0.006),
                pail(k + 1, 0.33, 0.006), pail(k, 0.33, 0.006)], hoop)
        m.face([pail(k, pz1), pail(k + 1, pz1),
                pail(k + 1, 0.36, -0.012), pail(k, 0.36, -0.012)], oak2)
    m.face([pail(k, 0.36, -0.012) for k in range(sides)], water)

    # Soap bar, half used, and a spare beside it.
    m.box((0.12, 0.10, 0.20), (0.22, 0.16, 0.235), soap, ("-z",))
    m.box((0.25, 0.11, 0.20), (0.31, 0.17, 0.22), soap, ("-z",))

    # Washboard leaning on the back rim: foot under the water, a ribbed zinc
    # face above it and a wooden header with the owner's notch.
    w = 0.40
    foot = Vector((-w / 2, 0.26, 0.66))
    rest = Vector((0.0, B1 - THICK - 0.04, RIM + 0.01))
    up = Vector((0.0, rest.y - foot.y, rest.z - foot.z)).normalized()
    length = 0.52
    normal = Vector((0.0, -up.z, up.y))  # points toward the washer
    t = 0.022
    across = Vector((w, 0, 0))
    for x0 in (0.0, w - 0.04):
        o = foot + Vector((x0, 0, 0))
        m.hexa(oriented(o, (0.04, 0, 0), up * length, -normal * t), oak)
    # Ribs above the water line only.
    for k in range(6):
        a = (WATER + 0.01 - foot.z) / up.z + 0.03 + k * 0.04
        o = foot + Vector((0.04, 0, 0)) + up * a + normal * 0.0
        m.hexa(oriented(o, (w - 0.08, 0, 0), up * 0.018, normal * 0.008), rib, ("-x", "+x"))
    back = (WATER + 0.01 - foot.z) / up.z
    m.hexa(oriented(foot + Vector((0.04, 0, 0)) + up * back, (w - 0.08, 0, 0),
                    up * (length - 0.14 - back), -normal * 0.006), rib, ("-x", "+x"))
    head = foot + up * (length - 0.14)
    m.hexa(oriented(head, across, up * 0.14, -normal * t), pine)
    notch = head + Vector((w * 0.5 - 0.035, 0, 0)) + up * 0.05 + normal * 0.002
    m.hexa(oriented(notch, (0.07, 0, 0), up * 0.04, -normal * 0.003), carved, ("+y",))

    # Scrubbing brush laid across the right end of the rim.
    bx, by = 0.48, 0.10
    ang = 1.35
    c, s = math.cos(ang), math.sin(ang)
    u = Vector((c, s, 0)) * 0.19
    v = Vector((-s, c, 0)) * 0.065
    base = Vector((bx, by, RIM + 0.002)) - u / 2 - v / 2
    m.hexa(oriented(base, u, v, (0, 0, 0.018)), bristle, ("-z",))
    m.hexa(oriented(base + Vector((0, 0, 0.018)), u, v, (0, 0, 0.025)), oak, ("-z",))

    return m.build("laundry_basin")


def frame_render(path, ob, view):
    scene = bpy.context.scene
    for o in list(scene.objects):
        if o.type in {"CAMERA", "LIGHT"}:
            bpy.data.objects.remove(o)
    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    target = Vector((0, 0, 0.55))
    cam.location = target + Vector(view)
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam_data.lens = 50
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 2.6
    sun.rotation_euler = (math.radians(50), math.radians(10), math.radians(-35))
    scene.collection.objects.link(sun)
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.55, 0.6, 0.65, 1)
    bg.inputs["Strength"].default_value = 0.6
    scene.world = world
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
    out = Path(argv[0] if argv else "laundry_basin.glb")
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
    print(f"laundry_basin: {tris} triangles, dims {tuple(round(d, 3) for d in ob.dimensions)}")
    views = [(1.3, -2.6, 1.3), (-1.4, -1.2, 2.0), (2.6, 0.3, 0.5), (0.5, 2.4, 1.0)]
    for png, view in zip(argv[1:], views):
        frame_render(str(Path(png).resolve()), ob, view)


if __name__ == "__main__":
    main()
