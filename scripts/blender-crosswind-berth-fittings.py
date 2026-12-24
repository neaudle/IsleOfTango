"""Build Tango's original Crosswind berth fittings: the worn gear on the west
face of the Crosswind landing deck beside one work-skiff berth.

Run from BlenderMCP with OUT set to the model root
(`crates/sim_preview/assets/models/tango`), or use:
blender -b --factory-startup -P scripts/blender-crosswind-berth-fittings.py -- OUTPUT_DIRECTORY

It writes harbor/crosswind-berth-fittings.glb under OUTPUT_DIRECTORY. Then run
python scripts/glb-trim-scenes.py OUTPUT_DIRECTORY/harbor/crosswind-berth-fittings.glb --index 0
so the fittings are the file's only scene (Preview loads `#Scene0`) and no
scene lacks a `nodes` list, which Bevy's glTF loader rejects. Built
from primitives here: no imported, generated, paid or textured parts.

Frame (glTF/Bevy axes, metres, Y up), fitted to `src/scene.rs` and
`sim_core::geography::ground` as they stand:
- origin: the top of the deck on its west (channel) face, level with one berth.
  Place one copy unrotated at (apron.x - 2.9, deck_top(), slot.z) for every
  `Piers::crosswind_slots` slot. The deck is 5.8 m wide, centred on apron.x.
- -X is the water side; the deck runs on +X; the berth (and the moored hull,
  bow +Z) lies along Z. Berths are 8 m apart, so the set stays in |z| < 3.3.
- the deck slab is 0.44 m thick; mean water is 3.34 m below the deck top
  (water::LEVEL -3.2 against deck_top 0.14) and spring tides move it 0.78 m
  either way, so the face gear runs from above the deck to y = -5.0.
- the skiff berth is at x = -2.1 here with a 2.7 m beam, so its side lies at
  about x = -0.75; the hanging fenders stand off to x = -0.45.
- the catch crate lands at x = +0.9, z = 0 (`boat.rs`), so the deck strip
  0.4 < x < 1.4 around z = 0 is left clear.
"""
import math
import random
import sys
from pathlib import Path

import bmesh
import bpy

DECK = 0.0
SLAB = 0.44
MEAN_WATER = -3.34
FOOT = -5.0
PILE_Z = (-1.85, 1.85)  # where scene.rs draws its stand-in fender posts
CLEAT_Z = (-2.55, 2.55)

COLOURS = {
    "pile_timber": (0x6B5B4C, 0.95),
    "pile_wet": (0x3F3A33, 0.8),
    "weed": (0x4F5A2E, 0.9),
    "barnacle": (0xB9B4A2, 0.98),
    "waler": (0x7A6A58, 0.93),
    "scuff_paint": (0x4F7F7C, 0.9),  # skiff teal rubbed off onto the timber
    "rub_red": (0x8F5F52, 0.9),
    "iron": (0x3B3936, 0.7),
    "rust": (0x8A4F2E, 0.95),
    "ladder_galv": (0x8D918C, 0.75),
    "fender_rubber": (0x2A2927, 0.85),
    "fender_buoy": (0xC46A3A, 0.88),
    "rope": (0xD4C4A1, 0.95),
    "rope_tarred": (0x5A4A36, 0.95),
    "tally": (0xE7D6A9, 0.9),
}


def srgb(hex_value):
    out = []
    for shift in (16, 8, 0):
        c = ((hex_value >> shift) & 0xFF) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return tuple(out)


def paint(name, hex_value, roughness):
    material = bpy.data.materials.new("crosswind_berth_" + name)
    material.diffuse_color = (*srgb(hex_value), 1.0)
    material.use_nodes = True
    bsdf = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = material.diffuse_color
    bsdf.inputs["Roughness"].default_value = roughness
    # Project convention: props stay non-metallic (tango_models checks it).
    bsdf.inputs["Metallic"].default_value = 0.0
    return material


def b(x, y, z):
    """Bevy/glTF (x, y up, z) -> Blender (x, -z, y)."""
    return (x, -z, y)


def cross(a, c):
    return (a[1] * c[2] - a[2] * c[1], a[2] * c[0] - a[0] * c[2], a[0] * c[1] - a[1] * c[0])


def norm(v):
    length = math.sqrt(sum(x * x for x in v)) or 1.0
    return tuple(x / length for x in v)


