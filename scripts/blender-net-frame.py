"""Original net-mending frame and hanging net for the Needle Cove boat shed, Isle of Tango.

Run from the repo root:
    blender -b --factory-startup -P scripts/blender-net-frame.py -- \
        crates/sim_preview/assets/models/tango/workshop/needle_cove_net_frame.glb \
        [front.png [three_quarter.png [frame_only.png]]]

Built only from primitives here; no reference image, download or generator.
Blender is Z-up; the glTF export is Y-up. In the exported file +Y is up, the
feet rest on y = 0 and the origin is the floor under the middle of the frame.
The posts stand at x = -1.6 and +1.6 (the 3.2 m station in workbenches.rs),
the head beam tops out at y = 2.5, and the net hangs on the glTF +Z face,
toward the mender who stands in front of the frame. Bounds: 3.5 x 2.5 x 0.7 m.

Two nodes, both at the identity transform so they share that frame:
  net_frame       the timber frame, always there
  net_frame_net   the net being mended, shown only while a repair is active
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Vector

rng = random.Random(51207)
POST_X = 1.6
TOP = 2.5
BEAM_HALF = 1.75
FOOT_HALF = 0.35
NET_Y = -0.11  # Blender -Y is glTF +Z, the mender's side
HEAD_Z = 2.36  # the head rope hangs from pegs just under the beam
LEAD_Z = 0.5  # the lead line clears the foot rail
NET_HALF = 1.42


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def srgb(hex_rgb):
    """Linear channels from an sRGB hex colour, matching the game's palette."""
    out = []
    for shift in (16, 8, 0):
        c = ((hex_rgb >> shift) & 0xFF) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


def paint(name, rgb, rough=0.9):
    # Matte only: the project prop contract keeps metallic at 0.
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1.0)
    mat.use_nodes = True
    mat.use_backface_culling = False  # net ribbons are single-sided quads
    pbr = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    pbr.inputs["Base Color"].default_value = (*rgb, 1.0)
    pbr.inputs["Roughness"].default_value = rough
    pbr.inputs["Metallic"].default_value = 0.0
    return mat


class Mesh:
    """One mesh built face by face, so faces nobody sees are never made."""

    def __init__(self):
        self.verts, self.faces, self.mats, self.slots = [], [], [], []

    def slot(self, mat):
        if mat not in self.slots:
            self.slots.append(mat)
        return self.slots.index(mat)

    def poly(self, pts, mat):
        base = len(self.verts)
        self.verts += [tuple(p) for p in pts]
        self.faces.append(tuple(range(base, base + len(pts))))
        self.mats.append(self.slot(mat))

    def box(self, lo, hi, mat, skip=(), face_mats=None):
        (x0, y0, z0), (x1, y1, z1) = lo, hi

        def p(sx, sy, sz):
            return (x1 if sx > 0 else x0, y1 if sy > 0 else y0, z1 if sz > 0 else z0)

        faces = {
            "-x": [(-1, -1, -1), (-1, -1, 1), (-1, 1, 1), (-1, 1, -1)],
            "+x": [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)],
            "-y": [(-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1)],
            "+y": [(-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)],
            "-z": [(-1, -1, -1), (-1, 1, -1), (1, 1, -1), (1, -1, -1)],
            "+z": [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)],
        }
        for key, corners in faces.items():
            if key not in skip:
                self.poly([p(*c) for c in corners], (face_mats or {}).get(key, mat))

    def strut(self, a, b, w, d, mat, side=Vector((0, 1, 0))):
        """A square-sawn timber from point a to b, w wide across `side`, d deep."""
        a, b = Vector(a), Vector(b)
        axis = (b - a).normalized()
        u = side.cross(axis).normalized() * w / 2
        v = axis.cross(u).normalized() * d / 2
        ring = [u + v, -u + v, -u - v, u - v]
        ra = [a + r for r in ring]
        rb = [b + r for r in ring]
        for i in range(4):
            j = (i + 1) % 4
            self.poly([ra[i], ra[j], rb[j], rb[i]], mat)

    def ribbon(self, a, b, w, mat, normal=Vector((0, -1, 0))):
        """A flat cord from a to b, w wide, lying in the net's surface."""
        a, b = Vector(a), Vector(b)
        side = (b - a).cross(normal).normalized() * w / 2
        self.poly([a - side, b - side, b + side, a + side], mat)

    def tube(self, center, radius, length, sides, mat, axis="x"):
        """A short prism (float, spool) lying along `axis`, capped."""
        c = Vector(center)
        rings = []
        for end in (-0.5, 0.5):
            ring = []
            for k in range(sides):
                t = 2 * math.pi * k / sides
                a, b = math.cos(t) * radius, math.sin(t) * radius
                off = {"x": (end * length, a, b), "y": (a, end * length, b),
                       "z": (a, b, end * length)}[axis]
                ring.append(c + Vector(off))
            rings.append(ring)
        for k in range(sides):
            j = (k + 1) % sides
            self.poly([rings[0][k], rings[0][j], rings[1][j], rings[1][k]], mat)
        self.poly(list(reversed(rings[0])), mat)
        self.poly(rings[1], mat)

    def mark(self, x, z, w, h, mat, y, angle=0.0, face=-1):
        """A flat paint, wear or bolt mark lying proud of a face that looks along y."""
        ca, sa = math.cos(angle), math.sin(angle)
        pts = []
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            du = u * w / 2 * ca - v * h / 2 * sa
            dv = u * w / 2 * sa + v * h / 2 * ca
            pts.append((x + du, y, z + dv))
        self.poly(pts if face < 0 else list(reversed(pts)), mat)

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


