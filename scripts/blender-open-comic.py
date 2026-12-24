"""Build Tango's original open comic: a small, worn paperback held open.

Run from BlenderMCP with OUT set to the target directory, or use:
blender -b --factory-startup -P scripts/blender-open-comic.py -- OUTPUT_DIRECTORY

It writes props/open_comic.glb under OUTPUT_DIRECTORY (the props folder must
already exist; in the repo it does). The comic is built from primitives
only, with no imported, generated, paid or textured parts and nothing from
the private references. It is the household's copy of "Harbour Adventures"
(content/items/equipment/0188-comic-book.toml), read at the home table.

Orientation in the exported glTF (Y up), in the frame of the `OpenComic`
held implement in src/activity.rs, whose 0.96 x 0.57 placeholder it replaces:
the origin is the middle of the spread; the spread runs along X with the
spine along Z at x = 0; the printed pages face +Y; the page tops are at -Z
(away from a reader at +Z). It spans 0.96 x 0.57 over the cover and about
y = -0.07 to 0, inside the placeholder's height range, so implement_transform
needs no change. Sizes are Preview units (a resident's paw span), not
real-world centimetres.

Worn details: a shallow V where the spine lies lowest, a creased paler
spine, scuffed cover corners, a dog-eared page corner, and a tea ring on the
left page's bottom margin from being read at the table.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy

HALF_W = 0.48  # cover half-width (x)
HALF_D = 0.285  # cover half-depth (z)
COVER_T = 0.006
PAGE_IN, PAGE_OUT, PAGE_D = 0.008, 0.462, 0.265
# Columns across one page, gutter (0) to outer edge (1).
COLS = [0.0, 0.05, 0.12, 0.22, 0.34, 0.5, 0.67, 0.84, 1.0]
LIFT = 0.0015  # print sits just above the paper so it never z-fights


def srgb(hex_colour):
    channels = [(hex_colour >> s & 0xFF) / 255 for s in (16, 8, 0)]
    return tuple(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels)


PAINT = {
    "cover": (0x285B77, 0.85),  # faded teal paperback cover
    "cover_scuff": (0x8FA8AE, 0.95),  # corners rubbed back to the card
    "spine": (0x6E8D99, 0.95),  # creased, paler spine
    "paper": (0xFFEDCF, 0.9),
    "page_edge": (0xE2CDA4, 0.95),  # yellowed page block
    "page_back": (0xCDBB98, 0.95),  # reverse of the dog-ear, faint show-through
    "ink": (0x2A2730, 0.8),
    "bubble": (0xFFFDF4, 0.85),
    "red": (0xB84F34, 0.85),
    "teal": (0x377D89, 0.85),
    "sky": (0x86B9D6, 0.85),
    "sea": (0x2F5E8C, 0.85),
    "mustard": (0xE0A93A, 0.85),
    "pink": (0xE59A8E, 0.85),
    "green": (0x6F9A4C, 0.85),
    "violet": (0x7A5A92, 0.85),
    "orange": (0xE87A2E, 0.85),
    "tea": (0xC4A274, 0.95),
}
ORDER = list(PAINT)


def to_blender(x, y, z):
    """glTF (Y up, page tops at -Z) to Blender (Z up)."""
    return (x, -z, y)


def cover_top(x):
    """The cover lies in a shallow V: the spine lowest, the edges raised."""
    return -0.064 + 0.018 * min(abs(x) / HALF_W, 1.0) + COVER_T


def stack(t):
    """Page block thickness from the gutter (t = 0) to the outer edge (t = 1)."""
    rise = 0.007 + 0.03 * math.sin(math.pi / 2 * min(t / 0.34, 1.0))
    return rise - 0.008 * max(0.0, (t - 0.34) / 0.66)


def page_x(t):
    return PAGE_IN + t * (PAGE_OUT - PAGE_IN)


def page_y(t):
    """Height of the paper surface, piecewise linear between COLS like the mesh."""
    t = min(max(t, 0.0), 1.0)
    for a, b in zip(COLS, COLS[1:]):
        if t <= b:
            f = (t - a) / (b - a)
            ya = cover_top(page_x(a)) + stack(a)
            yb = cover_top(page_x(b)) + stack(b)
            return ya + f * (yb - ya)
    return cover_top(page_x(1.0)) + stack(1.0)


class Builder:
    def __init__(self):
        self.bm = bmesh.new()

    def face(self, points, material, facing):
        """Add a face from glTF points, wound so its normal points along `facing`."""
        verts = [self.bm.verts.new(to_blender(*p)) for p in points]
        f = self.bm.faces.new(verts)
        f.normal_update()
        if f.normal.dot(to_blender(*facing)) < 0:
            f.normal_flip()
        f.material_index = ORDER.index(material)
        return f


# Printed area of a page, in page coordinates u (gutter 0 to outer edge 1)
# and v (top 0 to bottom 1).
MARGIN_GUTTER, MARGIN_OUTER, MARGIN_TOP, MARGIN_BOTTOM = 0.07, 0.06, 0.035, 0.05
GAP = 0.014


def page_point(side, u, v, lift):
    t = MARGIN_GUTTER + u * (1 - MARGIN_GUTTER - MARGIN_OUTER)
    z = -PAGE_D + MARGIN_TOP * 2 * PAGE_D + v * (1 - MARGIN_TOP - MARGIN_BOTTOM) * 2 * PAGE_D
    return (side * page_x(t), page_y(t) + lift, z)


def u_to_t(u):
    return MARGIN_GUTTER + u * (1 - MARGIN_GUTTER - MARGIN_OUTER)


def panel(b, side, u0, u1, v0, v1, material, lift=LIFT, inset=True):
    """A flat-colour panel that follows the curve of the page."""
    if inset:
        g_u = GAP / (2 * (PAGE_OUT - PAGE_IN))
        g_v = GAP / (4 * PAGE_D)
        u0, u1, v0, v1 = u0 + g_u, u1 - g_u, v0 + g_v, v1 - g_v
    # Break the panel at every mesh column it crosses so it hugs the paper.
    us = [u0] + [
        (c - MARGIN_GUTTER) / (1 - MARGIN_GUTTER - MARGIN_OUTER)
        for c in COLS
        if u0 < (c - MARGIN_GUTTER) / (1 - MARGIN_GUTTER - MARGIN_OUTER) < u1
    ] + [u1]
    for a, c in zip(us, us[1:]):
        b.face(
            [
                page_point(side, a, v0, lift),
                page_point(side, c, v0, lift),
                page_point(side, c, v1, lift),
                page_point(side, a, v1, lift),
            ],
            material,
            (0, 1, 0),
        )


def blob(b, side, cu, cv, ru, rv, n, material, lift):
    """A small ngon drawn on the page (speech bubble, sun, head)."""
    b.face(
        [
            page_point(side, cu + ru * math.cos(i * math.tau / n), cv + rv * math.sin(i * math.tau / n), lift)
            for i in range(n)
        ],
        material,
        (0, 1, 0),
    )


def tri(b, side, pts, material, lift):
    b.face([page_point(side, u, v, lift) for u, v in pts], material, (0, 1, 0))


def build_mesh():
    b = Builder()
    for side in (-1, 1):
        # Cover: top, bottom and the three outer edges, in two slopes.
        xs = [0.0, side * 0.24, side * HALF_W]
        for xa, xc in zip(xs, xs[1:]):
            ya, yc = cover_top(xa), cover_top(xc)
            b.face([(xa, ya, -HALF_D), (xc, yc, -HALF_D), (xc, yc, HALF_D), (xa, ya, HALF_D)], "cover", (0, 1, 0))
            b.face(
                [(xa, ya - COVER_T, -HALF_D), (xc, yc - COVER_T, -HALF_D), (xc, yc - COVER_T, HALF_D), (xa, ya - COVER_T, HALF_D)],
                "cover",
                (0, -1, 0),
            )
            for z in (-HALF_D, HALF_D):
                b.face([(xa, ya, z), (xc, yc, z), (xc, yc - COVER_T, z), (xa, ya - COVER_T, z)], "cover", (0, 0, z))
        xe, ye = side * HALF_W, cover_top(side * HALF_W)
        b.face([(xe, ye, -HALF_D), (xe, ye, HALF_D), (xe, ye - COVER_T, HALF_D), (xe, ye - COVER_T, -HALF_D)], "cover", (side, 0, 0))
        # Corners rubbed pale where thumbs hold the book.
        for z in (-HALF_D, HALF_D):
            k = 0.034
            zi = z - math.copysign(k, z)
            b.face(
                [(xe, ye + 0.0008, z), (xe - side * k, cover_top(xe - side * k) + 0.0008, z), (xe, ye + 0.0008, zi)],
                "cover_scuff",
                (0, 1, 0),
            )

        # Page block: curved top, front/back page edges and the outer edge.
        for ta, tc in zip(COLS, COLS[1:]):
            xa, xc = side * page_x(ta), side * page_x(tc)
            ya, yc = page_y(ta), page_y(tc)
            b.face([(xa, ya, -PAGE_D), (xc, yc, -PAGE_D), (xc, yc, PAGE_D), (xa, ya, PAGE_D)], "paper", (0, 1, 0))
            for z in (-PAGE_D, PAGE_D):
                b.face([(xa, ya, z), (xc, yc, z), (xc, cover_top(xc), z), (xa, cover_top(xa), z)], "page_edge", (0, 0, z))
        xo, yo = side * page_x(1.0), page_y(1.0)
        b.face([(xo, yo, -PAGE_D), (xo, yo, PAGE_D), (xo, cover_top(xo), PAGE_D), (xo, cover_top(xo), -PAGE_D)], "page_edge", (side, 0, 0))

    # Creased spine: a half-round under the gutter.
    r, n = 0.014, 5
    ring = [(math.cos(math.pi + i * math.pi / n) * r, -0.058 + math.sin(math.pi + i * math.pi / n) * r * 0.7) for i in range(n + 1)]
    for (xa, ya), (xc, yc) in zip(ring, ring[1:]):
        b.face([(xa, ya, -HALF_D), (xc, yc, -HALF_D), (xc, yc, HALF_D), (xa, ya, HALF_D)], "spine", (0, -1, 0))

    L, R = -1, 1
    # Left page: two panels, a wide sea splash, then two.
    panel(b, L, 0.0, 0.55, 0.0, 0.3, "sky")
    panel(b, L, 0.55, 1.0, 0.0, 0.3, "red")
    panel(b, L, 0.0, 1.0, 0.3, 0.62, "sky")
    panel(b, L, 0.0, 1.0, 0.47, 0.62, "sea", lift=LIFT * 2, inset=False)  # the bay under the sky
    panel(b, L, 0.0, 0.4, 0.62, 1.0, "mustard")
    panel(b, L, 0.4, 1.0, 0.62, 1.0, "pink")
    # Right page: a big action panel, a row of three, then two.
    panel(b, R, 0.0, 1.0, 0.0, 0.42, "orange")
    panel(b, R, 0.0, 0.33, 0.42, 0.7, "green")
    panel(b, R, 0.33, 0.66, 0.42, 0.7, "sky")
    panel(b, R, 0.66, 1.0, 0.42, 0.7, "mustard")
    panel(b, R, 0.0, 0.6, 0.7, 1.0, "teal")
    panel(b, R, 0.6, 1.0, 0.7, 1.0, "violet")

    hi = LIFT * 3
    # The hero: a round-headed, sharp-eared silhouette in the action panel.
    blob(b, R, 0.5, 0.25, 0.13, 0.11, 8, "ink", hi)
    tri(b, R, [(0.39, 0.2), (0.44, 0.06), (0.49, 0.17)], "ink", hi)
    tri(b, R, [(0.51, 0.17), (0.56, 0.06), (0.61, 0.2)], "ink", hi)
    # A boat on the splash panel's bay, and the sun.
    tri(b, L, [(0.25, 0.47), (0.55, 0.47), (0.48, 0.52)], "ink", hi)
    tri(b, L, [(0.37, 0.47), (0.37, 0.36), (0.45, 0.46)], "bubble", hi)
    blob(b, L, 0.82, 0.38, 0.06, 0.04, 6, "mustard", hi)
    # Speech bubbles.
    for side, u, v in [(L, 0.27, 0.1), (L, 0.7, 0.75), (R, 0.82, 0.1), (R, 0.15, 0.5), (R, 0.3, 0.82)]:
        blob(b, side, u, v, 0.11, 0.045, 6, "bubble", hi)
    # A tea ring on the left page's bottom margin.
    cu, cv, rr = 0.72, 0.86, 0.075
    for i in range(10):
        a0, a1 = i * math.tau / 10, (i + 1) * math.tau / 10
        pts = [
            (cu + rr * math.cos(a0), cv + rr * 1.6 * math.sin(a0)),
            (cu + rr * math.cos(a1), cv + rr * 1.6 * math.sin(a1)),
            (cu + rr * 0.8 * math.cos(a1), cv + rr * 1.28 * math.sin(a1)),
            (cu + rr * 0.8 * math.cos(a0), cv + rr * 1.28 * math.sin(a0)),
        ]
        b.face([page_point(L, u, v, hi + 0.0005) for u, v in pts], "tea", (0, 1, 0))

    # Dog-eared top outer corner of the right page, folded over onto the page.
    x0, x1 = page_x(1.0) - 0.08, page_x(1.0)
    z0, z1 = -PAGE_D, -PAGE_D + 0.08
    y = page_y(1.0) + 0.004
    b.face([(x0, y, z0), (x1, y, z1), (x0, y, z1)], "page_back", (0, 1, 0))
    b.face([(x0, y - 0.0015, z0), (x1, y - 0.0015, z1), (x0, y - 0.0015, z1)], "page_back", (0, -1, 0))

    # Cover art underneath: the front cover (left half) and back cover (right).
    def under(x0, x1, z0, z1, material):
        xs = sorted([x0, x1])
        pts = [(xs[0], z0), (xs[1], z0), (xs[1], z1), (xs[0], z1)]
        b.face([(x, cover_top(x) - COVER_T - 0.001, z) for x, z in pts], material, (0, -1, 0))

    under(-0.06, -0.44, -0.25, -0.13, "mustard")  # title band
    under(-0.14, -0.36, -0.08, 0.17, "red")  # cover art block
    under(0.3, 0.42, 0.17, 0.25, "bubble")  # price box
    return b.bm


def build(out, keep=False):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    target = Path(out) / "props" / "open_comic.glb"
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango open comic export")
    bpy.context.scene.collection.children.link(collection)

    materials = []
    for name in ORDER:
        hex_colour, roughness = PAINT[name]
        material = bpy.data.materials.new(f"comic_{name}")
        material.use_nodes = True
        bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Base Color"].default_value = (*srgb(hex_colour), 1.0)
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = roughness
        material.diffuse_color = (*srgb(hex_colour), 1.0)
        materials.append(material)

    bm = build_mesh()
    bm.normal_update()
    mesh = bpy.data.meshes.new("open_comic")
    bm.to_mesh(mesh)
    bm.free()
    for material in materials:
        mesh.materials.append(material)
    for poly in mesh.polygons:
        poly.use_smooth = False
    obj = bpy.data.objects.new("open_comic", mesh)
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