class Part:
    """One exported object: a bmesh plus the material names its faces use."""

    def __init__(self, name):
        self.name = name
        self.bm = bmesh.new()
        self.slots = []

    def slot(self, material):
        if material not in self.slots:
            self.slots.append(material)
        return self.slots.index(material)

    def faces(self, verts, polys, material):
        index = self.slot(material)
        vs = [self.bm.verts.new(b(*v)) for v in verts]
        for poly in polys:
            face = self.bm.faces.new([vs[i] for i in poly])
            face.material_index = index

    def box(self, lo, hi, material, yaw=0.0, tilt=0.0):
        """Box between Bevy corners lo and hi, yawed about Y and tilted about Z
        around its centre."""
        c = [(lo[i] + hi[i]) / 2 for i in range(3)]
        h = [(hi[i] - lo[i]) / 2 for i in range(3)]
        cy, sy = math.cos(yaw), math.sin(yaw)
        ct, st = math.cos(tilt), math.sin(tilt)
        verts = []
        for x in (-h[0], h[0]):
            for y in (-h[1], h[1]):
                for z in (-h[2], h[2]):
                    x1, y1 = x * ct - y * st, x * st + y * ct
                    x2, z2 = x1 * cy + z * sy, -x1 * sy + z * cy
                    verts.append((c[0] + x2, c[1] + y1, c[2] + z2))
        quads = [
            (0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1),
            (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3),
        ]
        self.faces(verts, quads, material)

    def tube(self, path, radius, material, sides=6, caps=True):
        """A faceted tube along a list of Bevy points."""
        index = self.slot(material)
        rings = []
        for k, p in enumerate(path):
            a = path[max(k - 1, 0)]
            c = path[min(k + 1, len(path) - 1)]
            t = norm([c[i] - a[i] for i in range(3)])
            ref = (0.0, 1.0, 0.0) if abs(t[1]) < 0.9 else (1.0, 0.0, 0.0)
            u = norm(cross(t, ref))
            v = cross(t, u)
            ring = []
            for s in range(sides):
                ang = math.tau * s / sides
                q = [p[i] + radius * (math.cos(ang) * u[i] + math.sin(ang) * v[i]) for i in range(3)]
                ring.append(self.bm.verts.new(b(*q)))
            rings.append(ring)
        for r0, r1 in zip(rings, rings[1:]):
            for s in range(sides):
                s2 = (s + 1) % sides
                self.bm.faces.new((r0[s], r0[s2], r1[s2], r1[s])).material_index = index
        if caps:
            self.bm.faces.new(list(reversed(rings[0]))).material_index = index
            self.bm.faces.new(rings[-1]).material_index = index

    def cylinder(self, centre, radius, half, material, axis="y", sides=8, bulge=0.0):
        """Closed cylinder along a Bevy axis; `bulge` swells the middle ring."""
        index = self.slot(material)

        def point(r, t, ang):
            p = list(centre)
            ai = "xyz".index(axis)
            o = [i for i in range(3) if i != ai]
            p[ai] += t
            p[o[0]] += r * math.cos(ang)
            p[o[1]] += r * math.sin(ang)
            return p

        stations = [(-half, radius * 0.8), (-half * 0.75, radius), (0.0, radius * (1 + bulge)),
                    (half * 0.75, radius), (half, radius * 0.8)]
        rings = []
        for t, r in stations:
            rings.append([self.bm.verts.new(b(*point(r, t, math.tau * s / sides))) for s in range(sides)])
        for r0, r1 in zip(rings, rings[1:]):
            for s in range(sides):
                s2 = (s + 1) % sides
                self.bm.faces.new((r0[s], r0[s2], r1[s2], r1[s])).material_index = index
        self.bm.faces.new(list(reversed(rings[0]))).material_index = index
        self.bm.faces.new(rings[-1]).material_index = index

    def torus(self, centre, major, minor, material, normal_axis="x", seg=12, sides=6):
        index = self.slot(material)
        rings = []
        for i in range(seg):
            a = math.tau * i / seg
            ring = []
            for j in range(sides):
                c = math.tau * j / sides
                r = major + minor * math.cos(c)
                along = minor * math.sin(c)
                if normal_axis == "x":
                    p = (centre[0] + along, centre[1] + r * math.sin(a), centre[2] + r * math.cos(a))
                else:
                    p = (centre[0] + r * math.cos(a), centre[1] + along, centre[2] + r * math.sin(a))
                ring.append(self.bm.verts.new(b(*p)))
            rings.append(ring)
        for i in range(seg):
            r0, r1 = rings[i], rings[(i + 1) % seg]
            for j in range(sides):
                j2 = (j + 1) % sides
                self.bm.faces.new((r0[j], r0[j2], r1[j2], r1[j])).material_index = index


