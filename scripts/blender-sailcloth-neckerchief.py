"""Build Tango's original sailcloth neckerchief: an undyed band knotted in front.

Run from BlenderMCP with OUT set to the target directory, or use:
blender -b --factory-startup -P scripts/blender-sailcloth-neckerchief.py -- OUTPUT_DIRECTORY

It writes clothing/sailcloth_neckerchief.glb under OUTPUT_DIRECTORY (the
clothing folder must already exist; in the repo it does). Then run
python scripts/glb-trim-scenes.py OUTPUT_DIRECTORY/clothing/sailcloth_neckerchief.glb --index 0
so the neckerchief is the file's only scene (Preview loads `#Scene0`) and no
scene lacks a `nodes` list, which Bevy's glTF loader rejects. It is built from
primitives only, with no imported, generated, paid or textured parts and
nothing from the private references. It is the neckerchief of the island
trend in `sim_core::trends` (NECKERCHIEF), cut from worn-out sailcloth.

Frame and scale (glTF, Y up). The model is authored at unit width: it is the
`neckerchief()` stand-in in crates/sim_preview/src/scene.rs with `width = 1`,
so the Game job scales it uniformly by that same `width` argument and keeps
the stand-in's translation (`at`, just above the coat collar). The origin is
the middle of the collar loop at the stand-in's band height; the knot faces
+Z (the resident's front) and the loop runs round the neck behind it, centred
at z = -0.1 like the stand-in band. Bounds are about 1.17 x 0.59 x 1.23
(x, y, z), y from -0.47 to 0.12 and z from -0.65 to 0.59: the stand-in
band's 1.15 x 1.1 footprint plus the knot and the two tails hanging in front.

Story details: the cloth is pale undyed canvas gone oatmeal with salt and
sun; the lower edge is the old sail's hem, still sewn with tarred twine; one
tail carries a faded fragment of a painted sail number; the reef knot sits a
little left of centre where a right-handed resident pulls it tight.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector


def srgb(hex_colour):
    channels = [(hex_colour >> s & 0xFF) / 255 for s in (16, 8, 0)]
    return tuple(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels)


PAINT = {
    "sailcloth": (0xDCCFAF, 0.95),  # undyed canvas, salt-bleached oatmeal
    "fold": (0xB9A783, 0.95),  # the same cloth in the knot's tight folds
    "twine": (0x4B3A2A, 0.9),  # tarred hem twine
    "sail_mark": (0xA65A3C, 0.95),  # faded paint of the old sail number
}
ORDER = list(PAINT)

# Collar loop, in units of the stand-in's `width`.
LOOP_A, LOOP_B, LOOP_Z = 0.53, 0.5, -0.1  # centreline half-axes (x, z) and centre z
SEGMENTS = 22
GAP = 0.13  # radians each side of the front left open for the knot
KNOT = (-0.02, -0.03, 0.46)  # knot centre (x, y, z)


def to_blender(p):
    """glTF (Y up, front +Z) to Blender (Z up, front -Y)."""
    x, y, z = p
    return (x, -z, y)


class Builder:
    def __init__(self):
        self.bm = bmesh.new()

    def part(self, quads, material, smooth=True, outward=None):
        """Add faces from glTF points. `outward(centroid)` gives the facing
        direction used to wind each face; parts without one are closed and
        get their normals recalculated as a whole."""
        faces = []
        for pts in quads:
            verts = [self.bm.verts.new(to_blender(p)) for p in pts]
            f = self.bm.faces.new(verts)
            f.material_index = ORDER.index(material)
            f.smooth = smooth
            faces.append(f)
        bmesh.ops.remove_doubles(self.bm, verts=[v for f in faces for v in f.verts], dist=1e-5)
        faces = [f for f in faces if f.is_valid]
        if outward is None:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        else:
            for f in faces:
                f.normal_update()
                c = f.calc_center_median()
                want = outward(c)
                if f.normal.dot(want) < 0:
                    f.normal_flip()
        return faces


def loop_section(theta):
    """Four corners of the rolled band's cross-section at angle theta
    (0 = front, +Z): outer-top, outer-bulge, outer-bottom, inner."""
    back = (1 - math.cos(theta)) / 2  # 0 at the front, 1 at the back
    # Hand-rolled cloth: a soft ripple in the radius and height.
    ripple = 0.012 * math.sin(5 * theta + 0.7)
    cx = (LOOP_A + ripple) * math.sin(theta)
    cz = LOOP_Z + (LOOP_B + ripple) * math.cos(theta)
    cy = -0.04 * (1 - back) + 0.02 * back  # dips toward the knot
    h = 0.14 + 0.06 * back + 0.01 * math.sin(3 * theta)
    out = (math.sin(theta) * LOOP_A / LOOP_B, math.cos(theta))
    n = math.hypot(*out)
    ox, oz = out[0] / n, out[1] / n
    thick = 0.055

    def at(r, y):
        return (cx + ox * r, cy + y, cz + oz * r)

    return [
        at(0.0, h / 2),  # top fold
        at(thick, 0.02),  # outer bulge
        at(0.01, -h / 2),  # bottom hem edge
        at(-thick * 0.6, 0.0),  # against the neck
    ]


def build_mesh():
    b = Builder()
    thetas = [GAP + i * (2 * math.pi - 2 * GAP) / SEGMENTS for i in range(SEGMENTS + 1)]
    rings = [loop_section(t) for t in thetas]
    band = []
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(4):
            band.append([r0[k], r0[(k + 1) % 4], r1[(k + 1) % 4], r1[k]])
    # The band's two ends disappear into the knot; cap them so it is closed.
    band.append(list(reversed(rings[0])))
    band.append(rings[-1])
    b.part(band, "sailcloth")

    # Tarred hem stitching: a thin strip just outside the bottom edge.
    hem = []
    for t0, t1 in zip(thetas[1:-1], thetas[2:-1]):
        quad = []
        for t, lift in ((t0, 0.0), (t1, 0.0), (t1, 0.022), (t0, 0.022)):
            _, bulge, bottom, _ = loop_section(t)
            f = 0.12 + lift / 0.022 * 0.16
            p = tuple(bottom[i] + (bulge[i] - bottom[i]) * f for i in range(3))
            out = (math.sin(t), 0.0, math.cos(t))
            quad.append(tuple(p[i] + out[i] * 0.004 for i in range(3)))
        hem.append(quad)
    # Face away from the loop's axis (Blender: x = 0, y = -LOOP_Z).
    b.part(hem, "twine", smooth=False, outward=lambda c: Vector((c.x, c.y + LOOP_Z, 0.0)))

    # Reef knot: a squashed lump turned a little, wrapped by the crossing fold.
    kx, ky, kz = KNOT
    b.part(ellipsoid((kx, ky, kz), (0.17, 0.13, 0.1), 8, 4, tilt=0.35), "sailcloth")
    b.part(wrap((kx + 0.01, ky, kz + 0.01), 0.17, 0.08, 0.06, -0.6), "fold")

    # Two tails hanging from under the knot and splaying apart, each wider at
    # the cut end like a folded triangle opening out.
    tail_l = [(kx - 0.05, ky - 0.06, kz + 0.02), (kx - 0.1, ky - 0.2, kz + 0.07), (kx - 0.17, ky - 0.36, kz + 0.06)]
    tail_r = [(kx + 0.05, ky - 0.06, kz + 0.03), (kx + 0.08, ky - 0.22, kz + 0.08), (kx + 0.1, ky - 0.4, kz + 0.07)]
    b.part(tail(tail_l, [0.09, 0.12, 0.15], -0.35), "sailcloth")
    b.part(tail(tail_r, [0.09, 0.11, 0.14], 0.2), "sailcloth")

    # A faded fragment of the old sail's painted number on the right tail.
    (x0, y0, z0), (x1, y1, z1) = tail_r[1], tail_r[2]
    def on_tail(u, v):
        x = x0 + (x1 - x0) * v + u
        y = y0 + (y1 - y0) * v
        z = z0 + (z1 - z0) * v + 0.019 + 0.002
        return (x, y, z)
    mark = [
        [on_tail(-0.045, 0.15), on_tail(0.035, 0.15), on_tail(0.035, 0.3), on_tail(-0.045, 0.3)],
        [on_tail(0.005, 0.3), on_tail(0.035, 0.3), on_tail(-0.01, 0.8), on_tail(-0.04, 0.8)],
    ]
    b.part(mark, "sail_mark", smooth=False, outward=lambda c: Vector(to_blender((0, 0, 1))))
    return b.bm


def ellipsoid(centre, radii, seg, rings, tilt=0.0):
    """Closed low-poly ellipsoid, rotated `tilt` about Z (the knot's lean)."""
    cx, cy, cz = centre
    rx, ry, rz = radii
    pts = []
    for j in range(rings + 1):
        phi = math.pi * j / rings
        row = []
        for i in range(seg):
            th = 2 * math.pi * i / seg
            x = rx * math.sin(phi) * math.cos(th)
            y = ry * math.cos(phi)
            z = rz * math.sin(phi) * math.sin(th)
            # Lumpier on the front where the cloth bunches.
            if z > 0:
                z *= 1.0 + 0.15 * math.sin(3 * th) ** 2
            xr = x * math.cos(tilt) - y * math.sin(tilt)
            yr = x * math.sin(tilt) + y * math.cos(tilt)
            row.append((cx + xr, cy + yr, cz + z))
        pts.append(row)
    faces = []
    for j in range(rings):
        for i in range(seg):
            a, b2 = pts[j][i], pts[j][(i + 1) % seg]
            c, d = pts[j + 1][(i + 1) % seg], pts[j + 1][i]
            if j == 0:
                faces.append([a, c, d])
            elif j == rings - 1:
                faces.append([a, b2, d])
            else:
                faces.append([a, b2, c, d])
    return faces


def wrap(centre, rx, ry, thick, tilt):
    """The fold that crosses over the knot: a flat loop round its lump."""
    cx, cy, cz = centre
    seg = 8
    faces = []
    ring = []
    for i in range(seg):
        th = 2 * math.pi * i / seg
        # Loop in the x-z plane round the knot, rotated by tilt about z.
        x, z = rx * math.cos(th), 0.115 * math.sin(th)
        inner = (x * 0.8, z * 0.8)
        pts = []
        for (px, pz), dy in (((x, z), -thick / 2), ((x, z), thick / 2), (inner, thick / 2), (inner, -thick / 2)):
            xr = px * math.cos(tilt) - dy * math.sin(tilt)
            yr = px * math.sin(tilt) + dy * math.cos(tilt)
            pts.append((cx + xr, cy + yr, cz + pz))
        ring.append(pts)
    for i in range(seg):
        r0, r1 = ring[i], ring[(i + 1) % seg]
        for k in range(4):
            faces.append([r0[k], r0[(k + 1) % 4], r1[(k + 1) % 4], r1[k]])
    return faces


def tail(spine, widths, twist):
    """A flat hanging cloth end along `spine`, closed, with a slanted cut end."""
    thick = 0.019
    rows = []
    for idx, ((x, y, z), w) in enumerate(zip(spine, widths)):
        t = twist * idx / (len(spine) - 1)
        dx, dz = math.cos(t) * w / 2, math.sin(t) * w / 2
        nx, nz = -math.sin(t) * thick, math.cos(t) * thick
        rows.append([
            (x - dx + nx, y, z - dz + nz),
            (x + dx + nx, y, z + dz + nz),
            (x + dx - nx, y, z + dz - nz),
            (x - dx - nx, y, z - dz - nz),
        ])
    # Slanted cut end: the outer corner hangs lower, as a cut triangle does.
    for k in (0, 3):
        x, y, z = rows[-1][k]
        rows[-1][k] = (x, y - 0.035, z)
    faces = []
    for r0, r1 in zip(rows, rows[1:]):
        for k in range(4):
            faces.append([r0[k], r0[(k + 1) % 4], r1[(k + 1) % 4], r1[k]])
    faces.append(list(reversed(rows[0])))
    faces.append(rows[-1])
    return faces


def build(out, keep=False):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    target = Path(out) / "clothing" / "sailcloth_neckerchief.glb"
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango neckerchief export")
    bpy.context.scene.collection.children.link(collection)

    materials = []
    for name in ORDER:
        hex_colour, roughness = PAINT[name]
        material = bpy.data.materials.new(f"neckerchief_{name}")
        material.use_nodes = True
        bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Base Color"].default_value = (*srgb(hex_colour), 1.0)
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = roughness
        material.diffuse_color = (*srgb(hex_colour), 1.0)
        materials.append(material)

    bm = build_mesh()
    bm.normal_update()
    mesh = bpy.data.meshes.new("sailcloth_neckerchief")
    bm.to_mesh(mesh)
    bm.free()
    for material in materials:
        mesh.materials.append(material)
    obj = bpy.data.objects.new("sailcloth_neckerchief", mesh)
    collection.objects.link(obj)

    for other in bpy.context.selected_objects:
        other.select_set(False)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj

    def cleanup():
        bpy.data.objects.remove(obj)
        bpy.data.meshes.remove(mesh)
        for material in materials:
            bpy.data.materials.remove(material)
        bpy.data.collections.remove(collection)
        for other in selected:
            if other.name in bpy.data.objects:
                other.select_set(True)
        if active and active.name in bpy.data.objects:
            bpy.context.view_layer.objects.active = active

    try:
        bpy.ops.export_scene.gltf(
            filepath=str(target),
            export_format="GLB",
            use_selection=True,
            use_active_scene=True,
            export_yup=True,
            export_apply=True,
            export_materials="EXPORT",
            export_animations=False,
        )
    except Exception:
        cleanup()
        raise
    if keep:
        # Left in the scene for a review render; call the returned cleanup after.
        return target, cleanup
    cleanup()
    return target


if __name__ == "__main__":
    out = globals().get("OUT")
    if out is None and "--" in sys.argv:
        out = sys.argv[sys.argv.index("--") + 1]
    if out is None:
        raise SystemExit("set OUT or pass an output directory after --")
    print(build(out, keep=globals().get("KEEP", False)))