def build_frame():
    # The game's timber 0x6b4f36, silvered where the weather reaches it.
    timber = paint("Shed spruce", srgb(0x6b4f36))
    silver = paint("Silvered end grain", srgb(0x8a8174), rough=0.95)
    dark = paint("Damp foot timber", srgb(0x3d2e22))
    peg = paint("Oak hanging pegs", srgb(0x9a7a52), rough=0.8)
    iron = paint("Tarred bolt iron", (0.03, 0.03, 0.03), rough=0.6)
    rust = paint("Rust run", srgb(0x6e3b1e))
    grime = paint("Hand grime", srgb(0x4a3a2b), rough=0.7)
    cut = paint("Knife cuts", srgb(0x2a231c), rough=0.9)
    salt = paint("Salt bloom", srgb(0x8f8c82), rough=0.97)
    ochre = paint("Faded co-op ochre", srgb(0xb88a3c))
    twine = paint("Tarred twine", srgb(0x2b2218), rough=0.75)
    needle = paint("Worn needle wood", srgb(0xc8b48a), rough=0.6)
    m = Mesh()

    # Sole plates and posts. The feet are what let the frame stand free of
    # the shed wall, so the net can be walked round and worked from both sides.
    for sx in (-1, 1):
        x = sx * POST_X
        m.box((x - 0.07, -FOOT_HALF, 0), (x + 0.07, FOOT_HALF, 0.1), dark, skip=("-z",),
              face_mats={"-y": silver, "+y": silver})
        m.box((x - 0.07, -0.07, 0.1), (x + 0.07, 0.07, TOP - 0.15), timber, skip=("-z", "+z"))
        # Knee braces, front and back, foot to post.
        for sy in (-1, 1):
            m.strut((x, sy * (FOOT_HALF - 0.06), 0.1), (x, sy * 0.07, 0.62), 0.07, 0.06, timber,
                    side=Vector((1, 0, 0)))
        # A corner brace from the post up under the head beam, inboard.
        m.strut((x, 0, 1.86), (x - sx * 0.42, 0, TOP - 0.15), 0.06, 0.08, timber)
        # Through-bolts at the beam joint and the foot.
        for z in (TOP - 0.075, 0.05):
            m.mark(x, z, 0.035, 0.035, iron, y=-0.071 if z > 1 else -FOOT_HALF - 0.001)
        m.mark(x, TOP - 0.16, 0.02, 0.09, rust, y=-0.0712)
        # Hands have darkened both posts at the height they are gripped.
        m.mark(x, 1.15, 0.1, 0.26, grime, y=-0.0705)
        m.mark(x, 0.15, 0.13, 0.05, salt, y=-0.0705)

    # Head beam, overhanging the posts like the stand-in, with silvered ends.
    m.box((-BEAM_HALF, -0.08, TOP - 0.15), (BEAM_HALF, 0.08, TOP), timber,
          face_mats={"-x": silver, "+x": silver, "+z": silver})
    # Foot rail between the posts: the lead line is lashed to it when the
    # net is stretched for mending.
    m.box((-POST_X + 0.07, -0.05, 0.31), (POST_X - 0.07, 0.05, 0.39), timber, skip=("-x", "+x"),
          face_mats={"+z": silver})

    # Oak pegs along the front of the head beam; the head rope hangs on them.
    for k in range(9):
        x = -NET_HALF + k * (2 * NET_HALF / 8)
        m.box((x - 0.018, -0.17, HEAD_Z + 0.02), (x + 0.018, -0.08, HEAD_Z + 0.056), peg,
              skip=("+y",))

    # The co-op's ochre band on the left post, which shed owns the frame,
    # and knife tallies under it, one for each net mended this season.
    m.mark(-POST_X, 1.72, 0.14, 0.08, ochre, y=-0.0708)
    for k in range(7):
        m.mark(-POST_X - 0.045 + 0.015 * k, 1.58, 0.006, 0.07, cut, y=-0.0709,
               angle=rng.uniform(-0.1, 0.1))
    m.mark(-POST_X - 0.005, 1.58, 0.1, 0.006, cut, y=-0.0710, angle=0.45)

    # On the right post: a spool of tarred twine on a nail, and the wooden
    # netting needle that gives the cove its name, hung through its eye.
    m.box((POST_X + 0.03, -0.16, 1.506), (POST_X + 0.042, -0.07, 1.518), iron, skip=("+y",))
    m.tube((POST_X + 0.036, -0.11, 1.45), 0.055, 0.07, 8, twine, axis="y")
    nx, ny = POST_X - 0.03, -0.075
    m.poly([(nx - 0.016, ny, 1.32), (nx + 0.016, ny, 1.32), (nx + 0.018, ny, 1.08),
            (nx, ny, 1.03), (nx - 0.018, ny, 1.08)], needle)
    m.mark(nx, 1.12, 0.03, 0.06, twine, y=ny - 0.001)  # twine still wound on it
    return m.object("net_frame")


