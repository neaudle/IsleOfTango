"""Original narrow timber drying rack for Kittiwake's wash house, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-laundry-drying-rack.py -- \
        crates/sim_preview/assets/models/tango/wash_house/laundry_drying_rack.glb [render.png ...]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
foot sills rest at y = 0, the origin is the centre of the footprint, the
1.6 m length runs along X and the 0.5 m depth along Z. Nothing hangs on it:
the preview draws washed garments itself, so the rack only carries the
places they hang from. Two empty nodes, `garment_hang_left` and
`garment_hang_right`, mark where a garment's top edge rides the top rail,
0.72 m apart like the slots `show_laundry` lays out. Each place has a pair
of open wooden pegs clipped on the rail 0.25 m either side of its centre,
wide enough for the 0.55 m garment between them.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

HALF = 0.74  # post centres at x = +-HALF
POST = 0.035  # half the post section
TOP = 2.0  # top of the post caps
RAIL = 1.95  # top rail centre; a hung garment's top edge
RAIL_R = 0.022
LOW = 0.62  # lower rail for cloths and stockings
SILL_Y = 0.25  # foot sills run y = -SILL_Y .. +SILL_Y
SLOT = 0.36  # garment centres at x = +-SLOT (0.72 m apart)
PEG_GAP = 0.25  # pegs either side of each garment centre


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

    def rod_x(self, x0, x1, y, z, r, mats, sides=6, caps=True):
        """A round rail along X. `mats(k, x0, x1)` picks each side's paint."""
        ring = [(y + r * math.cos(k * 2 * math.pi / sides + math.pi / sides),
                 z + r * math.sin(k * 2 * math.pi / sides + math.pi / sides))
                for k in range(sides)]
        for k in range(sides):
            (ya, za), (yb, zb) = ring[k], ring[(k + 1) % sides]
            self.face([(x0, ya, za), (x0, yb, zb), (x1, yb, zb), (x1, ya, za)], mats(k))
        if caps:
            self.face([(x0, yy, zz) for yy, zz in reversed(ring)], mats(0))
            self.face([(x1, yy, zz) for yy, zz in ring], mats(0))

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
        return ob, shift


def oriented(origin, u, v, w):
    """Box corners from an origin and three edge vectors."""
    o = Vector(origin)
    u, v, w = Vector(u), Vector(v), Vector(w)
    if u.cross(v).dot(w) < 0:  # keep the corner order right-handed
        o, u = o + u, -u
    return [o, o + u, o + u + v, o + v, o + w, o + u + w, o + u + v + w, o + v + w]


def strut(m, a, b, half, mat):
    """A square-section brace from point a to point b, kept in its XZ or YZ plane."""
    a, b = Vector(a), Vector(b)
    d = b - a
    side = Vector((0, 1, 0)) if abs(d.y) < abs(d.x) else Vector((1, 0, 0))
    n = d.cross(side).normalized() * (2 * half)
    o = a - n / 2 - side * half
    m.hexa(oriented(o, side * (2 * half), n, d), mat)


def peg(m, x, z, wood, band, tilt=0.0):
    """An open wooden peg clipped over the rail: two jaws, one wire band."""
    for s in (-1, 1):
        y = s * (RAIL_R + 0.004)
        lo = (x - 0.009 + tilt, y - (0.008 if s < 0 else 0), z - 0.08)
        hi = (x + 0.009 + tilt, y + (0.008 if s > 0 else 0), z + 0.035)
        m.box(lo, hi, wood)
    m.box((x - 0.010 + tilt, -RAIL_R - 0.014, z + 0.008),
          (x + 0.010 + tilt, RAIL_R + 0.014, z + 0.016), band)