def face_timber(rng):
    """Fender piles, walers and the growth bands left by the tide."""
    part = Part("crosswind_berth_face")
    for z in PILE_Z:
        x0, x1 = -0.36, -0.04
        # Above the reach of spring tides: dry, silvered timber with a cap.
        part.box((x0, -2.4, z - 0.16), (x1, 0.32, z + 0.16), "pile_timber")
        part.box((x0 - 0.02, 0.32, z - 0.18), (x1 + 0.02, 0.4, z + 0.18), "rope_tarred")
        # Tidal band: dark and wet, then weed, barnacles low down.
        part.box((x0 + 0.005, -3.1, z - 0.155), (x1 - 0.005, -2.4, z + 0.155), "pile_wet")
        part.box((x0 - 0.01, -3.9, z - 0.165), (x1, -3.1, z + 0.165), "weed")
        part.box((x0 - 0.015, -4.25, z - 0.17), (x1, -3.9, z + 0.17), "barnacle")
        part.box((x0, FOOT, z - 0.15), (x1, -4.25, z + 0.15), "pile_wet")
        # Where every skiff gunwale has leaned: teal paint ground into the
        # timber at rail height across the tide range.
        part.box((x0 - 0.012, -2.95 + rng.uniform(-0.05, 0.05), z - 0.1),
                 (x0 + 0.02, -2.35, z + 0.12), "scuff_paint")
        # Through-bolt plates top and bottom where the pile meets the walers.
        for y in (-0.22, -2.62):
            part.box((x0 - 0.03, y - 0.07, z - 0.07), (x0, y + 0.07, z + 0.07), "rust")
    # Walers: one along the deck slab, one low at half-tide, pile to pile and
    # a little beyond, bolted back to the deck structure.
    part.box((-0.1, -0.36, -3.2), (0.0, -0.08, 3.2), "waler")
    part.box((-0.12, -2.78, -2.4), (-0.02, -2.5, 2.4), "pile_wet")
    # A replaced length of top waler: newer, redder board in the middle.
    part.box((-0.105, -0.34, 0.6), (-0.005, -0.1, 2.15), "rub_red")
    return part


def ladder():
    """Galvanised boarding ladder amidships, with grab rails above the deck."""
    part = Part("crosswind_berth_ladder")
    x = -0.24
    for z in (-0.24, 0.24):
        # Stile down the face into the water, kinked in onto stand-off brackets.
        part.tube([(x, FOOT + 0.4, z), (x, -0.05, z), (x + 0.02, 0.55, z),
                   (x + 0.18, 0.95, z), (x + 0.42, 0.98, z), (0.42, 0.02, z)],
                  0.03, "ladder_galv", sides=6)
        for y in (-0.3, -2.7, -4.2):
            part.box((x, y - 0.04, z - 0.03), (0.0, y + 0.04, z + 0.03), "rust")
        # Base plate where the rail is bolted through the deck.
        part.box((0.34, 0.0, z - 0.07), (0.5, 0.02, z + 0.07), "iron")
    for i in range(16):
        y = -0.3 - i * 0.3
        if y < FOOT + 0.45:
            break
        material = "ladder_galv" if y > -2.5 else ("weed" if y > -3.9 else "barnacle")
        part.tube([(x, y, -0.24), (x, y, 0.24)], 0.02, material, sides=5)
    return part


def fenders(rng):
    """Two worn hanging fenders and an old tyre on the north pile."""
    part = Part("crosswind_berth_fenders")
    for z, colour, swing in ((-1.05, "fender_rubber", 0.03), (1.05, "fender_buoy", -0.02)):
        top = (-0.12, 0.05, z)
        body = (-0.32, -2.95, z + swing)
        # Lanyard from the deck edge, knotted round the top waler.
        part.tube([(0.12, 0.04, z), top, (body[0] + 0.03, body[1] + 0.52, body[2])],
                  0.016, "rope", sides=4, caps=False)
        part.cylinder(body, 0.14, 0.45, colour, axis="y", sides=10, bulge=0.06)
        # Chafed band where the hull rides.
        part.cylinder((body[0], body[1] - 0.05, body[2]), 0.152, 0.08,
                      "barnacle" if colour == "fender_rubber" else "rub_red",
                      axis="y", sides=10)
    # A lorry tyre lashed flat against the south pile at gunwale height.
    tz = PILE_Z[0]
    part.torus((-0.48, -2.7, tz), 0.3, 0.1, "fender_rubber", normal_axis="x", seg=14, sides=6)
    part.tube([(-0.1, 0.02, tz + 0.12), (-0.46, -2.36, tz + 0.12)], 0.015, "rope_tarred", sides=4)
    part.tube([(-0.1, 0.02, tz - 0.12), (-0.46, -2.36, tz - 0.12)], 0.015, "rope_tarred", sides=4)
    return part