def net_y(x, z):
    """The net bellies toward the mender between the head and lead lines."""
    t = (z - LEAD_Z) / (HEAD_Z - LEAD_Z)
    across = 1 - (x / NET_HALF) ** 2
    return NET_Y - 0.07 * math.sin(math.pi * t) * (0.4 + 0.6 * across) - 0.015 * math.sin(7 * x)


def build_net():
    # The game's net green 0x528b7c; an older patch in a greyer green, and the
    # repair under way in black tarred twine.
    green = paint("Nylon net green", srgb(0x528b7c), rough=0.85)
    old = paint("Old patch twine", srgb(0x8c9a8f), rough=0.9)
    tar = paint("Fresh tarred twine", srgb(0x1f1913), rough=0.7)
    rope = paint("Head and lead rope", srgb(0x3b3a33), rough=0.85)
    float_ = paint("Sun-faded float orange", srgb(0xd9662f), rough=0.7)
    lead = paint("Lead sinkers", srgb(0x55575a), rough=0.6)
    m = Mesh()

    # Mesh as two families of diagonal cords; knots are where they cross.
    cols, rows = 15, 10
    dx = 2 * NET_HALF / cols
    dz = (HEAD_Z - LEAD_Z) / rows
    tear = (0.45, 1.36, 0.46, 0.34)  # centre x, z and half sizes of the hole
    patch = (-0.85, 0.9, 0.34, 0.26)  # an earlier repair, done in other twine

    def inside(x, z, e):
        return ((x - e[0]) / e[2]) ** 2 + ((z - e[1]) / e[3]) ** 2 < 1

    def node(i, j):
        x = -NET_HALF + i * dx / 2
        z = LEAD_Z + j * dz / 2
        # Each diamond droops a little under the twine's weight.
        z -= 0.012 * math.sin(math.pi * (x / NET_HALF + 1)) * (1 - abs(j / rows - 1))
        return Vector((x, net_y(x, z), z))

    # Knot lattice: nodes on (i, j) with i + j even, i in 0..2*cols, j in 0..2*rows.
    for j in range(2 * rows):
        for i in range(2 * cols + 1):
            if (i + j) % 2:
                continue
            for di in (-1, 1):
                ni, nj = i + di, j + 1
                if not 0 <= ni <= 2 * cols:
                    continue
                a, b = node(i, j), node(ni, nj)
                mid = (a + b) / 2
                if inside(mid.x, mid.z, tear):
                    # Fresh twine climbs up from the bottom of the hole: the
                    # lower part is mended, the upper part is still open.
                    if mid.z < tear[1] - 0.02:
                        m.ribbon(a + Vector((0, -0.004, 0)), b + Vector((0, -0.004, 0)), 0.02, tar)
                    continue
                m.ribbon(a, b, 0.016, old if inside(mid.x, mid.z, patch) else green)

    # Broken strands still hanging into the open part of the hole.
    for k in range(5):
        ang = math.pi * (0.15 + 0.7 * k / 4)
        x = tear[0] + math.cos(ang) * tear[2] * 0.95
        z = tear[1] + math.sin(ang) * tear[3] * 0.95
        a = Vector((x, net_y(x, z) - 0.003, z))
        b = a + Vector((rng.uniform(-0.03, 0.03), -0.01, -rng.uniform(0.07, 0.12)))
        m.ribbon(a, b, 0.016, green)
    # The working end of the new twine, running from the last knot.
    knot = Vector((tear[0] + 0.05, net_y(tear[0], tear[1]) - 0.006, tear[1] - 0.03))
    m.ribbon(knot, knot + Vector((0.16, -0.03, -0.22)), 0.02, tar)

    # Selvedge cords down each side.
    for sx in (-1, 1):
        x = sx * NET_HALF
        for j in range(rows):
            za, zb = LEAD_Z + j * dz, LEAD_Z + (j + 1) * dz
            m.ribbon((x, net_y(x, za), za), (x, net_y(x, zb), zb), 0.02, rope)

    # Head rope looped over the pegs, sagging between them, with corks.
    peg_xs = [-NET_HALF + k * (2 * NET_HALF / 8) for k in range(9)]
    for xa, xb in zip(peg_xs, peg_xs[1:]):
        xm = (xa + xb) / 2
        pts = [Vector((xa, -0.12, HEAD_Z + 0.02)), Vector((xm, NET_Y - 0.01, HEAD_Z - 0.03)),
               Vector((xb, -0.12, HEAD_Z + 0.02))]
        for a, b in zip(pts, pts[1:]):
            m.strut(a, b, 0.024, 0.024, rope)
    for k, x in enumerate((-1.05, -0.35, 0.35, 1.05)):
        m.tube((x, NET_Y - 0.025, HEAD_Z - 0.025), 0.055, 0.15, 7, float_, axis="x")

    # Lead line along the bottom, with sinkers clamped on.
    m.strut((-NET_HALF, NET_Y, LEAD_Z), (NET_HALF, NET_Y, LEAD_Z), 0.028, 0.028, rope)
    for k in range(7):
        x = -1.2 + k * 0.4
        m.box((x - 0.035, NET_Y - 0.022, LEAD_Z - 0.022), (x + 0.035, NET_Y + 0.022, LEAD_Z + 0.022),
              lead, skip=())
    return m.object("net_frame_net")