def build():
    oak = paint("oak_frame", (0.42, 0.29, 0.18))
    oak2 = paint("oak_frame_dark", (0.32, 0.21, 0.13))
    grey = paint("oak_weathered_grey", (0.38, 0.35, 0.31), 0.9)
    worn = paint("rail_rubbed", (0.62, 0.48, 0.33), 0.6)
    wet = paint("oak_wet_foot", (0.19, 0.12, 0.08))
    pine = paint("pine_brace_new", (0.68, 0.52, 0.33))
    carved = paint("carved_mark", (0.10, 0.07, 0.05), 1.0)
    peg_wood = paint("peg_beech", (0.74, 0.62, 0.45), 0.7)
    peg_old = paint("peg_beech_old", (0.52, 0.47, 0.40), 0.8)
    wire = paint("peg_wire", (0.30, 0.31, 0.31), 0.6)
    red = paint("rack_number_red", (0.55, 0.15, 0.11), 0.8)
    stone = paint("beach_stone", (0.36, 0.37, 0.38), 0.95)
    twine = paint("tarred_twine", (0.27, 0.22, 0.15), 1.0)

    m = Mesh()

    # Two end frames: a foot sill along the depth, a post standing in its
    # middle and two raking braces. The outdoor wind is why the sills are so
    # long for so narrow a rack.
    for sx in (-1, 1):
        x = sx * HALF
        m.box((x - 0.04, -SILL_Y, 0.0), (x + 0.04, -SILL_Y + 0.06, 0.07), wet, ("-z",))
        m.box((x - 0.04, SILL_Y - 0.06, 0.0), (x + 0.04, SILL_Y, 0.07), wet, ("-z",))
        m.box((x - 0.04, -SILL_Y + 0.06, 0.0), (x + 0.04, SILL_Y - 0.06, 0.07), oak2, ("-z",))
        # Post: wet band at the foot, weathered grey up to the rail, capped.
        m.box((x - POST, -POST, 0.07), (x + POST, POST, 0.16), wet, ("-z",))
        m.box((x - POST, -POST, 0.16), (x + POST, POST, TOP - 0.03), grey if sx < 0 else oak,
              ("-z",))
        m.box((x - POST - 0.006, -POST - 0.006, TOP - 0.03), (x + POST + 0.006, POST + 0.006, TOP),
              oak2, ("-z",))
        # The left frame lost a brace once; its replacement is still pale pine.
        for sy in (-1, 1):
            mat = pine if (sx < 0 and sy > 0) else oak2
            strut(m, (x, sy * (SILL_Y - 0.06), 0.07), (x, sy * POST, 0.46), 0.017, mat)

    # Top rail, where the garments hang. Rubbed pale along the top between
    # each pair of pegs, where wet cloth is dragged over it twice a day.
    def rail_paint(x0, x1):
        def pick(k):
            if k in (1, 2) and any(abs((x0 + x1) / 2 - s * SLOT) < PEG_GAP for s in (-1, 1)):
                return worn
            return oak
        return pick
    stops = [-HALF + POST, -SLOT - PEG_GAP, -SLOT + PEG_GAP, SLOT - PEG_GAP, SLOT + PEG_GAP,
             HALF - POST]
    for x0, x1 in zip(stops, stops[1:]):
        m.rod_x(x0, x1, 0.0, RAIL, RAIL_R, rail_paint(x0, x1), caps=False)
    # Rail ends run through the posts and stand proud, pinned.
    for sx in (-1, 1):
        x0, x1 = sorted((sx * (HALF - POST), sx * (HALF + POST + 0.04)))
        m.rod_x(x0, x1, 0.0, RAIL, RAIL_R, lambda k: oak2)
        px = sx * (HALF + POST + 0.02)
        m.box((px - 0.006, -0.006, RAIL - 0.045), (px + 0.006, 0.006, RAIL + 0.045), carved)

    # Lower rail for cloths and stockings, and a stretcher low down that
    # people stand a basket against.
    m.rod_x(-HALF + POST, HALF - POST, 0.0, LOW, 0.018, lambda k: oak2, caps=False)
    m.box((-HALF + POST, -0.02, 0.20), (HALF - POST, 0.02, 0.26), oak2)

    # Attachment points: a pair of open pegs per garment on the top rail.
    # One peg on the right is an old grey one, the rest are newer beech.
    for s in (-1, 1):
        for d in (-1, 1):
            x = s * SLOT + d * PEG_GAP
            m_wood = peg_old if (s > 0 and d > 0) else peg_wood
            peg(m, x, RAIL, m_wood, wire)
    # Spare pegs parked on the lower rail, bunched to the left.
    for x in (-0.52, -0.47, -0.43):
        peg(m, x, LOW, peg_old if x > -0.45 else peg_wood, wire)

    # The wash house's rack number: a red band, and two painted ticks below
    # it for rack two, on the right post facing the room (Blender -Y, glTF +Z).
    x = HALF
    m.box((x - POST - 0.003, -POST - 0.003, 1.70), (x + POST + 0.003, POST + 0.003, 1.74), red,
          ("-z", "+z"))
    for dx in (-0.012, 0.012):
        m.box((x + dx - 0.006, -POST - 0.004, 1.58), (x + dx + 0.006, -POST, 1.66), red, ("+y",))

    # A small wing cut into the left post, the wash house's mark.
    for lean, dx in ((1.1, -0.012), (-1.1, 0.012)):
        c, s = math.cos(lean), math.sin(lean)
        y = -POST - 0.003
        ring = [(-HALF + dx + u * c - v * s, 1.30 + u * s + v * c)
                for u, v in ((-0.004, -0.022), (0.004, -0.022), (0.004, 0.022), (-0.004, 0.022))]
        m.hexa([(xx, y, z) for xx, z in ring] + [(xx, y + 0.003, z) for xx, z in ring], carved)

    # A hank of tarred twine looped on the left post for tying the rack down
    # outdoors, and a flat beach stone weighting the right sill.
    m.box((-HALF - POST - 0.008, -POST - 0.008, 1.12), (-HALF + POST + 0.008, POST + 0.008, 1.16),
          twine, ("-z", "+z"))
    m.box((-HALF - POST - 0.025, -0.03, 0.92), (-HALF - POST - 0.008, 0.03, 1.14), twine)
    sx0, sy0 = HALF - 0.03, 0.14
    ring = [(sx0 + 0.10 * math.cos(k * math.pi / 3 + 0.2), sy0 + 0.075 * math.sin(k * math.pi / 3 + 0.2))
            for k in range(6)]
    m.face([(a, b, 0.07) for a, b in reversed(ring)], stone)
    m.face([(a, b, 0.13) for a, b in ring], stone)
    for k in range(6):
        (a0, b0), (a1, b1) = ring[k], ring[(k + 1) % 6]
        m.face([(a0, b0, 0.07), (a1, b1, 0.07), (a1, b1, 0.13), (a0, b0, 0.13)], stone)

    ob, shift = m.build("laundry_drying_rack")

    # Hang points: the top of the rail at each garment centre.
    for name, s in (("garment_hang_left", -1), ("garment_hang_right", 1)):
        e = bpy.data.objects.new(name, None)
        e.location = Vector((s * SLOT, 0.0, RAIL + RAIL_R)) + shift
        bpy.context.scene.collection.objects.link(e)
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
    target = Vector((0, 0, 1.0))
    cam.location = target + Vector(view)
    cam.rotation_euler = (target - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam_data.lens = 45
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
    out = Path(argv[0] if argv else "laundry_drying_rack.glb")
    reset()
    ob = build()
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = ob
    bpy.ops.export_scene.gltf(
        filepath=str(out),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
    )
    tris = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    print(f"laundry_drying_rack: {tris} triangles, dims {tuple(round(d, 3) for d in ob.dimensions)}")
    views = [(1.6, -3.6, 0.9), (-2.2, -2.2, 2.0), (4.8, 0.8, 0.4), (0.8, 4.4, 0.6)]
    for png, view in zip(argv[1:], views):
        frame_render(str(Path(png).resolve()), ob, view)


if __name__ == "__main__":
    main()