def cleat(part, z, turned):
    """Cast iron horn cleat on a hardwood pad, horns along the deck edge."""
    x = 0.32
    part.box((x - 0.12, 0.0, z - 0.24), (x + 0.12, 0.04, z + 0.24), "waler")
    part.box((x - 0.05, 0.04, z - 0.07), (x + 0.05, 0.16, z + 0.07), "iron")
    part.tube([(x, 0.15, z - 0.2), (x, 0.18, z - 0.08), (x, 0.19, z),
               (x, 0.18, z + 0.08), (x, 0.15, z + 0.2)], 0.035, "iron", sides=6)
    part.box((x - 0.045, 0.0, z - 0.11), (x + 0.045, 0.03, z + 0.11), "rust")
    if turned:
        # Mooring line made fast with figure-eight turns, then away to the bow.
        for k, (a, c) in enumerate(((-0.17, 0.17), (0.17, -0.17), (-0.14, 0.14))):
            part.tube([(x - 0.06, 0.2 + k * 0.025, z + a), (x + 0.06, 0.2 + k * 0.025, z + c)],
                      0.016, "rope", sides=4)


def deck_gear(rng):
    """Cleats at bow and stern, a coiled spare line and a berth tally board."""
    part = Part("crosswind_berth_deck")
    cleat(part, CLEAT_Z[0], turned=False)
    cleat(part, CLEAT_Z[1], turned=True)
    # The working line leaves the north cleat for the skiff's bow, sagging over
    # the edge and into the water out toward the hull.
    z = CLEAT_Z[1]
    part.tube([(0.3, 0.22, z), (0.05, 0.08, z + 0.05), (-0.25, -0.6, z + 0.1),
               (-0.6, -2.1, z + 0.15), (-0.75, -3.3, z + 0.2)], 0.018, "rope", sides=4)
    # A spare stern line, coiled flat on the deck beside the south cleat.
    cz = CLEAT_Z[0] + 0.3
    for k in range(4):
        part.torus((0.85, 0.025 + 0.035 * k, cz), 0.26 - 0.03 * k, 0.022,
                   "rope_tarred" if k % 2 else "rope", normal_axis="y", seg=12, sides=4)
    # A tally board screwed to the top waler: a blank cream square with a
    # skiff-teal band, so a berth reads as someone's from the water.
    part.box((-0.13, -0.4, -0.38), (-0.1, -0.04, 0.38), "tally")
    part.box((-0.135, -0.3, -0.38), (-0.1, -0.2, 0.38), "scuff_paint")
    return part


def build(out):
    if bpy.context.mode != "OBJECT":
        raise RuntimeError("Exit Blender's current edit operation before exporting.")
    target = Path(out) / "harbor" / "crosswind-berth-fittings.glb"
    selected = list(bpy.context.selected_objects)
    active = bpy.context.view_layer.objects.active
    collection = bpy.data.collections.new("Tango crosswind berth fittings export")
    bpy.context.scene.collection.children.link(collection)
    materials = {name: paint(name, *spec) for name, spec in COLOURS.items()}

    rng = random.Random(4412)  # fixed so the export is repeatable
    objects, meshes = [], []
    for part in (face_timber(rng), ladder(), fenders(rng), deck_gear(rng)):
        bm = part.bm
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.normal_update()
        mesh = bpy.data.meshes.new(part.name)
        bm.to_mesh(mesh)
        bm.free()
        for name in part.slots:
            mesh.materials.append(materials[name])
        for poly in mesh.polygons:
            poly.use_smooth = False
        obj = bpy.data.objects.new(part.name, mesh)
        collection.objects.link(obj)
        objects.append(obj)
        meshes.append(mesh)

    for other in bpy.context.selected_objects:
        other.select_set(False)
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    keep = globals().get("KEEP")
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
    finally:
        if not keep:
            for obj in objects:
                bpy.data.objects.remove(obj)
            for mesh in meshes:
                bpy.data.meshes.remove(mesh)
            for material in materials.values():
                bpy.data.materials.remove(material)
            bpy.data.collections.remove(collection)
        for other in selected:
            if other.name in bpy.data.objects:
                other.select_set(True)
        if active and active.name in bpy.data.objects:
            bpy.context.view_layer.objects.active = active
    return target


if __name__ == "__main__":
    out = globals().get("OUT")
    if out is None and "--" in sys.argv:
        out = sys.argv[sys.argv.index("--") + 1]
    if out is None:
        raise SystemExit("set OUT or pass an output directory after --")
    print(build(out))