def check(*obs):
    for ob in obs:
        vs = [v.co for v in ob.data.vertices]
        lo = Vector([min(v[i] for v in vs) for i in range(3)])
        hi = Vector([max(v[i] for v in vs) for i in range(3)])
        print(ob.name, "min", tuple(round(c, 3) for c in lo), "max",
              tuple(round(c, 3) for c in hi), "tris",
              sum(len(p.vertices) - 2 for p in ob.data.polygons))


def stage():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 64
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = 1200
    scene.render.resolution_y = 900
    world = bpy.data.worlds.new("shed daylight")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value = (0.5, 0.56, 0.62, 1)
    bg.inputs[1].default_value = 0.7
    scene.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.2
    sun.rotation_euler = (math.radians(50), 0, math.radians(-25))
    scene.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=12, location=(0, 0, 0))
    bpy.context.active_object.data.materials.append(paint("shed floor", srgb(0x4a4138)))
    bpy.ops.mesh.primitive_cube_add(location=(0, 1.6, 2), scale=(5, 0.05, 2))
    bpy.context.active_object.data.materials.append(paint("shed wall", srgb(0x6a5a48)))
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.lens = 35
    scene.collection.objects.link(cam)
    scene.camera = cam


def render(path, eye, target=(0, 0, 1.3), hide_net=False):
    scene = bpy.context.scene
    bpy.data.objects["net_frame_net"].hide_render = hide_net
    cam = scene.camera
    cam.location = Vector(eye)
    cam.rotation_euler = (Vector(target) - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    out = Path(args[0])
    reset()
    frame = build_frame()
    net = build_net()
    check(frame, net)
    out.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    frame.select_set(True)
    net.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", use_selection=True,
                              export_yup=True, export_apply=True)
    if len(args) > 1:
        stage()
        render(str(Path(args[1]).resolve()), (0.2, -5.6, 1.6))
    if len(args) > 2:
        render(str(Path(args[2]).resolve()), (-3.2, -3.4, 2.3))
    if len(args) > 3:
        render(str(Path(args[3]).resolve()), (2.6, -4.4, 1.9), hide_net=True)


main()
